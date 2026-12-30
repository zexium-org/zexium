struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float side = u.p[0].x;
    float distance = u.p[0].y;
    float flip_vertical = u.p[0].z;
    float flip_horizontal = u.p[0].w;
    float centering = u.p[1].x;
    float2 dims = tex_dims(input_tex);
    float2 pixel = in.uv * dims;
    float2 low = u.frame.bounds.xy;
    float2 high = low + u.frame.bounds.zw;
    float2 size = u.frame.bounds.zw;
    float2 center = low + size * 0.5;
    int where_to = int(side);
    float2 offset = where_to == 0 ? float2(0.0, -size.y - distance) : where_to == 1 ? float2(0.0, size.y + distance)
                  : where_to == 2 ? float2(-size.x - distance, 0.0) : float2(size.x + distance, 0.0);
    float2 position = pixel + (centering > 0.5 ? offset * 0.5 : float2(0.0, 0.0));
    bool original = where_to == 0 ? position.y >= ceil(low.y - distance * 0.5)
                  : where_to == 1 ? position.y <= ceil(high.y + distance * 0.5)
                  : where_to == 2 ? position.x >= low.x - ceil(distance * 0.5)
                  : position.x <= ceil(high.x + distance * 0.5);
    if (original) return input_tex.Sample(input_sampler, position / dims) * inside(position / dims);
    float2 q = position - offset;
    if (flip_horizontal > 0.5) q.x = 2.0 * center.x - q.x;
    if (flip_vertical > 0.5) q.y = 2.0 * center.y - q.y;
    return input_tex.Sample(input_sampler, q / dims) * inside(q / dims);
}
