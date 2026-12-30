struct Uniforms { float4 p[4]; EffectFrame frame; };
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

// 格子の頂点。外周は矩形の辺に固定し、内側は1破片分までずらす（頂点は隣の破片と共有する）。
float2 grid_point(uint seed, int2 index, int2 pieces, float piece, float2 extent)
{
    float2 jitter = float2(random_unit(seed, uint(index.x * 64 + index.y), 6), random_unit(seed, uint(index.x * 64 + index.y), 7));
    float2 inner = floor((jitter + float2(index)) * piece - extent * 0.5 - (float2(pieces + 1) * piece - extent) * 0.5);
    float2 edge = select(index == int2(0), -extent * 0.5, extent * 0.5);
    return select(index == int2(0) || index == pieces, edge, inner);
}

bool in_quad(float2 p, float2 corner[4])
{
    bool within = false;
    for (int i = 0; i < 4; i++)
    {
        float2 a = corner[i];
        float2 b = corner[(i + 1) % 4];
        if ((a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)) within = !within;
    }
    return within;
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float size = u.p[0].x;
    float fly_speed = u.p[0].y;
    float fall_speed = u.p[0].z;
    float delay = u.p[0].w;
    float impact = u.p[1].x;
    float random_rotate = u.p[1].y;
    float random_vector = u.p[1].z;
    float x = u.p[1].w;
    float y = u.p[2].x;
    float z = u.p[2].y;
    float playback_rate = u.p[2].z;
    float is_in = u.p[2].w;
    float is_out = u.p[3].x;
    float seconds = u.p[3].y;
    float fps = max(u.frame.time.z, 1.0);
    float position = u.frame.time.x / fps;
    float entering = is_in > 0.5 ? seconds - position : 0.0;
    float leaving = is_out > 0.5 ? position - (u.frame.time.y / fps - seconds) : 0.0;
    float time = max(entering, leaving) * playback_rate / 100.0;
    float2 dims = tex_dims(input_tex);
    if (time <= 0.0) return input_tex.Sample(input_sampler, in.uv);
    float2 center = u.frame.bounds.xy + u.frame.bounds.zw * 0.5;
    float2 extent = max(u.frame.bounds.zw, float2(1.0));
    float2 screen = in.uv * dims - center;
    // 画素ごとに全破片を調べるため、破片は縦横最大48。
    float piece = max(size, max(extent.x, extent.y) / 48.0);
    int2 pieces = int2(ceil(extent / piece));
    float reach = max(length(extent) * 0.5, 1.0);
    float force = impact / 100.0 * 10.0;
    float speed = fly_speed / 100.0 * sqrt(force);
    float fall = fall_speed / 100.0 * 600.0;
    float spin = random_rotate / 100.0 * 3.0;
    float spread = random_vector / 100.0 * 1.25;
    uint seed = uint(u.frame.time.w);
    float4 result = float4(0.0);
    for (int column = 0; column < pieces.x; column++)
    {
        for (int row = 0; row < pieces.y; row++)
        {
            float2 corner[4];
            for (int k = 0; k < 4; k++)
            {
                int2 at_ = int2(column + (k == 1 || k == 2 ? 1 : 0), row + (k >= 2 ? 1 : 0));
                corner[k] = grid_point(seed, at_, pieces, piece, extent);
            }
            float3 middle = float3((corner[0] + corner[1] + corner[2] + corner[3]) * 0.25, 0.0);
            float t = max(time - length(middle - float3(x, y, z)) / reach * (delay / 100.0) / 5.0, 0.0);
            uint id = uint(column * 64 + row);
            float r[6];
            for (int k = 0; k < 6; k++) r[k] = random_unit(seed, id, k) * 2.0 - 1.0;
            float3 away = (middle - float3(x, y, z)) / (1.0 + dot(middle, middle) / (4.0 * reach * reach) * force);
            float3 velocity = (away + piece * float3(r[3], r[4], r[5]) * spread) * speed;
            float3 position = middle + velocity * t + float3(0.0, t * t * fall, 0.0);
            float3 turn = 3.14159265 * t * spin * float3(r[0], r[1], r[2]);
            float w = 1.0 - 0.001 * position.z;
            if (w <= 0.001 || length(screen - position.xy / w) > piece * 2.5 / w) continue;
            float2 local;
            if (!plane_hit(screen, position, rotate_xyz(float3(1.0, 0.0, 0.0), turn),
                           rotate_xyz(float3(0.0, 1.0, 0.0), turn), local)) continue;
            float2 at = middle.xy + local;
            if (!in_quad(at, corner)) continue;
            result = over(input_tex.SampleLevel(input_sampler, (at + center) / dims, 0.0), result);
        }
    }
    return result;
}
