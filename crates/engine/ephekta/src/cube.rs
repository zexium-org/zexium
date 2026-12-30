//! `.cube` 形式の 3D LUT。

use std::path::Path;

use crate::Compositor;

pub(crate) struct Lut {
    pub(crate) size: u32,
    /// 赤が最も速く変わる順。
    pub(crate) data: Vec<[f32; 3]>,
}

pub(crate) fn parse(text: &str) -> Result<Lut, String> {
    let mut size = 0u32;
    let mut data = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(value) = line.strip_prefix("LUT_3D_SIZE") {
            size = value
                .trim()
                .parse()
                .map_err(|e| format!("LUT_3D_SIZE: {e}"))?;
            continue;
        }
        if line.is_empty() || line.starts_with(|c: char| c.is_ascii_alphabetic() || c == '#') {
            continue;
        }
        let mut numbers = line.split_whitespace().map(str::parse::<f32>);
        match (numbers.next(), numbers.next(), numbers.next()) {
            (Some(Ok(r)), Some(Ok(g)), Some(Ok(b))) => data.push([r, g, b]),
            _ => return Err(format!("不正な行: {line}")),
        }
    }
    if !(2..=256).contains(&size) || data.len() != (size as usize).pow(3) {
        return Err(format!(
            "3D LUT の寸法と要素数が一致しません: {size}, {}",
            data.len()
        ));
    }
    Ok(Lut { size, data })
}

impl Compositor {
    pub(crate) fn lut(&mut self, path: &Path) -> Result<&Lut, String> {
        if !self.luts.contains_key(path) {
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            self.luts.insert(path.to_owned(), parse(&text)?);
        }
        self.luts
            .get(path)
            .ok_or_else(|| format!("{}: LUT がありません", path.display()))
    }
}
