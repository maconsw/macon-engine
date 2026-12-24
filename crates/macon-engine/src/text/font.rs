//! Nạp font, họ generic, cấu hình font và ngân sách byte font.

use std::collections::HashSet;
use std::sync::atomic::AtomicU64;

use cosmic_text::fontdb;
use cosmic_text::{Fallback, Family, FontSystem, PlatformFallback, SwashCache};

use super::fallback::{AppFallback, intern};
use super::{FontStyle, FontWeight, LOCALE, TextSystem};
use crate::error::Error;

/// Ngân sách mặc định (byte) cho font app nạp bằng `load_font`: 256 MiB.
pub const DEFAULT_MAX_FONT_BYTES: u64 = 256 * 1024 * 1024;

/// Số font tối đa nạp vào một [`TextSystem`]; vượt thì `load_font` trả `Error::Budget`.
pub const MAX_FONTS: usize = 1024;

/// Định danh một font đã nạp vào một [`TextSystem`] (`Copy`, nhỏ). Mang theo hệ thống đã cấp nó:
/// id của hệ thống khác bị coi là "không có font" (xem [`FontMode`]), không bao giờ dùng nhầm sang
/// font cùng chỉ số của hệ thống này.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontId {
    pub(super) owner: u64,
    pub(super) index: u32,
}

/// Mã hệ thống chữ kế tiếp (không bao giờ tái sử dụng trong một tiến trình).
pub(super) static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);

/// Họ font: họ generic hoặc một font cụ thể đã nạp bằng [`TextSystem::load_font`] hoặc đã tìm theo
/// tên bằng [`TextSystem::system_font`].
///
/// Chỉ font có [`FontId`] mới chọn được theo tên (font dự phòng có thể trộn glyph biểu tượng vào
/// chữ thường, vd. Wingdings, nên không nhận tên tuỳ ý trong `TextStyle`): muốn dùng font hệ thống cụ
/// thể thì xin id bằng `system_font`, hoặc nạp font từ bộ nhớ bằng `load_font`.
///
/// `Font(id)` chọn font theo danh tính face của `id` khi face đó phân biệt được với các face cùng họ
/// bằng weight, kiểu hoặc độ giãn. GIỚI HẠN: cosmic-text chọn face theo họ và các thuộc tính đó,
/// không theo id; hai face trùng cả họ lẫn ba thuộc tính thì engine không phân biệt được, và chữ
/// được dàn bằng face nào trong hai do cơ sở font quyết định. [`TextSystem::validate`] và bộ đếm
/// glyph dự phòng theo đúng face được dùng để dàn, nên không đếm nhầm glyph vẽ bằng face kia là dự
/// phòng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontFamily {
    /// Sans-serif (mặc định; hệ thống hoặc font đã gán bằng [`TextSystem::set_generic`]).
    #[default]
    SansSerif,
    /// Chữ có chân.
    Serif,
    /// Chữ đơn cách.
    Monospace,
    /// Một font đã nạp hoặc đã xin id (xem giới hạn chọn face ở [`FontFamily`]).
    Font(FontId),
}

