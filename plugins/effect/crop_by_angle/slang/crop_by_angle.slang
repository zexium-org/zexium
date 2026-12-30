struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

float erf_approx(float x)
{
    float a = abs(x);
    float t = 1.0 + a * (0.278393 + a * (0.230389 + a * (0.000972 + a * 0.078108)));
    float t2 = t * t;
    return sign(x) * (1.0 - 1.0 / (t2 * t2));
}

// 境界からの符号付き距離に対する、標準偏差 sigma でぼかした段差の値。
float step_coverage(float signed_distance, float sigma)
{
    if (sigma <= 0.0) return saturate(signed_distance + 0.5);
    return 0.5 + 0.5 * erf_approx(signed_distance / (sigma * 1.41421356));
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float x = u.p[0].x;
    float y = u.p[0].y;
    float angle = u.p[0].z;
    float blur = u.p[0].w;
    float width = u.p[1].x;
    float2 dims = tex_dims(input_tex);
    float2 p = in.uv * dims - (u.frame.bounds.xy + u.frame.bounds.zw * 0.5) - float2(x, y);
    float d = p.y * cos(radians(angle)) - p.x * sin(radians(angle));
    float half_width = abs(width) * 0.5;
    float mask;
    if (width == 0.0) mask = step_coverage(-d, blur);
    else
    {
        mask = step_coverage(half_width - d, blur) - step_coverage(-half_width - d, blur);
        if (width < 0.0) mask = 1.0 - mask;
    }
    return input_tex.Sample(input_sampler, in.uv) * saturate(mask);
}
