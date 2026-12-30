struct Uniforms { float4 p[2]; EffectFrame frame; };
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
    float direction = u.p[0].x;
    float lines = u.p[0].y;
    float randomness = u.p[0].z;
    float is_in = u.p[0].w;
    float is_out = u.p[1].x;
    float seconds = u.p[1].y;
    float easing_type = u.p[1].z;
    float easing_mode = u.p[1].w;
    float amount = ease(int(easing_type), int(easing_mode), in_out_rate(u.frame, is_in > 0.5, is_out > 0.5, seconds));
    float progress_value = 1.0 - amount;
    // 退場の最終フレームで全ての線が消えるよう、閾値を縮める。
    float threshold_scale = 1.0;
    float fps = max(u.frame.time.z, 1.0);
    bool first_half = is_in > 0.5 && u.frame.time.x * 2.0 < u.frame.time.y;
    if (is_out > 0.5 && seconds > 0.0 && !first_half)
    {
        float last = max(0.0, u.frame.time.y - 1.0) / fps;
        float in_rate = is_in > 0.5 ? saturate(last / seconds) : 1.0;
        float out_rate = saturate((u.frame.time.y / fps - last) / seconds);
        float remaining = saturate(1.0 - ease(int(easing_type), int(easing_mode), min(in_rate, out_rate)));
        if (remaining > 0.0) threshold_scale = remaining;
    }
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
