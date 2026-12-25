//! Kéo thả tệp: winit phát từng tệp một, ở đây gom thành một `PlatformEvent` cho mỗi lần rê vào hoặc thả. Không chạm cửa sổ.
//!
//! winit phát trọn danh sách trong một lần xử lý thông điệp của hệ thống, nên danh sách coi là đủ khi tới một sự kiện khác của cửa sổ
//! hoặc khi vòng lặp sắp ngủ (`Runner::about_to_wait`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use winit::event::WindowEvent;

use crate::runtime::event::PlatformEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Hover,
    Drop,
}

/// Lần kéo tệp đang diễn ra trên cửa sổ.
#[derive(Debug, Default)]
pub(super) struct FileDrop {
    /// Danh sách đang gom, chưa báo ứng dụng.
    pending: Option<(Stage, Vec<PathBuf>)>,
    /// Các tệp mà ứng dụng đang thấy rê trên cửa sổ.
    hovered: Option<Vec<PathBuf>>,
}

impl FileDrop {
    /// Ghi nhận một sự kiện của cửa sổ. Trả các sự kiện phải phát TRƯỚC khi xử lý nó.
    pub(super) fn window_event(&mut self, event: &WindowEvent) -> Vec<PlatformEvent> {
        match event {
            WindowEvent::HoveredFile(path) => self.add(Stage::Hover, path),
            WindowEvent::DroppedFile(path) => self.add(Stage::Drop, path),
            WindowEvent::HoveredFileCancelled => {
                let mut events = Vec::from_iter(self.flush());
                // X11 và macOS báo huỷ cả khi thứ rê qua không phải tệp.
                if self.hovered.take().is_some() {
                    events.push(PlatformEvent::FilesHoverCancelled);
                }
                events
            }
            _ => Vec::from_iter(self.flush()),
        }
    }

    fn add(&mut self, stage: Stage, path: &Path) -> Vec<PlatformEvent> {
        let mut before = Vec::new();
        if self.pending.as_ref().is_some_and(|(s, _)| *s != stage) {
            before.extend(self.flush());
        }
        let (_, paths) = self.pending.get_or_insert_with(|| (stage, Vec::new()));
        paths.push(path.to_path_buf());
        before
    }

    /// Danh sách đang gom đã đủ: sự kiện của nó, nếu có gì mới để báo.
    pub(super) fn flush(&mut self) -> Option<PlatformEvent> {
        let (stage, mut paths) = self.pending.take()?;
        // X11: con trỏ nhúc nhích trước khi ứng dụng nguồn kịp trả danh sách thì winit hỏi lại và phát danh sách thêm lần nữa.
        let mut seen = HashSet::new();
        paths.retain(|path| seen.insert(path.clone()));
        match stage {
            Stage::Hover if self.hovered.as_ref() == Some(&paths) => None,
            Stage::Hover => {
                self.hovered = Some(paths.clone());
                Some(PlatformEvent::files_hovered(paths))
            }
            Stage::Drop => {
                self.hovered = None;
                Some(PlatformEvent::files_dropped(paths))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hover(path: &str) -> WindowEvent {
        WindowEvent::HoveredFile(path.into())
    }

    fn drop_file(path: &str) -> WindowEvent {
        WindowEvent::DroppedFile(path.into())
    }

    fn hovered(paths: &[&str]) -> PlatformEvent {
        PlatformEvent::files_hovered(paths.iter().map(PathBuf::from).collect())
    }

    fn dropped(paths: &[&str]) -> PlatformEvent {
        PlatformEvent::files_dropped(paths.iter().map(PathBuf::from).collect())
    }

    /// Một lượt của vòng lặp: các sự kiện liền nhau, rồi `about_to_wait`.
    fn turn(files: &mut FileDrop, events: &[WindowEvent]) -> Vec<PlatformEvent> {
        let mut out: Vec<_> = events.iter().flat_map(|e| files.window_event(e)).collect();
        out.extend(files.flush());
        out
    }

    #[test]
    fn files_of_one_drag_arrive_as_one_event_per_stage() {
        let mut files = FileDrop::default();
        assert_eq!(
            turn(&mut files, &[hover("b"), hover("a"), hover("c")]),
            [hovered(&["b", "a", "c"])]
        );
        assert_eq!(turn(&mut files, &[]), []);
        assert_eq!(
            turn(
                &mut files,
                &[drop_file("b"), drop_file("a"), drop_file("c")]
            ),
            [dropped(&["b", "a", "c"])]
        );
        assert_eq!(turn(&mut files, &[]), []);
    }

    #[test]
    fn stages_in_one_turn_stay_in_order() {
        let mut files = FileDrop::default();
        assert_eq!(
            turn(
                &mut files,
                &[hover("a"), hover("b"), drop_file("a"), drop_file("b")]
            ),
            [hovered(&["a", "b"]), dropped(&["a", "b"])]
        );
        assert_eq!(
            turn(&mut files, &[hover("a"), WindowEvent::HoveredFileCancelled]),
            [hovered(&["a"]), PlatformEvent::FilesHoverCancelled]
        );
    }

    /// Vd. trên Windows `RedrawRequested` có thể tới trước `about_to_wait`: danh sách phải ra trước nó.
    #[test]
    fn another_window_event_releases_the_files_first() {
        let mut files = FileDrop::default();
        assert_eq!(files.window_event(&drop_file("a")), []);
        assert_eq!(
            files.window_event(&WindowEvent::RedrawRequested),
            [dropped(&["a"])]
        );
        assert_eq!(files.flush(), None);
    }

    #[test]
    fn cancel_is_told_only_after_a_hover() {
        let mut files = FileDrop::default();
        let cancel = WindowEvent::HoveredFileCancelled;
        assert_eq!(files.window_event(&cancel), []);
        turn(&mut files, &[hover("a")]);
        assert_eq!(
            files.window_event(&cancel),
            [PlatformEvent::FilesHoverCancelled]
        );
        assert_eq!(files.window_event(&cancel), []);
        // Thả đã kết thúc lần kéo.
        turn(&mut files, &[hover("a"), drop_file("a")]);
        assert_eq!(files.window_event(&cancel), []);
    }

    #[test]
    fn a_list_repeated_by_x11_is_told_once() {
        let mut files = FileDrop::default();
        let twice = [hover("a"), hover("b"), hover("a"), hover("b")];
        assert_eq!(turn(&mut files, &twice), [hovered(&["a", "b"])]);
        assert_eq!(turn(&mut files, &twice[..2]), []);
        // Lần kéo sau với cùng tệp vẫn được báo.
        turn(&mut files, &[WindowEvent::HoveredFileCancelled]);
        assert_eq!(turn(&mut files, &twice[..2]), [hovered(&["a", "b"])]);
    }
}
