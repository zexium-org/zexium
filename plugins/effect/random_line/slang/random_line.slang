struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

float line_hash(float line_number, float seed)
{
    float2 p = frac(float2(line_number, seed) * 0.1031);
    float d = dot(float3(p.x, p.y, p.x), float3(p.y, p.x, p.x) + 33.33);
    float2 q = p + d;
    return frac(q.x * (q.x + q.y));
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float progress = u.p[0].x;
    float direction = u.p[0].y;
    float lines = u.p[0].z;
    float randomness = u.p[0].w;
    float progress_value = progress / 100.0;
    float threshold_scale = 1.0;
    float2 dims = tex_dims(input_tex);
    float4 source = input_tex.Sample(input_sampler, in.uv);
    if (progress_value <= 0.0) return source;
    if (progress_value >= 1.0) return float4(0.0, 0.0, 0.0, 0.0);
    bool vertical = direction > 0.5;
    float2 position = in.uv * dims - u.frame.bounds.xy;
    float size = vertical ? u.frame.bounds.z : u.frame.bounds.w;
    float count = max(1.0, round(lines));
    float index = clamp(floor((vertical ? position.x : position.y) / max(size, 1e-9) * count), 0.0, count - 1.0);
    float noise = line_hash(index + 1.0, u.frame.time.w / 65536.0 + 1.0) - 0.5;
    float threshold = frac(randomness / 100.0 * noise + (index + 0.5) / count) * threshold_scale;
    return progress_value >= threshold ? float4(0.0, 0.0, 0.0, 0.0) : source;
}
