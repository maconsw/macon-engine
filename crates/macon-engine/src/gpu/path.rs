//! Bộ vẽ path, phần CPU (WP-PATH b2, nối vào `draw.rs` ở b3): khoá cache, cache lưới qua khung có ghim tập đang
//! dùng, tolerance hiệu lực, cull, ngân sách công tessellation của khung (hoãn path), van redraw tự xin cho path
//! hoãn, ghi đỉnh NDC/chỉ số đã cộng gốc, và liên kết của cache với sổ bộ nhớ (mức áp lực, byte ghi nhận).

use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

use crate::error::Error;
use crate::geometry::Point;
use crate::graphics::path::{
    FillRule, LineCap, LineJoin, MAX_PIXEL_COORD, MAX_TOLERANCE, MIN_RELATIVE_TOLERANCE, Mesh,
    MeshStyle, Path, Stop, WorkMeter, check_resolution, offset_pixels, stroke_pixel_width,
};
use crate::memory::{CacheDesc, CacheKind, CacheLink, MemoryLedger, MemoryPressure};

/// Tên của cache lưới path trong sổ bộ nhớ: `CacheKind::Other`, chỉ ghi nhận, hạn mức nội bộ [`PATH_CACHE_BYTES`] (3.4,
/// C-P6, Q-P9).
pub(crate) const PATH_CACHE_NAME: &str = "macon.path_mesh";

/// Tolerance làm phẳng (pixel vật lý), cùng hằng với golden CPU.
pub(crate) const TOLERANCE_PX: f32 = 0.05;
/// Trần byte của cache lưới khi không có tập đang dùng lớn hơn (3.4). Trần áp cho **byte hạch toán theo mục**
/// ([`PATH_ENTRY_BYTES`] gồm cả); ô trống của bảng băm không hạch toán mà được trả theo chính sách thu nhỏ bảng
/// ([`TABLE_SHRINK_MIN`]).
pub(crate) const PATH_CACHE_BYTES: u64 = 8 << 20;
/// Byte tính cho mỗi mục cache ngoài payload (khoá, giá trị, nút bảng băm, thứ tự LRU). Chốt ở b2: cận dưới
/// `size_of` khoá + mục + hai từ của bảng băm là 168 B trên 64 bit (test `cache_charges_capacity_and_entry_overhead`
/// in số này); bảng băm còn một byte điều khiển mỗi ô và tải tối đa 7/8, nên lấy 256.
pub(crate) const PATH_ENTRY_BYTES: u64 = 256;
/// Ngân sách công tessellation của một khung (mục 7, chốt ở b0).
pub(crate) const FRAME_TESSELLATION_UNITS: u64 = 4_000_000;
/// Path đã bị hoãn chừng ấy khung liền thì được chạy bất kể ngân sách (chống bỏ đói, 3.5).
pub(crate) const DEFER_MAX: u32 = 4;
/// Số lần tối đa một đợt tự xin của van redraw mở chuỗi mới vì tập khoá path của khung đổi ([`RedrawValve`], 3.5, I-P11).
/// Nhỏ: list đổi đúng ở khung bộ vẽ tự xin là hiếm (ứng dụng đổi list liên tục thường tự xin khung); cận này chặn vòng
/// tự xin khi mỗi khung là các `Path` mới.
pub(crate) const MAX_CHAIN_RESTARTS: u32 = 4;
/// Cận byte (tính như trần, [`PATH_ENTRY_BYTES`] gồm cả) của các lưới **mới** tessellate mà bị từ chối chỗ, được giữ
/// nguyên payload tới cuối khung để lần dùng sau trong cùng khung (cùng khoá, vd. path vẽ ở hai lớp) nhận chỗ mà không
/// tessellate lại. Vượt cận thì lưới mới bị từ chối chỉ còn cỡ ngay (mục cỡ). Không có cận thì khung có nhiều khoá bị
/// từ chối tích luỹ mọi lưới đầy đủ tới `end_frame`. 1 MiB = 1/8 [`PATH_CACHE_BYTES`]: đủ cho vài trăm lưới vài trăm đỉnh.
/// Cận chỉ chặn **payload** của các lưới được giữ; metadata vẫn tăng theo số khoá bị từ chối: mỗi khoá để lại một mục
/// (lưới giữ hay mục cỡ) hạch toán ít nhất [`PATH_ENTRY_BYTES`], ghim theo tập đang dùng như mọi mục khác.
pub(crate) const REFUSED_HOLD_BYTES: u64 = 1 << 20;
/// Dung lượng (số mục) dưới đó bảng mục và bảng hoãn không bị thu nhỏ (3.4): chính sách thu nhỏ chỉ áp khi bảng còn ít
/// hơn 1/4 dung lượng và dung lượng lớn hơn số này.
pub(crate) const TABLE_SHRINK_MIN: usize = 64;
/// Byte một đỉnh trong buffer đỉnh: `pos: f32x2` NDC + `record: u32`.
pub(crate) const VERTEX_BYTES: u64 = 12;
/// Byte một chỉ số (`u32`).
pub(crate) const INDEX_BYTES: u64 = 4;
/// Byte một bản ghi path trong buffer paint của lớp.
pub(crate) const RECORD_BYTES: u64 = 32;

/// Lề cull (pixel): đỉnh của lưới có thể lệch khỏi hộp bao điểm điều khiển vì sai số `f32`; cull chỉ là tối ưu
/// nên lề rộng không sai.
const CULL_MARGIN_PX: f64 = 1.0;

/// Tolerance hiệu lực cho path có cạnh hộp bao `extent_px` pixel: `max(TOLERANCE_PX, extent × 2^−20 × 1,01)`,
/// kẹp `MAX_TOLERANCE` (3.3).
pub(crate) fn effective_tolerance(extent_px: f64) -> f32 {
    let relative = extent_px * MIN_RELATIVE_TOLERANCE * 1.01;
    f64::from(TOLERANCE_PX)
        .max(relative)
        .min(f64::from(MAX_TOLERANCE)) as f32
}

/// Byte khung của một path có `vertices` đỉnh và `indices` chỉ số: `12·V + 4·I + 32` (3.5), bão hoà.
pub(crate) fn frame_bytes(vertices: u64, indices: u64) -> u64 {
    VERTEX_BYTES
        .saturating_mul(vertices)
        .saturating_add(INDEX_BYTES.saturating_mul(indices))
        .saturating_add(RECORD_BYTES)
}

/// Khoá cache (3.4): `PathId`, bit của kiểu, bit của `scale`, bit của tolerance xin (tolerance hiệu lực là hàm
/// của path và scale nên không cần riêng).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PathKey {
    id: u64,
    /// Loại (byte thấp: 0 tô, 1 nét) với luật tô hay nối và đầu nét, rồi độ rộng, miter limit và mẫu nét đứt (0 khi liền).
    style: [u32; 6],
    scale: u32,
    tolerance: u32,
}

impl PathKey {
    /// Khoá của `path` vẽ theo `style` ở `scale`. Khoá dùng `PathId`, KHÔNG dùng địa chỉ dữ liệu: địa chỉ của path
    /// đã thả có thể được cấp lại cho path mới (PA-33).
    pub(crate) fn new(path: &Path, style: &MeshStyle, scale: f32) -> Self {
        let style = match style {
            MeshStyle::Fill(rule) => {
                let rule = match rule {
                    FillRule::NonZero => 0,
                    FillRule::EvenOdd => 1,
                };
                [rule << 8, 0, 0, 0, 0, 0]
            }
            MeshStyle::Stroke(stroke) => {
                let join = match stroke.join {
                    LineJoin::Miter => 0,
                    LineJoin::Round => 1,
                    LineJoin::Bevel => 2,
                };
                let cap = match stroke.cap {
                    LineCap::Butt => 0,
                    LineCap::Round => 1,
                    LineCap::Square => 2,
                };
                let [length, gap, offset] = stroke.dash.map_or([0; 3], |dash| dash.key_bits());
                [
                    1 | join << 8 | cap << 16,
                    stroke.width.to_bits(),
                    stroke.miter_limit.to_bits(),
                    length,
                    gap,
                    offset,
                ]
            }
        };
        Self {
            id: path.id(),
            style,
            scale: scale.to_bits(),
            tolerance: TOLERANCE_PX.to_bits(),
        }
    }
}

/// Một path cần vẽ: path (dp), kiểu, scale, `offset` (dp, áp sau tessellation), scissor `[x0, y0, x1, y1]`
/// (pixel vật lý của đích).
#[derive(Debug, Clone, Copy)]
pub(crate) struct PathRequest<'a> {
    pub(crate) path: &'a Path,
    pub(crate) style: MeshStyle,
    pub(crate) scale: f32,
    pub(crate) offset: Point,
    pub(crate) scissor: [f32; 4],
}

impl<'a> PathRequest<'a> {
    /// Không dịch, scissor rất lớn.
    #[cfg(test)]
    pub(crate) fn new(path: &'a Path, style: MeshStyle, scale: f32) -> Self {
        Self {
            path,
            style,
            scale,
            offset: Point::new(0.0, 0.0),
            scissor: [-1.0e9, -1.0e9, 1.0e9, 1.0e9],
        }
    }

    /// Hộp bao điểm điều khiển ở pixel (đã cộng `offset`), nới tầm với của nét ([`Self::conservative_box`]) và lề
    /// [`CULL_MARGIN_PX`], có nằm hẳn ngoài scissor không. `NaN` không bao giờ cull. Đầu vào mà tessellation từ chối
    /// (`scale` không hữu hạn dương; toạ độ tràn sau scale, cùng phép kiểm [`Path::check_pixel_range`] với
    /// tessellation; kiểu nét hay độ rộng pixel mà [`stroke_pixel_width`] từ chối, cùng hàm và cùng số học `f32` với
    /// tessellation: các trường của `StrokeStyle` là công khai; path quá rộng so với tolerance hiệu lực
    /// ([`Self::tolerance`]), cùng phép kiểm [`check_resolution`] với tessellation) không bao giờ cull: biên tính từ chúng
    /// sai (lề âm, hộp bao lật) hay path đáng lẽ là lỗi, nên path phải tới đường kiểm tra lỗi của tessellation
    /// (`InvalidPath`); kết quả vì thế không phụ thuộc chỗ đặt clip (3.3). Dịch là dịch pixel đã làm tròn
    /// ([`offset_pixels`]), đúng dịch bộ vẽ cộng vào đỉnh.
    fn is_culled(&self) -> bool {
        let Some([x0, y0, x1, y1]) = self.conservative_box() else {
            return false;
        };
        let [sx0, sy0, sx1, sy1] = self.scissor.map(f64::from);
        x1 < sx0 || x0 > sx1 || y1 < sy0 || y0 > sy1
    }

    /// Hộp bao `[x0, y0, x1, y1]` (pixel, đã cộng dịch) mà mọi đỉnh của lưới nằm trong: hộp bao điểm điều khiển nhân
    /// scale, cộng dịch pixel đã làm tròn ([`offset_pixels`]), nới tầm với của nét và lề [`CULL_MARGIN_PX`]. Tầm với là
    /// độ rộng nét pixel `w` × `max(miter_limit, √2 / 2)`: lyon chỉ coi nối Miter là vượt giới hạn khi `|normal| > 2 ×
    /// miter_limit` (`miter_limit_is_exceeded`, lyon_tessellation 1.0) nên mũi Miter chưa cắt nằm cách điểm nối tới
    /// `|normal| × w/2 = miter_limit × w`, gấp đôi `miter_limit × w/2`; đầu Square với tới `w/2 × √2`. Dùng cho cull
    /// và cho biên nội dung của lớp (WP-LAYER 3.6, `gpu/layer_bounds.rs`). `None` khi tessellation từ chối đầu vào
    /// (path không được vẽ; các phép kiểm ở [`Self::is_culled`]). Có thể chứa `NaN`.
    pub(crate) fn conservative_box(&self) -> Option<[f64; 4]> {
        let scale = self.scale;
        if !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let pad = CULL_MARGIN_PX
            + match &self.style {
                MeshStyle::Fill(_) => 0.0,
                MeshStyle::Stroke(stroke) => {
                    let width = stroke_pixel_width(stroke, scale).ok()?;
                    if let Some(dash) = &stroke.dash {
                        dash.pixels(scale, self.tolerance()).ok()?;
                    }
                    f64::from(width)
                        * f64::from(stroke.miter_limit).max(std::f64::consts::FRAC_1_SQRT_2)
                }
            };
        // Toạ độ tràn là lỗi của path dù nằm ngoài clip: cùng phép kiểm với tessellation.
        if self.path.check_pixel_range(scale).is_err() {
            return None;
        }
        // Path quá rộng cho mọi tolerance (cạnh > trần × 2^20 px) cũng là lỗi dù nằm ngoài clip: cùng phép kiểm, cùng
        // tolerance với tessellation.
        if check_resolution(self.path.pixel_extent(scale), self.tolerance()).is_err() {
            return None;
        }
        let [x0, y0, x1, y1] = self.path.control_bounds();
        let [ox, oy] = offset_pixels(self.offset, scale);
        Some([
            f64::from(x0 * scale) + ox - pad,
            f64::from(y0 * scale) + oy - pad,
            f64::from(x1 * scale) + ox + pad,
            f64::from(y1 * scale) + oy + pad,
        ])
    }

    /// Tolerance hiệu lực mà bộ vẽ tessellate path này ([`effective_tolerance`] của cạnh hộp bao pixel): dùng chung cho
    /// tessellation và cull.
    fn tolerance(&self) -> f32 {
        effective_tolerance(self.path.pixel_extent(self.scale))
    }
}

/// Lưới trong cache: pixel vật lý, `offset = 0`, kèm hộp bao.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CachedMesh {
    mesh: Mesh,
    bounds: [f32; 4],
}

impl CachedMesh {
    /// Lưới (pixel vật lý, `offset = 0`).
    pub(crate) fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    /// Hộp bao `[min_x, min_y, max_x, max_y]` của lưới (pixel vật lý, `offset = 0`).
    pub(crate) fn bounds(&self) -> [f32; 4] {
        self.bounds
    }

    fn new(mut mesh: Mesh) -> Self {
        mesh.positions.shrink_to_fit();
        mesh.indices.shrink_to_fit();
        let bounds = if mesh.positions.is_empty() {
            [0.0; 4]
        } else {
            mesh.positions.iter().fold(
                [
                    f32::INFINITY,
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                    f32::NEG_INFINITY,
                ],
                |b, p| {
                    [
                        b[0].min(p[0]),
                        b[1].min(p[1]),
                        b[2].max(p[0]),
                        b[3].max(p[1]),
                    ]
                },
            )
        };
        Self { mesh, bounds }
    }

    fn counts(&self) -> (u64, u64) {
        (
            self.mesh.positions.len() as u64,
            self.mesh.indices.len() as u64,
        )
    }

    /// Byte tính vào trần (3.4): `8·capacity(positions) + 4·capacity(indices) + PATH_ENTRY_BYTES`.
    fn bytes(&self) -> u64 {
        8 * self.mesh.positions.capacity() as u64
            + 4 * self.mesh.indices.capacity() as u64
            + PATH_ENTRY_BYTES
    }
}

/// Chỗ của khung cho một lưới path `vertices` đỉnh, `indices` chỉ số (3.5), do bên gọi cài (b3: giới hạn buffer của lớp
/// rồi phép nhận chỗ của lớp, cho [`frame_bytes`] byte khung). Tách phép **kiểm** khỏi phép **ghi nhận**: path bị hoãn vì
/// thiếu công không được giữ chỗ, nhưng vẫn phải biết có chỗ hay không để thiếu chỗ (`Refused`) đứng trước thiếu công
/// (`Deferred`).
pub(crate) trait FrameRoom {
    /// Lưới có vừa chỗ không: cùng đáp án với [`FrameRoom::admit`] ở cùng trạng thái, nhưng chỉ KIỂM (3.4): không ghi
    /// nhận chỗ và không đổi trạng thái tài nguyên (không thả `R` hay ô rảnh của pool), nên kết quả của các phép xin chỗ
    /// sau không đổi vì lần kiểm này.
    fn fits(&mut self, vertices: u64, indices: u64) -> bool;
    /// Xin chỗ cho lưới; `true` là đã ghi nhận. Được thả tài nguyên rảnh trước khi trả lời (b3: thang của phép nhận chỗ,
    /// rồi `R`), nhưng chỉ sau khi các phép kiểm không tác dụng phụ (giới hạn buffer của lớp) đã qua.
    fn admit(&mut self, vertices: u64, indices: u64) -> bool;
}

