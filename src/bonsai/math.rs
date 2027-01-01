//! Just enough matrices (column-major, as Metal expects) and easing curves.
pub type V3 = [f32; 3];
pub type M4 = [f32; 16];

pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn normalize(a: V3) -> V3 { let l = dot(a, a).sqrt().max(1e-9); [a[0] / l, a[1] / l, a[2] / l] }
pub fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }

pub fn mul(a: &M4, b: &M4) -> M4 { std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b[i / 4 * 4 + k]).sum()) }

pub fn look_at(eye: V3, a: V3) -> M4 {
    let z = normalize(sub(eye, a)); let x = normalize(cross([0., 1., 0.], z)); let y = cross(z, x);
    [x[0], y[0], z[0], 0., x[1], y[1], z[1], 0., x[2], y[2], z[2], 0., -dot(x, eye), -dot(y, eye), -dot(z, eye), 1.]
}
/// Perspective with depth from 0 to 1. `dx` and `dy` shift the center to leave room for the greeting.
pub fn lens(f: f32, aspect: f32, near: f32, far: f32, dx: f32, dy: f32) -> M4 {
    let k = 1. / (f / 2.).tan();
    [k / aspect, 0., 0., 0., 0., k, 0., 0., -dx, -dy, far / (near - far), -1., 0., 0., far * near / (near - far), 0.]
}
pub fn flat(r: f32, near: f32, far: f32) -> M4 {
    [1. / r, 0., 0., 0., 0., 1. / r, 0., 0., 0., 0., -1. / (far - near), 0., 0., 0., -near / (far - near), 1.]
}
pub fn place(x: f32, y: f32, z: f32, turn: f32, s: f32) -> M4 {
    let (n, c) = (turn.sin() * s, turn.cos() * s);
    [c, 0., -n, 0., 0., s, 0., 0., n, 0., c, 0., x, y, z, 1.]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project(m: &M4, p: V3) -> V3 { let f = |i: usize| m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i]; [f(0) / f(3), f(1) / f(3), f(2) / f(3)] }
    #[test]
    fn depth_goes_from_zero_to_one() {
        let m = lens(0.36, 2., 5., 90., 0., 0.);
        assert!(project(&m, [0., 0., -5.])[2].abs() < 1e-5 && (project(&m, [0., 0., -90.])[2] - 1.).abs() < 1e-5);
        let o = flat(5.6, 1., 30.);
        assert!(project(&o, [0., 0., -1.])[2].abs() < 1e-5 && (project(&o, [0., 0., -30.])[2] - 1.).abs() < 1e-5);
    }
    #[test]
    fn the_target_is_centered() {
        let m = mul(&lens(0.36, 1.5, 5., 90., 0., 0.), &look_at([10., 8., 10.], [0., 1., 0.]));
        let p = project(&m, [0., 1., 0.]);
        assert!(p[0].abs() < 1e-5 && p[1].abs() < 1e-5);
    }
}
