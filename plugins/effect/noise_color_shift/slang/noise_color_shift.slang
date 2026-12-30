struct Uniforms { float4 p[9]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

// 定数配置を組み立て、ノイズの値を返す。
float sample_field(Uniforms u, float2 position, int seed)
{
    float frame = u.frame.time.x;
    float scale = u.p[1].x / 100.0;
    int kind = int(u.p[0].x);
    float4 cb[6] = {
        float4(fmod(u.p[2].x + u.p[3].x * frame, 123456.789), fmod(u.p[2].y + u.p[3].y * frame, 154321.0987),
               fmod(u.p[2].z + u.p[3].z * frame, 160213.8549), u.p[0].z / 100.0),
        float4(100.0 / max(0.001, u.p[1].y * scale), 100.0 / max(0.001, u.p[1].z * scale),
               100.0 / max(0.001, u.p[1].w * scale), u.p[0].y / 100.0),
        float4(asfloat(int(u.p[3].w)), asfloat(seed % 1234), asfloat(int(u.p[0].w)), -radians(u.p[2].w)),
        float4(u.p[4].z, max(0.01, u.p[4].w / 100.0), asfloat(int(u.p[5].x)), asfloat(int(u.p[5].y))),
        float4(asfloat(int(kind == 5 ? u.p[5].w : u.p[5].z)), u.p[4].x, u.p[4].y, 0.0),
        float4(u.p[6].x, u.p[6].y, u.p[6].z / 100.0, 0.0),
    };
    return field_noise(kind, position, cb).x;
}

// DisplacementMap: マップの値 value（0..1）で、中心からの画素位置 p の参照元を返す。
float2 displaced(Uniforms u, float2 p, float value)
{
    float d = 2.0 * (value - 0.5);
    int mode = int(u.p[6].w);
    if (mode == 0) return p + d * float2(u.p[7].x, u.p[7].y);
    float2 pivot = float2(u.p[8].y, u.p[8].z);
    float2 q = p - pivot;
    if (mode == 1)
    {
        float2 zoom = float2(u.p[7].z, u.p[7].w) / 100.0;
        float2 amount = select(zoom >= 1.0, zoom - 1.0, 1.0 - 1.0 / max(zoom, float2(1e-4)));
        float2 k = amount * d;
        return pivot + q * select(k >= 0.0, 1.0 / (k + 1.0), 1.0 - k);
    }
    float a = -radians(u.p[8].x) * d;
    return pivot + float2(q.x * cos(a) - q.y * sin(a), q.y * cos(a) + q.x * sin(a));
}

float4 sample_inside(Uniforms u, Interpolated<float4> image, Filter filtering, float2 p, float2 center, float2 dims)
{
    float2 pixel = p + center;
    bool within = all(pixel >= u.frame.bounds.xy) && all(pixel <= u.frame.bounds.xy + u.frame.bounds.zw);
    float2 at = pixel / dims;
    return image.Sample(filtering, at) * (within ? inside(at) : 0.0);
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float x = u.p[7].x;
    if (u.step_info.x < 0.0) return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    float2 p = in.uv * dims - center;
    if (u.step_info.x < 0.5) return float4(sample_field(u, p, 0), sample_field(u, p, 100), sample_field(u, p, 200), 1.0);
    float3 n = map_tex.Sample(input_sampler, in.uv).rgb;
    float4 r = sample_inside(u, input_tex, input_sampler, displaced(u, p, n.r), center, dims);
    float4 g = sample_inside(u, input_tex, input_sampler, displaced(u, p, n.g), center, dims);
    float4 b = sample_inside(u, input_tex, input_sampler, displaced(u, p, n.b), center, dims);
    return float4(r.r, g.g, b.b, max(r.a, max(g.a, b.a)));
}