/// Cách xử lý khi font yêu cầu không có hoặc thiếu glyph (dùng bởi [`TextSystem::validate`]).
///
/// Hợp đồng ([`TextSystem::validate`]; `measure`/vẽ không có kênh lỗi nên luôn theo cột `Fallback`):
///
/// | Tình huống | `Fallback` | `Strict` |
/// |---|---|---|
/// | Mọi glyph có trong font yêu cầu | `Ok`, `missing = 0`, `fallback = 0` | `Ok`, như bên trái |
/// | Glyph chỉ có ở font dự phòng (app, rồi font nạp khác, rồi hệ thống) | `Ok`, `fallback += 1` | `Err(Font)` |
/// | Glyph không có ở font nào | `Ok`, `missing += 1`, vẽ `.notdef` của font yêu cầu | `Err(Font)` |
/// | `FontId` lạ (của hệ thống khác) | `Ok`: dùng họ sans-serif | `Err(Font)` |
/// | Họ generic chưa gán và không có font hệ thống | `Ok`, báo cáo như glyph dự phòng/thiếu | `Err(Font)` |
/// | Hệ thống không có font nào (`deterministic()` chưa nạp) | `Err(Font)` | `Err(Font)` |
/// | Cỡ chữ không hợp lệ | `Ok(GlyphReport::default())` | `Ok(GlyphReport::default())` |
///
/// `measure`/vẽ trên hệ thống không có font trả kích thước 0 / không vẽ gì, không panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontMode {
    /// Dùng chuỗi dự phòng (font yêu cầu, rồi danh sách của app, rồi hệ thống nếu có) và ĐẾM mọi
    /// glyph không đến từ font yêu cầu hoặc bị thiếu. Glyph thiếu hẳn vẽ bằng `.notdef` của font
    /// yêu cầu (ô vuông/placeholder của font), không thay bằng U+FFFD.
    #[default]
    Fallback,
    /// Không chấp nhận dự phòng: glyph thiếu hoặc lấy từ font khác là lỗi ở nơi có kênh lỗi.
    Strict,
}

/// Cấu hình font. Thứ tự ưu tiên: font yêu cầu, rồi `fallback` theo thứ tự, rồi font hệ thống (chỉ
/// khi hệ thống tạo bằng [`TextSystem::new`]), rồi placeholder (`.notdef`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct FontConfig {
    /// Font dự phòng của ứng dụng, theo thứ tự ưu tiên.
    pub fallback: Vec<FontId>,
    /// Chế độ khi thiếu font/glyph.
    pub mode: FontMode,
}

impl FontConfig {
    /// Đặt danh sách dự phòng.
    #[must_use]
    pub fn with_fallback(mut self, fallback: Vec<FontId>) -> Self {
        self.fallback = fallback;
        self
    }

    /// Đặt chế độ.
    #[must_use]
    pub fn with_mode(mut self, mode: FontMode) -> Self {
        self.mode = mode;
        self
    }
}

/// Họ generic mặc định trên Windows (QĐ-5, ADR 0016): mỗi generic lấy họ đầu tiên có thật.
pub(super) const WINDOWS_DEFAULT_GENERICS: &[(FontFamily, &[&str])] = &[
    (FontFamily::SansSerif, &["Segoe UI"]),
    (FontFamily::Serif, &["Times New Roman"]),
    (FontFamily::Monospace, &["Cascadia Mono", "Consolas"]),
];

/// Họ generic mặc định trên Android (issue #410): mỗi generic lấy họ đầu tiên có thật. Hãng máy đổi
/// được bộ font, nên thiếu hết ứng viên thì [`fallback_face`] chọn.
pub(super) const ANDROID_DEFAULT_GENERICS: &[(FontFamily, &[&str])] = &[
    (
        FontFamily::SansSerif,
        &["Roboto", "Roboto Flex", "Noto Sans", "Droid Sans"],
    ),
    (FontFamily::Serif, &["Noto Serif", "Droid Serif"]),
    (
        FontFamily::Monospace,
        &["Droid Sans Mono", "Roboto Mono", "Noto Sans Mono"],
    ),
];

/// Họ generic mặc định trên iOS: mỗi generic lấy họ đầu tiên có thật. Không nêu San Francisco: tên
/// họ của phông này ẩn (bắt đầu bằng dấu chấm), Apple không cho gọi theo tên. CHƯA CHẠY trên máy
/// iOS: tên họ lấy theo hiểu biết về bộ phông iOS, chưa đọc từ máy thật.
pub(super) const IOS_DEFAULT_GENERICS: &[(FontFamily, &[&str])] = &[
    (
        FontFamily::SansSerif,
        &["Helvetica Neue", "Helvetica", "Arial"],
    ),
    (FontFamily::Serif, &["Times New Roman", "Georgia"]),
    (FontFamily::Monospace, &["Menlo", "Courier New", "Courier"]),
];

