struct Uniforms { float4 p[2]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float x = u.p[0].x;
    float y = u.p[0].y;
    float opacity = u.p[0].z;
    float blur = u.p[0].w;
    float color_r = u.p[1].x;
    float color_g = u.p[1].y;
    float color_b = u.p[1].z;
    float color_a = u.p[1].w;
    if (u.step_info.x < 0.0)
        return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);
    float2 at = in.uv - float2(x, y) / tex_dims(input_tex);
    // 反転アルファのぼかしは、アルファのぼかしの反転に等しい。
    float cover = 1.0 - input_tex.Sample(input_sampler, at).a * inside(at);
    float4 original = map_tex.Sample(map_sampler, in.uv);
    float alpha = cover * color_a * opacity / 100.0 * original.a;
    return over(float4(float3(color_r, color_g, color_b) * alpha, alpha), original);
}
