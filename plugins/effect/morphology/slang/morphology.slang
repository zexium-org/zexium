struct Uniforms { float4 p[1]; float4 step_info; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float mode = u.p[0].x;
    float width = u.p[0].y;
    float height = u.p[0].z;
    float2 texel = 1.0 / tex_dims(input_tex);
    bool first = u.step_info.x < 0.5;
    int count = max(1, int(first ? width : height));
    float2 direction = first ? float2(texel.x, 0.0) : float2(0.0, texel.y);
    bool erode = mode > 0.5;
    float4 result = erode ? float4(1.0, 1.0, 1.0, 1.0) : float4(0.0, 0.0, 0.0, 0.0);
    for (int i = 0; i < count; i++)
    {
        float2 at = in.uv + direction * float(i - (count - 1) / 2);
        float4 value = input_tex.Sample(input_sampler, at) * inside(at);
        result = erode ? min(result, value) : max(result, value);
    }
    return result;
}
