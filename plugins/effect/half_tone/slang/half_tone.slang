struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float layout = u.p[0].x;
    float distance = u.p[0].y;
    float size = u.p[0].z;
    float strength = u.p[0].w;
    float color_r = u.p[1].x;
    float color_g = u.p[1].y;
    float color_b = u.p[1].z;
    float color_a = u.p[1].w;
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    return halftone(input_tex, input_sampler, in.uv * dims - center, center, max(distance, 0.1), size / 100.0, strength / 100.0, float4(color_r, color_g, color_b, 1.0) * color_a, int(layout));
}