/// Kết quả vẽ một path ở khung này.
#[derive(Debug)]
pub(crate) enum Drawn<'a> {
    /// Ngoài scissor: không tessellate, không đếm.
    Culled,
    /// Có lưới, đã nhận chỗ.
    Mesh(&'a CachedMesh),
    /// Kết quả `Err` (mới hay từ cache).
    Failed(Error),
    /// Hết ngân sách công của khung.
    Deferred,
    /// Không nhận được chỗ trong khung.
    Refused,
}

/// Bộ đếm nội bộ của khung đang vẽ (3.15).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PathCounters {
    pub(crate) hits: u64,
    pub(crate) misses: u64,
    pub(crate) culled: u64,
    pub(crate) deferred: u64,
    /// Công tessellation đã tiêu (`tessellate_units`).
    pub(crate) units: u64,
    pub(crate) vertices: u64,
    pub(crate) indices: u64,
    /// Số lần sàng lọc ([`PathCache::screen`]) trong khung (chỉ test): đường render sàng lọc mỗi path một lần.
    #[cfg(test)]
    pub(crate) screens: u64,
}

impl PathCounters {
    /// Sau một lần phát lại nội dung lớp (WP-LAYER 3.6 (iv); bảng phân loại ở `gpu/context/replay.rs`): bộ đếm "không
    /// cộng" về `before` (giá trị ngay trước lần phát lại), giữ phần lần phát lại tự đếm của các bộ đếm "khôi phục" (đã
    /// về mốc trước lần dựng đầu ở [`PathCache::begin_replay`]). Destructure đầy đủ: thêm trường mà không xếp loại là
    /// lỗi biên dịch.
    fn end_replay(&mut self, before: &Self) {
        let Self {
            // Không cộng: lượt tra cache và sàng lọc của lần dựng đầu đứng; lần phát lại tra lại (cache đã có kết quả
            // của lần dựng đầu) mà không đếm, như đếm cache layout (3.6 (iv)).
            hits,
            misses,
            #[cfg(test)]
            screens,
            // Khôi phục: kết quả theo nội dung cuối (path ngoài scissor, hoãn, đỉnh và chỉ số đã nhận chỗ).
            culled: _,
            deferred: _,
            vertices: _,
            indices: _,
            // Không dùng ở bộ đếm trong: [`PathCache::counters`] lấy công đã tiêu từ đồng hồ (giữ qua phát lại).
            units: _,
        } = self;
        *hits = before.hits;
        *misses = before.misses;
        #[cfg(test)]
        {
            *screens = before.screens;
        }
    }
}

/// Phần của [`PathCache`] mà lần phát lại nội dung lớp trả về mốc trước lần dựng đầu (WP-LAYER 3.6 (iv), (v)).
#[derive(Debug, Clone, Copy)]
pub(super) struct PathCacheMark {
    counters: PathCounters,
    keys: u64,
}

/// Phần của [`PathState`] mà lần phát lại nội dung lớp trả về mốc trước lần dựng đầu.
#[derive(Debug, Clone, Copy)]
pub(super) struct PathMark {
    cache: PathCacheMark,
    room_drops: u64,
}

/// Giá trị của một mục cache.
#[derive(Debug)]
enum Value {
    /// Lưới.
    Mesh(CachedMesh),
    /// Lỗi tất định (không gồm hoãn).
    Failed(Error),
    /// Lưới bị từ chối chỗ cả một khung (hay lưới mới bị từ chối khi đã hết [`REFUSED_HOLD_BYTES`]): chỉ giữ cỡ để
    /// lần sau xin chỗ trước khi tessellate lại.
    Size { vertices: u64, indices: u64 },
}

#[derive(Debug)]
struct Entry {
    value: Value,
    /// Byte hạch toán của mục.
    bytes: u64,
    /// Công của lần tessellate đã cho giá trị này.
    units: u64,
    /// Khung dùng gần nhất; bằng khung hiện tại là được ghim.
    last_used: u64,
    /// Thứ tự thêm vào, phá hoà khi thu hồi LRU.
    order: u64,
    /// Trong khung `last_used`: có lần dùng được nhận chỗ / bị từ chối chỗ.
    admitted: bool,
    refused: bool,
}

/// Path bị hoãn ở các khung liền nhau.
#[derive(Debug, Clone, Copy)]
struct Deferral {
    /// Số khung liền bị hoãn.
    count: u32,
    /// Thứ tự lần hoãn đầu (nhỏ là cũ).
    seq: u64,
    /// Có được vẽ (và hoãn) trong khung hiện tại.
    seen: bool,
}

/// Kết quả tra cache, trước khi chạy tessellation.
enum Lookup {
    Mesh,
    Refused,
    Failed(Error),
    Size {
        vertices: u64,
        indices: u64,
        units: u64,
    },
    Miss,
}

/// Cache lưới path qua khung (3.4, 3.5).
#[derive(Debug)]
pub(crate) struct PathCache {
    entries: HashMap<PathKey, Entry>,
    deferrals: HashMap<PathKey, Deferral>,
    cap: u64,
    bytes: u64,
    /// Số khung đã bắt đầu.
    frame: u64,
    next_order: u64,
    next_seq: u64,
    meter: WorkMeter,
    /// Đã có path trượt trong khung (path trượt đầu tiên được miễn ngân sách).
    missed: bool,
    /// Path bị hoãn lâu nhất đã tới `DEFER_MAX`: được chạy bất kể ngân sách ở khung này.
    starved: Option<PathKey>,
    /// Byte của các lưới mới bị từ chối chỗ mà vẫn giữ payload trong khung này (≤ [`REFUSED_HOLD_BYTES`]). Chỉ tăng
    /// trong khung (lưới được giữ rồi nhận chỗ vẫn tính), đặt lại ở `begin_frame`.
    held: u64,
    pressure: MemoryPressure,
    counters: PathCounters,
    /// Dấu của tập khoá path đã tới [`Self::draw_screened`] trong khung: tổng (cộng vòng) băm cố định của từng khoá, không
    /// phụ thuộc thứ tự. Van redraw so dấu của hai khung liền nhau để biết list đổi (3.5).
    keys: u64,
}

impl PathCache {
    /// Cache trần [`PATH_CACHE_BYTES`].
    pub(crate) fn new() -> Self {
        Self::with_cap(PATH_CACHE_BYTES)
    }

    /// Trần byte `cap` (test đặt nhỏ).
    pub(crate) fn with_cap(cap: u64) -> Self {
        Self {
            entries: HashMap::new(),
            deferrals: HashMap::new(),
            cap,
            bytes: 0,
            frame: 0,
            next_order: 0,
            next_seq: 0,
            meter: WorkMeter::unlimited(),
            missed: false,
            starved: None,
            held: 0,
            pressure: MemoryPressure::Normal,
            counters: PathCounters::default(),
            keys: 0,
        }
    }

    /// Đầu khung; `budget` = ngân sách công (`None`: không có, như offscreen).
    pub(crate) fn begin_frame(&mut self, budget: Option<u64>) {
        self.frame += 1;
        self.meter = budget.map_or_else(WorkMeter::unlimited, WorkMeter::frame);
        self.missed = false;
        self.held = 0;
        self.counters = PathCounters::default();
        self.keys = 0;
        self.starved = self
            .deferrals
            .iter()
            .filter(|(_, d)| d.count >= DEFER_MAX)
            .min_by_key(|(_, d)| d.seq)
            .map(|(key, _)| *key);
    }

    /// Sàng lọc một path, không chạm cache hay chỗ: dịch không hợp lệ ⇒ `Failed(InvalidPath)`; ngoài scissor ⇒ `Culled`
    /// (đếm `culled`). `None`: path phải đi tiếp tới [`Self::draw_screened`]. Bộ vẽ gọi một lần mỗi path, rồi kiểm giới
    /// hạn của device và chỗ bản ghi của lớp sau cull, trước tessellation (3.8).
    pub(crate) fn screen(&mut self, request: &PathRequest<'_>) -> Option<Drawn<'static>> {
        #[cfg(test)]
        {
            self.counters.screens += 1;
        }
        // `offset` là trường công khai: dịch pixel không hữu hạn hay vượt `MAX_PIXEL_COORD` là lỗi của path (không vào
        // cache: khoá không gồm `offset`).
        if offset_pixels(request.offset, request.scale)
            .iter()
            .any(|v| !v.is_finite() || v.abs() > f64::from(MAX_PIXEL_COORD))
        {
            return Some(Drawn::Failed(Error::InvalidPath(format!(
                "path offset {:?} at scale {} is not a finite pixel offset within +/-{MAX_PIXEL_COORD}",
                request.offset, request.scale
            ))));
        }
        if request.is_culled() {
            self.counters.culled += 1;
            return Some(Drawn::Culled);
        }
        None
    }

    /// Vẽ một path: [`Self::screen`] rồi [`Self::draw_screened`] (chỉ test; bộ vẽ gọi hai bước riêng để kiểm giới hạn của
    /// device ở giữa).
    #[cfg(test)]
    pub(crate) fn draw(
        &mut self,
        request: &PathRequest<'_>,
        room: &mut dyn FrameRoom,
    ) -> Drawn<'_> {
        match self.screen(request) {
            Some(early) => early,
            None => self.draw_screened(request, room),
        }
    }