/// Face hợp lý nhất cho `generic` khi không có họ ứng viên nào: `Monospace` chỉ nhận face đơn cách,
/// `Serif` chỉ nhận họ có "Serif" trong tên, `SansSerif` ưu tiên họ có "Sans" trong tên; rồi tới kiểu
/// thường, độ giãn thường, weight gần 400 và tên họ (kết quả không theo thứ tự đọc thư mục). Bỏ qua họ ẩn (tên bắt đầu
/// bằng dấu chấm, kiểu của Apple: San Francisco, LastResort).
/// `covers(face, chữ)` cho biết face có đủ glyph không; chỉ được gọi tới face đầu tiên đạt.
pub(super) fn fallback_face<'a>(
    faces: impl Iterator<Item = &'a fontdb::FaceInfo>,
    generic: FontFamily,
    covers: impl Fn(&fontdb::FaceInfo, &str) -> bool,
) -> Option<&'a fontdb::FaceInfo> {
    let mono = generic == FontFamily::Monospace;
    let named = |face: &fontdb::FaceInfo, part: &str| {
        let name = face.families.first();
        name.is_some_and(|(name, _)| name.contains(part))
    };
    let mut faces: Vec<_> = faces
        .filter(|face| face.monospaced == mono)
        .filter(|face| !face.families.iter().any(|(name, _)| name.starts_with('.')))
        .filter(|face| generic != FontFamily::Serif || named(face, "Serif"))
        .collect();
    faces.sort_by_cached_key(|face| {
        (
            generic == FontFamily::SansSerif && !named(face, "Sans"),
            face.style != fontdb::Style::Normal,
            face.stretch != fontdb::Stretch::Normal,
            face.weight.0.abs_diff(400),
            face.families.first().map(|(name, _)| name.clone()),
        )
    });
    // Font đơn cách thiếu dấu tiếng Việt vẫn hơn font không đơn cách: glyph thiếu lấy từ dự phòng.
    let text = if mono { "Aa0" } else { "Aa0ế" };
    faces.into_iter().find(|face| covers(face, text))
}

/// Thuộc tính truyền cho cosmic-text để nó chọn đúng một face có thật của một họ.
#[derive(Debug, Clone, Copy)]
pub(super) struct FaceAttrs {
    pub(super) weight: fontdb::Weight,
    pub(super) style: fontdb::Style,
    pub(super) stretch: fontdb::Stretch,
    /// Face được chọn; `None` nếu họ không có face nào.
    pub(super) face: Option<fontdb::ID>,
}

impl FaceAttrs {
    /// Thuộc tính của chính `info` (thường, thẳng nếu không có), với `face` là face được chọn.
    pub(super) fn of(info: Option<&fontdb::FaceInfo>, face: Option<fontdb::ID>) -> Self {
        let default = fontdb::Query::default();
        Self {
            weight: info.map_or(default.weight, |f| f.weight),
            style: info.map_or(default.style, |f| f.style),
            stretch: info.map_or(default.stretch, |f| f.stretch),
            face,
        }
    }
}

pub(super) struct LoadedFont {
    pub(super) id: fontdb::ID,
    /// Tên họ dùng để dàn chữ và đặt họ generic (tên đầu tiên được ghi nhận).
    pub(super) family: String,
    /// Các tên họ khác của cùng face mà `system_font` đã tra thành công; `font_by_name` cũng khớp.
    pub(super) aliases: Vec<String>,
}

/// Face `id` có glyph cho mọi ký tự của `text`.
fn has_glyphs(db: &fontdb::Database, id: fontdb::ID, text: &str) -> bool {
    db.with_face_data(id, |data, index| {
        swash::FontRef::from_index(data, index as usize).is_some_and(|font| {
            let charmap = font.charmap();
            text.chars().all(|c| charmap.map(c) != 0)
        })
    })
    .unwrap_or(false)
}

/// Ước lượng tổng byte font của `db`: kích thước tệp (mỗi đường dẫn một lần) hoặc dữ liệu nhị phân.
pub(super) fn system_font_bytes(db: &fontdb::Database) -> u64 {
    let mut paths = HashSet::new();
    let mut total = 0u64;
    for face in db.faces() {
        match &face.source {
            fontdb::Source::Binary(data) => total += data.as_ref().as_ref().len() as u64,
            fontdb::Source::File(path) => {
                if paths.insert(path.clone()) {
                    total += std::fs::metadata(path).map_or(0, |m| m.len());
                }
            }
            fontdb::Source::SharedFile(path, data) => {
                if paths.insert(path.clone()) {
                    total += data.as_ref().as_ref().len() as u64;
                }
            }
        }
    }
    total
}

