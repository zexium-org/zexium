struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float x = u.p[0].x;
    float y = u.p[0].y;
    float2 dims = tex_dims(input_tex);
    float2 size = floor(u.frame.bounds.zw);
    if (size.x <= 0.0 || size.y <= 0.0) return float4(0.0, 0.0, 0.0, 0.0);
    float2 count = floor(float2(x, y));
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    float2 local = in.uv * dims - (center - size * count * 0.5);
    if (any(local < 0.0) || any(local >= size * count)) return float4(0.0, 0.0, 0.0, 0.0);
    float2 position = u.frame.bounds.xy + fmod(local, size);
    return input_tex.Sample(input_sampler, position / dims);
}
