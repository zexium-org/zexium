fn main() {
    zexium_object_shader_build::compile_object_shader(
        "shape",
        &[
            "../../../crates/api/effect/slang/shape_distance.slang",
            "../../../crates/api/effect/slang/fractal_noise.slang",
            "slang/shape.slang",
        ],
    );
}
