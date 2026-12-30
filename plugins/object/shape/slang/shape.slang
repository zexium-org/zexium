struct Uniforms
{
    float4x4 mvp;
    float opacity;
    float sides;
    float extrude_depth;
    float figure;
    float4 fill_color;
    // 0: (線幅, クリップ内フレーム, 0, 0)。1 以降: 図形固有の値（`FIGURE_PARAMS` の並び）。
    float4 extra[8];
};
[[vk::binding(0, 0)]] ConstantBuffer<Uniforms> u;

struct VertexOutput
{
    float4 position : SV_Position;
    float4 color : COLOR0;
    // オブジェクト中心からの画素位置（下が正）。
    float2 pixel : TEXCOORD0;
    nointerpolation float figure : TEXCOORD1;
    nointerpolation float line_width : TEXCOORD2;
    nointerpolation float frame : TEXCOORD3;
    nointerpolation float4 values0 : TEXCOORD4;
    nointerpolation float4 values1 : TEXCOORD5;
    nointerpolation float4 values2 : TEXCOORD6;
    nointerpolation float4 values3 : TEXCOORD7;
    nointerpolation float4 values4 : TEXCOORD8;
    nointerpolation float4 values5 : TEXCOORD9;
    nointerpolation float4 values6 : TEXCOORD10;
};

static const uint MAX_SIDES = 32u;
static const float SHAPE_PI = 3.14159265358979;
// オブジェクトの1単位の画素数（`UNIT_SIZE_PX`）。
static const float UNIT = 200.0;

static const int CIRCLE = 1;
static const int STAR = 6;
static const int FAN = 7;
static const int WEDGE = 8;
static const int SUPERFORMULA = 9;
static const int ARROW = 10;
static const int CONCENTRATION = 11;
static const int BACKGROUND = 12;
static const int LINE = 13;

[shader("vertex")]
VertexOutput vs_main(uint in_vertex_index : SV_VertexID)
{
    VertexOutput out;

    uint tri = in_vertex_index / 3u;
    uint corner = in_vertex_index % 3u;
    bool front = tri < MAX_SIDES;
    uint local_tri = front ? tri : tri - MAX_SIDES;

    uint sides_u = max(uint(u.sides), 3u);
    int figure = int(u.figure);

    float3 pos = float3(0.0, 0.0, 0.0);
    if (figure == 0 && local_tri < sides_u)
    {
        if (corner != 0u)
        {
            float a = (float(local_tri + corner - 1u) / float(sides_u)) * 2.0 * SHAPE_PI;
            pos = float3(cos(a) * 0.5, sin(a) * 0.5, 0.0);
        }
        if (!front) pos.z = -u.extrude_depth;
    }
    else if (figure != 0 && in_vertex_index < 6u)
    {
        static const float2 QUAD[6] = {
            float2(-1.0, -1.0), float2(1.0, -1.0), float2(1.0, 1.0),
            float2(-1.0, -1.0), float2(1.0, 1.0), float2(-1.0, 1.0),
        };
        // 集中線は直径 2000 画素、背景は画面全体、その他は縁の分の余白を持つ矩形。
        float extent = figure == CONCENTRATION ? 5.0 : 0.55;
        float2 corner_ = QUAD[in_vertex_index];
        pos = float3(corner_ * extent, 0.0);
        // 矢印の軸は原点から下へ、長さ 2 × 軸の長さだけ伸びる。
        if (figure == ARROW && corner_.y < 0.0) pos.y = -(extent + 2.0 * u.extra[4].x / 100.0);
        // 線は両端の点と太さを含む矩形。
        if (figure == LINE)
        {
            float2 reach = max(abs(u.extra[5].zw), abs(u.extra[6].xy)) + max(u.extra[0].x, 6.0) + 2.0;
            pos = float3(corner_ * reach / UNIT, 0.0);
        }
    }

    out.position = figure == BACKGROUND ? float4(pos.xy / 0.55, 0.0, 1.0) : mul(u.mvp, float4(pos, 1.0));
    out.color = float4(u.fill_color.rgb, u.fill_color.a * u.opacity);
    out.pixel = float2(pos.x, -pos.y) * UNIT;
    out.figure = u.figure;
    out.line_width = u.extra[0].x;
    out.frame = u.extra[0].y;
    out.values0 = u.extra[1];
    out.values1 = u.extra[2];
    out.values2 = u.extra[3];
    out.values3 = u.extra[4];
    out.values4 = u.extra[5];
    out.values5 = u.extra[6];
    out.values6 = u.extra[7];
    return out;
}

