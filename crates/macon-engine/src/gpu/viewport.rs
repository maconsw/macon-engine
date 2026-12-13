//! Texture của viewport nhúng: vẽ nội dung vào texture riêng, ghép lên khung như một quad 1:1.

use super::pipeline::{create_textured_quad_pipeline, texture_sampler_layout};
use crate::memory::{CacheDesc, CacheError, CacheKind, CacheLink, MemoryLedger};

/// Tên của pool viewport trong sổ cái bộ nhớ (bản thể 0, loại `GpuLayer`).
pub(crate) const VIEWPORT_POOL_NAME: &str = "macon.viewport_pool";

struct Entry {
    size: (u32, u32),
    // Giữ texture sống cùng view/bind group.
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    in_use: bool,
    /// Byte của texture đã được đặt trước trong sổ cái để giữ qua khung.
    reserved: bool,
}

impl Entry {
    fn bytes(&self) -> u64 {
        u64::from(self.size.0) * u64::from(self.size.1) * 4
    }
}

/// Pool texture theo kích thước, tái dùng giữa các khung.
///
/// Gắn sổ cái bộ nhớ ([`ViewportPool::attach`]): texture tạo trong khung là bộ nhớ làm việc của khung
/// (trần cứng `ResourceBudget` quyết, như trước); muốn GIỮ nó qua khung thì cuối khung phải đặt trước
/// byte của nó (loại `GpuLayer`). Bị từ chối thì texture không được giữ (ADR 0017 QĐ-12.3 bước 3).
/// Không gắn sổ thì giữ như trước.
pub(crate) struct ViewportPool {
    pub(crate) pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    /// `None` = chỗ trống do `release_idle` để lại. Chỉ số một mục KHÔNG đổi cho tới `end_frame`, nên
    /// slot đã trao cho người gọi trong khung luôn trỏ đúng texture.
    entries: Vec<Option<Entry>>,
    created: u64,
    /// Liên kết với sổ cái; `None` khi chưa gắn.
    memory: Option<CacheLink>,
}

