//! Hệ điều hành chưa có khay: `Tray::new` trả `Unsupported` trước khi tới đây. Có mặt để phần còn lại vẫn biên dịch.

use super::TrayError;
use super::worker::{Backend, Changes, Desired, Refused, Sink};

pub(super) enum SystemBackend {}

impl SystemBackend {
    pub(super) fn create(_desired: &Desired, _sink: Sink) -> Result<Self, TrayError> {
        Err(TrayError::Unsupported)
    }
}

impl Backend for SystemBackend {
    fn block_on(future: impl Future<Output = ()>) {
        pollster::block_on(future);
    }

    fn apply(&mut self, _desired: &Desired, _changes: Changes) -> Result<(), Refused> {
        match *self {}
    }
}
