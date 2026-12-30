struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

// u.p[0]: value0..value3
[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float4 color = input_tex.Sample(input_sampler, in.uv);
    return color;
}
