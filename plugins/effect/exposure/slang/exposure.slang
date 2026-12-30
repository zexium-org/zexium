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
    float4 c = straight(input_tex.Sample(input_sampler, in.uv));
    return premultiplied(float4(c.rgb * exp2(u.p[0].x / 100.0), c.a));
}