impl TextSystem {
    /// Nạp một font từ bộ nhớ (TTF/OTF/TTC); với TTC chỉ face đầu tiên được cấp [`FontId`].
    ///
    /// Font đầu tiên của hệ thống KHÔNG có font hệ thống ([`TextSystem::deterministic`],
    /// [`TextSystem::with_font_data`]) thành sans/serif/mono mặc định; gán lại bằng
    /// [`TextSystem::set_generic`]. Với hệ thống có font hệ thống ([`TextSystem::new`]) việc nạp font
    /// KHÔNG đổi họ generic nào: muốn dùng font vừa nạp làm sans/serif/mono thì gọi `set_generic`.
    /// (Trước đây font nạp đầu tiên luôn chiếm cả ba họ generic; xem "Thay đổi hành vi" trong
    /// `docs/RELEASE_NOTES.md`.) Lỗi `Error::Font` nếu dữ liệu không chứa face dùng được (font rác
    /// bị từ chối, hệ thống không đổi).
    pub fn load_font(&mut self, font_data: Vec<u8>) -> Result<FontId, Error> {
        if self.loaded.len() >= MAX_FONTS {
            return Err(Error::Budget(format!("more than {MAX_FONTS} loaded fonts")));
        }
        let size = font_data.len() as u64;
        if self.font_bytes.saturating_add(size) > self.max_font_bytes {
            return Err(Error::Budget(format!(
                "loading {size} bytes of font data would exceed the font budget \
                 ({} of {} bytes used)",
                self.font_bytes, self.max_font_bytes
            )));
        }
        let before: HashSet<fontdb::ID> = self.fonts.db().faces().map(|f| f.id).collect();
        self.fonts.db_mut().load_font_data(font_data);
        // Mọi face vừa thêm (kể cả các face sau của TTC) là của app, không phải của hệ điều hành:
        // `system_font` phải bỏ qua chúng dù trùng tên họ.
        let added: Vec<&fontdb::FaceInfo> = self
            .fonts
            .db()
            .faces()
            .filter(|face| !before.contains(&face.id))
            .collect();
        let new = added.first().and_then(|face| {
            face.families
                .first()
                .map(|(name, _)| (face.id, name.clone()))
        });
        let added_ids: Vec<fontdb::ID> = added.iter().map(|face| face.id).collect();
        let Some((id, family)) = new else {
            return Err(Error::Font("font data contains no usable face".into()));
        };
        self.app_faces.extend(added_ids);
        self.font_bytes += size;
        let font_id = self.mint(self.loaded.len());
        self.loaded.push(LoadedFont {
            id,
            family,
            aliases: Vec::new(),
        });
        if !self.has_system_fonts && self.loaded.len() == 1 {
            for generic in [
                FontFamily::SansSerif,
                FontFamily::Serif,
                FontFamily::Monospace,
            ] {
                self.assign_generic(generic, font_id);
            }
        }
        // Bộ font đổi: bố cục cũ có thể sai (face mới có thể được chọn làm dự phòng hay thắng tên).
        self.bump_generation();
        Ok(font_id)
    }

