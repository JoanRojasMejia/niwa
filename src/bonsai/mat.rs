//! Lo justo de matrices (por columnas, como las pide Metal) y de curvas.
pub type V3 = [f32; 3];
pub type M4 = [f32; 16];

pub fn menos(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn punto(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cruz(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn uni(a: V3) -> V3 { let l = punto(a, a).sqrt().max(1e-9); [a[0] / l, a[1] / l, a[2] / l] }
pub fn mezcla(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn suave(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }

pub fn por(a: &M4, b: &M4) -> M4 { std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b[i / 4 * 4 + k]).sum()) }

pub fn mirar(ojo: V3, a: V3) -> M4 {
    let z = uni(menos(ojo, a)); let x = uni(cruz([0., 1., 0.], z)); let y = cruz(z, x);
    [x[0], y[0], z[0], 0., x[1], y[1], z[1], 0., x[2], y[2], z[2], 0., -punto(x, ojo), -punto(y, ojo), -punto(z, ojo), 1.]
}
/// Perspectiva con la profundidad de 0 a 1. `dx` y `dy` corren el centro para dejarle sitio al saludo.
pub fn lente(f: f32, aspecto: f32, cerca: f32, lejos: f32, dx: f32, dy: f32) -> M4 {
    let k = 1. / (f / 2.).tan();
    [k / aspecto, 0., 0., 0., 0., k, 0., 0., -dx, -dy, lejos / (cerca - lejos), -1., 0., 0., lejos * cerca / (cerca - lejos), 0.]
}
pub fn plano(r: f32, cerca: f32, lejos: f32) -> M4 {
    [1. / r, 0., 0., 0., 0., 1. / r, 0., 0., 0., 0., -1. / (lejos - cerca), 0., 0., 0., -cerca / (lejos - cerca), 1.]
}
pub fn lugar(x: f32, y: f32, z: f32, giro: f32, s: f32) -> M4 {
    let (n, c) = (giro.sin() * s, giro.cos() * s);
    [c, 0., -n, 0., 0., s, 0., 0., n, 0., c, 0., x, y, z, 1.]
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn ver(m: &M4, p: V3) -> V3 { let f = |i: usize| m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i]; [f(0) / f(3), f(1) / f(3), f(2) / f(3)] }
    #[test]
    fn la_profundidad_va_de_cero_a_uno() {
        let m = lente(0.36, 2., 5., 90., 0., 0.);
        assert!(ver(&m, [0., 0., -5.])[2].abs() < 1e-5 && (ver(&m, [0., 0., -90.])[2] - 1.).abs() < 1e-5);
        let o = plano(5.6, 1., 30.);
        assert!(ver(&o, [0., 0., -1.])[2].abs() < 1e-5 && (ver(&o, [0., 0., -30.])[2] - 1.).abs() < 1e-5);
    }
    #[test]
    fn lo_que_se_mira_queda_en_el_centro() {
        let m = por(&lente(0.36, 1.5, 5., 90., 0., 0.), &mirar([10., 8., 10.], [0., 1., 0.]));
        let p = ver(&m, [0., 1., 0.]);
        assert!(p[0].abs() < 1e-5 && p[1].abs() < 1e-5);
    }
}
