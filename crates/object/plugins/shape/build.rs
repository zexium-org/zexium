fn main() {
    zexium_object_shader_build::compile_object_shader(
        "shape",
        &[
            "../../../effect/api/slang/shape_distance.slang",
            "../../../effect/api/slang/fractal_noise.slang",
            "slang/shape.slang",
        ],
    );
}