    /// Tìm trong font hệ điều hành face có tên họ `family_name` (so khớp chính xác, phân biệt hoa
    /// thường, vd. `"Consolas"`) và cấp [`FontId`] cho nó, để dùng với [`FontFamily::Font`] hoặc
    /// [`TextSystem::set_generic`]. Chọn face thường (weight 400, kiểu thường) của họ đó.
    ///
    /// Chỉ xét font của hệ điều hành: font app nạp bằng [`TextSystem::load_font`] bị bỏ qua dù trùng
    /// tên họ (họ chỉ có ở font app thì kết quả là `None`).
    ///
    /// Font do hệ điều hành sở hữu nên không tính vào ngân sách byte font (xem
    /// [`TextSystem::set_font_byte_budget`]); vẫn tính vào [`MAX_FONTS`]. Gọi lại với cùng tên trả
    /// cùng `FontId`. Hàm này KHÔNG bao giờ đổi họ generic: muốn dùng làm `Monospace` thì gọi thêm
    /// `set_generic(FontFamily::Monospace, id)`.
    ///
    /// `None` nếu không có font nào mang tên đó, đã đủ `MAX_FONTS` mà face chưa có id, hoặc hệ thống
    /// không có font hệ thống (tạo bằng [`TextSystem::deterministic`]/[`TextSystem::with_font_data`]).
    /// Khi đã đủ `MAX_FONTS`, vẫn tra lại được face đã có id, kể cả qua một tên họ khác của face đó.
    pub fn system_font(&mut self, family_name: &str) -> Option<FontId> {
        if !self.has_system_fonts {
            return None;
        }
        let face = self.system_face(family_name)?;
        if let Some(index) = self.loaded.iter().position(|f| f.id == face) {
            // Một face có thể mang nhiều tên họ: nhớ cả tên vừa tra để `font_by_name` khớp.
            let font = &mut self.loaded[index];
            if font.family != family_name && !font.aliases.iter().any(|a| a == family_name) {
                font.aliases.push(family_name.to_owned());
            }
            return Some(self.mint(index));
        }
        if self.loaded.len() >= MAX_FONTS {
            return None;
        }
        self.loaded.push(LoadedFont {
            id: face,
            family: family_name.to_owned(),
            aliases: Vec::new(),
        });
        Some(self.mint(self.loaded.len() - 1))
    }

    /// Face HỆ ĐIỀU HÀNH thường nhất (weight 400, kiểu và độ giãn thường; gần nhất nếu họ không có
    /// face đó) của họ `family_name`. Không dùng `fontdb::Database::query`: nó lọc theo tên họ trên
    /// mọi face, kể cả font app nạp bằng `load_font` cùng tên, nên có thể trả nhầm font của app.
    fn system_face(&self, family_name: &str) -> Option<fontdb::ID> {
        self.fonts
            .db()
            .faces()
            .filter(|face| !self.app_faces.contains(&face.id))
            .filter(|face| face.families.iter().any(|(name, _)| name == family_name))
            .min_by_key(|face| {
                (
                    face.style != fontdb::Style::Normal,
                    face.stretch != fontdb::Stretch::Normal,
                    face.weight.0.abs_diff(400),
                )
            })
            .map(|face| face.id)
    }

    /// Đặt họ generic mặc định theo bảng `defaults` (generic, danh sách họ ứng viên theo thứ tự ưu
    /// tiên): mỗi generic lấy họ hệ điều hành đầu tiên có trong cơ sở font, không có ứng viên nào thì
    /// để nguyên mặc định của cosmic-text. Chỉ dùng ở [`TextSystem::new`] (QĐ-5 của ADR 0016).
    pub(super) fn apply_default_generics(&mut self, defaults: &[(FontFamily, &[&str])]) {
        for (generic, candidates) in defaults {
            if let Some(id) = candidates.iter().find_map(|name| self.system_font(name)) {
                self.assign_generic(*generic, id);
            }
        }
    }

    /// Đặt họ generic trên Android và iOS theo bảng `defaults` ([`ANDROID_DEFAULT_GENERICS`],
    /// [`IOS_DEFAULT_GENERICS`]); thiếu hết ứng viên thì theo [`fallback_face`], rồi tới font đã
    /// chọn cho `SansSerif`. Không tìm được gì thì để nguyên mặc định của cosmic-text, không lỗi.
    pub(super) fn apply_generics_with_fallback(&mut self, defaults: &[(FontFamily, &[&str])]) {
        self.apply_default_generics(defaults);
        let generics = [
            FontFamily::SansSerif,
            FontFamily::Serif,
            FontFamily::Monospace,
        ];
        for (slot, generic) in generics.into_iter().enumerate() {
            if self.generics[slot].is_some() {
                continue;
            }
            let db = self.fonts.db();
            let name = fallback_face(db.faces(), generic, |face, text| {
                has_glyphs(db, face.id, text)
            })
            .and_then(|face| face.families.first())
            .map(|(name, _)| name.clone());
            let font = name.and_then(|name| self.system_font(&name));
            if let Some(font) = font.or(self.generics[0]) {
                self.assign_generic(generic, font);
            }
        }
    }

