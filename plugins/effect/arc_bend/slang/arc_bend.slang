struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float2 dims = tex_dims(input_tex);
    float2 size = u.frame.bounds.zw;
    float theta = radians(u.p[0].x);
    if (size.x <= 0.0 || size.y <= 0.0 || abs(theta) < 0.0001) return input_tex.Sample(input_sampler, in.uv);
    float alpha = radians(u.p[0].y);
    float s = sin(alpha);
    float c = cos(alpha);
    float2 center = u.frame.bounds.xy + size * 0.5;
    float2 p = in.uv * dims - center;
    float along = p.x * c + p.y * s;
    float across = p.y * c - p.x * s;
    float wrap = size.x * abs(c) + size.y * abs(s);
    float anchor = u.p[0].z / 100.0;
    float origin = (anchor - 0.5) * wrap;
    float radius = wrap / theta;
    float direction = radius >= 0.0 ? 1.0 : -1.0;
    float2 v = float2(radius - across, along - origin);
    float rho = length(v);
    float phi = atan2(v.y * direction, v.x * direction);
    bool full = abs(theta) >= 6.28218508;
    float low = min(-theta * anchor, theta * (1.0 - anchor));
    float high = max(-theta * anchor, theta * (1.0 - anchor));
    if (phi < low) phi += 6.28318531;
    else if (phi > high) phi -= 6.28318531;
    float source_along = phi / theta * wrap + origin;
    float source_across = radius - rho * direction;
    if (full) source_along = (frac(source_along / wrap + 0.5) - 0.5) * wrap;
    float2 source = float2(source_along * c - source_across * s, source_along * s + source_across * c);
    float2 uv = source / size + 0.5;
    float margin = full ? 0.0001 : 0.0;
    if (any(uv < -margin) || any(uv > 1.0 + margin)) return float4(0.0, 0.0, 0.0, 0.0);
    float2 cover = saturate(size * min(uv, 1.0 - uv));
    // 一周させた場合、巻き方向の端は繋がるため薄めない。
    if (full) cover = float2(max(abs(c), cover.x), max(abs(s), cover.y));
    float2 half_size = max(size * 0.5 - 0.5, float2(0.0, 0.0));
    float2 position = center + clamp(source, -half_size, half_size);
    return input_tex.Sample(input_sampler, position / dims) * min(cover.x, cover.y);
}
