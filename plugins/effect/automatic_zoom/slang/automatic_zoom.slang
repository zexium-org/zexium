struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float mode = u.p[0].x;
    float target = u.p[0].y;
    float margin_top = u.p[0].z;
    float margin_left = u.p[0].w;
    float2 room = max(tex_dims(input_tex) - 2.0 * float2(margin_left, margin_top), float2(0.0));
    float2 ratio = room / max(u.frame.bounds.zw, float2(1.0));
    int axis = int(target);
    float factor = axis == 1 ? ratio.x : axis == 2 ? ratio.y : min(ratio.x, ratio.y);
    int direction = int(mode);
    if (direction == 0) factor = min(factor, 1.0);
    else if (direction == 1) factor = max(factor, 1.0);
    float2 dims = tex_dims(input_tex);
    float2 from = transform_source(u.frame, in.uv, dims, float2(0.0, 0.0), float2(factor, factor), 0.0, float2(0.0, 0.0), float2(0.0, 0.0));
    return input_tex.Sample(input_sampler, from) * inside(from);
}