    /// Vẽ một path đã qua [`Self::screen`] (`None`): tra cache, tessellate trong ngân sách, xin chỗ bằng
    /// `room.admit(byte khung)` (hay chỉ kiểm bằng `room.fits` khi hoãn).
    pub(crate) fn draw_screened(
        &mut self,
        request: &PathRequest<'_>,
        room: &mut dyn FrameRoom,
    ) -> Drawn<'_> {
        let key = PathKey::new(request.path, &request.style, request.scale);
        // Băm cố định (`DefaultHasher::new`, không ngẫu nhiên): dấu tất định theo list.
        self.keys = self
            .keys
            .wrapping_add(BuildHasherDefault::<DefaultHasher>::default().hash_one(key));
        let lookup = match self.entries.get_mut(&key) {
            None => Lookup::Miss,
            Some(entry) => {
                if entry.last_used != self.frame {
                    entry.last_used = self.frame;
                    entry.admitted = false;
                    entry.refused = false;
                }
                match &entry.value {
                    Value::Mesh(cached) => {
                        self.counters.hits += 1;
                        let (vertices, indices) = cached.counts();
                        if room.admit(vertices, indices) {
                            entry.admitted = true;
                            self.counters.vertices += vertices;
                            self.counters.indices += indices;
                            Lookup::Mesh
                        } else {
                            entry.refused = true;
                            Lookup::Refused
                        }
                    }
                    Value::Failed(error) => {
                        self.counters.hits += 1;
                        Lookup::Failed(error.clone())
                    }
                    Value::Size { vertices, indices } => Lookup::Size {
                        vertices: *vertices,
                        indices: *indices,
                        units: entry.units,
                    },
                }
            }
        };
        match lookup {
            Lookup::Mesh => self.mesh_at(&key),
            Lookup::Refused => Drawn::Refused,
            Lookup::Failed(error) => Drawn::Failed(error),
            Lookup::Miss => self.tessellate(request, key, room, false),
            Lookup::Size {
                vertices,
                indices,
                units,
            } => {
                // Biết trước công và cỡ. Thiếu chỗ đứng trước thiếu công: không có chỗ thì `Refused` dù công có vừa hay
                // không (hoãn một path không nhận được chỗ làm sai phân loại và lịch sử hoãn). Công vừa thì xin chỗ (ghi
                // nhận) rồi mới tessellate lại; công không vừa thì chỉ kiểm chỗ, rồi hoãn mà không giữ chỗ.
                self.meter.begin_path(self.is_exempt(&key));
                let work_fits = self.meter.fits_frame(units);
                let has_room = if work_fits {
                    room.admit(vertices, indices)
                } else {
                    room.fits(vertices, indices)
                };
                if !has_room {
                    self.counters.hits += 1;
                    if let Some(entry) = self.entries.get_mut(&key) {
                        entry.refused = true;
                    }
                    return Drawn::Refused;
                }
                if !work_fits {
                    self.counters.misses += 1;
                    return self.defer(key);
                }
                self.tessellate(request, key, room, true)
            }
        }
    }

    /// Path trượt đầu tiên của khung và path bị bỏ đói được chạy bất kể ngân sách khung.
    fn is_exempt(&self, key: &PathKey) -> bool {
        !self.missed || self.starved == Some(*key)
    }

    /// Tessellate path trượt (hay mục cỡ, `admitted` = đã nhận chỗ) và lưu kết quả, trừ khi bị hoãn.
    fn tessellate(
        &mut self,
        request: &PathRequest<'_>,
        key: PathKey,
        room: &mut dyn FrameRoom,
        admitted: bool,
    ) -> Drawn<'_> {
        self.counters.misses += 1;
        self.meter.begin_path(self.is_exempt(&key));
        self.missed = true;
        let tolerance = request.tolerance();
        let before = self.meter.used();
        let result =
            request
                .path
                .tessellate(&request.style, request.scale, tolerance, &mut self.meter);
        // Công tính vào khung, gồm cả phần không tính vào trần của path: lần sau `fits_frame` so với đúng số này.
        let units = self.meter.used() - before;
        match result {
            Err(Stop::Deferred) => self.defer(key),
            Err(Stop::Failed(error)) => {
                self.ran(key);
                self.insert(key, Value::Failed(error.clone()), units, false);
                Drawn::Failed(error)
            }
            Ok(mesh) => {
                self.ran(key);
                let cached = CachedMesh::new(mesh);
                let (vertices, indices) = cached.counts();
                if admitted || room.admit(vertices, indices) {
                    self.counters.vertices += vertices;
                    self.counters.indices += indices;
                    self.insert(key, Value::Mesh(cached), units, true);
                    return self.mesh_at(&key);
                }
                // Bị từ chối chỗ: giữ lưới tới cuối khung nếu còn trong cận giữ, không thì chỉ giữ cỡ ngay (thả payload).
                let bytes = cached.bytes();
                if self.held.saturating_add(bytes) <= REFUSED_HOLD_BYTES {
                    self.held += bytes;
                    self.insert(key, Value::Mesh(cached), units, false);
                } else {
                    drop(cached);
                    self.insert(key, Value::Size { vertices, indices }, units, false);
                }
                Drawn::Refused
            }
        }
    }

    /// Ghi một lần hoãn của `key` (đếm một lần mỗi khung).
    fn defer(&mut self, key: PathKey) -> Drawn<'_> {
        self.counters.deferred += 1;
        let next_seq = &mut self.next_seq;
        let deferral = self.deferrals.entry(key).or_insert_with(|| {
            *next_seq += 1;
            Deferral {
                count: 0,
                seq: *next_seq,
                seen: false,
            }
        });
        if !deferral.seen {
            deferral.seen = true;
            deferral.count = deferral.count.saturating_add(1);
        }
        Drawn::Deferred
    }

    /// `key` đã chạy xong (có lưới hay lỗi): không còn bị hoãn.
    fn ran(&mut self, key: PathKey) {
        self.deferrals.remove(&key);
        if self.starved == Some(key) {
            self.starved = None;
        }
    }

    fn insert(&mut self, key: PathKey, value: Value, units: u64, admitted: bool) {
        let bytes = match &value {
            Value::Mesh(cached) => cached.bytes(),
            Value::Failed(_) | Value::Size { .. } => PATH_ENTRY_BYTES,
        };
        // Chỉ lưới bị từ chối chỗ mới thành mục cỡ cuối khung.
        let refused = matches!(value, Value::Mesh(_)) && !admitted;
        self.next_order += 1;
        let entry = Entry {
            value,
            bytes,
            units,
            last_used: self.frame,
            order: self.next_order,
            admitted,
            refused,
        };
        self.bytes += bytes;
        if let Some(old) = self.entries.insert(key, entry) {
            self.bytes -= old.bytes;
        }
    }

    fn mesh_at(&self, key: &PathKey) -> Drawn<'_> {
        match self.entries.get(key).map(|entry| &entry.value) {
            Some(Value::Mesh(cached)) => Drawn::Mesh(cached),
            _ => Drawn::Refused,
        }
    }

    /// Cuối khung: đổi lưới bị từ chối cả khung thành mục cỡ, thu hồi LRU ngoài tập đang dùng.
    pub(crate) fn end_frame(&mut self) {
        for entry in self.entries.values_mut() {
            if entry.last_used != self.frame || entry.admitted || !entry.refused {
                continue;
            }
            if let Value::Mesh(cached) = &entry.value {
                let (vertices, indices) = cached.counts();
                entry.value = Value::Size { vertices, indices };
                self.bytes -= entry.bytes;
                entry.bytes = PATH_ENTRY_BYTES;
                self.bytes += entry.bytes;
            }
        }
        // Path không được vẽ (hay không bị hoãn) ở khung này: đếm lại từ đầu nếu sau này bị hoãn.
        self.deferrals
            .retain(|_, deferral| std::mem::take(&mut deferral.seen));
        self.evict_to(self.cap);
        self.shrink_tables();
    }

    /// Chính sách thu nhỏ bảng (3.4): `remove`/`retain` của `HashMap` giữ vùng cấp phát, nên sau khung lớn rồi khung rỗng
    /// bảng vẫn giữ ô của khung lớn dù byte hạch toán đã về 0. Bảng nào còn ít hơn 1/4 dung lượng (`4 × len < capacity`,
    /// [`needs_shrink`]) mà dung lượng lớn hơn [`TABLE_SHRINK_MIN`] thì `shrink_to_fit`. Ngưỡng 1/4 (không phải 1/2) để
    /// bảng dao động quanh một cỡ không cấp phát lại mỗi khung; chi phí `O(số mục)` chỉ trả khi bảng đã co ít nhất 4 lần.
    fn shrink_tables(&mut self) {
        fn shrink<V>(table: &mut HashMap<PathKey, V>) {
            if needs_shrink(table.len(), table.capacity()) {
                table.shrink_to_fit();
            }
        }
        shrink(&mut self.entries);
        shrink(&mut self.deferrals);
    }

    /// Thu hồi mục không dùng ở khung gần nhất, cũ nhất trước, tới khi byte ≤ `cap` hay hết mục không ghim.
    fn evict_to(&mut self, cap: u64) {
        if self.bytes <= cap {
            return;
        }
        let mut unpinned: Vec<(u64, u64, PathKey)> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.last_used != self.frame)
            .map(|(key, entry)| (entry.last_used, entry.order, *key))
            .collect();
        unpinned.sort_unstable_by_key(|(last_used, order, _)| (*last_used, *order));
        for (_, _, key) in unpinned {
            if self.bytes <= cap {
                break;
            }
            if let Some(entry) = self.entries.remove(&key) {
                self.bytes -= entry.bytes;
            }
        }
    }

    /// Mức áp lực bộ nhớ; hành động chỉ khi chuyển mức: `Low` thu hồi mọi mục không dùng ở khung gần nhất rồi áp chính
    /// sách thu nhỏ bảng, `Hidden` xoá hết và trả cả vùng cấp phát của hai bảng (`HashMap::clear` giữ vùng đó).
    ///
    /// Lịch sử hoãn **không** được giữ qua lần chuyển sang `Hidden`: cache trống nên mọi path lại trượt, cận hội tụ
    /// đếm lại từ khung đầu sau đó (3.5, điều kiện 2), và path từng bị hoãn lại đợi đủ [`DEFER_MAX`] khung như path mới.
    pub(crate) fn set_pressure(&mut self, pressure: MemoryPressure) {
        if pressure == self.pressure {
            return;
        }
        self.pressure = pressure;
        match pressure {
            MemoryPressure::Low => {
                self.evict_to(0);
                self.shrink_tables();
            }
            MemoryPressure::Hidden => {
                self.entries = HashMap::new();
                self.deferrals = HashMap::new();
                self.starved = None;
                self.held = 0;
                self.bytes = 0;
            }
            _ => {}
        }
    }

    /// Byte đang hạch toán (`path_cache_bytes`).
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Số mục.
    pub(crate) fn entries(&self) -> usize {
        self.entries.len()
    }

    /// Dấu của tập khoá path của khung gần nhất (hay đang vẽ): bằng nhau khi hai khung vẽ cùng tập khoá (cùng `Path`,
    /// kiểu, scale), kể cả khác thứ tự.
    pub(crate) fn frame_keys(&self) -> u64 {
        self.keys
    }

    /// Bộ đếm của khung gần nhất (hay đang vẽ).
    pub(crate) fn counters(&self) -> PathCounters {
        PathCounters {
            units: self.meter.used(),
            ..self.counters
        }
    }

    /// Chụp trước lần dựng đầu của một lớp cần target (WP-LAYER 3.6 (iv), (v); bảng phân loại ở
    /// `gpu/context/replay.rs`). Destructure đầy đủ: thêm trường mà không xếp loại (khôi phục, không cộng hay giữ) là lỗi
    /// biên dịch.
    pub(super) fn replay_mark(&self) -> PathCacheMark {
        let Self {
            // Khôi phục: bộ đếm của khung (trừ lượt tra cache: không cộng, [`PathCounters::end_replay`]) và dấu tập khoá
            // (van redraw so dấu của hai khung: cùng list phải cho cùng dấu dù dựng mấy lần).
            counters,
            keys,
            // Giữ: nội dung cache (lần phát lại dùng lại lưới của lần dựng đầu, không tessellate lại), lịch sử hoãn (mỗi
            // path đếm một lần mỗi khung nhờ `seen`), thứ tự, khung, trần và mức áp lực.
            entries: _,
            deferrals: _,
            cap: _,
            bytes: _,
            frame: _,
            next_order: _,
            next_seq: _,
            pressure: _,
            // Giữ: công đã tiêu thật (ngân sách thời gian của khung: trả lại thì lần phát lại tiêu quá ngân sách), quyền
            // miễn của path trượt đầu tiên đã dùng, path bị bỏ đói đã chạy, byte lưới bị từ chối đang giữ thật.
            meter: _,
            missed: _,
            starved: _,
            held: _,
        } = self;
        PathCacheMark {
            counters: *counters,
            keys: *keys,
        }
    }

    /// Trước một lần phát lại: phần khôi phục về `mark`; trả bộ đếm ngay trước lần phát lại cho
    /// [`Self::end_replay`].
    fn begin_replay(&mut self, mark: &PathCacheMark) -> PathCounters {
        let before = self.counters;
        let PathCacheMark { counters, keys } = *mark;
        self.counters = counters;
        self.keys = keys;
        before
    }

    /// Sau lần phát lại: bộ đếm "không cộng" về `before`.
    fn end_replay(&mut self, before: &PathCounters) {
        self.counters.end_replay(before);
    }
}

/// Bảng `len` mục, dung lượng `capacity` có phải thu nhỏ không (chính sách của [`PathCache::shrink_tables`]): `4 × len <
/// capacity`, so trực tiếp. `len < capacity / 4` chia nguyên trước nên bỏ sót `len = ⌊capacity / 4⌋` khi `capacity`
/// không chia hết cho 4 (vd. 427 mục, dung lượng 1.710 > 4 × 427); dung lượng của `HashMap` sau `remove`/`retain` có
/// thể là số như vậy.
fn needs_shrink(len: usize, capacity: usize) -> bool {
    capacity > TABLE_SHRINK_MIN && len.saturating_mul(4) < capacity
}

// Bảng địa chỉ giả theo `PathId` (chỉ test, móc PA-33 của 3.4).
#[cfg(test)]
thread_local! {
    static FAKE_ADDRESSES: std::cell::RefCell<HashMap<u64, usize>> = std::cell::RefCell::new(HashMap::new());
}

/// Đăng ký địa chỉ giả `address` cho `PathId` của `path` (chỉ test).
#[cfg(test)]
pub(crate) fn register_cache_address(path: &Path, address: usize) {
    FAKE_ADDRESSES.with(|map| map.borrow_mut().insert(path.id(), address));
}

/// Địa chỉ giả đã đăng ký cho `PathId` của `path`, không có thì địa chỉ khối dữ liệu (chỉ test). Mã sản phẩm
/// không gọi; chỉ bản vá đột biến PA-33 gọi.
#[cfg(test)]
pub(crate) fn cache_address(path: &Path) -> usize {
    FAKE_ADDRESSES
        .with(|map| map.borrow().get(&path.id()).copied())
        .unwrap_or_else(|| path.data_address())
}

/// Cận dưới của `PATH_ENTRY_BYTES`: khoá + mục + hai từ của bảng băm (chỉ test).
#[cfg(test)]
fn entry_overhead_floor() -> usize {
    size_of::<PathKey>() + size_of::<Entry>() + 2 * size_of::<usize>()
}

#[cfg(test)]
impl PathCache {
    /// Tổng byte tính lại từ từng mục.
    fn recount(&self) -> u64 {
        self.entries.values().map(|entry| entry.bytes).sum()
    }

    /// `B_dùng`: byte hạch toán của các mục dùng ở khung gần nhất.
    fn used_bytes(&self) -> u64 {
        self.entries
            .values()
            .filter(|entry| entry.last_used == self.frame)
            .map(|entry| entry.bytes)
            .sum()
    }
}

/// Van redraw tự xin cho path bị hoãn (3.5, I-P11, bảo đảm không điều kiện). Một *đợt tự xin* bắt đầu ở khung không do bộ
/// vẽ tự xin (khung trước không xin, hay scale hoặc cỡ đích đổi) và gồm các khung liền sau mà bộ vẽ đã xin. Trong một đợt,
/// một *chuỗi* bắt đầu ở khung đầu đợt, hoặc ở khung có tập khoá path khác khung trước (list đổi: mất điều kiện 1 của hội
/// tụ, đếm lại với `N` mới), tối đa [`MAX_CHAIN_RESTARTS`] lần mỗi đợt. Bộ vẽ chỉ xin khung tiếp khi khung này có path
/// hoãn **và** số khung đã xin trong chuỗi còn nhỏ hơn số path hoãn ở khung đầu chuỗi. Vậy mỗi đợt có tối đa
/// `1 + MAX_CHAIN_RESTARTS` chuỗi, mỗi chuỗi tối đa ngần ấy khung tự xin: đợt luôn dừng, kể cả khi mỗi khung là các `Path`
/// mới. Khung được vẽ ngay sau một lần xin mà thật ra do bên ngoài xin (ứng dụng xin cùng lúc) vẫn tính vào đợt: van chỉ
/// chặt hơn, không lỏng hơn.
///
/// Ngoại lệ của cam kết hội tụ (3.5, I-P11): list vừa đổi chỉ được đếm lại với `N` mới khi đợt chưa hết
/// [`MAX_CHAIN_RESTARTS`] lần mở lại. Lần đổi sau đó giữ chuỗi đang chạy, nên van có thể thôi xin ngay ở khung đầu của
/// list mới (vd. chuỗi bắt đầu với 1 path hoãn và đã xin 1 khung); phần path hoãn còn lại chờ khung do ứng dụng tự yêu
/// cầu, và khung đó mở đợt mới.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RedrawValve {
    /// Khung vẽ gần nhất có xin khung tiếp.
    asked: bool,
    /// Số path hoãn ở khung đầu chuỗi.
    chain_deferred: u64,
    /// Số khung đã xin trong chuỗi.
    asked_in_chain: u64,
    /// Số chuỗi đã mở lại vì list đổi trong đợt.
    restarts: u32,
    /// Bit của scale và cỡ đích (pixel) của khung vẽ gần nhất.
    env: Option<(u32, (u32, u32))>,
    /// Dấu tập khoá path ([`PathCache::frame_keys`]) của khung vẽ gần nhất.
    keys: u64,
}

impl RedrawValve {
    /// Ghi một khung đã vẽ xong (đã submit) có `deferred` path hoãn, dấu tập khoá `keys`, ở `scale` trên đích `physical`;
    /// trả có xin khung tiếp không.
    pub(crate) fn frame(
        &mut self,
        deferred: u64,
        keys: u64,
        scale: f32,
        physical: (u32, u32),
    ) -> bool {
        let env = Some((scale.to_bits(), physical));
        if !(self.asked && self.env == env) {
            // Đợt mới.
            self.restarts = 0;
            self.open_chain(deferred);
        } else if keys != self.keys && self.restarts < MAX_CHAIN_RESTARTS {
            // List đổi ở khung tự xin: chuỗi mới trong cùng đợt.
            self.restarts += 1;
            self.open_chain(deferred);
        }
        self.env = env;
        self.keys = keys;
        self.asked = deferred > 0 && self.asked_in_chain < self.chain_deferred;
        if self.asked {
            self.asked_in_chain += 1;
        }
        self.asked
    }

    /// Mở chuỗi ở khung có `deferred` path hoãn.
    fn open_chain(&mut self, deferred: u64) {
        self.chain_deferred = deferred;
        self.asked_in_chain = 0;
    }

    /// Khung vẽ gần nhất có xin khung tiếp không.
    pub(crate) fn wants(&self) -> bool {
        self.asked
    }
}

/// Trạng thái path của một bộ vẽ (`Gpu`): cache lưới, công tối đa mỗi khung, van redraw, số path bị bỏ vì giới hạn
/// chỗ của lớp, và sổ bộ nhớ đã gắn.
pub(crate) struct PathState {
    /// Cache lưới qua khung (3.4).
    pub(crate) cache: PathCache,
    /// Công tessellation tối đa mỗi khung (3.5): cửa sổ và headless đặt [`FRAME_TESSELLATION_UNITS`]; `None` (mặc định
    /// của `OffscreenRenderer`) là không giới hạn.
    pub(crate) budget: Option<u64>,
    /// Van redraw tự xin.
    pub(crate) valve: RedrawValve,
    /// Khung đã vẽ mà chưa submit: `(số path hoãn, dấu tập khoá, scale, cỡ đích)`; van chỉ nhận khung đã submit (khung vẽ
    /// lại vì atlas đầy ghi đè lần vẽ trước).
    pub(crate) pending: Option<(u64, u64, f32, (u32, u32))>,
    /// Path bị bỏ vì chỗ của lớp (buffer paint không còn 32 B, vượt `max_buffer_size`), cộng dồn: góp `drop_mark` vì chỗ
    /// còn lại phụ thuộc các lệnh trước trong lớp (3.8, 3.15).
    pub(crate) room_drops: u64,
    /// Giới hạn byte thay `max_buffer_size` của device cho buffer đỉnh và chỉ số path của lớp (chỉ test).
    #[cfg(test)]
    pub(crate) buffer_limit: Option<u64>,
    /// Sổ bộ nhớ đã gắn (`Gpu::attach_memory`): nguồn mức áp lực của cache.
    ledger: Option<MemoryLedger>,
    /// Đăng ký [`PATH_CACHE_NAME`] trong `ledger`, lười: chỉ khi cache có mục, nên list không có path không đổi sổ.
    memory: Option<CacheLink>,
}

impl PathState {
    /// Cache rỗng, công mỗi khung `budget`.
    pub(crate) fn new(budget: Option<u64>) -> Self {
        Self {
            cache: PathCache::new(),
            budget,
            valve: RedrawValve::default(),
            pending: None,
            room_drops: 0,
            #[cfg(test)]
            buffer_limit: None,
            ledger: None,
            memory: None,
        }
    }

    /// Gắn sổ `ledger` (thay sổ cũ): huỷ đăng ký ở sổ cũ; đăng ký lại lười ở sổ mới.
    pub(crate) fn attach(&mut self, ledger: &MemoryLedger) {
        self.memory = None;
        self.ledger = Some(ledger.share());
    }

