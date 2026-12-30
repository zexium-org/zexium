struct Uniforms { float4 p[3]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float x = u.p[0].x;
    float y = u.p[0].y;
    float opacity = u.p[0].z;
    float zoom = u.p[0].w;
    float angle = u.p[1].x;
    float blur = u.p[1].y;
    float color_r = u.p[1].z;
    float color_g = u.p[1].w;
    float color_b = u.p[2].x;
    float color_a = u.p[2].y;
    if (u.step_info.x < 0.0)
        return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);
    float2 dims = tex_dims(input_tex);
    float2 at = transform_source(u.frame, in.uv, dims, float2(x, y), float2(zoom, zoom) / 100.0, angle,
                                 float2(0.0, 0.0), float2(0.0, 0.0));
    float alpha = input_tex.Sample(input_sampler, at).a * inside(at) * color_a * opacity / 100.0;
    return over(map_tex.Sample(map_sampler, in.uv), float4(float3(color_r, color_g, color_b) * alpha, alpha));
}