impl ViewportPool {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = texture_sampler_layout(device);
        let pipeline = create_textured_quad_pipeline(
            device,
            format,
            &layout,
            "viewport blit",
            include_str!("blit.wgsl"),
        );
        // Ghép 1:1 nên lọc tuyến tính hay gần nhất cho cùng kết quả; dùng mặc định (gần nhất).
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        Self {
            pipeline,
            layout,
            sampler,
            format,
            entries: Vec::new(),
            created: 0,
            memory: None,
        }
    }

    /// Gắn pool vào `ledger` (bỏ liên kết cũ). Texture đang giữ bị bỏ (chưa được đặt trước ở sổ mới);
    /// khung sau tạo lại.
    pub(crate) fn attach(&mut self, ledger: &MemoryLedger) -> Result<(), CacheError> {
        self.release_idle();
        // Hủy đăng ký cũ TRƯỚC (cùng sổ thì tên mới không bị coi là trùng).
        self.memory.take();
        self.memory = Some(CacheLink::register(
            ledger,
            CacheDesc::new(VIEWPORT_POOL_NAME, CacheKind::GpuLayer),
        )?);
        Ok(())
    }

    /// Bỏ texture ở ô `slot` (phải rảnh); trả byte về sổ nếu đã đặt trước.
    fn drop_entry(&mut self, slot: usize) {
        #[cfg(test)]
        if self.entries[slot].is_some() {
            super::lock::before_destroy();
        }
        if let Some(entry) = self.entries[slot].take()
            && entry.reserved
            && let Some(memory) = &self.memory
        {
            memory.release(entry.bytes());
        }
    }

    /// Bỏ texture rảnh đã giữ (giữa hai khung: mọi texture) cho tới khi phần giữ vừa hạn mức hiện tại
    /// trong sổ. Hạn mức đổi ở mọi lần sổ chia lại (đăng ký/hủy cache cùng loại, đổi trọng số, đổi hồ
    /// sơ, áp lực); runner gọi sau mỗi lần app xử lý sự kiện và khi áp lực đổi, `end_frame` tự cắt
    /// cuối mỗi khung. Hạn mức 0 thì bỏ hết.
    pub(crate) fn fit_to_quota(&mut self) {
        self.trim_to_quota();
        self.report();
    }

    /// `true` nếu phần giữ đang vượt hạn mức hiện tại, tức [`ViewportPool::fit_to_quota`] sẽ bỏ
    /// texture. Chỉ đọc, không đụng GPU (người gọi quyết có cần khoá GPU không).
    pub(crate) fn over_quota(&self) -> bool {
        self.memory
            .as_ref()
            .is_some_and(|memory| self.held() > memory.quota())
    }

    /// Phần của [`ViewportPool::fit_to_quota`] không báo sổ: bỏ texture rảnh đã đặt trước (theo thứ
    /// tự ô) cho tới khi phần giữ ≤ hạn mức hiện tại. Không gắn sổ thì không làm gì.
    fn trim_to_quota(&mut self) {
        let Some(quota) = self.memory.as_ref().map(CacheLink::quota) else {
            return;
        };
        let mut held = self.held();
        for slot in 0..self.entries.len() {
            if held <= quota {
                break;
            }
            if let Some(entry) = &self.entries[slot]
                && !entry.in_use
                && entry.reserved
            {
                held -= entry.bytes();
                self.drop_entry(slot);
            }
        }
    }

    /// Byte đã đặt trước trong sổ (texture được giữ qua khung).
    fn held(&self) -> u64 {
        self.entries
            .iter()
            .flatten()
            .filter(|e| e.reserved)
            .map(Entry::bytes)
            .sum()
    }

    /// Đối chiếu số thật với sổ.
    fn report(&self) {
        if let Some(memory) = &self.memory {
            let entries = self.entries.iter().flatten().filter(|e| e.reserved).count();
            memory.report(self.held(), entries as u64);
        }
    }

    /// Lấy một texture kích thước `size` chưa dùng trong khung này (tái dùng hoặc tạo mới).
    pub(crate) fn acquire(&mut self, device: &wgpu::Device, size: (u32, u32)) -> usize {
        if let Some(slot) = self
            .entries
            .iter()
            .position(|e| e.as_ref().is_some_and(|e| !e.in_use && e.size == size))
        {
            self.entry_mut(slot).in_use = true;
            return slot;
        }
        self.created += 1;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("viewport"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let entry = Some(Entry {
            size,
            _texture: texture,
            view,
            bind_group,
            in_use: true,
            reserved: false,
        });
        // Dùng lại chỗ trống nếu có (chỉ số các mục khác không đổi), không thì thêm vào cuối.
        if let Some(free) = self.entries.iter().position(Option::is_none) {
            self.entries[free] = entry;
            free
        } else {
            self.entries.push(entry);
            self.entries.len() - 1
        }
    }

    fn entry(&self, slot: usize) -> &Entry {
        self.entries[slot]
            .as_ref()
            .expect("slot trỏ tới texture đã bị giải phóng")
    }

    fn entry_mut(&mut self, slot: usize) -> &mut Entry {
        self.entries[slot]
            .as_mut()
            .expect("slot trỏ tới texture đã bị giải phóng")
    }

    /// Tổng byte texture đang giữ (4 byte/pixel).
    pub(crate) fn bytes(&self) -> u64 {
        self.entries.iter().flatten().map(Entry::bytes).sum()
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.iter().flatten().count()
    }

    pub(crate) fn created(&self) -> u64 {
        self.created
    }

    pub(crate) fn view(&self, slot: usize) -> wgpu::TextureView {
        self.entry(slot).view.clone()
    }

    pub(crate) fn bind_group(&self, slot: usize) -> &wgpu::BindGroup {
        &self.entry(slot).bind_group
    }

    /// Giải phóng texture không dùng trong khung này (khi cần chỗ dưới ngân sách). Để lại chỗ trống,
    /// KHÔNG dồn mục: slot đang được giữ trong khung vẫn đúng.
    pub(crate) fn release_idle(&mut self) {
        for slot in 0..self.entries.len() {
            if self.entries[slot].as_ref().is_some_and(|e| !e.in_use) {
                self.drop_entry(slot);
            }
        }
    }

    /// Cuối khung, theo ba bước:
    /// 1. giải phóng texture không dùng trong khung này (vd. sau khi đổi cỡ cửa sổ);
    /// 2. texture đã đặt trước từ khung cũ được cắt theo hạn mức HIỆN TẠI (hạn mức có thể đã giảm từ
    ///    lúc đặt trước: cache khác cùng loại đăng ký, đổi trọng số...), như `fit_to_quota`;
    /// 3. texture mới của khung được giữ cho khung sau chỉ khi đặt trước được bây giờ (`try_reserve`
    ///    TRƯỚC khi giữ); bị từ chối thì bỏ.
    ///
    /// Sau bước này phần giữ ≤ hạn mức hiện tại (khi gắn sổ).
    pub(crate) fn end_frame(&mut self) {
        for slot in 0..self.entries.len() {
            if self.entries[slot].as_ref().is_some_and(|e| !e.in_use) {
                self.drop_entry(slot);
            }
        }
        for entry in self.entries.iter_mut().flatten() {
            if entry.reserved {
                entry.in_use = false;
            }
        }
        self.trim_to_quota();
        for slot in 0..self.entries.len() {
            let keep = match (&self.entries[slot], &self.memory) {
                (Some(entry), Some(memory)) if entry.in_use => {
                    memory.try_reserve(entry.bytes()).is_granted()
                }
                (Some(entry), None) if entry.in_use => true,
                // Ô trống, hoặc texture đã đặt trước còn lại sau bước 2.
                _ => continue,
            };
            if keep {
                if let Some(entry) = self.entries[slot].as_mut() {
                    entry.reserved = true;
                    entry.in_use = false;
                }
            } else {
                if let Some(entry) = self.entries[slot].as_mut() {
                    // Chưa đặt trước thì không có gì để trả.
                    entry.in_use = false;
                }
                self.drop_entry(slot);
            }
        }
        // Chỉ ở đây (cuối khung, không còn slot nào được giữ) mới dồn mục.
        self.entries.retain(Option::is_some);
        self.report();
    }
}
