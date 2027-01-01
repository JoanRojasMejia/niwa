// Exports the bonsai meshes (island, tree at 21 ages, flowers, fish, clouds and water) from the JavaScript generator.
// Usage: node tools/meshes.mjs [path to bonsai.js]. Only needed if the shape changes; the .bin files already come in assets/.
import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib"; import { fileURLToPath } from "node:url";
const here = path.dirname(fileURLToPath(import.meta.url)), out = path.join(here, "../assets/bonsai");
const js = fs.readFileSync(process.argv[2] || path.join(here, "../../web/bonsai.js"), "utf8"), marker = "return {\n    poner";
if (js.split(marker).length !== 2) throw new Error("bonsai.js changed: check the marker");
const sandbox = {}; new Function("window", "matchMedia", "document", js.replace(marker, "return { arbol, jardin, florecitas, agua, koi, nube, C, LUZ, plano, ESTANQUE, FAROL, SITIOS,\n    poner"))(sandbox, () => ({ matches: false }), {});
const B = sandbox.Bonsai; let bytes = 0, max = 0;
// vertices, indices; per vertex: position i16 x4 (1/4096), normal i8 x4, color u8 x4 (the fourth is how much it glows, over 4)
function save(name, m, extra = Buffer.alloc(0)) {
  const n = m.v.length / 10, b = Buffer.alloc(8 + n * 16 + m.i.length * 4); b.writeUInt32LE(n, 0); b.writeUInt32LE(m.i.length, 4);
  for (let i = 0; i < n; i++) {
    const v = m.v.slice(i * 10, i * 10 + 10), o = 8 + i * 16, l = Math.hypot(v[3], v[4], v[5]) || 1; max = Math.max(max, ...v.slice(6, 9)); if (v[9] > 4 || Math.max(...v.slice(0, 3).map(Math.abs)) >= 8) throw new Error(name + ": value out of range");
    for (let e = 0; e < 3; e++) { b.writeInt16LE(Math.round(v[e] * 4096), o + e * 2); b.writeInt8(Math.round(v[3 + e] / l * 127), o + 8 + e); b.writeUInt8(Math.round(Math.min(1, v[6 + e]) * 255), o + 12 + e); }
    b.writeUInt8(Math.round(v[9] / 4 * 255), o + 15);
  }
  m.i.forEach((x, k) => b.writeUInt32LE(x, 8 + n * 16 + k * 4));
  const z = zlib.deflateRawSync(Buffer.concat([b, extra]), { level: 9 }); bytes += z.length; fs.writeFileSync(path.join(out, name + ".bin"), z); console.log(name, n, m.i.length / 3);
}
save("island", B.jardin()); for (let k = 0; k <= 20; k++) save("tree" + k, B.arbol(k / 20, 0));
const until = Buffer.alloc(31 * 4); for (let n = 0; n <= 30; n++) until.writeUInt32LE(B.florecitas(n).i.length, n * 4);
save("flowers", B.florecitas(30), until); save("water", B.agua()); for (const k of [0, 1, 2]) save("fish" + (k + 1), B.koi(k)); save("cloud1", B.nube(3)); save("cloud2", B.nube(8));
console.log("pond", B.ESTANQUE, "lantern", B.FAROL, "sites", B.SITIOS.length, "highest color", max.toFixed(2), (bytes / 1e6).toFixed(1) + " MB");
for (const k of ["alba", "dia", "tarde", "noche"]) console.log(k, B.plano(B.LUZ[k]).map((x) => +x.toFixed(4)).join(","));
