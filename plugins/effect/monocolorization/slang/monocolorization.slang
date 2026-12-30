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

static const float3 LUMA = float3(0.299, 0.587, 0.114);

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float4 src = input_tex.Sample(input_sampler, in.uv);
    // u.p[0] = (強さ, R, G, B)、u.p[1] = (A, 輝度保持)。
    float alpha = u.p[1].x;
    float4 tint = float4(u.p[0].yzw * alpha, alpha);
    float4 mono = tint * src.a;
    float shift = dot(src.rgb, LUMA) - dot(mono.rgb, LUMA);
    float4 kept = mono + float4(shift, shift, shift, 0.0);
    float4 result = u.p[1].y > 0.5 ? kept : mono;
    return lerp(src, result, u.p[0].x / 100.0);
}
