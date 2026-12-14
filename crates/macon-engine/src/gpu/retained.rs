//! Render target bền vững `R` của một bộ vẽ (ADR 0017 QĐ-9, QĐ-9.1, QĐ-9.2; ADR 0015 QĐ-9; WP E-D3a).
//!
//! Bước này chỉ có máy trạng thái thuần (`policy`) và test của nó; bộ vẽ chưa dùng.

// Nối vào bộ vẽ ở commit sau (texture `R`, sổ cái, đường F).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) mod policy;
#[cfg(test)]
mod tests;
