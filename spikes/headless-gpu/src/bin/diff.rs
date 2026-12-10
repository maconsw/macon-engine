//! So hai tệp pixel RGBA thô: in số pixel khác nhau và chênh lệch kênh lớn nhất.
fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [a, b] = args.as_slice() else {
        return Err("dùng: diff <a.rgba> <b.rgba>".into());
    };
    let a = std::fs::read(a).map_err(|e| format!("{a}: {e}"))?;
    let b = std::fs::read(b).map_err(|e| format!("{b}: {e}"))?;
    if a.len() != b.len() {
        return Err(format!("khác kích thước: {} vs {}", a.len(), b.len()));
    }
    let differing = a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x != y).count();
    let max_delta = a
        .iter()
        .zip(&b)
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0);
    println!(
        "pixel khác: {differing}/{} | chênh kênh lớn nhất: {max_delta}/255",
        a.len() / 4
    );
    Ok(())
}
