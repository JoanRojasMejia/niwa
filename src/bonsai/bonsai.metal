// The bonsai: island and tree with shadows, water, clouds, fireflies and petals.
// At the end the image goes into two planes (luma and chroma), which GPUI can show without copying.
#include <metal_stdlib>
using namespace metal;

struct Vertex { short4 p; char4 n; uchar4 c; };
struct Scene {
  float4x4 view, light;
  float4 sun, warmth, sky, floor_light, lantern, eye; // eye.w: time; lantern.w: lantern glow
  float4 above, below, background;                 // colors of the card and of what is behind its corners
  float4 size;                               // width, height, corner radius, size of a point
};
struct Part { float4x4 place; float wind, kind; float2 unused; };
struct Varying { float4 pos [[position]]; float3 p, n, l; float4 c; };

static float3 sway(float3 w, float wind, float t) {
  float k = max(w.y - 1.5, 0.0) * max(wind, 0.0);
  w.x += sin(t * 1.1 + w.y * 1.2 + w.z * 0.8) * k * 0.014;
  w.z += cos(t * 0.9 + w.y + w.x * 0.9) * k * 0.01;
  w.y += sin(t * 2.3 + w.x * 5.0 + w.z * 4.0) * k * 0.003;
  return w;
}

// the koi (negative wind) sway their body, more towards the tail
static float3 swim(float3 p, float wind, float t) {
  if (wind < 0) p.z += p.x * p.x * 1.2 + sin(t * 4.6 + p.x * 13 - wind * 2) * (0.033 - 0.03 * smoothstep(-0.24, 0.1, p.x));
  return p;
}

vertex Varying part_v(uint i [[vertex_id]], const device Vertex *v [[buffer(0)]], constant Scene &e [[buffer(1)]], constant Part &q [[buffer(2)]]) {
  float3 w = sway((q.place * float4(swim(float3(v[i].p.xyz) / 4096.0, q.wind, e.eye.w), 1)).xyz, q.wind, e.eye.w);
  float3 n = (q.place * float4(float3(v[i].n.xyz) / 127.0, 0)).xyz;
  float4 l = e.light * float4(w + normalize(n) * 0.035, 1);
  Varying o; o.pos = e.view * float4(w, 1); o.p = w; o.n = n; o.l = float3(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5, l.z);
  o.c = float4(v[i].c) / 255.0; o.c.a *= 4.0; return o;
}
vertex float4 shadow_v(uint i [[vertex_id]], const device Vertex *v [[buffer(0)]], constant Scene &e [[buffer(1)]], constant Part &q [[buffer(2)]]) {
  return e.light * float4(sway((q.place * float4(swim(float3(v[i].p.xyz) / 4096.0, q.wind, e.eye.w), 1)).xyz, q.wind, e.eye.w), 1);
}

constant float2 DISK[12] = {{-.33,-.41},{.55,-.2},{-.7,.28},{.12,.62},{.87,.42},{-.18,.05},{.3,-.83},{-.88,-.35},{-.45,.83},{.48,.2},{.05,-.35},{-.6,-.78}};

