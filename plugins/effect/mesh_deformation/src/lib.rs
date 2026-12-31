zexium_effect_api::fragment_effect! {
    id: "mesh_deformation",
    name: "MeshDeformation",
    category: "Distortion",
    shader: "mesh_deformation",
    params: [
        ("top_left_x", "左上X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("top_left_y", "左上Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("top_right_x", "右上X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("top_right_y", "右上Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("bottom_left_x", "左下X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("bottom_left_y", "左下Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("bottom_right_x", "右下X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("bottom_right_y", "右下Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