    /// `Some(true)` nếu face của `id` tự khai báo là đơn cách (bảng `post` của font); `Some(false)`
    /// nếu không; `None` nếu `id` lạ (của hệ thống khác). Font hỏng có thể khai báo sai: đây là
    /// thông tin do font cung cấp, không phải kiểm tra bề rộng glyph.
    pub fn is_monospace(&self, id: FontId) -> Option<bool> {
        let face = self.font(id)?.id;
        self.fonts.db().face(face).map(|info| info.monospaced)
    }

    /// `FontId` của font đã nạp (hoặc đã xin bằng [`TextSystem::system_font`]) có tên họ `name` (so
    /// khớp chính xác; với font hệ thống, mọi tên họ đã tra thành công bằng `system_font` đều khớp).
    /// Không tự tìm trong font hệ thống chưa được xin id: dùng `system_font`.
    ///
    /// Trùng tên giữa hai nguồn thì font ỨNG DỤNG nạp bằng [`TextSystem::load_font`] thắng, bất kể
    /// nạp trước hay sau khi xin font hệ thống; `system_font(name)` vẫn trả id hệ thống riêng. Cùng
    /// nguồn thì font có id đến trước thắng.
    pub fn font_by_name(&self, name: &str) -> Option<FontId> {
        let find = |from_app: bool| {
            self.loaded.iter().position(|f| {
                (f.family == name || f.aliases.iter().any(|a| a == name))
                    && self.app_faces.contains(&f.id) == from_app
            })
        };
        find(true).or_else(|| find(false)).map(|i| self.mint(i))
    }

    /// `FontId` của font thứ `index` của hệ thống này (`index < MAX_FONTS` nên vừa `u32`).
    pub(super) fn mint(&self, index: usize) -> FontId {
        FontId {
            owner: self.owner,
            index: index as u32,
        }
    }

    /// Font đã nạp ứng với `id`; `None` nếu id do hệ thống khác cấp hoặc không còn.
    pub(super) fn font(&self, id: FontId) -> Option<&LoadedFont> {
        if id.owner != self.owner {
            return None;
        }
        self.loaded.get(id.index as usize)
    }

    /// Gán họ generic (`SansSerif`, `Serif`, `Monospace`) cho một font đã nạp. Lỗi nếu `family` không
    /// phải generic hoặc `font` lạ.
    ///
    /// Chữ được dàn bằng đúng face của `font` khi face đó phân biệt được với các face cùng họ bằng
    /// weight, kiểu hoặc độ giãn (vd. font app cùng họ với font hệ thống nhưng đậm hơn). Hai face
    /// trùng cả họ lẫn ba thuộc tính đó thì engine không phân biệt được (cosmic-text chọn face theo
    /// họ và thuộc tính, không theo id): lấy face nào trong hai do cơ sở font quyết định. Giới hạn này
    /// cũng áp dụng cho [`FontFamily::Font`].
    pub fn set_generic(&mut self, family: FontFamily, font: FontId) -> Result<(), Error> {
        if self.font(font).is_none() {
            return Err(Error::Font("unknown font id".into()));
        }
        if matches!(family, FontFamily::Font(_)) {
            return Err(Error::Font("only generic families can be assigned".into()));
        }
        self.assign_generic(family, font);
        Ok(())
    }

    pub(super) fn assign_generic(&mut self, family: FontFamily, font: FontId) {
        let Some(name) = self.font(font).map(|f| f.family.clone()) else {
            return;
        };
        let slot = match family {
            FontFamily::SansSerif => {
                self.fonts.db_mut().set_sans_serif_family(name);
                0
            }
            FontFamily::Serif => {
                self.fonts.db_mut().set_serif_family(name);
                1
            }
            FontFamily::Monospace => {
                self.fonts.db_mut().set_monospace_family(name);
                2
            }
            FontFamily::Font(_) => return,
        };
        self.generics[slot] = Some(font);
        self.bump_generation();
    }