fragment float4 part_f(Varying v [[stage_in]], constant Scene &e [[buffer(1)]], constant Part &q [[buffer(2)]], depth2d<float> shadow_map [[texture(0)]]) {
  constexpr sampler smp(filter::linear, address::clamp_to_edge, compare_func::less_equal);
  float3 n = normalize(v.n), view_dir = normalize(e.eye.xyz - v.p), a = v.c.rgb; float t = e.eye.w, s = 1, alpha = 1; bool water = q.kind > 0.5 && q.kind < 1.5, cloud = q.kind > 1.5;
  if (!cloud) {
    float g = fract(sin(dot(v.pos.xy, float2(12.98, 78.23))) * 43758.5) * 6.283, cg = cos(g), sg = sin(g); float2x2 r(float2(cg, sg), float2(-sg, cg)); s = 0;
    for (int i = 0; i < 12; i++) s += shadow_map.sample_compare(smp, v.l.xy + r * DISK[i] * 0.0032, v.l.z - 0.0012);
    s /= 12;
  }
  if (water) {
    float o = sin(v.p.x * 7 + t * 1.1) + sin(v.p.z * 9 - t * 0.9) + sin((v.p.x + v.p.z) * 6 + t * 0.7);
    n = normalize(float3(cos(v.p.x * 7 + t * 1.1) * 0.09, 1, cos(v.p.z * 9 - t * 0.9) * 0.09)); a *= 0.86 + 0.07 * o;
  }
  float w = saturate((dot(n, e.sun.xyz) + 0.22) / 1.22), b = e.lantern.w;
  float3 c = a * (mix(e.floor_light.rgb, e.sky.rgb, n.y * 0.5 + 0.5) + e.warmth.rgb * w * w * mix(0.12, 1.0, s) * 0.62);
  float3 f = e.lantern.xyz - v.p; float d = dot(f, f);
  c += a * float3(2.6, 1.35, 0.5) * b * saturate(dot(n, normalize(f)) * 0.6 + 0.4) / (1 + d * 1.6);
  c += e.sky.rgb * pow(1 - max(dot(n, view_dir), 0.0), 3.0) * 0.1;
  if (water) { // shows the bottom and the koi, except where the sun glints or at grazing angles
    float h = pow(max(dot(n, normalize(e.sun.xyz + view_dir)), 0.0), 90.0) * 0.8 * s;
    c += e.warmth.rgb * h + e.sky.rgb * 0.12; alpha = saturate(0.3 + 0.5 * pow(1 - max(dot(n, view_dir), 0.0), 3.0) + h);
  }
  c += a * v.c.a * (b * 2.2 + 0.25);
  if (cloud) c = mix(c, e.sky.rgb + e.warmth.rgb * 0.28, 0.35);
  c = c * (1 + c * 0.06) / (1 + c * 0.34);
  return float4(pow(saturate(c), 1 / 2.2) * alpha, alpha);
}

// the card's sky
struct Full { float4 pos [[position]]; float2 uv; };
vertex Full full_v(uint i [[vertex_id]]) { float2 p = float2((i << 1) & 2, i & 2); Full o; o.pos = float4(p * 2 - 1, 1, 1); o.uv = float2(p.x, 1 - p.y); return o; }
fragment float4 sky_f(Full v [[stage_in]], constant Scene &e [[buffer(1)]]) { return float4(mix(e.above.rgb, e.below.rgb, saturate(v.uv.y / 0.78)), 1); }

// the soft shadow below the island
struct Ground { float4 pos [[position]]; float2 v; };
vertex Ground ground_v(uint i [[vertex_id]], constant Scene &e [[buffer(1)]]) { float2 p = float2(i & 1, i >> 1) * 2 - 1; Ground o; o.pos = e.view * float4(p.x * 6, -2.7, p.y * 6, 1); o.v = p; return o; }
fragment float4 ground_f(Ground v [[stage_in]], constant Scene &e [[buffer(1)]]) { float a = e.background.w * (1 - smoothstep(0.12, 1.0, length(v.v))); return float4(float3(0.1, 0.08, 0.2) * a, a); }

// fireflies at night, petals when it blooms
struct Glow { float4 p, c; };
struct Speck { float4 pos [[position]]; float side [[point_size]]; float4 c; };
vertex Speck speck_v(uint i [[vertex_id]], constant Glow *b [[buffer(0)]], constant Scene &e [[buffer(1)]]) { Speck o; o.pos = e.view * float4(b[i].p.xyz, 1); o.side = b[i].p.w * e.size.w; o.c = b[i].c; return o; }
fragment float4 speck_f(Speck v [[stage_in]], float2 p [[point_coord]]) { float a = v.c.a * (1 - smoothstep(0.25, 1.0, length(p - 0.5) * 2)); return float4(v.c.rgb * a, a); }

// rounded corners and conversion to luma and chroma
static float3 card(float2 uv, texture2d<float> t, constant Scene &e) {
  constexpr sampler smp(filter::linear, address::clamp_to_edge);
  float2 m = e.size.xy, r = float2(e.size.z), q = abs(uv * m - m * 0.5) - m * 0.5 + r;
  float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r.x, noise = fract(sin(dot(uv * m, float2(12.98, 78.23))) * 43758.5) - 0.5;
  return mix(e.background.rgb, t.sample(smp, uv).rgb + noise / 255, saturate(0.5 - d));
}
fragment float luma_f(Full v [[stage_in]], constant Scene &e [[buffer(1)]], texture2d<float> t [[texture(0)]]) { return dot(card(v.uv, t, e), float3(0.299, 0.587, 0.114)); }
fragment float2 chroma_f(Full v [[stage_in]], constant Scene &e [[buffer(1)]], texture2d<float> t [[texture(0)]]) {
  float3 c = card(v.uv, t, e); float y = dot(c, float3(0.299, 0.587, 0.114)); return float2((c.b - y) / 1.772, (c.r - y) / 1.402) + 0.5;
}