float angle_of(float2 p)
{
    // 上を 0 とし、時計回りに増える角度。
    float a = atan2(p.x, -p.y);
    return a < 0.0 ? a + 2.0 * SHAPE_PI : a;
}

// 中心角 central（度）の扇形。base は切れ込みの向き（%）。
float fan_distance(float2 p, float2 half_size, float central, float base)
{
    if (central >= 360.0) return ellipse_distance(p, half_size);
    float start = radians((360.0 - central) * 0.5 * (1.0 + base / 100.0));
    float sweep = radians(max(central, 0.0));
    int steps = 2 + int(central / 3.0);
    Outline o = outline_begin(p);
    outline_add(o, float2(0.0));
    for (int i = 0; i <= steps; i++) outline_add(o, ellipse_point(start + sweep * float(i) / float(steps), half_size));
    return outline_end(o);
}

// くさび形の4頂点（先端、右下、くぼみ、左下）。
float wedge_distance(float2 p, float2 half_size, float dent)
{
    Outline o = outline_begin(p);
    outline_add(o, float2(0.0, -half_size.y));
    outline_add(o, ellipse_point(2.0943951, half_size));
    outline_add(o, float2(0.0, -half_size.y * dent + half_size.y * (1.0 - dent) * 0.5));
    outline_add(o, ellipse_point(4.1887902, half_size));
    return outline_end(o);
}

float superformula_distance(float2 p, float2 half_size, float m, float n)
{
    Outline o = outline_begin(p);
    for (int i = 0; i < 720; i++)
    {
        float a = 2.0 * SHAPE_PI * float(i) / 720.0;
        float t = floor(m) * a * 0.25;
        float r = pow(pow(abs(cos(t)), n) + pow(abs(sin(t)), n), -1.0 / n);
        outline_add(o, float2(cos(a), sin(a)) * r * half_size);
    }
    return outline_end(o);
}

// 矢印。くさび形の頭と軸の和を1本の輪郭にする。kind: 三角, 矩形, 両矢印。
float arrow_distance(float2 p, float dent, float length_, float thickness, int kind)
{
    float r = UNIT * 0.5;
    float inner = -r * dent + r * (1.0 - dent) * 0.5;
    float2 right = ellipse_point(2.0943951, float2(r));
    float slope = (right.y - inner) / right.x;
    float bar = r * 0.5 * thickness;
    float end = max(2.0 * UNIT * length_, inner + 1.0);
    float x = kind == 0 ? bar * (end - inner) / (end + bar * slope) : bar;
    float y = inner + slope * x;
    Outline o = outline_begin(p);
    outline_add(o, float2(0.0, -r));
    outline_add(o, right);
    outline_add(o, float2(x, y));
    if (kind == 0)
    {
        outline_add(o, float2(0.0, end));
    }
    else if (kind == 1)
    {
        outline_add(o, float2(bar, end));
        outline_add(o, float2(-bar, end));
    }
    else
    {
        outline_add(o, float2(x, end - y));
        outline_add(o, float2(right.x, end - right.y));
        outline_add(o, float2(0.0, end + r));
        outline_add(o, float2(-right.x, end - right.y));
        outline_add(o, float2(-x, end - y));
    }
    outline_add(o, float2(-x, y));
    outline_add(o, float2(-right.x, right.y));
    return outline_end(o);
}

// 集中線。フラクタルノイズ → 矩形で切り抜き → 縦ぼかし → 極座標変換の手順を1画素ずつ辿る。
float concentration_cover(float2 p, float density, float length_, float thickness, float center_width, float speed,
                          float frame)
{
    float n = max(2.0, 2000.0 * SHAPE_PI / 4.0);
    float width = center_width / 100.0;
    float top = -n * 0.5 + min(n * width, n - 1.0);
    float bottom = n * 0.5;
    float height = bottom - top;
    float core = n * width * 0.5;
    float outer = (n + height + core * SHAPE_PI) / SHAPE_PI;
    float inner = core / height;
    float ry = length(p) / outer * (1.0 + inner) - inner;
    if (ry < 0.0 || ry > 1.0) return 0.0;
    float turn = frac(atan2(p.y, p.x) / (2.0 * SHAPE_PI) + 0.5);
    float scale_y = max(0.001, 0.5 * (1.0 - length_ / 100.0));
    float4 cb[6] = {
        float4(0.0, speed * frame / scale_y, 0.0, 1.0 - density / 100.0),
        float4(20.0 * (1.0 - thickness / 100.0), scale_y, 0.0, 1.0),
        float4(0.0), float4(0.0), float4(0.0), float4(0.0),
    };
    float x = -n * 0.5 + turn * n;
    float y = top + ry * height;
    float sigma = n * width * 0.5;
    float sum = 0.0;
    float total = 0.0;
    for (int i = -12; i <= 12; i++)
    {
        float d = float(i) / 4.0;
        float at = y + d * sigma;
        float weight = exp(-0.5 * d * d);
        if (at >= top && at < bottom) sum += field_noise_fractal(float2(x, at), cb).x * weight;
        total += weight;
        if (sigma <= 0.0) break;
    }
    float radial_soft = saturate((1.0 - ry) * outer);
    return sum / total * radial_soft;
}

