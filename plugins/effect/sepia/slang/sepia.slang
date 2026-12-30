struct Uniforms { float4 p[1]; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;
// 乗算済みアルファを解除する。
float4 straight(float4 c)
{
    return c.a > 0.0 ? float4(c.rgb / c.a, c.a) : float4(0.0, 0.0, 0.0, 0.0);
}

float4 premultiplied(float4 c)
{
    float a = saturate(c.a);
    return float4(saturate(c.rgb) * a, a);
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float4 src = input_tex.Sample(input_sampler, in.uv);
    float4 c = straight(src);
    float3 toned = float3(
        dot(c.rgb, float3(0.393, 0.769, 0.189)),
        dot(c.rgb, float3(0.349, 0.686, 0.168)),
        dot(c.rgb, float3(0.272, 0.534, 0.131)));
    float3 rgb = lerp(c.rgb, toned, u.p[0].y / 100.0);
    return lerp(src, premultiplied(float4(rgb, c.a)), u.p[0].x / 100.0);
}
