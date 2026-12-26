//! Luật thuần của khay: chữ, cú bấm, mã mục menu, điểm ảnh. Không gọi hệ điều hành, nên test được ở mọi máy.

#[cfg(any(windows, test))]
use unicode_segmentation::UnicodeSegmentation;

/// `text` không có ký tự NUL: Windows dừng đọc ở đó, D-Bus từ chối cả chuỗi.
pub(super) fn without_nul(text: String) -> String {
    if text.contains('\0') {
        text.replace('\0', "")
    } else {
        text
    }
}

/// Nhãn menu để hệ thống hiện đúng chữ thuần. `mnemonic` là ký hiệu phím tắt (`&` trên Windows, `_` trên Linux): nhân đôi. Ký tự
/// điều khiển thành dấu cách: Windows coi phần sau dấu tab là phím tắt.
#[cfg(any(windows, target_os = "linux", test))]
pub(super) fn menu_label(label: &str, mnemonic: char) -> String {
    let mut shown = String::with_capacity(label.len());
    for c in label.chars() {
        shown.push(if c.is_control() { ' ' } else { c });
        if c == mnemonic {
            shown.push(c);
        }
    }
    shown
}

/// Phần đầu của `text` vừa ô tooltip của Windows: 127 đơn vị UTF-16 (ô 128 kể cả ký tự kết thúc), không cắt giữa một grapheme.
#[cfg(any(windows, test))]
pub(super) fn windows_tooltip(text: &str) -> &str {
    const MAX_UNITS: usize = 127;
    let mut units = 0;
    let fits = |grapheme: &&str| {
        units += grapheme.encode_utf16().count();
        units <= MAX_UNITS
    };
    let end = text.graphemes(true).take_while(fits).map(str::len).sum();
    &text[..end]
}

/// Sự kiện chuột trên icon mà engine quan tâm.
#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Press {
    LeftUp,
    LeftDouble,
    RightUp,
}

/// Việc phải làm sau một [`Press`].
#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Click {
    Activate,
    ShowMenu,
}

/// Đổi chuỗi sự kiện chuột thành cú bấm. Windows gửi nhấp đúp là: nhả, nhấp đúp, nhả; cả chuỗi chỉ là một lần mở.
#[cfg(any(windows, test))]
#[derive(Debug, Default)]
pub(super) struct Clicks {
    skip_left_up: bool,
}

#[cfg(any(windows, test))]
impl Clicks {
    pub(super) fn on(&mut self, press: Press) -> Option<Click> {
        match press {
            Press::LeftUp if std::mem::take(&mut self.skip_left_up) => None,
            Press::LeftUp => Some(Click::Activate),
            Press::LeftDouble => {
                self.skip_left_up = true;
                None
            }
            Press::RightUp => Some(Click::ShowMenu),
        }
    }
}

#[cfg(any(windows, test))]
const TRAY_ID_PREFIX: &str = "macon-tray:";

/// Mã `muda` của mục `item` thuộc khay `tray`. Hàm nhận sự kiện của `muda` là toàn cục và chỉ cho biết mã này.
#[cfg(any(windows, test))]
pub(super) fn menu_id(tray: &str, item: &str) -> String {
    format!("{tray}/{item}")
}

/// Ngược của [`menu_id`]: (khay, mục). `None` nếu mã không phải của engine.
#[cfg(any(windows, test))]
pub(super) fn split_menu_id(id: &str) -> Option<(&str, &str)> {
    id.starts_with(TRAY_ID_PREFIX)
        .then(|| id.split_once('/'))
        .flatten()
}

/// Mã của khay thứ `number` trong tiến trình.
#[cfg(any(windows, test))]
pub(super) fn tray_id(number: u64) -> String {
    format!("{TRAY_ID_PREFIX}{number}")
}

/// Điểm ảnh RGBA thành ARGB theo thứ tự byte của mạng, như giao thức StatusNotifierItem đòi.
#[cfg(any(target_os = "linux", test))]
pub(super) fn argb(rgba: &[u8]) -> Vec<u8> {
    let (pixels, _) = rgba.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|[r, g, b, a]| [*a, *r, *g, *b])
        .collect()
}

