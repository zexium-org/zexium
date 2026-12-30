struct Uniforms { float4 p[1]; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float2 dims = tex_dims(input_tex);
    float cell = max(u.p[0].x, 1.0);
    // 模様は画面中心を原点にする。
    float2 origin = dims * 0.5;
    float2 p = in.uv * dims - origin;
    float2 q = p / cell;
    float2 skewed = float2(2.0 * q.x, -q.x + q.y * 0.57735026);
    float2 f = frac(skewed);
    float2 index = floor(skewed);
    float upper = f.y * 3.0 + f.x > 2.0 ? 1.0 : 0.0;
    float2 folded = lerp(f, 1.0 - f, upper);
    float side = (1.0 >= 3.0 * folded.y + 2.0 * folded.x ? -1.0 : 0.0) + upper;
    float2 hex = float2(index.x - abs(side) + 1.0, upper + index.y);
    float2 center = float2(0.5 * cell * hex.x, cell * dot(float2(0.8660254, 1.7320508), hex));
    return input_tex.Sample(input_sampler, (center + origin) / dims);
}
