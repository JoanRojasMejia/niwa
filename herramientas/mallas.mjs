// Saca las mallas del bonsái (isla, árbol en 21 edades, flores, peces, nubes y agua) desde el generador en JavaScript.
// Uso: node herramientas/mallas.mjs [ruta a bonsai.js]. Solo hace falta si cambia la forma; los .bin ya vienen en recursos/.
import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib"; import { fileURLToPath } from "node:url";
const aqui = path.dirname(fileURLToPath(import.meta.url)), sale = path.join(aqui, "../recursos/bonsai");
const js = fs.readFileSync(process.argv[2] || path.join(aqui, "../../web/bonsai.js"), "utf8"), marca = "return {\n    poner";
if (js.split(marca).length !== 2) throw new Error("bonsai.js cambió: revisar la marca");
const caja = {}; new Function("window", "matchMedia", "document", js.replace(marca, "return { arbol, jardin, florecitas, agua, koi, nube, C, LUZ, plano, ESTANQUE, FAROL, SITIOS,\n    poner"))(caja, () => ({ matches: false }), {});
const B = caja.Bonsai; let peso = 0, tope = 0;
// vértices, índices; por vértice: posición i16 x4 (1/4096), normal i8 x4, color u8 x4 (el cuarto es cuánto brilla, sobre 4)
function guardar(nombre, m, extra = Buffer.alloc(0)) {
  const n = m.v.length / 10, b = Buffer.alloc(8 + n * 16 + m.i.length * 4); b.writeUInt32LE(n, 0); b.writeUInt32LE(m.i.length, 4);
  for (let i = 0; i < n; i++) {
    const v = m.v.slice(i * 10, i * 10 + 10), o = 8 + i * 16, l = Math.hypot(v[3], v[4], v[5]) || 1; tope = Math.max(tope, ...v.slice(6, 9)); if (v[9] > 4 || Math.max(...v.slice(0, 3).map(Math.abs)) >= 8) throw new Error(nombre + ": dato fuera de rango");
    for (let e = 0; e < 3; e++) { b.writeInt16LE(Math.round(v[e] * 4096), o + e * 2); b.writeInt8(Math.round(v[3 + e] / l * 127), o + 8 + e); b.writeUInt8(Math.round(Math.min(1, v[6 + e]) * 255), o + 12 + e); }
    b.writeUInt8(Math.round(v[9] / 4 * 255), o + 15);
  }
  m.i.forEach((x, k) => b.writeUInt32LE(x, 8 + n * 16 + k * 4));
  const z = zlib.deflateRawSync(Buffer.concat([b, extra]), { level: 9 }); peso += z.length; fs.writeFileSync(path.join(sale, nombre + ".bin"), z); console.log(nombre, n, m.i.length / 3);
}
guardar("isla", B.jardin()); for (let k = 0; k <= 20; k++) guardar("arbol" + k, B.arbol(k / 20, 0));
const hasta = Buffer.alloc(31 * 4); for (let n = 0; n <= 30; n++) hasta.writeUInt32LE(B.florecitas(n).i.length, n * 4);
guardar("flores", B.florecitas(30), hasta); guardar("agua", B.agua()); for (const k of [0, 1, 2]) guardar("pez" + (k + 1), B.koi(k)); guardar("nube1", B.nube(3)); guardar("nube2", B.nube(8));
console.log("estanque", B.ESTANQUE, "farol", B.FAROL, "sitios", B.SITIOS.length, "color más alto", tope.toFixed(2), (peso / 1e6).toFixed(1) + " MB");
for (const k of ["alba", "dia", "tarde", "noche"]) console.log(k, B.plano(B.LUZ[k]).map((x) => +x.toFixed(4)).join(","));
