//! Vẽ chữ: atlas glyph R8 (xếp theo kệ) + pipeline quad có mặt nạ alpha, và atlas RGBA8 (tạo lười,
//! tính vào ngân sách) cho glyph màu (emoji bitmap, COLR).

use std::collections::{HashMap, HashSet};

use cosmic_text::CacheKey;

use super::admit::{Admit, Item, SceneHolder};
use super::glyph_images::GlyphImages;
use super::instance::{linear_rgba, write_floats};
use super::pipeline::{PerSamples, create_textured_quad_pipeline, texture_sampler_layout};
use crate::damage::{PixelBox, add_glyph_ink};
use crate::display_list::TextPrimitive;
use crate::resource::{BYTES_PER_QUAD, Demand, FLOATS_PER_QUAD};
use crate::text::TextSystem;
use crate::text::{GlyphBitmap, PlacedGlyph, Raster};

/// Cạnh atlas (pixel). Đầy thì xoá atlas và dựng lại ở khung sau.
const ATLAS_SIZE: u32 = 2048;
/// Byte của atlas glyph R8.
pub(crate) const ATLAS_BYTES: u64 = ATLAS_SIZE as u64 * ATLAS_SIZE as u64;

/// Cạnh atlas màu RGBA8 (pixel): 4 MiB. Nhỏ hơn atlas mặt nạ vì glyph màu ít và tạo lười.
const COLOR_ATLAS_SIZE: u32 = 1024;
/// Byte của atlas màu khi đã được tạo.
pub(crate) const COLOR_ATLAS_BYTES: u64 = COLOR_ATLAS_SIZE as u64 * COLOR_ATLAS_SIZE as u64 * 4;

struct Shelf {
    y: u32,
    height: u32,
    cursor_x: u32,
}

/// Bộ xếp hình chữ nhật theo kệ ngang.
pub(crate) struct ShelfPacker {
    size: u32,
    shelves: Vec<Shelf>,
    next_y: u32,
}

impl ShelfPacker {
    pub(crate) fn new(size: u32) -> Self {
        Self {
            size,
            shelves: Vec::new(),
            next_y: 0,
        }
    }

    /// Chỗ cho ảnh `width` x `height`; `None` nếu hết chỗ.
    pub(crate) fn allocate(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if width > self.size || height > self.size {
            return None;
        }
        for shelf in &mut self.shelves {
            if shelf.height >= height && shelf.cursor_x + width <= self.size {
                let x = shelf.cursor_x;
                shelf.cursor_x += width;
                return Some((x, shelf.y));
            }
        }
        if self.next_y + height > self.size {
            return None;
        }
        let y = self.next_y;
        self.shelves.push(Shelf {
            y,
            height,
            cursor_x: width,
        });
        self.next_y += height;
        Some((0, y))
    }

    pub(crate) fn reset(&mut self) {
        self.shelves.clear();
        self.next_y = 0;
    }
}

#[derive(Clone, Copy)]
struct Slot {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    left: i32,
    top: i32,
    /// Nằm ở atlas màu (RGBA) thay vì atlas mặt nạ.
    color: bool,
}

/// Atlas màu RGBA8, chỉ tạo khi gặp glyph màu đầu tiên (và còn ngân sách).
struct ColorAtlas {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    packer: ShelfPacker,
}

/// Kết quả của `queue_text`.
pub(crate) struct Queued {
    /// Số instance glyph đã ghi.
    pub(crate) glyphs: u32,
    /// Số instance glyph màu đã ghi (vào buffer riêng).
    pub(crate) color_glyphs: u32,
    /// Số glyph/ký tự bỏ vì ngân sách instance (đã cộng vào `glyphs_dropped`).
    pub(crate) over_budget: u64,
    /// Biên pixel (chưa cắt clip) của mọi quad glyph đã ghi, theo `damage::quad_box`; `None` nếu không
    /// ghi quad nào hoặc không được yêu cầu tính (`record_ink` của `queue_text`).
    pub(crate) ink: Option<PixelBox>,
}

/// Giới hạn |toạ độ| pixel của gốc chữ (nhỏ hơn nhiều `i32::MAX`, chừa chỗ cho vị trí glyph).
const COORD_LIMIT: f32 = 1.0e9;

