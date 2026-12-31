zexium_effect_api::fragment_effect! {
    id: "slang_code",
    name: "SlangCode",
    category: "Filtering",
    shader: "slang_code",
    params: [
        ("value0", "値0", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("value1", "値1", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("value2", "値2", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("value3", "値3", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("shader_source", "コード", Text, 0.0, 0.0, 0.0, 0.0, r#"struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

// u.p[0]: value0..value3
[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float4 color = input_tex.Sample(input_sampler, in.uv);
    return color;
}
"#),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
