struct Uniforms { float4 p[3]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

float3 to_yuv(float3 c)
{
    return float3(dot(c, float3(0.299, 0.587, 0.114)), dot(c, float3(-0.14713, -0.28886, 0.436)),
                  dot(c, float3(0.615, -0.51499, -0.10001)));
}

float3 to_lab(float3 c)
{
    float3 xyz = float3(dot(c, float3(0.4124564, 0.3575761, 0.1804375)), dot(c, float3(0.2126729, 0.7151522, 0.072175)),
                        dot(c, float3(0.0193339, 0.119192, 0.9503041))) * float3(1.0521111, 1.0, 0.918417);
    float3 f = select(xyz > 0.008856, pow(max(xyz, float3(0.0)), float3(1.0 / 3.0)), (xyz * 903.3 + 16.0) / 116.0);
    return float3(116.0 * f.y - 16.0, 500.0 * (f.x - f.y), 200.0 * (f.y - f.z));
}

float hue_degrees(float a, float b)
{
    if (abs(a) < 1e-6 && abs(b) < 1e-6) return 0.0;
    float h = degrees(atan2(b, a));
    return h < 0.0 ? h + 360.0 : h;
}

float ciede2000(float3 one, float3 two)
{
    float mean_c = (length(one.yz) + length(two.yz)) * 0.5;
    float boost = 1.0 + 0.5 * (1.0 - sqrt(pow(mean_c, 7.0) / (pow(mean_c, 7.0) + 6103515625.0)));
    float a1 = one.y * boost;
    float a2 = two.y * boost;
    float c1 = length(float2(a1, one.z));
    float c2 = length(float2(a2, two.z));
    float h1 = hue_degrees(a1, one.z);
    float h2 = hue_degrees(a2, two.z);
    bool grey = c1 * c2 < 1e-6;
    float dh = grey ? 0.0 : h2 - h1;
    if (dh > 180.0) dh -= 360.0;
    if (dh < -180.0) dh += 360.0;
    float big_dh = 2.0 * sqrt(c1 * c2) * sin(radians(dh * 0.5));
    float mean_h = h1 + h2;
    if (!grey) mean_h = abs(h1 - h2) <= 180.0 ? mean_h * 0.5 : (mean_h < 360.0 ? mean_h + 360.0 : mean_h - 360.0) * 0.5;
    float mean_l = (one.x + two.x) * 0.5;
    float mean_cp = (c1 + c2) * 0.5;
    float t = 1.0 - 0.17 * cos(radians(mean_h - 30.0)) + 0.24 * cos(radians(2.0 * mean_h))
            + 0.32 * cos(radians(3.0 * mean_h + 6.0)) - 0.2 * cos(radians(4.0 * mean_h - 63.0));
    float sl = 1.0 + 0.015 * (mean_l - 50.0) * (mean_l - 50.0) / sqrt(20.0 + (mean_l - 50.0) * (mean_l - 50.0));
    float sc = 1.0 + 0.045 * mean_cp;
    float sh = 1.0 + 0.015 * mean_cp * t;
    float theta = 30.0 * exp(-pow((mean_h - 275.0) / 25.0, 2.0));
    float rt = -sin(radians(2.0 * theta)) * 2.0 * sqrt(pow(mean_cp, 7.0) / (pow(mean_cp, 7.0) + 6103515625.0));
    float l = (two.x - one.x) / sl;
    float cc = (c2 - c1) / sc;
    float h = big_dh / sh;
    return sqrt(max(0.0, l * l + cc * cc + h * h + rt * cc * h));
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float key_r = u.p[0].x;
    float key_g = u.p[0].y;
    float key_b = u.p[0].z;
    float key_a = u.p[0].w;
    float distance_mode = u.p[1].x;
    float threshold = u.p[1].y;
    float smoothness = u.p[1].z;
    float despill = u.p[1].w;
    float invert = u.p[2].x;
    float4 c = input_tex.Sample(input_sampler, in.uv);
    if (c.a <= 0.0) return c;
    float3 rgb = c.rgb / c.a;
    float3 key = float3(key_r, key_g, key_b);
    int mode = int(distance_mode);
    int channel = key.g >= key.r && key.g >= key.b ? 1 : key.r >= key.b ? 0 : 2;
    int first = (channel + 1) % 3;
    int second = (channel + 2) % 3;
    float t = threshold / 100.0;
    float s = max(smoothness / 100.0, 1e-6);
    float d = 0.0;
    if (mode == 0) d = length(rgb - key) * 0.57735;
    else if (mode == 1) d = length(to_yuv(rgb) - to_yuv(key)) * 0.552486;
    else if (mode == 2) d = length(to_yuv(rgb).yz - to_yuv(key).yz) * 0.662252;
    else if (mode == 3) d = ciede2000(to_lab(rgb), to_lab(key)) * 0.01;
    else d = 1.0 - saturate((rgb[channel] - max(rgb[first], rgb[second])) / max(key[channel] - max(key[first], key[second]), 1e-4));
    float excess = d - t;
    float matte = d <= t ? 0.0
                : mode == 4 ? saturate(excess / max(max(1.0 - t, s), 1e-4))
                            : pow(saturate(excess / s), 1.5);
    if (invert > 0.5) return c * (1.0 - matte);
    float3 cleaned = rgb;
    if (mode == 4)
    {
        cleaned[channel] = lerp(rgb[channel], min(rgb[channel], max(rgb[first], rgb[second])), saturate(despill / 100.0));
        cleaned += dot(rgb - cleaned, float3(0.299, 0.587, 0.114));
    }
    else
    {
        float weight = 1.0 - pow(saturate(excess / max(despill / 100.0, 1e-6)), 1.5);
        cleaned[channel] = lerp(rgb[channel], (rgb[first] + rgb[second]) * 0.5, despill > 0.0 ? weight : 0.0);
    }
    return float4(saturate(cleaned), 1.0) * (c.a * matte);
}
