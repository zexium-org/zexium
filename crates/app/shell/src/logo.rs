//! `assets/zexium/icon-transparent.svg` の形。色は描く側が決める。

use std::sync::LazyLock;

use contixion::icons::{IconData, Layer};

const SVG: &str = include_str!("../../../../assets/zexium/icon-transparent.svg");

static LAYERS: LazyLock<[Layer; 1]> = LazyLock::new(|| {
    let d = SVG
        .split_once(" d=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map_or("", |(d, _)| d);
    [Layer {
        d,
        opacity: 1.0,
        // 元の図の `translate(-180,-180)`。
        matrix: [1.0, 0.0, 0.0, 1.0, -180.0, -180.0],
    }]
});

static LOGO: LazyLock<IconData> = LazyLock::new(|| IconData {
    view_box: [360.0, 360.0],
    layers: LAYERS.as_slice(),
});

pub fn logo() -> &'static IconData {
    &LOGO
}

#[cfg(test)]
mod tests {
    use super::{SVG, logo};

    #[test]
    fn the_asset_matches_the_assumed_frame() {
        assert!(SVG.contains("viewBox=\"0 0 360 360\""));
        assert!(SVG.contains("translate(-180,-180)"));
        assert!(logo().layers.iter().all(|layer| layer.d.starts_with('M')));
    }
}
