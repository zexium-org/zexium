struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float2 dims = tex_dims(input_tex);
    float2 size = u.frame.bounds.zw;
    float core = u.p[0].x;
    float outer = (size.x + size.y + core * 3.14159265) / 3.14159265;
    if (outer <= 0.0 || size.y <= 0.0) return float4(0.0, 0.0, 0.0, 0.0);
    float diameter = 2.0 * outer;
    float2 q = (in.uv * dims - (u.frame.bounds.xy + size * 0.5)) / diameter;
    float y = 2.0 * length(q) * (core / size.y + 1.0) - core / size.y;
    if (y < 0.0 || y > 1.0) return float4(0.0, 0.0, 0.0, 0.0);
    float x = frac(atan2(q.x, q.y) / 6.28318531 + 0.5 + y * u.p[0].y / 360.0);
    float2 position = u.frame.bounds.xy + clamp(float2(x, y) * size, float2(0.5, 0.5), max(size - 0.5, float2(0.5, 0.5)));
    float coverage = saturate((core > 0.0 ? y : 1.0 - y) * diameter);
    return input_tex.Sample(input_sampler, position / dims) * coverage;
}
