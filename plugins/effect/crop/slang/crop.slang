struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float top = u.p[0].x;
    float bottom = u.p[0].y;
    float left = u.p[0].z;
    float right = u.p[0].w;
    float centering = u.p[1].x;
    float2 dims = tex_dims(input_tex);
    float2 size = u.frame.bounds.zw;
    float2 low = float2(left, top);
    float2 high = float2(right, bottom);
    // 合計が寸法を超える軸は、下・右の指定を無効にする。
    bool2 over = low + high > size;
    low = select(over, size, low);
    high = select(over, float2(0.0, 0.0), high);
    float2 shift = centering > 0.5 ? (high - low) * 0.5 : float2(0.0, 0.0);
    float2 position = in.uv * dims - shift;
    float2 local = position - u.frame.bounds.xy;
    float visible = all(local >= low) && all(local <= size - high) ? 1.0 : 0.0;
    return input_tex.Sample(input_sampler, position / dims) * visible;
}
