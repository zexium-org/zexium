struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

float cross2(float2 a, float2 b)
{
    return a.x * b.y - a.y * b.x;
}

// 四隅 a(左上) b(右上) c(右下) d(左下) の双一次写像の逆。範囲外は負の値。
float2 inverse_bilinear(float2 p, float2 a, float2 b, float2 c, float2 d)
{
    float2 e = b - a;
    float2 f = d - a;
    float2 g = a - b + c - d;
    float2 h = p - a;
    float k2 = cross2(g, f);
    float k1 = cross2(e, f) + cross2(h, g);
    float k0 = cross2(h, e);
    float roots[2] = { -1.0, -1.0 };
    if (abs(k2) < 1e-4 * max(abs(k1), 1.0))
    {
        roots[0] = -k0 / k1;
    }
    else
    {
        float discriminant = k1 * k1 - 4.0 * k0 * k2;
        if (discriminant < 0.0) return float2(-1.0);
        float root = sqrt(discriminant);
        roots[0] = (-k1 - root) / (2.0 * k2);
        roots[1] = (-k1 + root) / (2.0 * k2);
    }
    for (int i = 0; i < 2; i++)
    {
        float v = roots[i];
        float2 across = e + g * v;
        float s = abs(across.x) > abs(across.y) ? (h.x - f.x * v) / across.x : (h.y - f.y * v) / across.y;
        if (s >= -0.001 && s <= 1.001 && v >= -0.001 && v <= 1.001) return float2(s, v);
    }
    return float2(-1.0);
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float2 dims = tex_dims(input_tex);
    float2 low = u.frame.bounds.xy;
    float2 size = u.frame.bounds.zw;
    float2 local = inverse_bilinear(in.uv * dims,
                                    low + u.p[0].xy,
                                    low + float2(size.x, 0.0) + u.p[0].zw,
                                    low + size + u.p[1].zw,
                                    low + float2(0.0, size.y) + u.p[1].xy);
    if (local.x < -0.5) return float4(0.0);
    float2 at = (low + saturate(local) * size) / dims;
    return input_tex.SampleLevel(input_sampler, at, 0.0);
}
