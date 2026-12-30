struct Uniforms { float4 p[1]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float x_range = u.p[0].x;
    float clockwise = u.p[0].y;
    float sync_rotation = u.p[0].z;
    float2 offset = u.frame.bounds.xy + u.frame.bounds.zw * 0.5 - tex_dims(input_tex) * 0.5;
    float turn = x_range == 0.0 ? 1.5707963 : 6.2831853 * offset.x / x_range;
    float side = clockwise > 0.5 ? 1.0 : -1.0;
    float a = turn * side;
    // (0, -y) を回した位置へ移す。
    float2 moved = float2(sin(a), -cos(a)) * offset.y;
    float degrees_ = sync_rotation > 0.5 ? degrees(a) + 170.0 : 0.0;
    float2 dims = tex_dims(input_tex);
    float2 from = transform_source(u.frame, in.uv, dims, moved - offset, float2(1.0, 1.0), degrees_, float2(0.0, 0.0), float2(0.0, 0.0));
    return input_tex.Sample(input_sampler, from) * inside(from);
}
