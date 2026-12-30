struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float opacity = u.p[0].x;
    float brush_only = u.p[0].y;
    float color_r = u.p[0].z;
    float color_g = u.p[0].w;
    float color_b = u.p[1].x;
    float color_a = u.p[1].y;
    float4 fill = float4(float3(color_r, color_g, color_b) * color_a, color_a);
    float4 source = input_tex.Sample(input_sampler, in.uv);
    float4 paint = fill * (source.a * opacity / 100.0);
    return brush_only > 0.5 ? paint : over(paint, source);
}