    /// Đặt cấu hình font (danh sách dự phòng + chế độ). Lỗi nếu có `FontId` lạ (cấu hình cũ giữ
    /// nguyên). Dựng lại bộ dàn chữ nội bộ nên cache dàn chữ/glyph bị xoá.
    pub fn set_font_config(&mut self, config: FontConfig) -> Result<(), Error> {
        let mut common = Vec::new();
        for id in &config.fallback {
            let font = self
                .font(*id)
                .ok_or_else(|| Error::Font("unknown font id in fallback list".into()))?;
            common.push(intern(&font.family)?);
        }
        // Danh sách của hệ điều hành đứng sau danh sách của app.
        common.extend_from_slice(PlatformFallback.common_fallback());
        let placeholder = FontSystem::new_with_locale_and_db_and_fallback(
            LOCALE.into(),
            fontdb::Database::new(),
            AppFallback {
                common: Vec::new(),
                platform: PlatformFallback,
            },
        );
        let (locale, db) = std::mem::replace(&mut self.fonts, placeholder).into_locale_and_db();
        self.fonts = FontSystem::new_with_locale_and_db_and_fallback(
            locale,
            db,
            AppFallback {
                common,
                platform: PlatformFallback,
            },
        );
        self.swash = SwashCache::new();
        self.config = config;
        self.bump_generation();
        Ok(())
    }

    /// Cấu hình font hiện tại.
    pub fn font_config(&self) -> &FontConfig {
        &self.config
    }

    /// Đặt ngân sách byte cho font nạp bằng `load_font` (mặc định [`DEFAULT_MAX_FONT_BYTES`]).
    /// `Error::Budget` nếu font đã nạp vượt mức mới (ngân sách giữ nguyên).
    pub fn set_font_byte_budget(&mut self, max_bytes: u64) -> Result<(), Error> {
        if self.font_bytes > max_bytes {
            return Err(Error::Budget(format!(
                "{} bytes of fonts already loaded exceed the new budget of {max_bytes}",
                self.font_bytes
            )));
        }
        self.max_font_bytes = max_bytes;
        Ok(())
    }

    /// Ngân sách byte font hiện tại.
    pub fn font_byte_budget(&self) -> u64 {
        self.max_font_bytes
    }

    /// Face mà `family` ghim: font cụ thể, hoặc font đã gán cho họ generic bằng `set_generic`
    /// (`None` nếu generic chưa gán). Dùng để dàn chữ và báo cáo theo đúng face đó, không chỉ theo
    /// tên họ.
    pub(super) fn pinned_face(&self, family: FontFamily) -> Option<&fontdb::FaceInfo> {
        let id = match family {
            FontFamily::Font(id) => Some(id),
            FontFamily::SansSerif => self.generics[0],
            FontFamily::Serif => self.generics[1],
            FontFamily::Monospace => self.generics[2],
        }?;
        self.fonts.db().face(self.font(id)?.id)
    }

