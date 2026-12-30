// 図形の輪郭と符号付き距離（内側が負）。
static const float OUTLINE_PI = 3.14159265358979;

// 頂点を順に受け取り、閉じた輪郭までの距離を求める。
struct Outline
{
    float2 p;
    float2 first;
    float2 last;
    float nearest;
    bool inner;
    bool started;
};

Outline outline_begin(float2 p)
{
    Outline o;
    o.p = p;
    o.first = float2(0.0);
    o.last = float2(0.0);
    o.nearest = 1e20;
    o.inner = false;
    o.started = false;
    return o;
}

void outline_edge(inout Outline o, float2 a, float2 b)
{
    float2 edge = a - b;
    float2 w = o.p - b;
    float2 d = w - edge * saturate(dot(w, edge) / max(dot(edge, edge), 1e-12));
    o.nearest = min(o.nearest, dot(d, d));
    if ((b.y > o.p.y) != (a.y > o.p.y) && o.p.x < b.x + edge.x * (o.p.y - b.y) / edge.y) o.inner = !o.inner;
}

void outline_add(inout Outline o, float2 v)
{
    if (o.started) outline_edge(o, o.last, v);
    else o.first = v;
    o.last = v;
    o.started = true;
}

float outline_end(inout Outline o)
{
    outline_edge(o, o.last, o.first);
    return o.inner ? -sqrt(o.nearest) : sqrt(o.nearest);
}

// 角 v を半径 radius の円弧で丸めて追加する。接線の長さは辺の半分まで。
void outline_corner(inout Outline o, float2 previous, float2 v, float2 next, float radius)
{
    if (radius <= 0.0)
    {
        outline_add(o, v);
        return;
    }
    float2 a = normalize(previous - v);
    float2 b = normalize(next - v);
    float half_angle = acos(clamp(dot(a, b), -1.0, 1.0)) * 0.5;
    float tangent = min(radius / max(tan(half_angle), 1e-4), min(length(previous - v), length(next - v)) * 0.5);
    float2 center = v + normalize(a + b) * (tangent / max(cos(half_angle), 1e-4));
    float2 from = v + a * tangent - center;
    float2 to = v + b * tangent - center;
    float start = atan2(from.y, from.x);
    float sweep = atan2(from.x * to.y - from.y * to.x, dot(from, to));
    for (int i = 0; i <= 8; i++)
    {
        float angle = start + sweep * float(i) / 8.0;
        outline_add(o, center + float2(cos(angle), sin(angle)) * length(from));
    }
}

// 上を 0 とし時計回りの角度 angle にある、楕円に内接する点。
float2 ellipse_point(float angle, float2 half_size)
{
    return float2(sin(angle), -cos(angle)) * half_size;
}

float ellipse_distance(float2 p, float2 half_size)
{
    float k0 = length(p / half_size);
    float k1 = length(p / (half_size * half_size));
    return k1 > 1e-6 ? k0 * (k0 - 1.0) / k1 : -min(half_size.x, half_size.y);
}

// 正多角形（楕円に内接）。四角形は矩形そのもの。
float polygon_distance(float2 p, int sides, float2 half_size, float radius)
{
    Outline o = outline_begin(p);
    for (int i = 0; i < sides; i++)
    {
        float2 corner[3];
        for (int k = 0; k < 3; k++)
        {
            int index = (i + sides + k - 1) % sides;
            float angle = 2.0 * OUTLINE_PI * (float(index) + (sides == 4 ? 0.5 : 0.0)) / float(sides);
            corner[k] = ellipse_point(angle, half_size * (sides == 4 ? 1.4142135 : 1.0));
        }
        outline_corner(o, corner[0], corner[1], corner[2], radius);
    }
    return outline_end(o);
}

// 星。inflation は 0..1、target は丸める角（0: 外側, 1: 内側, 2: 両方）。
float star_distance(float2 p, float2 half_size, float inflation, float radius, int target)
{
    float golden = 0.3819660;
    float rate = inflation < 0.5 ? golden * inflation * 2.0 : golden + (0.8090170 - golden) * (inflation - 0.5) * 2.0;
    Outline o = outline_begin(p);
    for (int i = 0; i < 10; i++)
    {
        float2 corner[3];
        for (int k = 0; k < 3; k++)
        {
            int index = (i + k + 9) % 10;
            corner[k] = ellipse_point(OUTLINE_PI * float(index) / 5.0, half_size) * (index % 2 == 0 ? 1.0 : rate);
        }
        bool rounded = target == 2 || (i % 2) == target;
        outline_corner(o, corner[0], corner[1], corner[2], rounded ? radius : 0.0);
    }
    return outline_end(o);
}

// shape: Rectangle, Ellipse, Triangle, Pentagon, Hexagon, Star。
float shape_distance(int shape, float2 p, float2 half_size, float corner)
{
    half_size = max(half_size, float2(0.5));
    if (shape == 1) return ellipse_distance(p, half_size);
    if (shape == 5) return star_distance(p, half_size, 0.5, corner, 0);
    int sides = shape == 0 ? 4 : shape == 2 ? 3 : shape == 3 ? 5 : 6;
    return polygon_distance(p, sides, half_size, corner);
}
