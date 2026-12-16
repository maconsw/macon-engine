//! Pool target của bộ vẽ (ADR 0015 QĐ-7, WP-RT1 3.2). RT1-a chỉ có sổ thuần CPU (`book`); `TargetPool` (texture,
//! view, bind group, thay `ViewportPool`) đến ở RT1-b.

pub(super) mod book;
#[cfg(test)]
mod tests;
