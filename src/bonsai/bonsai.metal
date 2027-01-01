// El bonsái: isla y árbol con sombra, agua, nubes, luciérnagas y pétalos.
// Al final la imagen pasa a dos planos (brillo y color), que es lo que GPUI sabe mostrar sin copiarla.
#include <metal_stdlib>
using namespace metal;

struct Punto { short4 p; char4 n; uchar4 c; };
struct Escena {
  float4x4 vista, luz;
  float4 sol, calor, cielo, suelo, farol, ojo; // ojo.w: tiempo; farol.w: brillo del farol
  float4 arriba, abajo, fondo;                 // colores de la tarjeta y de lo que queda detrás de sus esquinas
  float4 medida;                               // ancho, alto, radio de las esquinas, tamaño de un punto
};
struct Pieza { float4x4 lugar; float viento, tipo; float2 nada; };
struct Paso { float4 pos [[position]]; float3 p, n, l; float4 c; };

static float3 mecer(float3 w, float viento, float t) {
  float k = max(w.y - 1.5, 0.0) * max(viento, 0.0);
  w.x += sin(t * 1.1 + w.y * 1.2 + w.z * 0.8) * k * 0.014;
  w.z += cos(t * 0.9 + w.y + w.x * 0.9) * k * 0.01;
  w.y += sin(t * 2.3 + w.x * 5.0 + w.z * 4.0) * k * 0.003;
  return w;
}

// los koi (viento negativo) ondulan el cuerpo, más en la cola
static float3 nadar(float3 p, float viento, float t) {
  if (viento < 0) p.z += p.x * p.x * 1.2 + sin(t * 4.6 + p.x * 13 - viento * 2) * (0.033 - 0.03 * smoothstep(-0.24, 0.1, p.x));
  return p;
}

vertex Paso pieza_v(uint i [[vertex_id]], const device Punto *v [[buffer(0)]], constant Escena &e [[buffer(1)]], constant Pieza &q [[buffer(2)]]) {
  float3 w = mecer((q.lugar * float4(nadar(float3(v[i].p.xyz) / 4096.0, q.viento, e.ojo.w), 1)).xyz, q.viento, e.ojo.w);
  float3 n = (q.lugar * float4(float3(v[i].n.xyz) / 127.0, 0)).xyz;
  float4 l = e.luz * float4(w + normalize(n) * 0.035, 1);
  Paso o; o.pos = e.vista * float4(w, 1); o.p = w; o.n = n; o.l = float3(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5, l.z);
  o.c = float4(v[i].c) / 255.0; o.c.a *= 4.0; return o;
}
vertex float4 sombra_v(uint i [[vertex_id]], const device Punto *v [[buffer(0)]], constant Escena &e [[buffer(1)]], constant Pieza &q [[buffer(2)]]) {
  return e.luz * float4(mecer((q.lugar * float4(nadar(float3(v[i].p.xyz) / 4096.0, q.viento, e.ojo.w), 1)).xyz, q.viento, e.ojo.w), 1);
}

constant float2 DISCO[12] = {{-.33,-.41},{.55,-.2},{-.7,.28},{.12,.62},{.87,.42},{-.18,.05},{.3,-.83},{-.88,-.35},{-.45,.83},{.48,.2},{.05,-.35},{-.6,-.78}};