/// Gốc hộp chữ theo pixel vật lý (làm tròn, chặn trong `±COORD_LIMIT`); `None` nếu không hữu hạn (không vẽ).
pub(super) fn text_origin(text: &TextPrimitive, scale: f32) -> Option<(i32, i32)> {
    let (x, y) = (text.origin.x * scale, text.origin.y * scale);
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    // Chặn để cộng với vị trí glyph không tràn i32; chữ ở xa thế này nằm ngoài khung dù sao.
    Some((
        x.round().clamp(-COORD_LIMIT, COORD_LIMIT) as i32,
        y.round().clamp(-COORD_LIMIT, COORD_LIMIT) as i32,
    ))
}

/// Quad `[x, y, rộng, cao]` (pixel vật lý) của một glyph: gốc chữ + vị trí bút + lệch của ảnh glyph
/// (`left`, `top`, cỡ ảnh). Một định nghĩa cho cả instance ghi lên GPU lẫn biên damage.
pub(super) fn glyph_quad(
    origin: (i32, i32),
    glyph: &PlacedGlyph,
    (left, top): (i32, i32),
    (width, height): (u32, u32),
) -> [f32; 4] {
    [
        (origin.0 + glyph.x + left) as f32,
        (origin.1 + glyph.y - top) as f32,
        width as f32,
        height as f32,
    ]
}

/// Số mục tối đa của cache glyph trước khi bị xoá ở đầu khung kế tiếp.
const MAX_CACHE_ENTRIES: usize = 4096;

/// Glyph đã biết của một `TextSystem`. Id font trong `CacheKey` chỉ có nghĩa trong `TextSystem` cấp nó
/// (font đầu tiên của mọi hệ có cùng id), nên mỗi hệ có bảng riêng.
#[derive(Default)]
struct GlyphTable {
    /// `None` = glyph không có ảnh (khoảng trắng): nhớ để khỏi rasterize lại.
    slots: HashMap<CacheKey, Option<Slot>>,
    /// Khoá glyph không vẽ được đã biết (để khỏi đọc lại). KHÔNG xoá cùng `slots`: lý do nằm ở font, không ở atlas, và
    /// khi atlas đầy thì `slots` bị xoá ở mọi khung. Dọn ở `TextRenderer::remember_unsupported`.
    unsupported: HashSet<CacheKey>,
}

pub(crate) struct TextRenderer {
    /// Pipeline chữ mặt nạ theo số mẫu (WP-MSAA 3.8): biến thể 1 mẫu tạo cùng bộ vẽ.
    pub(super) pipelines: PerSamples<wgpu::RenderPipeline>,
    pub(crate) bind_group: wgpu::BindGroup,
    /// Pipeline chữ màu theo số mẫu, như `pipelines`.
    pub(super) color_pipelines: PerSamples<wgpu::RenderPipeline>,
    pub(super) layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    color_atlas: Option<ColorAtlas>,
    /// Số glyph bỏ riêng vì ngân sách (atlas màu không vừa) trong lần `queue_text` hiện tại.
    over_budget: u64,
    texture: wgpu::Texture,
    packer: ShelfPacker,
    /// Mã của `TextSystem` mà `table` thuộc về.
    owner: u64,
    /// Bảng của hệ chữ đang vẽ: tra mỗi glyph chỉ đụng bảng này, hệ chữ được chọn một lần mỗi primitive.
    table: GlyphTable,
    /// Bảng (không rỗng) của các hệ chữ khác, theo mã hệ. Chung atlas với `table` nên `slots` xoá cùng lúc.
    parked: HashMap<u64, GlyphTable>,
    /// Tổng số mục `slots` và `unsupported` trong `parked`: giới hạn cache tính chung mọi hệ chữ.
    parked_slots: usize,
    parked_unsupported: usize,
    atlas_full: bool,
    /// Glyph không vẽ được từ khi tạo (atlas đầy hoặc cache đầy), để báo trong `Diagnostics`.
    glyphs_dropped: u64,
    /// Primitive chữ bỏ qua nguyên khối vì cache glyph đã đầy (không dàn chữ).
    texts_skipped: u64,
    /// Byte texel đã ghi vào atlas (R8 và RGBA) từ khi tạo; profiler đọc hiệu hai thời điểm.
    uploaded_bytes: u64,
    /// Glyph màu gặp phải (chưa hỗ trợ), tính mỗi lần xuất hiện.
    glyphs_unsupported: u64,
    /// Khoá glyph màu bị từ chối vì atlas màu không vừa ngân sách: khung sau hỏi lại ngân sách TRƯỚC khi rasterize. Xoá
    /// khi tạo được atlas màu, cùng `slots`, và khi chữ đến từ `TextSystem` khác `refused_by`.
    refused: HashSet<CacheKey>,
    /// `TextSystem::identity` của các khoá trong `refused` (cùng khoá ở bộ font khác có thể là glyph khác).
    refused_by: (u64, u64),
    /// Ảnh glyph COLR v1 giữ lại trong lúc atlas không chứa hết một khung.
    pub(super) images: GlyphImages,
    /// Atlas vừa bị xoá vì khung trước không vừa: khung này có lẽ cũng vậy, nên giữ ảnh ngay từ đầu khung.
    keep_images: bool,
}

