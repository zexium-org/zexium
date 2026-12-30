struct Uniforms { float4 p[9]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float gradient_type = u.p[0].x;
    float coordinate_mode = u.p[0].y;
    float extend_mode = u.p[0].z;
    float blend_mode = u.p[0].w;
    float x = u.p[1].x;
    float y = u.p[1].y;
    float size = u.p[1].z;
    float rotation = u.p[1].w;
    float opacity = u.p[2].x;
    float mid_count = u.p[2].y;
    float from_r = u.p[2].z;
    float from_g = u.p[2].w;
    float from_b = u.p[3].x;
    float from_a = u.p[3].y;
    float to_r = u.p[3].z;
    float to_g = u.p[3].w;
    float to_b = u.p[4].x;
    float to_a = u.p[4].y;
    float mid1_at = u.p[4].z;
    float mid1_r = u.p[4].w;
    float mid1_g = u.p[5].x;
    float mid1_b = u.p[5].y;
    float mid1_a = u.p[5].z;
    float mid2_at = u.p[5].w;
    float mid2_r = u.p[6].x;
    float mid2_g = u.p[6].y;
    float mid2_b = u.p[6].z;
    float mid2_a = u.p[6].w;
    float mid3_at = u.p[7].x;
    float mid3_r = u.p[7].y;
    float mid3_g = u.p[7].z;
    float mid3_b = u.p[7].w;
    float mid3_a = u.p[8].x;
    float4 c = input_tex.Sample(input_sampler, in.uv);
    float2 dims = tex_dims(input_tex);
    float2 extent = u.frame.bounds.zw;
    float2 p = in.uv * dims - u.frame.bounds.xy - extent * 0.5;
    float cr = cos(radians(rotation));
    float sr = sin(radians(rotation));
    int shape = int(gradient_type);
    float2 origin = float2(x, y);
    float length_ = size;
    if (coordinate_mode > 0.5)
    {
        float reference = shape == 1 ? length(extent)
                        : shape == 2 ? max(extent.x * abs(cr) + extent.y * abs(sr), extent.x * abs(sr) + extent.y * abs(cr))
                                     : extent.x * abs(sr) + extent.y * abs(cr);
        origin = extent * float2(x, y) / 100.0;
        length_ = reference * size / 100.0;
    }
    p -= origin;
    float2 q = float2(p.x * cr + p.y * sr, p.y * cr - p.x * sr);
    float radius = max(length_ * 0.5, 0.01);
    float t = shape == 1 ? length(q) / radius
            : shape == 2 ? max(abs(q.x), abs(q.y)) / radius
                         : q.y / (radius * 2.0) + 0.5;
    int extend = int(extend_mode);
    t = extend == 1 ? frac(t) : extend == 2 ? 1.0 - abs(frac(t * 0.5) * 2.0 - 1.0) : saturate(t);
    if (shape == 3) t = 1.0 - abs(t * 2.0 - 1.0);
    // 開始色、位置順の中間色、終了色の間を線形に補間する。
    float4 stops[3] = { float4(mid1_r, mid1_g, mid1_b, mid1_a), float4(mid2_r, mid2_g, mid2_b, mid2_a), float4(mid3_r, mid3_g, mid3_b, mid3_a) };
    float places[3] = { mid1_at / 100.0, mid2_at / 100.0, mid3_at / 100.0 };
    int count = int(mid_count);
    float low = 0.0;
    float high = 1.0;
    float4 low_color = float4(from_r, from_g, from_b, from_a);
    float4 high_color = float4(to_r, to_g, to_b, to_a);
    for (int i = 0; i < count; i++)
    {
        if (places[i] <= t && places[i] >= low)
        {
            low = places[i];
            low_color = stops[i];
        }
        if (places[i] > t && places[i] <= high)
        {
            high = places[i];
            high_color = stops[i];
        }
    }
    float4 color = lerp(low_color, high_color, saturate((t - low) / max(high - low, 1e-6)));
    float alpha = color.a * opacity / 100.0 * c.a;
    float noise = random_unit(uint(u.frame.time.w), uint(in.position.x) + uint(in.position.y) * 8192u, 0);
    return blend_layer(int(blend_mode), float4(color.rgb * alpha, alpha), c, noise);
}
