struct Uniforms { float4 p[2]; };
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
    float4 c = straight(input_tex.Sample(input_sampler, in.uv));
    float4 intercept = float4(u.p[0].x, u.p[0].z, u.p[1].x, u.p[1].z) / 100.0;
    float4 slope = float4(u.p[0].y, u.p[0].w, u.p[1].y, u.p[1].w) / 100.0;
    return premultiplied(saturate(c * slope + intercept));
}