impl TextRenderer {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glyph atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let layout = texture_sampler_layout(device);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glyph atlas"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let mut text = Self {
            pipelines: PerSamples::default(),
            bind_group,
            color_pipelines: PerSamples::default(),
            layout,
            sampler,
            color_atlas: None,
            over_budget: 0,
            texture,
            packer: ShelfPacker::new(ATLAS_SIZE),
            owner: 0,
            table: GlyphTable::default(),
            parked: HashMap::new(),
            parked_slots: 0,
            parked_unsupported: 0,
            atlas_full: false,
            glyphs_dropped: 0,
            texts_skipped: 0,
            uploaded_bytes: 0,
            glyphs_unsupported: 0,
            refused: HashSet::new(),
            refused_by: (0, 0),
            images: GlyphImages::new(),
            keep_images: false,
        };
        text.ensure_pipelines(device, format, 1);
        text
    }

    /// Tạo biến thể `samples` mẫu của hai pipeline chữ (mặt nạ, màu) cho đích `format` nếu chưa có (WP-MSAA 3.8).
    pub(super) fn ensure_pipelines(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        samples: u32,
    ) {
        self.pipelines.ensure(samples, |samples| {
            create_textured_quad_pipeline(
                device,
                format,
                &self.layout,
                "text",
                include_str!("text.wgsl"),
                samples,
                None,
            )
        });
        self.color_pipelines.ensure(samples, |samples| {
            create_textured_quad_pipeline(
                device,
                format,
                &self.layout,
                "text color",
                include_str!("text_color.wgsl"),
                samples,
                None,
            )
        });
    }

    /// Byte GPU của atlas màu: 0 cho tới khi có glyph màu đầu tiên.
    pub(crate) fn color_atlas_bytes(&self) -> u64 {
        if self.color_atlas.is_some() {
            COLOR_ATLAS_BYTES
        } else {
            0
        }
    }

    pub(crate) fn color_bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.color_atlas.as_ref().map(|a| &a.bind_group)
    }

    pub(crate) fn glyphs_dropped(&self) -> u64 {
        self.glyphs_dropped
    }

    pub(crate) fn glyphs_unsupported(&self) -> u64 {
        self.glyphs_unsupported
    }

    pub(crate) fn texts_skipped(&self) -> u64 {
        self.texts_skipped
    }

    /// Byte texel đã ghi vào atlas từ khi tạo (cộng dồn).
    pub(crate) fn uploaded_bytes(&self) -> u64 {
        self.uploaded_bytes
    }

    pub(crate) fn set_counters(&mut self, dropped: u64, unsupported: u64, skipped: u64) {
        self.texts_skipped = skipped;
        self.glyphs_dropped = dropped;
        self.glyphs_unsupported = unsupported;
    }

    /// Số mục cache glyph của mọi hệ chữ.
    pub(crate) fn cache_entries(&self) -> usize {
        self.table.slots.len() + self.parked_slots
    }

    /// Chọn bảng glyph của hệ chữ `owner`, cất bảng của hệ trước. Glyph đã nạp của cả hai còn nguyên trong atlas.
    fn select(&mut self, owner: u64) {
        if self.owner == owner {
            return;
        }
        let next = self.parked.remove(&owner).unwrap_or_default();
        self.parked_slots -= next.slots.len();
        self.parked_unsupported -= next.unsupported.len();
        let last = std::mem::replace(&mut self.table, next);
        let last_owner = std::mem::replace(&mut self.owner, owner);
        // Không cất bảng rỗng: số bảng không vượt số mục, vốn có giới hạn.
        if !last.slots.is_empty() || !last.unsupported.is_empty() {
            self.parked_slots += last.slots.len();
            self.parked_unsupported += last.unsupported.len();
            self.parked.insert(last_owner, last);
        }
    }

    /// Đầu khung: nếu atlas từng đầy thì xoá để dựng lại từ đầu. Trả `true` nếu đã xoá.
    pub(crate) fn reset_if_overflowed(&mut self) -> bool {
        // Glyph rỗng (khoảng trắng...) cũng được nhớ nên cache có thể phình dù atlas còn chỗ (vd.
        // cỡ chữ đổi liên tục): vượt ngưỡng thì dựng lại từ đầu.
        let reset = self.atlas_full || self.cache_entries() >= MAX_CACHE_ENTRIES;
        if reset {
            self.reset();
        }
        self.keep_images = reset;
        self.images.begin_frame();
        reset
    }

    /// Cuối một lần vẽ khung (chưa submit): atlas chứa đủ khung này thì thả các ảnh glyph giữ ở CPU.
    pub(crate) fn end_frame(&mut self) {
        self.images.end_frame(self.atlas_full);
    }

    /// Nhớ `key` của hệ chữ đang vẽ là không vẽ được. Trần tính chung mọi hệ; đầy thì quên phần của các hệ đang cất trước
    /// (gồm hệ đã thả, không bao giờ quay lại), và chỉ quên phần của hệ đang vẽ khi riêng nó đã đầy.
    fn remember_unsupported(&mut self, key: CacheKey) {
        if self.table.unsupported.len() + self.parked_unsupported >= MAX_CACHE_ENTRIES {
            self.parked.retain(|_, table| {
                table.unsupported = HashSet::new();
                !table.slots.is_empty()
            });
            self.parked_unsupported = 0;
            if self.table.unsupported.len() >= MAX_CACHE_ENTRIES {
                self.table.unsupported.clear();
            }
        }
        self.table.unsupported.insert(key);
    }

    /// Quên mọi glyph đã nạp của mọi hệ chữ; texture của atlas và `unsupported` giữ nguyên.
    fn reset(&mut self) {
        self.atlas_full = false;
        self.packer.reset();
        if let Some(atlas) = &mut self.color_atlas {
            atlas.packer.reset();
        }
        self.table.slots.clear();
        self.parked.retain(|_, table| {
            table.slots = HashMap::new();
            !table.unsupported.is_empty()
        });
        self.parked_slots = 0;
        self.refused.clear();
    }

    /// Lượt vẽ gặp lỗi GPU (issue #202): glyph nạp trong lượt có thể chưa tới atlas, và atlas màu có thể là texture hỏng.
    /// Bỏ atlas màu và quên mọi glyph; khung sau nạp lại từ đầu.
    pub(crate) fn distrust(&mut self) {
        self.color_atlas = None;
        self.reset();
    }

    /// Cuối khung: atlas có hết chỗ trong khung này không. Nếu có, khung này thiếu glyph và cần vẽ
    /// lại; lần `draw` sau sẽ xoá atlas trước.
    pub(crate) fn overflowed(&self) -> bool {
        self.atlas_full
    }

    /// Chiếm hết chỗ của atlas đơn sắc (chỉ test). Glyph đã nạp vẫn dùng được (texture và `slots` giữ
    /// nguyên); glyph mới không còn chỗ nên atlas đầy giữa khung, như khi atlas đầy thật.
    #[cfg(test)]
    pub(crate) fn fill_atlas(&mut self) {
        self.packer = ShelfPacker::new(ATLAS_SIZE);
        let filled = self.packer.allocate(ATLAS_SIZE, ATLAS_SIZE);
        debug_assert!(filled.is_some(), "atlas rỗng phải nhận một ô cỡ cả atlas");
    }

    /// Dàn `text`, nạp glyph còn thiếu vào atlas, ghi instance vào `out`. `admit`: phép nhận chỗ của lớp
    /// (`gpu/admit.rs`) mở lúc primitive bắt đầu: mỗi glyph và atlas màu (nếu cần tạo) xin chỗ ở đó, nên
    /// `R` bị thả TRƯỚC khi tạo atlas hay bỏ glyph mà thả giúp được. Chữ dài hơn chỗ tối đa (không tính
    /// `R`) bị cắt TRƯỚC khi dàn/cấp phát, không phải sau. `record_ink`: có tính biên glyph cho damage
    /// không (chỉ khi bộ vẽ đang ghi damage).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn queue_text<S: SceneHolder>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        system: &mut TextSystem,
        text: &TextPrimitive,
        scale: f32,
        viewport: (u32, u32),
        out: &mut Vec<u8>,
        color_out: &mut Vec<u8>,
        admit: &mut Admit<'_, S>,
        record_ink: bool,
    ) -> Queued {
        let none = Queued {
            glyphs: 0,
            color_glyphs: 0,
            over_budget: 0,
            ink: None,
        };
        self.over_budget = 0;
        // Cache đã đầy trong khung này: mọi glyph mới đằng nào cũng bị bỏ, nên khỏi dàn chữ (đắt:
        // ~0,16–0,34 ms/primitive ở release) mà đếm cả primitive là bị bỏ.
        if self.cache_entries() >= MAX_CACHE_ENTRIES {
            self.atlas_full = true;
            self.texts_skipped += 1;
            return none;
        }
        let Some(origin) = text_origin(text, scale) else {
            return none;
        };
        let color = linear_rgba(text.color);
        let atlas = ATLAS_SIZE as f32;
        let mut count = 0;
        let mut color_count = 0;
        let mut ink = None;
        // Ngân sách: mỗi glyph tối đa một instance, nên không cần dàn nhiều ký tự hơn số instance còn
        // được ghi (kể cả khi thả `R`). Cắt chuỗi ở ranh giới ký tự trước khi dàn (dàn chuỗi 1e6 ký tự tốn
        // hàng trăm MB). Instance phải vừa CẢ hai ngân sách GPU và CPU.
        let allowed = |(room_gpu, room_cpu): (u64, u64)| {
            usize::try_from(room_gpu.min(room_cpu) / BYTES_PER_QUAD as u64).unwrap_or(usize::MAX)
        };
        // Nhu cầu của ký tự đầu tiên vượt chỗ.
        let past = |allowed: usize| {
            let quads = (allowed as u64).saturating_add(1);
            Demand::instance(quads.saturating_mul(BYTES_PER_QUAD as u64))
        };
        let mut fits = allowed(admit.room());
        let mut cut = text.text.char_indices().nth(fits);
        if cut.is_some() && admit.reclaim(past(fits)) {
            // Attachment rảnh của khung trước chiếm chỗ: đã thả, tính lại TRƯỚC khi cắt (WP-MSAA 3.5).
            fits = allowed(admit.room());
            cut = text.text.char_indices().nth(fits);
        }
        let mut over_budget = 0_u64;
        let source = match cut {
            Some((cut, _)) => {
                // Ký tự bị cắt cũng là bị bỏ: ký tự đầu tiên bị cắt xin chỗ qua phép nhận chỗ như mọi glyph.
                // Nó không vừa kể cả khi thả `R` (vượt `room`), nên bị từ chối; nếu `R` góp vào phần thiếu
                // GPU thì `R` được thả TRƯỚC khi cắt (bất biến của `gpu/admit.rs`).
                admit.admit(Item::Glyph, past(fits));
                over_budget += text.text[cut..].chars().count() as u64;
                &text.text[..cut]
            }
            None => text.text.as_str(),
        };
        let start = out.len() + color_out.len();
        let spans = crate::text::spans_for_draw(source, &text.spans);
        self.select(system.owner());
        let placed = system.layout_spans(source, &text.style, &spans, scale);
        for glyph in placed.iter() {
            let color = glyph.color.map_or(color, linear_rgba);
            let queued_bytes = (out.len() + color_out.len() - start) as u64;
            let need = queued_bytes.saturating_add(BYTES_PER_QUAD as u64);
            if !admit.admit(Item::Glyph, Demand::instance(need)) {
                over_budget += 1;
                continue;
            }
            let Some(slot) = self.slot(queue, device, system, glyph.key, admit, queued_bytes)
            else {
                continue;
            };
            // Glyph màu giữ nguyên màu của nó: chỉ nhân alpha của màu chữ.
            let (color, atlas) = if slot.color {
                ([1.0, 1.0, 1.0, color[3]], COLOR_ATLAS_SIZE as f32)
            } else {
                (color, atlas)
            };
            let dst = glyph_quad(
                origin,
                glyph,
                (slot.left, slot.top),
                (slot.width, slot.height),
            );
            if record_ink {
                add_glyph_ink(&mut ink, dst);
            }
            let quad: [f32; FLOATS_PER_QUAD] = [
                dst[0],
                dst[1],
                dst[2],
                dst[3],
                slot.x as f32 / atlas,
                slot.y as f32 / atlas,
                (slot.x + slot.width) as f32 / atlas,
                (slot.y + slot.height) as f32 / atlas,
                color[0],
                color[1],
                color[2],
                color[3],
                viewport.0 as f32,
                viewport.1 as f32,
                0.0,
                0.0,
            ];
            if slot.color {
                write_floats(&quad, color_out);
                color_count += 1;
            } else {
                write_floats(&quad, out);
                count += 1;
            }
        }
        over_budget += self.over_budget;
        self.glyphs_dropped += over_budget;
        Queued {
            glyphs: count,
            color_glyphs: color_count,
            over_budget,
            ink,
        }
    }

    fn slot<S: SceneHolder>(
        &mut self,
        queue: &wgpu::Queue,
        device: &wgpu::Device,
        system: &mut TextSystem,
        key: CacheKey,
        admit: &mut Admit<'_, S>,
        queued_bytes: u64,
    ) -> Option<Slot> {
        if let Some(cached) = self.table.slots.get(&key) {
            return *cached;
        }
        if self.table.unsupported.contains(&key) {
            self.glyphs_unsupported += 1;
            return None;
        }
        let fonts = system.identity();
        if self.refused_by == fonts
            && self.refused.contains(&key)
            && !self.admit_color_atlas(device, admit, queued_bytes)
        {
            return None;
        }
        let raster = match self.images.take(key, fonts) {
            Some(bitmap) => Raster::Color(bitmap),
            None => system.rasterize(key),
        };
        let (bitmap, color) = match raster {
            Raster::Mask(bitmap) => (bitmap, false),
            Raster::Color(bitmap) => (bitmap, true),
            Raster::Empty => {
                // Glyph rỗng (khoảng trắng...): nhớ để khỏi rasterize lại, trừ khi cache đã đầy
                // (không mất gì vì không có gì để vẽ).
                if self.cache_entries() < MAX_CACHE_ENTRIES {
                    self.table.slots.insert(key, None);
                }
                return None;
            }
            Raster::Unsupported => {
                // Glyph màu không vẽ được (vd. SVG): không vẽ, nhưng mỗi lần gặp đều đếm (nhớ khoá để khỏi rasterize lại).
                self.remember_unsupported(key);
                self.glyphs_unsupported += 1;
                return None;
            }
        };
        let slot = self.place(
            queue,
            device,
            key,
            fonts,
            &bitmap,
            color,
            admit,
            queued_bytes,
        );
        if bitmap.painted && (self.keep_images || self.atlas_full) {
            self.images.keep(key, fonts, bitmap);
        }
        slot
    }

    /// Xếp `bitmap` của `key` vào atlas và ghi texel; `None`: glyph bị bỏ, đã đếm.
    #[allow(clippy::too_many_arguments)]
    fn place<S: SceneHolder>(
        &mut self,
        queue: &wgpu::Queue,
        device: &wgpu::Device,
        key: CacheKey,
        fonts: (u64, u64),
        bitmap: &GlyphBitmap,
        color: bool,
        admit: &mut Admit<'_, S>,
        queued_bytes: u64,
    ) -> Option<Slot> {
        if self.cache_entries() >= MAX_CACHE_ENTRIES {
            // Cache đầy GIỮA khung (vd. 1e6 glyph khác nhau): bỏ glyph này, đếm, và đòi vẽ lại sau
            // khi xoá cache ở đầu khung kế tiếp.
            self.atlas_full = true;
            self.glyphs_dropped += 1;
            return None;
        }
        if color && !self.admit_color_atlas(device, admit, queued_bytes) {
            if self.refused_by != fonts || self.refused.len() >= MAX_CACHE_ENTRIES {
                self.refused.clear();
                self.refused_by = fonts;
            }
            self.refused.insert(key);
            return None;
        }
        let (texture, packer) = if color {
            let atlas = self.color_atlas.as_mut()?;
            (&atlas.texture, &mut atlas.packer)
        } else {
            (&self.texture, &mut self.packer)
        };
        let Some((x, y)) = packer.allocate(bitmap.width, bitmap.height) else {
            // Hết chỗ: bỏ glyph này, không nhớ (để thử lại sau khi xoá atlas).
            self.atlas_full = true;
            self.glyphs_dropped += 1;
            return None;
        };
        let bytes_per_pixel = if color { 4 } else { 1 };
        let Some(bytes_per_row) = bitmap.width.checked_mul(bytes_per_pixel) else {
            self.glyphs_dropped += 1;
            return None;
        };
        self.uploaded_bytes = self.uploaded_bytes.saturating_add(bitmap.data.len() as u64);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &bitmap.data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(bitmap.height),
            },
            wgpu::Extent3d {
                width: bitmap.width,
                height: bitmap.height,
                depth_or_array_layers: 1,
            },
        );
        let slot = Slot {
            x,
            y,
            width: bitmap.width,
            height: bitmap.height,
            left: bitmap.left,
            top: bitmap.top,
            color,
        };
        self.table.slots.insert(key, Some(slot));
        Some(slot)
    }

    /// Có atlas màu cho glyph màu đang xét chưa; chưa có thì xin chỗ rồi tạo. `false`: không vừa ngân sách, glyph phải bị
    /// bỏ, đã đếm (vào cả `glyphs_dropped` lẫn `over_budget` ở cuối `queue_text`).
    fn admit_color_atlas<S: SceneHolder>(
        &mut self,
        device: &wgpu::Device,
        admit: &mut Admit<'_, S>,
        queued_bytes: u64,
    ) -> bool {
        if self.color_atlas.is_some() {
            return true;
        }
        // Atlas cùng tồn tại với instance đã dựng (kể cả của primitive này và glyph này) và với `R`:
        // xin chỗ TRƯỚC khi tạo; chỉ vừa khi không có `R` thì `R` bị thả trước (phiên `admit` cộng atlas
        // vào phần giữ, nên các glyph sau thấy nó).
        let demand = Demand {
            gpu: COLOR_ATLAS_BYTES,
            instance: queued_bytes.saturating_add(BYTES_PER_QUAD as u64),
        };
        if !admit.admit(Item::ColorAtlas, demand) {
            self.over_budget += 1;
            return false;
        }
        self.color_atlas = Some(ColorAtlas::new(device, &self.layout, &self.sampler));
        self.refused.clear();
        true
    }
}