    /// Rời mọi sổ (sau khi `Gpu::attach_memory` lỗi), như trước lần gắn đầu.
    pub(crate) fn detach(&mut self) {
        self.memory = None;
        self.ledger = None;
    }

    /// Áp mức áp lực của sổ cho cache (chỉ lần chuyển mức mới thu hồi, 3.4) rồi báo byte và số mục cho sổ. Gọi đầu
    /// mỗi khung và khi host cho cache của engine cắt theo sổ (`Gpu::fit_memory`).
    pub(crate) fn fit_memory(&mut self) {
        if let Some(ledger) = &self.ledger {
            self.cache.set_pressure(ledger.memory_pressure());
        }
        self.report();
    }

    /// Báo byte và số mục của cache cho sổ; đăng ký ở lần đầu cache có mục.
    fn report(&mut self) {
        let (bytes, entries) = (self.cache.bytes(), self.cache.entries() as u64);
        if self.memory.is_none()
            && entries > 0
            && let Some(ledger) = &self.ledger
        {
            // Lỗi duy nhất có thể là tên trùng, tức sổ đã có bộ vẽ khác; khi đó `Gpu::attach_memory` đã lỗi ở
            // `macon.viewport_pool` và gỡ sổ. Không đăng ký được thì cache vẫn chạy trong hạn mức nội bộ.
            self.memory =
                CacheLink::register(ledger, CacheDesc::new(PATH_CACHE_NAME, CacheKind::Other)).ok();
        }
        if let Some(link) = &self.memory {
            link.report(bytes, entries);
        }
    }

    /// Chụp trước lần dựng đầu của một lớp cần target (WP-LAYER 3.6 (iv), (v); bảng phân loại ở
    /// `gpu/context/replay.rs`). Destructure đầy đủ: thêm trường mà không xếp loại (khôi phục hay giữ) là lỗi biên dịch.
    pub(super) fn replay_mark(&self) -> PathMark {
        let Self {
            // Khôi phục: cache ([`PathCache::replay_mark`]) và path bỏ vì chỗ của lớp (góp `drop_mark`).
            cache,
            room_drops,
            // Giữ: cấu hình (công mỗi khung, giới hạn buffer của test), van và khung chờ submit (chỉ đổi sau phần dựng),
            // sổ bộ nhớ.
            budget: _,
            valve: _,
            pending: _,
            #[cfg(test)]
                buffer_limit: _,
            ledger: _,
            memory: _,
        } = self;
        PathMark {
            cache: cache.replay_mark(),
            room_drops: *room_drops,
        }
    }

    /// Trước một lần phát lại: phần khôi phục về `mark`; trả bộ đếm ngay trước lần phát lại cho
    /// [`Self::end_replay`].
    pub(super) fn begin_replay(&mut self, mark: &PathMark) -> PathCounters {
        let PathMark { cache, room_drops } = mark;
        self.room_drops = *room_drops;
        self.cache.begin_replay(cache)
    }

    /// Sau lần phát lại: bộ đếm "không cộng" (lượt tra cache) về `before`.
    pub(super) fn end_replay(&mut self, before: &PathCounters) {
        self.cache.end_replay(before);
    }

    /// Đầu một lần vẽ khung: áp mức áp lực của sổ, rồi mở khung của cache với công `budget`.
    pub(crate) fn begin_frame(&mut self) {
        if let Some(ledger) = &self.ledger {
            self.cache.set_pressure(ledger.memory_pressure());
        }
        self.cache.begin_frame(self.budget);
    }

    /// Cuối một lần vẽ khung ở `scale` trên đích `physical` (chưa submit): đóng khung của cache (thu hồi theo trần) và
    /// báo sổ.
    pub(crate) fn end_frame(&mut self, scale: f32, physical: (u32, u32)) {
        self.cache.end_frame();
        self.report();
        self.pending = Some((
            self.cache.counters().deferred,
            self.cache.frame_keys(),
            scale,
            physical,
        ));
    }

    /// Khung đã submit: cập nhật van.
    pub(crate) fn submitted(&mut self) {
        if let Some((deferred, keys, scale, physical)) = self.pending.take() {
            self.valve.frame(deferred, keys, scale, physical);
        }
    }

    /// Khung bị bỏ không submit: van không đổi.
    pub(crate) fn discarded(&mut self) {
        self.pending = None;
    }
}

