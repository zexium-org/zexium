struct Uniforms { float4 p[8]; EffectFrame frame; };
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

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float is_color = u.p[6].w;
    float is_alpha = u.p[7].x;
    float unique_seed = u.p[7].y;
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    float2 p = in.uv * dims - center;
    float4 c = input_tex.Sample(input_sampler, in.uv);
    int seed = unique_seed > 0.5 ? int(u.frame.time.w) : 0;
    float3 tint = float3(1.0);
    float alpha = 1.0;
    if (is_color > 0.5) tint = float3(sample_field(u, p, seed + 100), sample_field(u, p, seed + 200), sample_field(u, p, seed + 300));
    else if (is_alpha < 0.5) tint = float3(sample_field(u, p, seed));
    if (is_alpha > 0.5) alpha = sample_field(u, p, seed);
    return float4(c.rgb * tint, c.a) * alpha;
}