impl ColorAtlas {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler) -> Self {
        let mips = 1;
        #[cfg(test)]
        let mips =
            mips * super::frame_fault::texture_mips(super::frame_fault::Stage::ColorAtlas, device);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("color glyph atlas"),
            size: wgpu::Extent3d {
                width: COLOR_ATLAS_SIZE,
                height: COLOR_ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Không phải `*Srgb`: shader tự giải nén sRGB sau khi bỏ nhân alpha (xem text_color.wgsl).
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("color glyph atlas"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        Self {
            texture,
            bind_group,
            packer: ShelfPacker::new(COLOR_ATLAS_SIZE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_left_to_right_on_one_shelf() {
        let mut packer = ShelfPacker::new(100);
        assert_eq!(packer.allocate(30, 10), Some((0, 0)));
        assert_eq!(packer.allocate(30, 8), Some((30, 0)));
    }

    #[test]
    fn opens_new_shelf_when_row_is_full_or_too_tall() {
        let mut packer = ShelfPacker::new(100);
        assert_eq!(packer.allocate(60, 10), Some((0, 0)));
        assert_eq!(packer.allocate(60, 10), Some((0, 10))); // hết ngang
        assert_eq!(packer.allocate(10, 20), Some((0, 20))); // cao hơn mọi kệ
    }

    #[test]
    fn returns_none_when_full_or_oversized_then_reset_frees() {
        let mut packer = ShelfPacker::new(20);
        assert_eq!(packer.allocate(21, 1), None);
        assert!(packer.allocate(20, 20).is_some());
        assert_eq!(packer.allocate(1, 1), None);
        packer.reset();
        assert_eq!(packer.allocate(1, 1), Some((0, 0)));
    }
}