    /// Họ của cosmic-text ứng với `family`. Id lạ: sans-serif (chế độ `Strict` báo lỗi ở `validate`).
    pub(super) fn family_of(&self, family: FontFamily) -> Family<'_> {
        match family {
            FontFamily::SansSerif => Family::SansSerif,
            FontFamily::Serif => Family::Serif,
            FontFamily::Monospace => Family::Monospace,
            FontFamily::Font(id) => self
                .font(id)
                .map_or(Family::SansSerif, |f| Family::Name(&f.family)),
        }
    }

    /// Thuộc tính để dàn chữ của `family` theo độ đậm và kiểu nghiêng đã xin. Cả hai mặc định thì là
    /// thuộc tính của face đã gán/đã xin (không có thì thường, thẳng), không tìm face gần nhất.
    pub(super) fn requested_face(
        &self,
        family: FontFamily,
        weight: FontWeight,
        style: FontStyle,
    ) -> FaceAttrs {
        // Ghim đúng face đã gán/đã xin: cosmic-text chọn face theo họ và weight/kiểu/độ giãn nên
        // truyền thuộc tính của chính face đó để hai face cùng họ không bị lẫn.
        let own = FaceAttrs::of(self.pinned_face(family), self.primary_font(family));
        self.nearest_face(self.family_of(family), own, weight, style)
    }

    /// Face của họ `family` gần nhất với độ đậm và kiểu nghiêng đã xin; giá trị mặc định lấy theo `own`.
    ///
    /// Phải tự tìm face có thật: khi không face nào có đúng độ đậm được truyền vào, cosmic-text bỏ qua
    /// cả họ và lấy một họ khác có độ đậm đó.
    pub(super) fn nearest_face(
        &self,
        family: Family<'_>,
        own: FaceAttrs,
        weight: FontWeight,
        style: FontStyle,
    ) -> FaceAttrs {
        if weight == FontWeight::NORMAL && style == FontStyle::Normal {
            return own;
        }
        let mut wanted = own;
        if weight != FontWeight::NORMAL {
            wanted.weight = fontdb::Weight(weight.value());
        }
        match style {
            FontStyle::Normal => {}
            FontStyle::Italic => wanted.style = fontdb::Style::Italic,
            FontStyle::Oblique => wanted.style = fontdb::Style::Oblique,
        }
        let query = fontdb::Query {
            families: &[family],
            weight: wanted.weight,
            stretch: wanted.stretch,
            style: wanted.style,
        };
        let db = self.fonts.db();
        if let Some(face) = db.query(&query).and_then(|id| db.face(id)) {
            wanted.face = Some(face.id);
            if face.weight != wanted.weight {
                wanted.weight = self
                    .on_weight_axis(face.id, wanted.weight)
                    .unwrap_or(face.weight);
            }
        }
        wanted
    }

    /// `weight` kẹp vào trục `wght` của face `id`; `None` nếu face không có trục đó.
    fn on_weight_axis(&self, id: fontdb::ID, weight: fontdb::Weight) -> Option<fontdb::Weight> {
        self.fonts
            .db()
            .with_face_data(id, |data, index| {
                let axis = swash::FontRef::from_index(data, index as usize)?
                    .variations()
                    .find_by_tag(swash::tag_from_bytes(b"wght"))?;
                let value = f32::from(weight.0).max(axis.min_value());
                Some(fontdb::Weight(value.min(axis.max_value()) as u16))
            })
            .flatten()
    }

    /// Face font mà `family` yêu cầu ở độ đậm và kiểu nghiêng mặc định; `None` nếu không có (id lạ,
    /// hoặc generic chưa gán và không có font hệ thống phù hợp).
    ///
    /// Với `FontFamily::Font(id)` đây là face mà `shape_spans` thực sự chọn (cùng truy vấn: họ của
    /// font cộng weight/kiểu/độ giãn của face), không phải `id` một cách máy móc: cosmic-text không
    /// chọn face theo id, nên với hai face trùng cả họ lẫn ba thuộc tính đó thì báo cáo phải theo
    /// face được dùng để dàn, nếu không glyph vẽ bằng face kia bị đếm nhầm là dự phòng.
    pub(super) fn primary_font(&self, family: FontFamily) -> Option<fontdb::ID> {
        let query = |f: Family<'_>| {
            // Cùng truy vấn với lúc dàn chữ (xem `shape_spans`): họ cộng thuộc tính của face đã
            // gán/đã xin, nên hai face cùng họ khác weight/kiểu/độ giãn được phân biệt.
            let mut query = fontdb::Query {
                families: &[f],
                ..fontdb::Query::default()
            };
            if let Some(face) = self.pinned_face(family) {
                query.weight = face.weight;
                query.style = face.style;
                query.stretch = face.stretch;
            }
            self.fonts.db().query(&query)
        };
        match family {
            FontFamily::Font(id) => {
                let font = self.font(id)?;
                query(Family::Name(&font.family)).or(Some(font.id))
            }
            generic => query(self.family_of(generic)),
        }
    }
}