/// Nội dung `/proc/<pid>/cgroup` cho biết tiến trình chạy trong Snap.
#[cfg(any(target_os = "linux", test))]
pub(super) fn cgroup_is_snap(cgroup: &str) -> bool {
    // Mỗi dòng: `số:bộ điều khiển:đường dẫn`.
    cgroup.lines().any(|line| {
        let mut parts = line.splitn(3, ':');
        let numbered = parts.next().is_some_and(|n| n.parse::<u32>().is_ok());
        let known = matches!(parts.next(), Some("" | "freezer" | "name=systemd"));
        let unit = parts.next().and_then(|path| path.rsplit('/').next());
        numbered && known && unit.is_some_and(|unit| unit.starts_with("snap."))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nul_is_removed() {
        assert_eq!(without_nul("a\0b\0".into()), "ab");
        assert_eq!(without_nul("dòng 1\ndòng 2".into()), "dòng 1\ndòng 2");
    }

    #[test]
    fn a_label_is_shown_as_plain_text() {
        for (label, windows, linux) in [
            ("Lưu & thoát", "Lưu && thoát", "Lưu & thoát"),
            ("a_b", "a_b", "a__b"),
            ("&&", "&&&&", "&&"),
            ("Mở\tCtrl+O", "Mở Ctrl+O", "Mở Ctrl+O"),
            ("a\0b\nc", "a b c", "a b c"),
        ] {
            assert_eq!(menu_label(label, '&'), windows, "{label:?}");
            assert_eq!(menu_label(label, '_'), linux, "{label:?}");
        }
    }

    #[test]
    fn a_tooltip_is_cut_at_127_utf16_units() {
        let fits = "a".repeat(127);
        assert_eq!(windows_tooltip(&fits), fits);
        assert_eq!(windows_tooltip(&"a".repeat(128)), fits);
        assert_eq!(windows_tooltip(""), "");
    }

    #[test]
    fn a_tooltip_is_not_cut_inside_a_character() {
        let head = "a".repeat(126);
        for tail in [
            "\u{1F600}",                                   // cặp thay thế
            "e\u{0302}\u{0301}",                           // "ế" tổ hợp
            "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}", // emoji ghép
        ] {
            assert_eq!(windows_tooltip(&format!("{head}{tail}")), head, "{tail:?}");
        }
        // Vừa khít thì giữ: 125 + 2 đơn vị.
        let whole = format!("{}\u{1F600}", "a".repeat(125));
        assert_eq!(windows_tooltip(&whole), whole);
    }

    fn clicks(presses: &[Press]) -> Vec<Click> {
        let mut clicks = Clicks::default();
        presses.iter().filter_map(|p| clicks.on(*p)).collect()
    }

    #[test]
    fn left_opens_and_right_shows_the_menu() {
        assert_eq!(clicks(&[Press::LeftUp]), [Click::Activate]);
        assert_eq!(clicks(&[Press::RightUp]), [Click::ShowMenu]);
        assert_eq!(
            clicks(&[Press::LeftUp, Press::LeftUp]),
            [Click::Activate, Click::Activate]
        );
    }

    #[test]
    fn a_double_click_opens_once() {
        use Press::{LeftDouble, LeftUp};
        assert_eq!(clicks(&[LeftUp, LeftDouble, LeftUp]), [Click::Activate]);
        // Cú bấm sau đó lại tính.
        assert_eq!(
            clicks(&[LeftUp, LeftDouble, LeftUp, LeftUp]),
            [Click::Activate, Click::Activate]
        );
    }

    #[test]
    fn a_menu_id_names_its_tray_and_item() {
        let (one, eleven) = (tray_id(1), tray_id(11));
        for item in ["open", "a/b", "macon-tray:2/x", "Mở"] {
            assert_eq!(split_menu_id(&menu_id(&one, item)), Some((&*one, item)));
            assert_eq!(
                split_menu_id(&menu_id(&eleven, item)),
                Some((&*eleven, item))
            );
        }
        for foreign in ["", "1001", "open", "x/open", "macon-tray:1"] {
            assert_eq!(split_menu_id(foreign), None, "{foreign:?}");
        }
    }

    #[test]
    fn pixels_are_reordered_to_argb() {
        assert_eq!(argb(&[1, 2, 3, 4, 5, 6, 7, 8]), [4, 1, 2, 3, 8, 5, 6, 7]);
    }

    #[test]
    fn a_snap_is_recognised_by_its_cgroup() {
        for snap in [
            "0::/user.slice/user-1000.slice/user@1000.service/app.slice/snap.viewer.viewer-1.scope\n",
            "12:cpu:/\n1:name=systemd:/user.slice/snap.viewer.viewer.scope\n",
            "3:freezer:/snap.viewer\n",
        ] {
            assert!(cgroup_is_snap(snap), "{snap}");
        }
        for other in [
            "",
            "0::/user.slice/app.slice/app-org.example.App-1.scope\n",
            "0::/snap.viewer/app.scope\n",
            "x::/snap.viewer\n",
            "5:memory:/snap.viewer\n",
        ] {
            assert!(!cgroup_is_snap(other), "{other}");
        }
    }
}
