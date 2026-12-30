struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

float3 rotate_xyz(float3 v, float3 a)
{
    float3 c = cos(a);
    float3 s = sin(a);
    v = float3(v.x * c.z - v.y * s.z, v.x * s.z + v.y * c.z, v.z);
    v = float3(v.x * c.y + v.z * s.y, v.y, v.z * c.y - v.x * s.y);
    return float3(v.x, v.y * c.x - v.z * s.x, v.y * s.x + v.z * c.x);
}

// 画素 screen に写る、面上の座標（origin + u * axis_u + v * axis_v の (u, v)）。写らなければ false。
bool plane_hit(float2 screen, float3 origin, float3 axis_u, float3 axis_v, out float2 local)
{
    float2 column_u = axis_u.xy + screen * 0.001 * axis_u.z;
    float2 column_v = axis_v.xy + screen * 0.001 * axis_v.z;
    float2 target = screen * (1.0 - 0.001 * origin.z) - origin.xy;
    float det = column_u.x * column_v.y - column_u.y * column_v.x;
    local = float2(0.0);
    if (abs(det) < 1e-6) return false;
    local = float2(target.x * column_v.y - target.y * column_v.x, column_u.x * target.y - column_u.y * target.x) / det;
    return 1.0 - 0.001 * (origin.z + axis_u.z * local.x + axis_v.z * local.y) > 0.001;
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float base = u.p[0].x;
    float direction = u.p[0].y;
    float is_in = u.p[0].w;
    float is_out = u.p[1].x;
    float seconds = u.p[1].y;
    float easing = u.p[1].z;
    float ease_mode = u.p[1].w;
    float2 dims = tex_dims(input_tex);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    float2 half_size = u.frame.bounds.zw * 0.5;
    float rate = ease(int(easing), int(ease_mode), in_out_rate(u.frame, is_in > 0.5, is_out > 0.5, seconds));
    float value = radians(90.0 * (1.0 - rate)) * (direction > 0.5 ? -1.0 : 1.0);
    int line_ = int(base);
    float2 pivot = line_ == 0 ? float2(0.0, -half_size.y) : line_ == 1 ? float2(0.0, half_size.y)
                 : line_ == 2 ? float2(-half_size.x, 0.0) : line_ == 3 ? float2(half_size.x, 0.0) : float2(0.0);
    float3 turn = line_ == 0 ? float3(-value, 0.0, 0.0) : line_ == 2 ? float3(0.0, value, 0.0)
                : line_ == 3 ? float3(0.0, -value, 0.0) : line_ == 5 || line_ == 7 ? float3(0.0, value, 0.0)
                             : float3(value, 0.0, 0.0);
    float2 local;
    if (!plane_hit(in.uv * dims - center - pivot, float3(0.0), rotate_xyz(float3(1.0, 0.0, 0.0), turn),
                   rotate_xyz(float3(0.0, 1.0, 0.0), turn), local)) return float4(0.0);
    float2 from = (local + pivot + center) / dims;
    return input_tex.Sample(input_sampler, from) * inside(from);
}
