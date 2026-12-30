struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float count = u.p[0].x;
    float radius = u.p[0].y;
    float rate = u.p[0].z;
    float synced_angle = u.p[0].w;
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    float2 p = in.uv * dims - center;
    int total = int(clamp(count, 1.0, 512.0));
    float4 result = float4(0.0);
    for (int i = 0; i < total; i++)
    {
        float a = 6.2831853 * rate / 100.0 * (float(i) - float(total - 1) * 0.5) / float(total);
        float c = cos(a);
        float s = sin(a);
        // 配置は (0, -半径) を角度 a で回した位置。同期しない場合は複製の向きを保つ。
        float2 q = p - float2(s, -c) * radius;
        if (synced_angle > 0.5) q = float2(q.x * c + q.y * s, q.y * c - q.x * s);
        float2 from = (q + center) / dims;
        if (inside(from) > 0.0) result = over(input_tex.SampleLevel(input_sampler, from, 0.0), result);
    }
    return result;
}