fragment float4 pieza_f(Paso v [[stage_in]], constant Escena &e [[buffer(1)]], constant Pieza &q [[buffer(2)]], depth2d<float> mapa [[texture(0)]]) {
  constexpr sampler lee(filter::linear, address::clamp_to_edge, compare_func::less_equal);
  float3 n = normalize(v.n), ver = normalize(e.ojo.xyz - v.p), a = v.c.rgb; float t = e.ojo.w, s = 1, opaco = 1; bool agua = q.tipo > 0.5 && q.tipo < 1.5, nube = q.tipo > 1.5;
  if (!nube) {
    float g = fract(sin(dot(v.pos.xy, float2(12.98, 78.23))) * 43758.5) * 6.283, cg = cos(g), sg = sin(g); float2x2 r(float2(cg, sg), float2(-sg, cg)); s = 0;
    for (int i = 0; i < 12; i++) s += mapa.sample_compare(lee, v.l.xy + r * DISCO[i] * 0.0032, v.l.z - 0.0012);
    s /= 12;
  }
  if (agua) {
    float o = sin(v.p.x * 7 + t * 1.1) + sin(v.p.z * 9 - t * 0.9) + sin((v.p.x + v.p.z) * 6 + t * 0.7);
    n = normalize(float3(cos(v.p.x * 7 + t * 1.1) * 0.09, 1, cos(v.p.z * 9 - t * 0.9) * 0.09)); a *= 0.86 + 0.07 * o;
  }
  float w = saturate((dot(n, e.sol.xyz) + 0.22) / 1.22), b = e.farol.w;
  float3 c = a * (mix(e.suelo.rgb, e.cielo.rgb, n.y * 0.5 + 0.5) + e.calor.rgb * w * w * mix(0.12, 1.0, s) * 0.62);
  float3 f = e.farol.xyz - v.p; float d = dot(f, f);
  c += a * float3(2.6, 1.35, 0.5) * b * saturate(dot(n, normalize(f)) * 0.6 + 0.4) / (1 + d * 1.6);
  c += e.cielo.rgb * pow(1 - max(dot(n, ver), 0.0), 3.0) * 0.1;
  if (agua) { // deja ver el fondo y los koi, menos donde brilla el sol o se mira de lado
    float h = pow(max(dot(n, normalize(e.sol.xyz + ver)), 0.0), 90.0) * 0.8 * s;
    c += e.calor.rgb * h + e.cielo.rgb * 0.12; opaco = saturate(0.3 + 0.5 * pow(1 - max(dot(n, ver), 0.0), 3.0) + h);
  }
  c += a * v.c.a * (b * 2.2 + 0.25);
  if (nube) c = mix(c, e.cielo.rgb + e.calor.rgb * 0.28, 0.35);
  c = c * (1 + c * 0.06) / (1 + c * 0.34);
  return float4(pow(saturate(c), 1 / 2.2) * opaco, opaco);
}

// el cielo de la tarjeta
struct Lleno { float4 pos [[position]]; float2 uv; };
vertex Lleno lleno_v(uint i [[vertex_id]]) { float2 p = float2((i << 1) & 2, i & 2); Lleno o; o.pos = float4(p * 2 - 1, 1, 1); o.uv = float2(p.x, 1 - p.y); return o; }
fragment float4 cielo_f(Lleno v [[stage_in]], constant Escena &e [[buffer(1)]]) { return float4(mix(e.arriba.rgb, e.abajo.rgb, saturate(v.uv.y / 0.78)), 1); }

// la sombra suave que la isla deja debajo
struct Piso { float4 pos [[position]]; float2 v; };
vertex Piso piso_v(uint i [[vertex_id]], constant Escena &e [[buffer(1)]]) { float2 p = float2(i & 1, i >> 1) * 2 - 1; Piso o; o.pos = e.vista * float4(p.x * 6, -2.7, p.y * 6, 1); o.v = p; return o; }
fragment float4 piso_f(Piso v [[stage_in]], constant Escena &e [[buffer(1)]]) { float a = e.fondo.w * (1 - smoothstep(0.12, 1.0, length(v.v))); return float4(float3(0.1, 0.08, 0.2) * a, a); }

// luciérnagas de noche, pétalos cuando florece
struct Brillo { float4 p, c; };
struct Mota { float4 pos [[position]]; float lado [[point_size]]; float4 c; };
vertex Mota mota_v(uint i [[vertex_id]], constant Brillo *b [[buffer(0)]], constant Escena &e [[buffer(1)]]) { Mota o; o.pos = e.vista * float4(b[i].p.xyz, 1); o.lado = b[i].p.w * e.medida.w; o.c = b[i].c; return o; }
fragment float4 mota_f(Mota v [[stage_in]], float2 p [[point_coord]]) { float a = v.c.a * (1 - smoothstep(0.25, 1.0, length(p - 0.5) * 2)); return float4(v.c.rgb * a, a); }

// esquinas redondas y paso a brillo y color
static float3 tarjeta(float2 uv, texture2d<float> t, constant Escena &e) {
  constexpr sampler lee(filter::linear, address::clamp_to_edge);
  float2 m = e.medida.xy, r = float2(e.medida.z), q = abs(uv * m - m * 0.5) - m * 0.5 + r;
  float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r.x, ruido = fract(sin(dot(uv * m, float2(12.98, 78.23))) * 43758.5) - 0.5;
  return mix(e.fondo.rgb, t.sample(lee, uv).rgb + ruido / 255, saturate(0.5 - d));
}
fragment float brillo_f(Lleno v [[stage_in]], constant Escena &e [[buffer(1)]], texture2d<float> t [[texture(0)]]) { return dot(tarjeta(v.uv, t, e), float3(0.299, 0.587, 0.114)); }
fragment float2 color_f(Lleno v [[stage_in]], constant Escena &e [[buffer(1)]], texture2d<float> t [[texture(0)]]) {
  float3 c = tarjeta(v.uv, t, e); float y = dot(c, float3(0.299, 0.587, 0.114)); return float2((c.b - y) / 1.772, (c.r - y) / 1.402) + 0.5;
}
