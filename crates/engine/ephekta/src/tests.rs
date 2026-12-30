use crate::cube::parse;
use crate::effect::cubic;
use crate::{is_host_effect, is_scene_effect};

#[test]
fn curve_passes_through_its_points() {
    let points = [0.1, 0.5, 0.6, 0.9];
    let [a, b, c, d] = cubic(points);
    for (x, expected) in [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0].into_iter().zip(points) {
        let y = ((a * x + b) * x + c) * x + d;
        assert!((y - expected).abs() < 1e-5, "{x}: {y} != {expected}");
    }
    let identity = cubic([0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]);
    assert!(
        identity
            .iter()
            .zip([0.0, 0.0, 1.0, 0.0])
            .all(|(a, b)| (a - b).abs() < 1e-5)
    );
}

#[test]
fn cube_file_is_parsed_red_fastest() {
    let text =
        "TITLE \"t\"\nLUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n";
    let lut = parse(text).expect("parse");
    assert_eq!((lut.size, lut.data.len()), (2, 8));
    assert_eq!(lut.data.get(1), Some(&[1.0, 0.0, 0.0]));
    assert!(parse("LUT_3D_SIZE 2\n0 0 0\n").is_err());
}

#[test]
fn effect_ids_are_classified() {
    assert!(is_host_effect("bloom") && !is_host_effect("mosaic"));
    assert!(is_scene_effect("rt_light") && !is_scene_effect("rotate"));
}