// 2 点を結ぶ線の被覆率。cap: 丸, 平ら, 四角。dash が 0 なら実線。
float line_cover(float2 p, float2 start, float2 end, float width, float rate, float dash, float gap, int cap)
{
    float2 delta = end - start;
    float full = max(length(delta), 1e-4);
    float2 along = delta / full;
    float shown = full * saturate(rate);
    if (shown <= 0.0) return 0.0;
    float x = dot(p - start, along);
    float y = abs(dot(p - start, float2(-along.y, along.x)));
    float half_width = width * 0.5;
    // 線分（破線なら各区間）の端からはみ出した長さ。内側は負。
    float over_end = max(-x, x - shown);
    if (dash > 0.0)
    {
        float period = dash + max(gap, 0.0);
        float at = x - floor(x / period) * period;
        float in_dash = max(-at, at - dash);
        float to_next = period - at;
        over_end = max(over_end, min(max(in_dash, 0.0), to_next) + min(in_dash, 0.0));
    }
    float d = cap == 0 ? length(float2(max(over_end, 0.0), y)) - half_width
            : max(y - half_width, over_end - (cap == 2 ? half_width : 0.0));
    return saturate(0.5 - d / max(fwidth(d), 1e-4));
}

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    int figure = int(in.figure);
    if (figure == 0 || figure == BACKGROUND) return in.color;
    // values は `FIGURE_PARAMS` の並び。
    float aspect = in.values0.x / 100.0;
    float round = in.values0.y;
    float inflation = in.values0.z / 100.0;
    float central = in.values0.w;
    float dent = in.values1.x / 100.0;
    bool cut_line = in.values3.z > 0.5;
    float2 half_size = max(UNIT * 0.5 * float2(1.0 - max(aspect, 0.0), 1.0 + min(aspect, 0.0)), float2(0.5));
    float2 p = in.pixel;
    float cover;
    if (figure == LINE)
    {
        float width = in.line_width > 0.0 ? in.line_width : 6.0;
        cover = line_cover(p, in.values4.zw, in.values5.xy, width, in.values5.z / 100.0, in.values5.w,
                           in.values6.x, int(in.values6.y));
    }
    else if (figure == CONCENTRATION)
    {
        cover = concentration_cover(p, in.values1.w, in.values2.x, in.values2.y, in.values2.z, in.values2.w, in.frame);
    }
    else
    {
        float d = 0.0;
        // 線の幅を測る輪郭。扇形とくさび形は、切れ込み線を出さないとき円と三角形を使う。
        float edge = 1e20;
        if (figure == CIRCLE) d = ellipse_distance(p, half_size);
        else if (figure <= 5) d = polygon_distance(p, figure == 2 ? 4 : figure == 3 ? 3 : figure + 1, half_size, round);
        else if (figure == STAR) d = star_distance(p, half_size, inflation, round, int(in.values3.w));
        else if (figure == FAN)
        {
            d = fan_distance(p, half_size, central, in.values4.x);
            if (!cut_line) edge = ellipse_distance(p, half_size);
        }
        else if (figure == WEDGE)
        {
            d = wedge_distance(p, half_size, dent);
            if (!cut_line) edge = polygon_distance(p, 3, half_size, 0.0);
        }
        else if (figure == SUPERFORMULA) d = superformula_distance(p, half_size, in.values1.y, max(in.values1.z, 0.1));
        else
        {
            float2 scale = max(float2(1.0 - max(aspect, 0.0), 1.0 + min(aspect, 0.0)), float2(0.01));
            d = arrow_distance(p / scale, dent, in.values3.x / 100.0, in.values3.y / 100.0, int(in.values4.y))
              * min(scale.x, scale.y);
        }
        if (edge > 1e19) edge = d;
        float soft = max(fwidth(d), 1e-4);
        cover = saturate(0.5 - d / soft);
        // 線幅を指定すると、輪郭からその幅の内側だけを残す。
        if (in.line_width > 0.0) cover *= saturate(0.5 + (in.line_width - abs(edge)) / max(fwidth(edge), 1e-4));
    }
    if (cover <= 0.0) discard;
    return float4(in.color.rgb, in.color.a * cover);
}
