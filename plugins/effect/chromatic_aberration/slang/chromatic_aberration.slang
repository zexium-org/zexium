struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float strength = u.p[0].x;
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    float2 p = in.uv * dims - center;
    float s = strength / 100.0;
    float2 ru = (p / (1.0 + s) + center) / dims;
    float2 bu = (p / max(1.0 - s, 1e-4) + center) / dims;
    float4 r = input_tex.Sample(input_sampler, ru) * inside(ru);
    float4 g = input_tex.Sample(input_sampler, in.uv);
    float4 b = input_tex.Sample(input_sampler, bu) * inside(bu);
    return float4(r.r, g.g, b.b, saturate(r.a + g.a + b.a));
}