/// Ghi lưới `mesh` (pixel, `offset = 0`) vào buffer đỉnh/chỉ số của lớp: cộng `offset_px`, đổi sang NDC của đích
/// `target` (tính `f64`, ghi `f32`), gắn `record`, cộng `base` vào chỉ số. Bên gọi giữ `base + số đỉnh ≤ u32::MAX`
/// (vượt thì chỉ số bão hoà, không panic).
pub(crate) fn write_mesh(
    mesh: &Mesh,
    offset_px: [f64; 2],
    target: (u32, u32),
    record: u32,
    base: u32,
    vertices: &mut Vec<u8>,
    indices: &mut Vec<u8>,
) {
    let (width, height) = (f64::from(target.0), f64::from(target.1));
    vertices.reserve(VERTEX_BYTES as usize * mesh.positions.len());
    for p in &mesh.positions {
        let x = f64::from(p[0]) + offset_px[0];
        let y = f64::from(p[1]) + offset_px[1];
        let ndc_x = (x / width * 2.0 - 1.0) as f32;
        let ndc_y = (1.0 - y / height * 2.0) as f32;
        vertices.extend_from_slice(&ndc_x.to_le_bytes());
        vertices.extend_from_slice(&ndc_y.to_le_bytes());
        vertices.extend_from_slice(&record.to_le_bytes());
    }
    indices.reserve(INDEX_BYTES as usize * mesh.indices.len());
    for index in &mesh.indices {
        indices.extend_from_slice(&index.saturating_add(base).to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::path::{
        Dash, FillRule, LineCap, LineJoin, MAX_TOLERANCE, PathBuilder, StrokeStyle, U_PATH,
        WorkSplit, fill_front_units,
    };

    fn pt(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    fn square(x: f32, y: f32, side: f32) -> Path {
        let mut b = PathBuilder::new();
        b.move_to(pt(x, y))
            .line_to(pt(x + side, y))
            .line_to(pt(x + side, y + side))
            .line_to(pt(x, y + side))
            .close();
        b.finish().expect("path")
    }

    /// Đa giác đều `n` cạnh tâm `(cx, cy)`.
    fn polygon(n: usize, cx: f32, cy: f32, r: f32) -> Path {
        let mut b = PathBuilder::new();
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let p = pt(cx + r * a.cos(), cy + r * a.sin());
            if i == 0 {
                b.move_to(p);
            } else {
                b.line_to(p);
            }
        }
        b.close();
        b.finish().expect("path")
    }

    /// Path hợp lệ ở dp nhưng tràn `MAX_PIXEL_COORD` ở scale 20: `InvalidPath` khi tessellate.
    fn overflowing(i: usize) -> Path {
        let x = 9.0e5 - i as f32;
        let mut b = PathBuilder::new();
        b.move_to(pt(x, x))
            .line_to(pt(x - 1.0, x))
            .line_to(pt(x, x - 1.0))
            .close();
        b.finish().expect("path")
    }

    const FILL: MeshStyle = MeshStyle::Fill(FillRule::NonZero);

    fn fill(path: &Path) -> PathRequest<'_> {
        PathRequest::new(path, FILL, 1.0)
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Culled,
        Mesh,
        Failed,
        Deferred,
        Refused,
    }

    fn kind(drawn: &Drawn<'_>) -> Kind {
        match drawn {
            Drawn::Culled => Kind::Culled,
            Drawn::Mesh(_) => Kind::Mesh,
            Drawn::Failed(_) => Kind::Failed,
            Drawn::Deferred => Kind::Deferred,
            Drawn::Refused => Kind::Refused,
        }
    }

    /// Chính sách chỗ thuần của test: kiểm và xin chỗ cùng trả lời `F(byte)`.
    struct Policy<F: FnMut(u64) -> bool>(F);

    impl<F: FnMut(u64) -> bool> FrameRoom for Policy<F> {
        fn fits(&mut self, vertices: u64, indices: u64) -> bool {
            (self.0)(frame_bytes(vertices, indices))
        }

        fn admit(&mut self, vertices: u64, indices: u64) -> bool {
            (self.0)(frame_bytes(vertices, indices))
        }
    }

    /// Chỗ cố định `left` byte, ghi lại từng lần kiểm và từng lần xin.
    #[derive(Default)]
    struct Room {
        left: u64,
        checked: Vec<u64>,
        admitted: Vec<u64>,
    }

    impl FrameRoom for Room {
        fn fits(&mut self, vertices: u64, indices: u64) -> bool {
            let bytes = frame_bytes(vertices, indices);
            self.checked.push(bytes);
            bytes <= self.left
        }

        fn admit(&mut self, vertices: u64, indices: u64) -> bool {
            let bytes = frame_bytes(vertices, indices);
            if bytes > self.left {
                return false;
            }
            self.left -= bytes;
            self.admitted.push(bytes);
            true
        }
    }

    fn draw(cache: &mut PathCache, request: &PathRequest<'_>) -> Kind {
        kind(&cache.draw(request, &mut Policy(|_| true)))
    }

    /// Một khung: vẽ mọi request (nhận chỗ hết), trả kết quả từng path.
    fn frame(
        cache: &mut PathCache,
        budget: Option<u64>,
        requests: &[PathRequest<'_>],
    ) -> Vec<Kind> {
        cache.begin_frame(budget);
        let out = requests.iter().map(|r| draw(cache, r)).collect();
        cache.end_frame();
        out
    }

    /// Công của path chạy riêng (không ngân sách).
    fn units_of(request: &PathRequest<'_>) -> WorkSplit {
        let tolerance = effective_tolerance(request.path.pixel_extent(request.scale));
        request
            .path
            .work_split(&request.style, request.scale, tolerance)
            .expect("split")
    }

    fn total(split: WorkSplit) -> u64 {
        split.check + split.lyon
    }

    // ------------------------------------------------------------ khoá và cache (3.4)

    #[test]
    fn cache_hits_on_the_same_arc_and_misses_on_a_new_one() {
        let mut cache = PathCache::new();
        let p = square(0.0, 0.0, 10.0);
        let clone = p.clone();
        let rebuilt = square(0.0, 0.0, 10.0);
        cache.begin_frame(None);
        assert_eq!(draw(&mut cache, &fill(&p)), Kind::Mesh);
        assert_eq!((cache.counters().misses, cache.counters().hits), (1, 0));
        assert_eq!(draw(&mut cache, &fill(&clone)), Kind::Mesh);
        assert_eq!((cache.counters().misses, cache.counters().hits), (1, 1));
        // Cùng nội dung, `Path` khác: khoá khác (không gộp theo nội dung).
        assert_eq!(draw(&mut cache, &fill(&rebuilt)), Kind::Mesh);
        assert_eq!((cache.counters().misses, cache.counters().hits), (2, 1));
        cache.end_frame();
        assert_eq!(cache.entries(), 2);
        // I-P5: khung 2 không tessellate lại.
        assert_eq!(
            frame(&mut cache, None, &[fill(&p), fill(&rebuilt)]),
            [Kind::Mesh; 2]
        );
        assert_eq!(cache.counters().misses, 0);
        assert_eq!(cache.counters().hits, 2);
        assert_eq!(cache.counters().units, 0);
    }

    #[test]
    fn cache_key_separates_scale_and_style() {
        let mut cache = PathCache::new();
        let p = square(1.0, 2.0, 10.0);
        let stroke = StrokeStyle::new(2.0).expect("style");
        let requests = [
            fill(&p),
            PathRequest::new(&p, FILL, 2.0),
            PathRequest::new(&p, MeshStyle::Fill(FillRule::EvenOdd), 1.0),
            PathRequest::new(&p, MeshStyle::Stroke(stroke), 1.0),
            PathRequest::new(
                &p,
                MeshStyle::Stroke(StrokeStyle::new(3.0).expect("style")),
                1.0,
            ),
            PathRequest::new(
                &p,
                MeshStyle::Stroke(stroke.with_join(LineJoin::Round)),
                1.0,
            ),
            PathRequest::new(&p, MeshStyle::Stroke(stroke.with_cap(LineCap::Square)), 1.0),
            PathRequest::new(
                &p,
                MeshStyle::Stroke(stroke.with_miter_limit(9.0).expect("style")),
                1.0,
            ),
        ];
        assert_eq!(frame(&mut cache, None, &requests), [Kind::Mesh; 8]);
        assert_eq!(cache.counters().misses, 8);
        assert_eq!(cache.entries(), 8);
        cache.begin_frame(None);
        let bounds = |cache: &mut PathCache, r: &PathRequest<'_>| match cache
            .draw(r, &mut Policy(|_| true))
        {
            Drawn::Mesh(m) => m.bounds(),
            other => panic!("{other:?}"),
        };
        assert_eq!(bounds(&mut cache, &requests[0]), [1.0, 2.0, 11.0, 12.0]);
        assert_eq!(bounds(&mut cache, &requests[1]), [2.0, 4.0, 22.0, 24.0]);
        for r in &requests[2..] {
            assert_eq!(draw(&mut cache, r), Kind::Mesh);
        }
        cache.end_frame();
        assert_eq!((cache.counters().misses, cache.counters().hits), (0, 8));
    }

    /// Mỗi số của mẫu nét đứt tách khoá; pha lặp lại sau một chu kỳ thì trúng cache. Khoá không lớn thêm.
    #[test]
    fn cache_key_separates_dash_patterns_and_repeated_offsets_hit() {
        let mut cache = PathCache::new();
        let p = square(1.0, 2.0, 40.0);
        let solid = StrokeStyle::new(2.0).expect("style");
        let request = |length: f32, gap: f32, offset: f32| {
            let dash = Dash::new(length, gap).and_then(|d| d.with_offset(offset));
            let style = solid.with_dash(dash.expect("dash"));
            PathRequest::new(&p, MeshStyle::Stroke(style), 1.0)
        };
        let requests = [
            PathRequest::new(&p, MeshStyle::Stroke(solid), 1.0),
            request(6.0, 3.0, 0.0),
            request(7.0, 3.0, 0.0),
            request(6.0, 4.0, 0.0),
            request(6.0, 3.0, 1.0),
        ];
        assert_eq!(frame(&mut cache, None, &requests), [Kind::Mesh; 5]);
        assert_eq!((cache.counters().misses, cache.counters().hits), (5, 0));
        let repeated = [request(6.0, 3.0, 9.0), request(6.0, 3.0, -8.0)];
        assert_eq!(frame(&mut cache, None, &repeated), [Kind::Mesh; 2]);
        assert_eq!((cache.counters().misses, cache.counters().hits), (0, 2));
        assert_eq!(size_of::<PathKey>(), 40);
    }

    /// Công của nét đứt nằm trong ngân sách khung (hoãn, rồi vẽ được), và mẫu quá nhỏ là lỗi dù path nằm ngoài scissor.
    #[test]
    fn dashes_use_the_frame_budget_and_bad_patterns_are_not_culled() {
        let line = |x: f32| {
            let mut b = PathBuilder::new();
            b.move_to(pt(x, 0.0)).line_to(pt(x, 1000.0));
            b.finish().expect("path")
        };
        let p = line(10.0);
        let dashed = |length: f32, gap: f32| {
            let dash = Dash::new(length, gap).expect("dash");
            MeshStyle::Stroke(StrokeStyle::new(2.0).expect("style").with_dash(dash))
        };
        let request = PathRequest::new(&p, dashed(1.0, 1.0), 1.0);
        let need = total(units_of(&request));
        assert!(need > 500 * 300, "{need}");
        // Path trượt đầu tiên của khung được miễn ngân sách, nên nét đứt đứng sau một path khác.
        let first = square(0.0, 0.0, 10.0);
        let requests = [fill(&first), request];
        let both = total(units_of(&requests[0])) + need;
        for (budget, expected) in [(both - 1, Kind::Deferred), (both, Kind::Mesh)] {
            let mut cache = PathCache::new();
            assert_eq!(
                frame(&mut cache, Some(budget), &requests),
                [Kind::Mesh, expected]
            );
        }
        let mut cache = PathCache::new();

        let far = line(900.0);
        let outside = |style: MeshStyle| PathRequest {
            scissor: [0.0, 0.0, 100.0, 100.0],
            ..PathRequest::new(&far, style, 1.0)
        };
        assert_eq!(
            frame(
                &mut cache,
                None,
                &[
                    outside(dashed(4.0, 4.0)),
                    outside(dashed(0.1, 4.0)),
                    outside(dashed(4.0, 0.1))
                ]
            ),
            [Kind::Culled, Kind::Failed, Kind::Failed]
        );
    }

    #[test]
    fn a_new_path_never_hits_a_dead_paths_entry() {
        let mut cache = PathCache::new();
        // Trong miền `u32`: literal vượt `usize` 32 bit là lỗi biên dịch (`overflowing_literals`) trên `wasm32`.
        let fake = 0xdead_0000_usize;
        // 1. P1 với địa chỉ giả `X`: trượt, có mục; rồi thả P1.
        let p1 = square(0.0, 0.0, 10.0);
        register_cache_address(&p1, fake);
        assert_eq!(frame(&mut cache, None, &[fill(&p1)]), [Kind::Mesh]);
        assert_eq!(cache.entries(), 1);
        let (id1, address1) = (p1.id(), cache_address(&p1));
        drop(p1);
        // 2. P2 hình khác, cùng địa chỉ giả: tiền đề phải đúng, nếu không test đỏ.
        let p2 = square(100.0, 100.0, 30.0);
        register_cache_address(&p2, fake);
        assert_ne!(id1, p2.id(), "tiền đề: hai PathId khác nhau");
        assert_eq!(address1, cache_address(&p2), "tiền đề: cùng địa chỉ");
        // 3. Tra P2: trượt đúng một lần, không trúng, lưới là của P2.
        cache.begin_frame(None);
        match cache.draw(&fill(&p2), &mut Policy(|_| true)) {
            Drawn::Mesh(m) => assert_eq!(m.bounds(), [100.0, 100.0, 130.0, 130.0]),
            other => panic!("{other:?}"),
        }
        cache.end_frame();
        assert_eq!(cache.counters().misses, 1);
        assert_eq!(cache.counters().hits, 0);
    }

    #[test]
    fn cache_never_keeps_path_data_alive() {
        let mut cache = PathCache::new();
        let mesh = square(0.0, 0.0, 10.0);
        let failed = overflowing(0);
        let deferred = polygon(64, 50.0, 50.0, 40.0);
        let requests = [
            fill(&mesh),
            PathRequest::new(&failed, FILL, 20.0),
            fill(&deferred),
        ];
        // Ngân sách đủ cho lưới đầu và phần đầu (trước khi chạm đoạn) của path lỗi: path lỗi tới được bước kiểm
        // toạ độ, path thứ ba bị hoãn.
        let budget =
            total(units_of(&requests[0])) + fill_front_units(failed.segment_count() as u64);
        assert_eq!(
            frame(&mut cache, Some(budget), &requests),
            [Kind::Mesh, Kind::Failed, Kind::Deferred]
        );
        assert_eq!(cache.entries(), 2);
        // Chỉ bản của test còn giữ dữ liệu: thả nó là giải phóng (I-P10).
        for path in [&mesh, &failed, &deferred] {
            assert_eq!(path.strong_count(), 1);
        }
        let clone = mesh.clone();
        assert_eq!(mesh.strong_count(), 2);
        drop(clone);
        assert_eq!(mesh.strong_count(), 1);
    }

    #[test]
    fn cache_charges_capacity_and_entry_overhead() {
        eprintln!("entry overhead floor: {} B", entry_overhead_floor());
        assert!(
            PATH_ENTRY_BYTES as usize >= entry_overhead_floor(),
            "{} < {}",
            PATH_ENTRY_BYTES,
            entry_overhead_floor()
        );
        let mut cache = PathCache::new();
        let p = polygon(50, 30.0, 30.0, 20.0);
        cache.begin_frame(None);
        let expected = match cache.draw(&fill(&p), &mut Policy(|_| true)) {
            Drawn::Mesh(m) => {
                8 * m.mesh().positions.capacity() as u64
                    + 4 * m.mesh().indices.capacity() as u64
                    + PATH_ENTRY_BYTES
            }
            other => panic!("{other:?}"),
        };
        cache.end_frame();
        assert_eq!(cache.bytes(), expected);
        assert_eq!(cache.bytes(), cache.recount());
        // Mục lỗi: đúng `PATH_ENTRY_BYTES`.
        let bad = overflowing(0);
        frame(
            &mut cache,
            None,
            &[fill(&p), PathRequest::new(&bad, FILL, 20.0)],
        );
        assert_eq!(cache.bytes(), expected + PATH_ENTRY_BYTES);
    }

    #[test]
    fn huge_path_gets_a_coarser_tolerance_not_an_error() {
        assert_eq!(effective_tolerance(0.0), TOLERANCE_PX);
        assert_eq!(effective_tolerance(1000.0), TOLERANCE_PX);
        let big = 9.0e5_f64;
        let t = f64::from(effective_tolerance(big));
        assert!((t - big / 1_048_576.0 * 1.01).abs() < 1e-6, "{t}");
        assert_eq!(effective_tolerance(2.0e7), MAX_TOLERANCE);
        // Path 9e5 dp ở scale 1: tolerance 0,05 bị từ chối, tolerance hiệu lực thì không.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .cubic_to(pt(3.0e5, 9.0e5), pt(6.0e5, -9.0e5), pt(9.0e5, 0.0))
            .close();
        let path = b.finish().expect("path");
        assert!(matches!(
            path.fill_mesh(FillRule::NonZero, 1.0, TOLERANCE_PX),
            Err(Error::InvalidPath(_))
        ));
        let mut cache = PathCache::new();
        assert_eq!(frame(&mut cache, None, &[fill(&path)]), [Kind::Mesh]);
        // Ngoài miền (cạnh 2e7 px ở scale 10): vẫn `InvalidPath`, có đếm như lỗi.
        let mut b = PathBuilder::new();
        b.move_to(pt(-1.0e6, -1.0e6))
            .line_to(pt(1.0e6, -1.0e6))
            .line_to(pt(0.0, 1.0e6))
            .close();
        let huge = b.finish().expect("path");
        cache.begin_frame(None);
        let result = cache.draw(&PathRequest::new(&huge, FILL, 10.0), &mut Policy(|_| true));
        assert!(
            matches!(result, Drawn::Failed(Error::InvalidPath(_))),
            "{result:?}"
        );
        cache.end_frame();
    }

    #[test]
    fn culled_path_is_never_tessellated() {
        let mut cache = PathCache::new();
        fn placed<'a>(r: PathRequest<'a>, offset: Point) -> PathRequest<'a> {
            PathRequest {
                scissor: [0.0, 0.0, 100.0, 100.0],
                offset,
                ..r
            }
        }
        let with = placed;
        let far = square(200.0, 200.0, 10.0);
        let zero = pt(0.0, 0.0);
        assert_eq!(
            frame(&mut cache, None, &[with(fill(&far), zero)]),
            [Kind::Culled]
        );
        let c = cache.counters();
        assert_eq!((c.culled, c.misses, c.hits, c.units), (1, 0, 0, 0));
        assert_eq!(cache.entries(), 0);
        // `offset` đưa path vào scissor: không cull.
        assert_eq!(
            frame(&mut cache, None, &[with(fill(&far), pt(-150.0, -150.0))]),
            [Kind::Mesh]
        );
        // Đường đứng ở x = 110: tô bị cull; nét rộng 30 (rộng × miter limit 4 = 120 > 10) chạm scissor nên
        // không bị cull.
        let mut b = PathBuilder::new();
        b.move_to(pt(110.0, 50.0)).line_to(pt(110.0, 60.0));
        let line = b.finish().expect("path");
        let stroke = MeshStyle::Stroke(StrokeStyle::new(30.0).expect("style"));
        assert_eq!(
            frame(
                &mut cache,
                None,
                &[
                    with(fill(&line), zero),
                    with(PathRequest::new(&line, stroke, 1.0), zero),
                ]
            ),
            [Kind::Culled, Kind::Mesh]
        );
        // Nét mảnh ở x = 130: bị cull.
        let thin = MeshStyle::Stroke(StrokeStyle::new(2.0).expect("style"));
        let mut b = PathBuilder::new();
        b.move_to(pt(130.0, 50.0)).line_to(pt(130.0, 60.0));
        let line = b.finish().expect("path");
        assert_eq!(
            frame(
                &mut cache,
                None,
                &[with(PathRequest::new(&line, thin, 1.0), zero)]
            ),
            [Kind::Culled]
        );
    }

    #[test]
    fn sharp_miter_tip_stays_inside_the_conservative_box() {
        // Góc nhọn ≈ 19,3° tại (100, 0): `|normal|` ≈ 5,97 < 2 × miter limit 4 nên lyon giữ mũi Miter chưa cắt, cách
        // điểm nối ≈ 5,97 × w/2 > 4 × w/2 (tầm với cũ). Mọi đỉnh lưới phải trong hộp bảo thủ, và scissor chỉ chạm mũi
        // không được cull path.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .line_to(pt(100.0, 0.0))
            .line_to(pt(0.0, 35.0));
        let path = b.finish().expect("path");
        let style = StrokeStyle::new(2.0).expect("style");
        let mesh = path.stroke_mesh(&style, 1.0, TOLERANCE_PX).expect("mesh");
        let tip = mesh.positions.iter().fold(f32::MIN, |m, p| m.max(p[0]));
        assert!(
            f64::from(tip) > 100.0 + CULL_MARGIN_PX + 4.0,
            "mũi Miter {tip} phải vượt tầm với cũ"
        );
        let request = PathRequest {
            scissor: [tip - 0.5, -50.0, 200.0, 50.0],
            ..PathRequest::new(&path, MeshStyle::Stroke(style), 1.0)
        };
        let [x0, y0, x1, y1] = request.conservative_box().expect("box");
        for p in &mesh.positions {
            let [x, y] = p.map(f64::from);
            assert!(
                x0 <= x && x <= x1 && y0 <= y && y <= y1,
                "{p:?} ngoài {:?}",
                [x0, y0, x1, y1]
            );
        }
        assert!(!request.is_culled());
    }

    #[test]
    fn invalid_style_or_scale_is_an_error_not_culled() {
        // Path [10, 20]² nằm trong scissor [0, 100]². Đầu vào không hợp lệ làm biên cull sai (lề âm, hộp bao lật) nên
        // phải tới đường kiểm tra lỗi, không được `Culled`.
        let p = square(10.0, 10.0, 10.0);
        let inside = |style: MeshStyle, scale: f32| PathRequest {
            scissor: [0.0, 0.0, 100.0, 100.0],
            ..PathRequest::new(&p, style, scale)
        };
        // `width` là trường công khai, sửa trực tiếp (không qua `StrokeStyle::new`): miter limit 4 cho lề
        // 1 − 100/2 × 4 = −199, nên 20 − 199 < 0.
        let mut negative = StrokeStyle::new(2.0).expect("style");
        negative.width = -100.0;
        // Miter limit không hợp lệ với độ rộng hợp lệ (không gộp với độ rộng âm, để mỗi điều kiện được thử riêng;
        // ca ngoài scissor ở `stroke_width_in_pixels_is_checked_like_tessellation_before_culling`).
        let mut low_miter = StrokeStyle::new(2.0).expect("style");
        low_miter.miter_limit = 0.5;
        let requests = [
            inside(MeshStyle::Stroke(negative), 1.0),
            inside(MeshStyle::Stroke(low_miter), 1.0),
            // Scale âm lật hộp bao: [-20, -10]² nằm ngoài scissor.
            inside(FILL, -1.0),
        ];
        for request in &requests {
            let mut cache = PathCache::new();
            cache.begin_frame(None);
            let drawn = cache.draw(request, &mut Policy(|_| true));
            assert!(
                matches!(drawn, Drawn::Failed(Error::InvalidPath(_))),
                "{:?} scale {}: {drawn:?}",
                request.style,
                request.scale
            );
            cache.end_frame();
            assert_eq!(cache.counters().culled, 0);
        }
        // Kiểu hợp lệ thật sự ngoài scissor vẫn bị cull.
        let far = square(200.0, 200.0, 10.0);
        let stroke = MeshStyle::Stroke(StrokeStyle::new(2.0).expect("style"));
        let mut cache = PathCache::new();
        let request = PathRequest {
            scissor: [0.0, 0.0, 100.0, 100.0],
            ..PathRequest::new(&far, stroke, 1.0)
        };
        assert_eq!(frame(&mut cache, None, &[request]), [Kind::Culled]);
    }

    #[test]
    fn overflowing_path_outside_the_scissor_is_an_error_not_culled() {
        // Nợ của b2: toạ độ vượt `MAX_PIXEL_COORD` sau scale là lỗi của path (tất định theo list), dù path nằm ngoài
        // scissor. Cull phải dùng cùng phép kiểm toạ độ với tessellation, nên kết quả không phụ thuộc chỗ đặt clip.
        let p = overflowing(0);
        let scissor = [0.0, 0.0, 100.0, 100.0];
        let fill_at = |scale: f32| PathRequest {
            scissor,
            ..PathRequest::new(&p, FILL, scale)
        };
        let stroke = MeshStyle::Stroke(StrokeStyle::new(2.0).expect("style"));
        let cases = [
            ("tô, scale 20", fill_at(20.0)),
            (
                "nét, scale 20",
                PathRequest {
                    scissor,
                    ..PathRequest::new(&p, stroke, 20.0)
                },
            ),
        ];
        for (what, request) in &cases {
            let mut cache = PathCache::new();
            cache.begin_frame(None);
            let drawn = cache.draw(request, &mut Policy(|_| true));
            assert!(
                matches!(drawn, Drawn::Failed(Error::InvalidPath(_))),
                "{what}: {drawn:?}"
            );
            cache.end_frame();
            assert_eq!(cache.counters().culled, 0, "{what}");
        }
        // Cùng path ở scale 1 không tràn: ngoài scissor thì vẫn cull.
        let mut cache = PathCache::new();
        assert_eq!(frame(&mut cache, None, &[fill_at(1.0)]), [Kind::Culled]);
    }

    #[test]
    fn a_path_too_wide_for_any_tolerance_is_an_error_wherever_the_clip_is() {
        // Codex pathb3-r1 #2: ±8e5 dp ở scale 10 là x từ −8e6 tới +8e6 px (mỗi toạ độ trong ±`MAX_PIXEL_COORD`, qua
        // `check_pixel_range`; dp trong ±`MAX_PATH_COORD`) nhưng
        // bề ngang 1,6e7 px đòi tolerance ≈ 15,3 px > trần `MAX_TOLERANCE` 10 px: tessellation trả `InvalidPath` (3.3).
        // Kết quả không được phụ thuộc chỗ đặt clip: scissor cắt qua path và scissor nằm hẳn ngoài path theo trục y cho
        // cùng `InvalidPath`, không `Culled`.
        const SCALE: f32 = 10.0;
        let mut b = PathBuilder::new();
        b.move_to(pt(-8.0e5, 0.0))
            .line_to(pt(8.0e5, 0.0))
            .line_to(pt(0.0, 10.0))
            .close();
        let wide = b.finish().expect("path");
        assert!(
            wide.check_pixel_range(SCALE).is_ok(),
            "tiền đề: toạ độ trong miền"
        );
        assert!(
            effective_tolerance(wide.pixel_extent(SCALE))
                < (wide.pixel_extent(SCALE) / 1_048_576.0) as f32,
            "tiền đề: tolerance hiệu lực dưới độ phân giải của path"
        );
        let stroke = MeshStyle::Stroke(StrokeStyle::new(2.0).expect("style"));
        for style in [FILL, stroke] {
            let at = |scissor: [f32; 4]| PathRequest {
                scissor,
                ..PathRequest::new(&wide, style, SCALE)
            };
            let mut seen = Vec::new();
            for (what, request) in [
                ("cắt qua", at([0.0, 0.0, 100.0, 100.0])),
                ("ngoài theo y", at([0.0, 1000.0, 100.0, 1100.0])),
            ] {
                let mut cache = PathCache::new();
                cache.begin_frame(None);
                let drawn = cache.draw(&request, &mut Policy(|_| true));
                assert!(
                    matches!(drawn, Drawn::Failed(Error::InvalidPath(_))),
                    "{style:?} {what}: {drawn:?}"
                );
                seen.push(kind(&drawn));
                cache.end_frame();
                assert_eq!(cache.counters().culled, 0, "{style:?} {what}");
            }
            assert_eq!(seen[0], seen[1], "{style:?}");
        }
        // Đối chứng: path hẹp (cần tolerance dưới trần) ở cùng chỗ ngoài scissor vẫn bị cull.
        let mut b = PathBuilder::new();
        b.move_to(pt(-4.0e5, 0.0))
            .line_to(pt(4.0e5, 0.0))
            .line_to(pt(0.0, 10.0))
            .close();
        let narrow = b.finish().expect("path");
        let mut cache = PathCache::new();
        let request = PathRequest {
            scissor: [0.0, 1000.0, 100.0, 1100.0],
            ..PathRequest::new(&narrow, FILL, SCALE)
        };
        assert_eq!(frame(&mut cache, None, &[request]), [Kind::Culled]);
    }

    #[test]
    fn stroke_width_in_pixels_is_checked_like_tessellation_before_culling() {
        // Path [0, 1]² gần gốc, scissor [20, 100]²: với kiểu hợp lệ (hộp bảo thủ tới 1 + 1 + 2 × 4 = 10) path nằm hẳn
        // ngoài scissor. Kiểu nét mà tessellation từ chối (`InvalidPath`) phải tới đường kiểm tra lỗi, không được
        // `Culled`, dù từng thừa số tự nó hợp lệ.
        let p = square(0.0, 0.0, 1.0);
        let outside = |style: StrokeStyle, scale: f32| PathRequest {
            scissor: [20.0, 20.0, 100.0, 100.0],
            ..PathRequest::new(&p, MeshStyle::Stroke(style), scale)
        };
        let valid = StrokeStyle::new(2.0).expect("style");
        // Miter limit không hợp lệ với độ rộng hợp lệ (trường công khai, sửa sau `new`).
        let mut low_miter = valid;
        low_miter.miter_limit = 0.5;
        let mut nan_miter = valid;
        nan_miter.miter_limit = f32::NAN;
        let cases = [
            ("miter 0,5", outside(low_miter, 1.0)),
            ("miter NaN", outside(nan_miter, 1.0)),
            // `width × scale` hụt về 0 ở `f32` (1e-60 dưới số `f32` nhỏ nhất) dù cả hai thừa số hữu hạn dương.
            (
                "tích hụt về 0",
                outside(StrokeStyle::new(1.0e-30).expect("style"), 1.0e-30),
            ),
            // Tích vượt `MAX_PIXEL_COORD`: vô cực ở `f32`, và hữu hạn mà vượt 1e7.
            (
                "tích vô cực",
                outside(StrokeStyle::new(1.0e30).expect("style"), 1.0e10),
            ),
            (
                "tích vượt giới hạn",
                outside(StrokeStyle::new(3.0e6).expect("style"), 4.0),
            ),
        ];
        for (what, request) in &cases {
            let mut cache = PathCache::new();
            cache.begin_frame(None);
            let drawn = cache.draw(request, &mut Policy(|_| true));
            assert!(
                matches!(drawn, Drawn::Failed(Error::InvalidPath(_))),
                "{what}: {drawn:?}"
            );
            cache.end_frame();
            assert_eq!(cache.counters().culled, 0, "{what}");
        }
        // Đối chứng: kiểu hợp lệ ở cùng chỗ bị cull.
        let mut cache = PathCache::new();
        assert_eq!(
            frame(&mut cache, None, &[outside(valid, 1.0)]),
            [Kind::Culled]
        );
    }

    #[test]
    fn vertices_carry_the_offset_and_rebased_indices() {
        let mut cache = PathCache::new();
        let p = square(0.0, 0.0, 10.0);
        cache.begin_frame(None);
        let mesh = match cache.draw(&PathRequest::new(&p, FILL, 2.0), &mut Policy(|_| true)) {
            Drawn::Mesh(m) => m.mesh().clone(),
            other => panic!("{other:?}"),
        };
        cache.end_frame();
        let (mut vertices, mut indices) = (vec![0xAA; 12], vec![0xBB; 8]);
        let offset = [5.5, -3.25];
        write_mesh(&mesh, offset, (100, 50), 7, 4, &mut vertices, &mut indices);
        assert_eq!(&vertices[..12], &[0xAA; 12]);
        assert_eq!(vertices.len(), 12 + 12 * mesh.positions.len());
        assert_eq!(indices.len(), 8 + 4 * mesh.indices.len());
        for (k, p) in mesh.positions.iter().enumerate() {
            let at = 12 + 12 * k;
            let word = |i: usize| {
                u32::from_le_bytes(vertices[at + 4 * i..at + 4 * i + 4].try_into().expect("4"))
            };
            let (x, y) = (f64::from(p[0]) + offset[0], f64::from(p[1]) + offset[1]);
            let ndc = [
                (x / 100.0 * 2.0 - 1.0) as f32,
                (1.0 - y / 50.0 * 2.0) as f32,
            ];
            assert_eq!(f32::from_bits(word(0)), ndc[0], "đỉnh {k}");
            assert_eq!(f32::from_bits(word(1)), ndc[1], "đỉnh {k}");
            assert_eq!(word(2), 7);
        }
        for (k, i) in mesh.indices.iter().enumerate() {
            let at = 8 + 4 * k;
            let got = u32::from_le_bytes(indices[at..at + 4].try_into().expect("4"));
            assert_eq!(got, i + 4);
        }
        // Path thứ hai nối tiếp: gốc mới.
        let before = (vertices.len(), indices.len());
        write_mesh(
            &mesh,
            [0.0, 0.0],
            (100, 50),
            8,
            4 + mesh.positions.len() as u32,
            &mut vertices,
            &mut indices,
        );
        let first = u32::from_le_bytes(indices[before.1..before.1 + 4].try_into().expect("4"));
        assert_eq!(first, mesh.indices[0] + 4 + mesh.positions.len() as u32);
        assert_eq!(vertices.len(), before.0 + 12 * mesh.positions.len());
        assert_eq!(frame_bytes(3, 6), 12 * 3 + 4 * 6 + 32);
        assert_eq!(frame_bytes(u64::MAX, 1), u64::MAX);
    }

    // ------------------------------------------------------------ mục lỗi, mục cỡ (3.4)

    #[test]
    fn failed_tessellation_is_cached_and_not_rerun() {
        let mut cache = PathCache::new();
        let bad = overflowing(0);
        // Lỗi `Budget` của trần công (vòng 99.998 đoạn) cũng vào cache.
        let costly = polygon(99_998, 1000.0, 1000.0, 1000.0);
        let requests = [PathRequest::new(&bad, FILL, 20.0), fill(&costly)];
        cache.begin_frame(None);
        for r in &requests {
            assert!(matches!(
                cache.draw(r, &mut Policy(|_| true)),
                Drawn::Failed(_)
            ));
        }
        cache.end_frame();
        assert_eq!(cache.counters().misses, 2);
        assert!(cache.counters().units > 0);
        cache.begin_frame(None);
        assert!(matches!(
            cache.draw(&requests[0], &mut Policy(|_| true)),
            Drawn::Failed(Error::InvalidPath(_))
        ));
        assert!(matches!(
            cache.draw(&requests[1], &mut Policy(|_| true)),
            Drawn::Failed(Error::Budget(_))
        ));
        cache.end_frame();
        let c = cache.counters();
        assert_eq!((c.misses, c.hits, c.units), (0, 2, 0));
    }

    #[test]
    fn pinned_error_and_size_entries_are_charged() {
        let cap = 10 * PATH_ENTRY_BYTES;
        let mut cache = PathCache::with_cap(cap);
        let bad: Vec<Path> = (0..100).map(overflowing).collect();
        let bad_requests: Vec<_> = bad
            .iter()
            .map(|p| PathRequest::new(p, FILL, 20.0))
            .collect();
        for _ in 0..2 {
            assert!(
                frame(&mut cache, None, &bad_requests)
                    .iter()
                    .all(|k| *k == Kind::Failed)
            );
            assert_eq!(cache.bytes(), 100 * PATH_ENTRY_BYTES);
            assert_eq!(cache.entries(), 100);
        }
        // Ngân sách instance 0: mọi lưới bị từ chối chỗ, thành mục cỡ (byte nhận chỗ = 0).
        let good: Vec<Path> = (0..100).map(|i| square(i as f32, 0.0, 5.0)).collect();
        for round in 0..2 {
            cache.begin_frame(None);
            for p in &good {
                assert_eq!(
                    kind(&cache.draw(&fill(p), &mut Policy(|_| false))),
                    Kind::Refused
                );
            }
            cache.end_frame();
            assert_eq!(cache.bytes(), 100 * PATH_ENTRY_BYTES, "vòng {round}");
            assert_eq!(cache.entries(), 100, "vòng {round}");
            if round == 1 {
                // Mục cỡ không vừa chỗ: bỏ luôn, không tessellate lại.
                assert_eq!(cache.counters().misses, 0);
                assert_eq!(cache.counters().units, 0);
            }
        }
        frame(&mut cache, None, &[]);
        assert!(cache.bytes() <= cap, "{}", cache.bytes());
    }

    #[test]
    fn a_cached_mesh_refused_for_a_frame_keeps_only_its_size() {
        let mut cache = PathCache::new();
        let p = polygon(40, 30.0, 30.0, 20.0);
        assert_eq!(frame(&mut cache, None, &[fill(&p)]), [Kind::Mesh]);
        assert!(cache.bytes() > PATH_ENTRY_BYTES);
        let mut asked = Vec::new();
        // Một lần dùng được nhận, một lần bị từ chối: vẫn giữ lưới.
        cache.begin_frame(None);
        assert_eq!(
            kind(&cache.draw(
                &fill(&p),
                &mut Policy(|b| {
                    asked.push(b);
                    true
                })
            )),
            Kind::Mesh
        );
        assert_eq!(
            kind(&cache.draw(&fill(&p), &mut Policy(|_| false))),
            Kind::Refused
        );
        cache.end_frame();
        assert!(cache.bytes() > PATH_ENTRY_BYTES);
        // Mọi lần dùng bị từ chối: cuối khung chỉ còn cỡ.
        cache.begin_frame(None);
        assert_eq!(
            kind(&cache.draw(&fill(&p), &mut Policy(|_| false))),
            Kind::Refused
        );
        cache.end_frame();
        assert_eq!(cache.bytes(), PATH_ENTRY_BYTES);
        // Khung sau xin chỗ bằng đúng cỡ đó trước khi tessellate.
        let mut asked_again = Vec::new();
        cache.begin_frame(None);
        assert_eq!(
            kind(&cache.draw(
                &fill(&p),
                &mut Policy(|b| {
                    asked_again.push(b);
                    true
                })
            )),
            Kind::Mesh
        );
        cache.end_frame();
        assert_eq!(asked_again, asked);
        assert_eq!(cache.counters().misses, 1);
    }

    /// `n` đa giác 2.000 cạnh rời nhau: mỗi lưới tô ≈ 40 KB.
    fn big_polygons(n: usize) -> Vec<Path> {
        (0..n)
            .map(|i| polygon(2000, 300.0 * (i % 8) as f32, 300.0 * (i / 8) as f32, 100.0))
            .collect()
    }

    /// Hộp bao lưới của `request` dựng riêng (cache mới, nhận chỗ).
    fn bounds_alone(request: &PathRequest<'_>) -> [f32; 4] {
        let mut cache = PathCache::new();
        cache.begin_frame(None);
        match cache.draw(request, &mut Policy(|_| true)) {
            Drawn::Mesh(m) => m.bounds(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn refused_new_meshes_beyond_the_hold_keep_only_their_size() {
        let paths = big_polygons(64);
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let n = requests.len() as u64;
        let mut probe = PathCache::new();
        frame(&mut probe, None, &requests);
        assert!(
            probe.bytes() > 2 * REFUSED_HOLD_BYTES,
            "tiền đề: tổng lưới {} B phải vượt cận giữ",
            probe.bytes()
        );
        let mut cache = PathCache::new();
        cache.begin_frame(None);
        for r in &requests {
            assert_eq!(kind(&cache.draw(r, &mut Policy(|_| false))), Kind::Refused);
        }
        // Trước `end_frame`: payload giữ lại ≤ cận, mọi khoá khác chỉ còn cỡ.
        let held: u64 = cache
            .entries
            .values()
            .filter(|entry| matches!(entry.value, Value::Mesh(_)))
            .map(|entry| entry.bytes)
            .sum();
        assert!(held <= REFUSED_HOLD_BYTES, "giữ {held} B");
        assert!(
            cache.bytes() <= REFUSED_HOLD_BYTES + n * PATH_ENTRY_BYTES,
            "trước end_frame: {} B",
            cache.bytes()
        );
        assert_eq!(cache.bytes(), cache.recount());
        assert_eq!(cache.entries(), requests.len());
        cache.end_frame();
        assert_eq!(cache.bytes(), n * PATH_ENTRY_BYTES);
        // Khung sau: mọi khoá xin chỗ bằng cỡ đã biết rồi tessellate lại.
        assert_eq!(
            frame(&mut cache, None, &requests),
            vec![Kind::Mesh; requests.len()]
        );
        assert_eq!(cache.counters().misses, n);
    }

    #[test]
    fn a_key_refused_then_admitted_in_the_same_frame_draws() {
        // Trong cận giữ: lần nhận chỗ sau dùng lại lưới đã dựng, không tessellate lại.
        let p = polygon(40, 30.0, 30.0, 20.0);
        let want = bounds_alone(&fill(&p));
        let mut cache = PathCache::new();
        cache.begin_frame(None);
        assert_eq!(
            kind(&cache.draw(&fill(&p), &mut Policy(|_| false))),
            Kind::Refused
        );
        match cache.draw(&fill(&p), &mut Policy(|_| true)) {
            Drawn::Mesh(m) => assert_eq!(m.bounds(), want),
            other => panic!("{other:?}"),
        }
        assert_eq!(cache.counters().misses, 1);
        cache.end_frame();
        assert!(
            cache.bytes() > PATH_ENTRY_BYTES,
            "lưới đã nhận chỗ được giữ"
        );

        // Ngoài cận giữ: khoá bị từ chối chỉ còn cỡ; lần nhận chỗ sau trong cùng khung tessellate lại và vẽ đúng.
        let big = big_polygons(64);
        let q = polygon(2000, 3000.0, 30.0, 100.0);
        let want = bounds_alone(&fill(&q));
        let mut cache = PathCache::new();
        cache.begin_frame(None);
        for b in &big {
            assert_eq!(
                kind(&cache.draw(&fill(b), &mut Policy(|_| false))),
                Kind::Refused
            );
        }
        assert_eq!(
            kind(&cache.draw(&fill(&q), &mut Policy(|_| false))),
            Kind::Refused
        );
        assert!(
            matches!(
                cache.entries[&PathKey::new(&q, &FILL, 1.0)].value,
                Value::Size { .. }
            ),
            "tiền đề: lưới của q đã vượt cận giữ"
        );
        let misses = cache.counters().misses;
        match cache.draw(&fill(&q), &mut Policy(|_| true)) {
            Drawn::Mesh(m) => assert_eq!(m.bounds(), want),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            cache.counters().misses,
            misses + 1,
            "tessellate lại từ mục cỡ"
        );
        assert_eq!(cache.bytes(), cache.recount());
        cache.end_frame();
        cache.begin_frame(None);
        assert_eq!(
            kind(&cache.draw(&fill(&q), &mut Policy(|_| true))),
            Kind::Mesh
        );
        assert_eq!(
            cache.counters().misses,
            0,
            "lưới đã nhận chỗ được giữ qua khung"
        );
        cache.end_frame();
    }

    #[test]
    fn a_rejected_mesh_is_not_tessellated_again() {
        let mut cache = PathCache::new();
        let p = polygon(40, 30.0, 30.0, 20.0);
        cache.begin_frame(None);
        assert_eq!(
            kind(&cache.draw(&fill(&p), &mut Policy(|_| false))),
            Kind::Refused
        );
        cache.end_frame();
        assert_eq!(cache.counters().misses, 1);
        for _ in 0..3 {
            cache.begin_frame(Some(0));
            assert_eq!(
                kind(&cache.draw(&fill(&p), &mut Policy(|_| false))),
                Kind::Refused
            );
            cache.end_frame();
            let c = cache.counters();
            assert_eq!((c.misses, c.units), (0, 0));
        }
        assert_eq!(frame(&mut cache, None, &[fill(&p)]), [Kind::Mesh]);
        assert_eq!(cache.counters().misses, 1);
    }

    #[test]
    fn a_size_entry_without_room_is_refused_before_the_work_check() {
        let mut cache = PathCache::new();
        let b = polygon(40, 300.0, 30.0, 20.0);
        let key = PathKey::new(&b, &FILL, 1.0);
        // Khung 1: B bị từ chối chỗ cả khung, thành mục cỡ.
        cache.begin_frame(None);
        assert_eq!(
            kind(&cache.draw(&fill(&b), &mut Policy(|_| false))),
            Kind::Refused
        );
        cache.end_frame();
        assert!(matches!(cache.entries[&key].value, Value::Size { .. }));
        // Khung 2, ngân sách 0: path trượt A đứng trước (path trượt đầu tiên, được miễn) tiêu hết ngân sách. B không có
        // chỗ: thiếu chỗ đứng trước thiếu công, nên `Refused`, không `Deferred`, và B không vào lịch sử hoãn.
        let a = polygon(64, 50.0, 50.0, 40.0);
        cache.begin_frame(Some(0));
        assert_eq!(
            kind(&cache.draw(&fill(&a), &mut Policy(|_| true))),
            Kind::Mesh
        );
        assert!(cache.counters().units > 0, "tiền đề: A đã tiêu ngân sách");
        let mut full = Room::default();
        assert_eq!(kind(&cache.draw(&fill(&b), &mut full)), Kind::Refused);
        assert_eq!(cache.counters().deferred, 0);
        assert!(cache.deferrals.is_empty(), "B không thiếu công");
        assert_eq!((full.checked.len(), full.admitted.len()), (1, 0));
        cache.end_frame();
        assert!(cache.deferrals.is_empty());
        assert!(matches!(cache.entries[&key].value, Value::Size { .. }));
        // Khung 3: B có chỗ nhưng thiếu công (path trượt mới C đứng trước): `Deferred`, một lần hoãn; chỗ chỉ được
        // kiểm, không được ghi nhận.
        let c = polygon(64, 150.0, 50.0, 40.0);
        cache.begin_frame(Some(0));
        assert_eq!(
            kind(&cache.draw(&fill(&c), &mut Policy(|_| true))),
            Kind::Mesh
        );
        let mut roomy = Room {
            left: u64::MAX,
            ..Room::default()
        };
        assert_eq!(kind(&cache.draw(&fill(&b), &mut roomy)), Kind::Deferred);
        cache.end_frame();
        assert_eq!(roomy.checked.len(), 1);
        assert!(roomy.admitted.is_empty(), "hoãn không được ghi nhận chỗ");
        assert_eq!(roomy.left, u64::MAX);
        assert_eq!(cache.counters().deferred, 1);
        assert_eq!(cache.deferrals[&key].count, 1);
        // Khung 4: đủ công (không ngân sách) và đủ chỗ: xin chỗ đúng một lần bằng cỡ đã kiểm, rồi tessellate lại.
        let mut room = Room {
            left: u64::MAX,
            ..Room::default()
        };
        cache.begin_frame(None);
        assert_eq!(kind(&cache.draw(&fill(&b), &mut room)), Kind::Mesh);
        cache.end_frame();
        assert!(room.checked.is_empty());
        assert_eq!(room.admitted, roomy.checked);
        assert!(cache.deferrals.is_empty());
    }

    #[test]
    fn cache_stays_within_cap_or_working_set() {
        let cap = 40_000;
        let mut cache = PathCache::with_cap(cap);
        let paths: Vec<Path> = (0..40)
            .map(|i| match i % 4 {
                0 => square(i as f32, 0.0, 3.0 + i as f32),
                1 => polygon(8 + 4 * i, 50.0, 50.0, 10.0 + i as f32),
                2 => polygon(200 + 10 * i, 300.0, 300.0, 250.0),
                _ => overflowing(i),
            })
            .collect();
        let mut state = 0x5eed_cafe_u64;
        let mut next = move |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % n
        };
        for f in 0..300 {
            match next(40) {
                0 => cache.set_pressure(MemoryPressure::Low),
                1 => cache.set_pressure(MemoryPressure::Hidden),
                2 | 3 => cache.set_pressure(MemoryPressure::Normal),
                _ => {}
            }
            let budget = [None, Some(0), Some(200_000)][next(3) as usize];
            cache.begin_frame(budget);
            for _ in 0..next(12) {
                let i = next(paths.len() as u64) as usize;
                let scale = if i % 4 == 3 {
                    20.0
                } else {
                    [1.0, 2.0][next(2) as usize]
                };
                let refuse = next(5) == 0;
                let _ = cache.draw(
                    &PathRequest::new(&paths[i], FILL, scale),
                    &mut Policy(|_| !refuse),
                );
            }
            cache.end_frame();
            let used = cache.used_bytes();
            assert!(
                cache.bytes() <= cap.max(used),
                "khung {f}: {} > max({cap}, {used})",
                cache.bytes()
            );
            assert_eq!(cache.bytes(), cache.recount(), "khung {f}");
        }
    }

    #[test]
    fn memory_pressure_evicts_once_per_transition() {
        let mut cache = PathCache::new();
        let (a, b) = (square(0.0, 0.0, 5.0), square(10.0, 0.0, 5.0));
        frame(&mut cache, None, &[fill(&a), fill(&b)]);
        frame(&mut cache, None, &[fill(&a)]);
        assert_eq!(cache.entries(), 2);
        // `Low`: thu hồi mọi mục ngoài tập dùng ở khung gần nhất.
        cache.set_pressure(MemoryPressure::Low);
        assert_eq!(cache.entries(), 1);
        frame(&mut cache, None, &[fill(&b)]);
        frame(&mut cache, None, &[fill(&a)]);
        cache.set_pressure(MemoryPressure::Low);
        assert_eq!(cache.entries(), 2, "không chuyển mức: không làm gì");
        // `Hidden`: xoá hết.
        cache.set_pressure(MemoryPressure::Hidden);
        assert_eq!((cache.entries(), cache.bytes()), (0, 0));
    }

    #[test]
    fn hidden_returns_table_memory_and_drops_deferral_history() {
        let mut cache = PathCache::new();
        let many: Vec<Path> = (0..200).map(|i| square(i as f32, 0.0, 5.0)).collect();
        let requests: Vec<_> = many.iter().map(fill).collect();
        frame(&mut cache, None, &requests);
        assert!(cache.entries.capacity() >= 200);
        // B bị hoãn 3 khung liền (mỗi khung một path mới đứng trước, như `a_changing_list_does_not_starve_an_old_miss`).
        let b = polygon(64, 500.0, 500.0, 40.0);
        let mut f = 0;
        let mut next_frame = |cache: &mut PathCache| {
            f += 1;
            let fresh = polygon(64, f as f32 * 10.0, 0.0, 40.0);
            frame(cache, Some(0), &[fill(&fresh), fill(&b)])[1]
        };
        for _ in 0..3 {
            assert_eq!(next_frame(&mut cache), Kind::Deferred);
        }
        assert_eq!(cache.deferrals.len(), 1);
        cache.set_pressure(MemoryPressure::Hidden);
        // Trả cả vùng cấp phát của hai bảng, không chỉ đặt số mục về 0.
        assert_eq!((cache.entries(), cache.bytes()), (0, 0));
        assert_eq!(
            cache.entries.capacity(),
            0,
            "bảng mục còn giữ vùng cấp phát"
        );
        assert!(cache.deferrals.is_empty(), "lịch sử hoãn phải bỏ");
        assert_eq!(
            cache.deferrals.capacity(),
            0,
            "bảng hoãn còn giữ vùng cấp phát"
        );
        cache.set_pressure(MemoryPressure::Normal);
        // Lịch sử hoãn không qua lần chuyển: B lại đợi đủ `DEFER_MAX` khung như path mới.
        let drawn_at = (1..=10).find(|_| next_frame(&mut cache) == Kind::Mesh);
        assert_eq!(drawn_at, Some(DEFER_MAX as usize + 1));
    }

    /// Chính sách thu nhỏ bảng: sau `end_frame` và khi chuyển sang `Low`, bảng còn ít hơn 1/4 dung lượng mà dung lượng trên
    /// [`TABLE_SHRINK_MIN`] thì trả phần dư. Hậu điều kiện: `capacity ≤ max(TABLE_SHRINK_MIN, 4 × len)` cho cả hai bảng.
    fn assert_tables_fit(cache: &PathCache, at: &str) {
        for (name, len, capacity) in [
            ("mục", cache.entries.len(), cache.entries.capacity()),
            ("hoãn", cache.deferrals.len(), cache.deferrals.capacity()),
        ] {
            assert!(
                capacity <= TABLE_SHRINK_MIN.max(4 * len),
                "{at}: bảng {name} giữ dung lượng {capacity} cho {len} mục"
            );
        }
    }

    #[test]
    fn tables_shrink_after_a_large_frame() {
        // Trần 0: mọi mục không dùng ở khung gần nhất bị thu hồi cuối khung.
        let mut cache = PathCache::with_cap(0);
        let pinned: Vec<Path> = (0..1000).map(|i| square(i as f32, 0.0, 5.0)).collect();
        let fresh: Vec<Path> = (0..1000).map(|i| square(i as f32, 50.0, 5.0)).collect();
        // Khung lớn 1: 1.000 mục ghim.
        let requests: Vec<_> = pinned.iter().map(fill).collect();
        assert_eq!(frame(&mut cache, None, &requests), vec![Kind::Mesh; 1000]);
        // Khung lớn 2: 1.000 mục cũ trúng (không tốn công), rồi 1.000 path mới với ngân sách 0: path mới đầu tiên chạy,
        // 999 path bị hoãn.
        let requests: Vec<_> = pinned.iter().chain(&fresh).map(fill).collect();
        let kinds = frame(&mut cache, Some(0), &requests);
        assert_eq!(kinds.iter().filter(|k| **k == Kind::Deferred).count(), 999);
        assert_eq!((cache.entries.len(), cache.deferrals.len()), (1001, 999));
        assert!(cache.entries.capacity() >= 1001);
        assert!(cache.deferrals.capacity() >= 999);
        // Khung rỗng: mọi mục bị thu hồi, mọi bản ghi hoãn bị bỏ; hai bảng phải trả vùng cấp phát.
        frame(&mut cache, None, &[]);
        assert_eq!((cache.entries(), cache.bytes()), (0, 0));
        assert!(cache.deferrals.is_empty());
        assert_tables_fit(&cache, "sau khung rỗng");
    }

    #[test]
    fn the_shrink_rule_keeps_capacity_within_four_times_the_entries() {
        // `HashMap::capacity` không luôn là bội số của 4: ô xoá để lại dấu, nên sau `remove`/`retain` dung lượng có thể
        // là 1.710 (lượt đỏ của b2 fix2). Ca sát ngưỡng: 1.710 > 4 × 427 = 1.708 phải thu nhỏ.
        assert!(needs_shrink(427, 1_710));
        assert!(!needs_shrink(428, 1_712));
        assert!(needs_shrink(0, TABLE_SHRINK_MIN + 1));
        assert!(!needs_shrink(0, TABLE_SHRINK_MIN));
        // Không thu nhỏ thì hậu điều kiện `capacity ≤ max(TABLE_SHRINK_MIN, 4 × len)` phải đã đúng, với mọi dung lượng
        // (không chỉ bội số của 4).
        for capacity in 0..2_000 {
            for len in 0..=capacity {
                assert!(
                    needs_shrink(len, capacity) || capacity <= TABLE_SHRINK_MIN.max(4 * len),
                    "dung lượng {capacity}, {len} mục: không thu nhỏ"
                );
            }
        }
    }

    #[test]
    fn tables_with_entries_left_shrink_near_the_threshold() {
        // Bảng còn mục: khung 1.000 mục rồi khung chỉ dùng lại 447 (trần 0: mục không dùng bị thu hồi). Dung lượng sau
        // thu hồi nằm trong [447 + 792, 1.792] tuỳ số ô xoá còn dấu, quanh ngưỡng 4 × 447 = 1.788.
        let mut cache = PathCache::with_cap(0);
        let paths: Vec<Path> = (0..1000).map(|i| square(i as f32, 0.0, 5.0)).collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        frame(&mut cache, None, &requests);
        assert!(cache.entries.capacity() >= 1000);
        frame(&mut cache, None, &requests[..447]);
        assert_eq!(cache.entries(), 447);
        assert_tables_fit(&cache, "còn 447 mục");
    }

    #[test]
    fn low_pressure_shrinks_the_entry_table() {
        // Trần mặc định: 1.000 hình vuông nhỏ dưới trần nên khung rỗng không thu hồi gì.
        let mut cache = PathCache::new();
        let many: Vec<Path> = (0..1000).map(|i| square(i as f32, 0.0, 5.0)).collect();
        let requests: Vec<_> = many.iter().map(fill).collect();
        frame(&mut cache, None, &requests);
        frame(&mut cache, None, &[]);
        assert_eq!(cache.entries(), 1000);
        assert_tables_fit(&cache, "dưới trần");
        // `Low`: thu hồi mọi mục không dùng ở khung gần nhất, rồi thu nhỏ bảng.
        cache.set_pressure(MemoryPressure::Low);
        assert_eq!((cache.entries(), cache.bytes()), (0, 0));
        assert_tables_fit(&cache, "sau Low");
    }

    // ------------------------------------------------------------ ngân sách công của khung (3.5)

    #[test]
    fn frame_budget_defers_misses_and_counts_them() {
        let mut cache = PathCache::new();
        let paths: Vec<Path> = (0..3)
            .map(|i| polygon(32, 50.0 * i as f32, 0.0, 20.0))
            .collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let first = total(units_of(&requests[0]));
        assert_eq!(
            frame(&mut cache, Some(first), &requests),
            [Kind::Mesh, Kind::Deferred, Kind::Deferred]
        );
        let c = cache.counters();
        assert_eq!((c.deferred, c.misses), (2, 3));
        assert!(c.units <= first + first, "{c:?}");
        // Hoãn không vào cache.
        assert_eq!(cache.entries(), 1);
        assert_eq!(
            frame(&mut cache, Some(first), &requests),
            [Kind::Mesh, Kind::Mesh, Kind::Deferred]
        );
        assert_eq!(frame(&mut cache, Some(first), &requests), [Kind::Mesh; 3]);
        assert_eq!(cache.counters().deferred, 0);
    }

    #[test]
    fn first_miss_of_a_frame_always_runs() {
        let mut cache = PathCache::new();
        let (a, b) = (
            polygon(64, 50.0, 50.0, 40.0),
            polygon(64, 150.0, 50.0, 40.0),
        );
        assert_eq!(
            frame(&mut cache, Some(0), &[fill(&a), fill(&b)]),
            [Kind::Mesh, Kind::Deferred]
        );
        assert_eq!(cache.counters().units, total(units_of(&fill(&a))));
        // Path đầu đã trúng cache: path trượt đầu tiên là `b`.
        assert_eq!(
            frame(&mut cache, Some(0), &[fill(&a), fill(&b)]),
            [Kind::Mesh, Kind::Mesh]
        );
    }

    #[test]
    fn deferral_is_never_cached_as_an_error() {
        let mut cache = PathCache::new();
        let (a, b) = (square(0.0, 0.0, 5.0), polygon(64, 150.0, 50.0, 40.0));
        assert_eq!(
            frame(&mut cache, Some(0), &[fill(&a), fill(&b)]),
            [Kind::Mesh, Kind::Deferred]
        );
        assert_eq!(cache.entries(), 1);
        assert_eq!(cache.bytes(), cache.recount());
        // Khung không ngân sách: `b` được tessellate (trượt), không phải lỗi từ cache.
        assert_eq!(frame(&mut cache, None, &[fill(&b)]), [Kind::Mesh]);
        assert_eq!(cache.counters().misses, 1);
    }

    #[test]
    fn a_miss_is_deferred_only_for_the_work_left() {
        let (a, b) = (
            polygon(48, 50.0, 50.0, 40.0),
            polygon(64, 150.0, 50.0, 40.0),
        );
        let (ua, ub) = (units_of(&fill(&a)), units_of(&fill(&b)));
        assert!(b.pair_count_for_test(1.0).tests > 0, "B phải có phép so");
        let budget = total(ua) + total(ub);
        let mut cache = PathCache::new();
        assert_eq!(
            frame(&mut cache, Some(budget), &[fill(&a), fill(&b)]),
            [Kind::Mesh, Kind::Mesh]
        );
        assert_eq!(cache.counters().units, budget);
        let mut cache = PathCache::new();
        assert_eq!(
            frame(&mut cache, Some(budget - 1), &[fill(&a), fill(&b)]),
            [Kind::Mesh, Kind::Deferred]
        );
        assert_eq!(cache.counters().units, total(ua) + ub.check);
    }

    #[test]
    fn work_per_path_is_capped_at_u_path_in_every_mode() {
        let costly = polygon(99_998, 1000.0, 1000.0, 1000.0);
        assert!(total(units_of(&fill(&costly))) > U_PATH);
        for budget in [None, Some(0), Some(u64::MAX)] {
            let mut cache = PathCache::new();
            cache.begin_frame(budget);
            assert!(matches!(
                cache.draw(&fill(&costly), &mut Policy(|_| true)),
                Drawn::Failed(Error::Budget(_))
            ));
            cache.end_frame();
            assert!(cache.counters().units <= U_PATH);
        }
    }

    // ------------------------------------------------------------ hội tụ (3.5, I-P11)

    /// Chạy khung tới khi mọi path có kết quả (không hoãn), tối đa `limit` khung; trả số khung.
    fn frames_until_complete(
        cache: &mut PathCache,
        budget: Option<u64>,
        requests: &[PathRequest<'_>],
        limit: usize,
    ) -> Option<usize> {
        (1..=limit).find(|_| {
            frame(cache, budget, requests)
                .iter()
                .all(|k| *k != Kind::Deferred)
        })
    }

    #[test]
    fn an_oversized_mesh_does_not_starve_the_next_path() {
        let a = polygon(400, 300.0, 300.0, 250.0);
        let b = square(0.0, 0.0, 5.0);
        let requests = [fill(&a), fill(&b)];
        // Trần nhỏ hơn lưới A.
        let mut cache = PathCache::with_cap(PATH_ENTRY_BYTES);
        assert_eq!(
            frames_until_complete(&mut cache, Some(0), &requests, 10),
            Some(2)
        );
        assert!(
            cache.bytes() > PATH_ENTRY_BYTES,
            "A được ghim dù lớn hơn trần"
        );
        assert_eq!(frame(&mut cache, Some(0), &requests), [Kind::Mesh; 2]);
        assert_eq!(cache.counters().misses, 0);
    }

    #[test]
    fn a_working_set_above_the_cap_converges() {
        let paths: Vec<Path> = (0..3)
            .map(|i| polygon(300, 300.0 * i as f32, 0.0, 100.0))
            .collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let mut probe = PathCache::new();
        frame(&mut probe, None, &requests[..1]);
        // Mỗi lưới ≈ 5/8 trần.
        let cap = probe.bytes() * 8 / 5;
        let mut cache = PathCache::with_cap(cap);
        assert_eq!(
            frames_until_complete(&mut cache, Some(0), &requests, 10),
            Some(3)
        );
        assert!(cache.bytes() > cap);
        assert_eq!(frame(&mut cache, Some(0), &requests), [Kind::Mesh; 3]);
        assert_eq!(cache.counters().misses, 0);
    }

    #[test]
    fn a_zero_cap_cache_still_converges() {
        let paths: Vec<Path> = (0..3)
            .map(|i| polygon(16, 50.0 * i as f32, 0.0, 20.0))
            .collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let mut cache = PathCache::with_cap(0);
        assert_eq!(
            frames_until_complete(&mut cache, Some(0), &requests, 10),
            Some(3)
        );
        // Khung rỗng: thu hồi hết.
        frame(&mut cache, Some(0), &[]);
        assert_eq!(cache.bytes(), 0);
    }

    #[test]
    fn a_changing_list_does_not_starve_an_old_miss() {
        let mut cache = PathCache::new();
        let b = polygon(64, 500.0, 500.0, 40.0);
        let mut drawn_at = None;
        for f in 1..=10 {
            // Mỗi khung một path mới đứng trước B: nó luôn là path trượt đầu tiên.
            let fresh = polygon(64, f as f32 * 10.0, 0.0, 40.0);
            let kinds = frame(&mut cache, Some(0), &[fill(&fresh), fill(&b)]);
            assert_eq!(kinds[0], Kind::Mesh, "khung {f}");
            if kinds[1] == Kind::Mesh {
                drawn_at = Some(f);
                break;
            }
        }
        assert_eq!(drawn_at, Some(DEFER_MAX as usize + 1));
    }

    #[test]
    fn at_most_one_starved_path_runs_per_frame() {
        let mut cache = PathCache::new();
        let olds: Vec<Path> = (0..3)
            .map(|i| polygon(64, 500.0 + 100.0 * i as f32, 500.0, 40.0))
            .collect();
        let mut first_drawn = Vec::new();
        for f in 1..=12 {
            let fresh = polygon(64, f as f32 * 10.0, 0.0, 40.0);
            let mut requests = vec![fill(&fresh)];
            requests.extend(olds.iter().map(fill));
            let kinds = frame(&mut cache, Some(0), &requests);
            let drawn = kinds[1..].iter().filter(|k| **k == Kind::Mesh).count();
            assert!(drawn <= first_drawn.len() + 1, "khung {f}: {kinds:?}");
            first_drawn.resize(drawn, f);
        }
        // Path cũ nhất trước, mỗi khung một.
        assert_eq!(first_drawn, [5, 6, 7]);
    }

    #[test]
    fn a_scale_change_or_hidden_restarts_the_bound() {
        let paths: Vec<Path> = (0..4)
            .map(|i| polygon(32, 60.0 * i as f32, 0.0, 25.0))
            .collect();
        let at = |scale: f32| -> Vec<PathRequest<'_>> {
            paths
                .iter()
                .map(|p| PathRequest::new(p, FILL, scale))
                .collect()
        };
        let mut cache = PathCache::new();
        // Hai khung ở scale 1 (còn path hoãn), rồi đổi scale: đủ trong N = 4 khung tính từ lúc đổi.
        frame(&mut cache, Some(0), &at(1.0));
        frame(&mut cache, Some(0), &at(1.0));
        assert_eq!(
            frames_until_complete(&mut cache, Some(0), &at(2.0), 10),
            Some(4)
        );
        // Hai khung ở scale 1 lại (cache của scale 1 còn 2 lưới), rồi `Hidden` xoá cache: đủ trong 4 khung.
        frame(&mut cache, Some(0), &at(1.0));
        cache.set_pressure(MemoryPressure::Hidden);
        cache.set_pressure(MemoryPressure::Normal);
        assert_eq!(cache.entries(), 0);
        assert_eq!(
            frames_until_complete(&mut cache, Some(0), &at(1.0), 10),
            Some(4)
        );
    }

    #[test]
    fn deferred_paths_appear_within_the_bound() {
        let paths: Vec<Path> = (0..6)
            .map(|i| polygon(48, 60.0 * i as f32, 0.0, 25.0))
            .collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let one = total(units_of(&requests[0]));
        for budget in [0, one, 2 * one, 3 * one] {
            let mut cache = PathCache::new();
            let frames = frames_until_complete(&mut cache, Some(budget), &requests, 20);
            assert!(
                frames.is_some_and(|n| n <= 6),
                "ngân sách {budget}: {frames:?}"
            );
        }
    }

    #[test]
    fn offscreen_frames_have_no_frame_budget() {
        let paths: Vec<Path> = (0..40)
            .map(|i| polygon(400, 60.0 * i as f32, 0.0, 25.0))
            .collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let work: u64 = requests.iter().map(|r| total(units_of(r))).sum();
        assert!(
            work > FRAME_TESSELLATION_UNITS,
            "tiền đề: tổng công {work} phải vượt ngân sách khung"
        );
        // Cùng tập path, ngân sách khung của cửa sổ: có path bị hoãn.
        let mut cache = PathCache::new();
        let kinds = frame(&mut cache, Some(FRAME_TESSELLATION_UNITS), &requests);
        assert!(kinds.contains(&Kind::Deferred), "{kinds:?}");
        assert!(cache.counters().deferred > 0);
        assert!(cache.counters().units < work);
        // Không ngân sách (offscreen): mọi path có lưới trong một khung, tiêu đủ tổng công.
        let mut cache = PathCache::new();
        assert_eq!(
            frame(&mut cache, None, &requests),
            vec![Kind::Mesh; requests.len()]
        );
        assert_eq!(cache.counters().deferred, 0);
        assert_eq!(cache.counters().units, work);
    }

    /// Một khung qua `PathState` như bộ vẽ ở scale 1 trên đích 400 × 400: mở khung, vẽ mọi request (nhận chỗ hết), đóng
    /// khung, submit; trả `(số path hoãn, van có xin khung tiếp không)`.
    fn valve_frame(state: &mut PathState, requests: &[PathRequest<'_>]) -> (u64, bool) {
        state.begin_frame();
        for request in requests {
            state.cache.draw(request, &mut Policy(|_| true));
        }
        state.end_frame(1.0, (400, 400));
        state.submitted();
        (state.cache.counters().deferred, state.valve.wants())
    }

    /// Codex pathb3-r2 mục 1: list đổi ở khung tự xin (cùng scale, cùng cỡ đích) mở chuỗi mới, đếm theo số path hoãn ở
    /// khung đầu của list mới (3.5: mất một điều kiện hội tụ thì đếm lại với `N` mới), nên list mới được tự xin tới hội tụ.
    #[test]
    fn a_new_list_opens_a_new_redraw_chain() {
        // Công 0: đúng một path trượt chạy mỗi khung.
        let mut state = PathState::new(Some(0));
        let a: Vec<Path> = (0..2)
            .map(|i| polygon(16, 50.0 + 60.0 * i as f32, 50.0, 20.0))
            .collect();
        let b: Vec<Path> = (0..4)
            .map(|i| polygon(16, 50.0 + 60.0 * i as f32, 150.0, 20.0))
            .collect();
        let (a, b): (Vec<_>, Vec<_>) = (a.iter().map(fill).collect(), b.iter().map(fill).collect());
        assert_eq!(valve_frame(&mut state, &a), (1, true), "A hoãn 1 path");
        let frames: Vec<(u64, bool)> = (0..4).map(|_| valve_frame(&mut state, &b)).collect();
        assert_eq!(
            frames,
            [(3, true), (2, true), (1, true), (0, false)],
            "B (3 path hoãn ở khung đầu) phải được tự xin tới hội tụ"
        );
    }

    /// Mỗi khung là các `Path` mới (list đổi mọi khung, không hội tụ): van mở lại chuỗi tối đa [`MAX_CHAIN_RESTARTS`] lần
    /// mỗi đợt, rồi chuỗi cuối dừng theo số path hoãn ở khung đầu của nó. Với `d` = 2 path hoãn mỗi khung, đợt có đúng
    /// `1 + MAX_CHAIN_RESTARTS + d` khung, dù vẫn còn path hoãn (I-P11, không điều kiện).
    #[test]
    fn new_paths_every_frame_still_stop_the_valve() {
        let mut state = PathState::new(Some(0));
        let mut frames = 0;
        loop {
            let paths: Vec<Path> = (0..3)
                .map(|i| polygon(16, 50.0 + 60.0 * i as f32, 50.0, 20.0))
                .collect();
            let requests: Vec<_> = paths.iter().map(fill).collect();
            let (deferred, asked) = valve_frame(&mut state, &requests);
            assert_eq!(deferred, 2);
            frames += 1;
            if !asked {
                break;
            }
            assert!(frames < 100, "van không dừng");
        }
        assert_eq!(frames, 1 + MAX_CHAIN_RESTARTS as usize + 2);
    }

    /// Codex pathb3-r3 mục 1, ngoại lệ đã ghi ở 3.5 và I-P11: đợt đã dùng hết [`MAX_CHAIN_RESTARTS`] lần mở lại thì lần
    /// đổi list kế tiếp không mở chuỗi mới. Chuỗi đang chạy bắt đầu với 1 path hoãn và đã xin 1 khung, nên ở khung đầu của
    /// list mới van thôi xin dù list còn path hoãn. Giữ nguyên list: khung kế tiếp (do ứng dụng xin) mở đợt mới và van
    /// lại xin tới khi hết path hoãn.
    #[test]
    fn a_list_change_after_the_last_restart_waits_for_the_app() {
        let mut state = PathState::new(Some(0));
        let fresh = |n: usize| -> Vec<Path> {
            (0..n)
                .map(|i| polygon(16, 50.0 + 60.0 * i as f32, 50.0, 20.0))
                .collect()
        };
        // Khung đầu đợt rồi `MAX_CHAIN_RESTARTS` lần mở lại: mỗi khung 2 `Path` mới, hoãn 1, mỗi chuỗi xin 1 khung.
        for f in 0..=MAX_CHAIN_RESTARTS {
            let paths = fresh(2);
            let requests: Vec<_> = paths.iter().map(fill).collect();
            assert_eq!(valve_frame(&mut state, &requests), (1, true), "khung {f}");
        }
        // Lần đổi thứ `MAX_CHAIN_RESTARTS + 1`: list C (3 `Path` mới, hoãn 2) không mở chuỗi, chuỗi cuối đã xin đủ 1 khung.
        let c = fresh(3);
        let c: Vec<_> = c.iter().map(fill).collect();
        assert_eq!(
            valve_frame(&mut state, &c),
            (2, false),
            "hết lần mở lại: van thôi xin ở khung đầu của C"
        );
        // Khung do ứng dụng xin, cùng C: đợt mới, path hoãn tiếp tục được vẽ tới hội tụ.
        assert_eq!(valve_frame(&mut state, &c), (1, true));
        assert_eq!(valve_frame(&mut state, &c), (0, false));
    }

    /// Cùng tập khoá theo thứ tự khác là cùng list (dấu không phụ thuộc thứ tự): không mở chuỗi mới.
    #[test]
    fn reordering_the_same_paths_keeps_the_chain() {
        let paths: Vec<Path> = (0..3)
            .map(|i| polygon(16, 50.0 + 60.0 * i as f32, 50.0, 20.0))
            .collect();
        let forward: Vec<_> = paths.iter().map(fill).collect();
        let backward: Vec<_> = paths.iter().rev().map(fill).collect();
        let mut cache = PathCache::new();
        frame(&mut cache, None, &forward);
        let keys = cache.frame_keys();
        frame(&mut cache, None, &backward);
        assert_eq!(cache.frame_keys(), keys);
        frame(&mut cache, None, &forward[..2]);
        assert_ne!(cache.frame_keys(), keys, "bớt một path là list khác");
    }
}
