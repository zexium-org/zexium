struct Uniforms { float4 p[3]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float shape = u.p[0].x;
    float width = u.p[0].y;
    float height = u.p[0].z;
    float x = u.p[0].w;
    float y = u.p[1].x;
    float angle = u.p[1].y;
    float opacity = u.p[1].z;
    float invert = u.p[2].x;
    if (u.step_info.x < 0.0) return kawase_pass(input_tex, map_tex, input_sampler, in.uv, u.step_info, u.frame.bounds);
    float4 c = input_tex.Sample(input_sampler, in.uv);
    if (u.step_info.x < 0.5)
    {
        float2 dims = tex_dims(input_tex);
        float2 p = in.uv * dims - u.frame.bounds.xy - u.frame.bounds.zw * 0.5 - float2(x, y);
        float a = radians(angle);
        p = float2(p.x * cos(a) + p.y * sin(a), p.y * cos(a) - p.x * sin(a));
        return float4(saturate(0.5 - shape_distance(int(shape), p, float2(width, height) * 0.5, 0.0)));
    }
    float cover = map_tex.Sample(input_sampler, in.uv).a;
    if (invert > 0.5) cover = 1.0 - cover;
    return c * lerp(1.0, cover, opacity / 100.0);
}
