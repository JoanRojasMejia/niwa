//! La tarjeta del bonsái: pide los cuadros al motor en otro hilo y responde al ratón.
use super::{mat::{mezcla, V3}, motor::{luz, Cuadro, Imagen, Luz, Momento, Motor}};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, time::{Duration, Instant}};

const QUIETO: Duration = Duration::from_millis(33); // mientras nadie lo toca, 30 cuadros por segundo

pub struct Bonsai {
    motor: Option<Motor>,
    imagen: Option<Imagen>,
    fallo: Option<String>,
    caja: Rc<Cell<Bounds<Pixels>>>,
    pub anio: f32,
    pub flores: usize,
    pub momento: Momento,
    visible: bool,
    luz: Option<Luz>,
    giro: f32, vel: f32, alza: f32, acerco: f32, meta: f32,
    agarra: Option<Point<Pixels>>,
    inicio: Instant,
    ultimo: Instant,
    turno: usize,
    espera: bool,
    pub cuadros: usize,
    pub tardo: Duration,
}

impl Bonsai {
    pub fn nuevo(momento: Momento, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let t = Instant::now();
        cx.spawn_in(w, async move |yo, cx| {
            let m = cx.background_spawn(async { Motor::nuevo() }).await;
            let _ = yo.update_in(cx, |b, w, cx| { match m { Ok(m) => b.motor = Some(m), Err(e) => { eprintln!("Bonsái: {e}"); b.fallo = Some(e) } } b.pedir(w, cx); cx.notify(); });
        }).detach();
        cx.observe_window_activation(w, |b, w, cx| b.pedir(w, cx)).detach();
        Self { motor: None, imagen: None, fallo: None, caja: Rc::default(), anio: 0., flores: 0, momento, visible: true, luz: None, giro: 0., vel: 0., alza: 0., acerco: 1., meta: 1., agarra: None, inicio: t, ultimo: t, turno: 0, espera: false, cuadros: 0, tardo: Duration::ZERO }
    }
    pub fn ver(&mut self, si: bool, w: &mut Window, cx: &mut Context<Self>) { if self.visible != si { self.visible = si; if si { self.pedir(w, cx); } } }
    pub fn listo(&self) -> bool { self.imagen.is_some() }
    fn acercar(&mut self, z: f32, w: &mut Window, cx: &mut Context<Self>) { self.meta = z.clamp(1., 3.4); self.pedir(w, cx); }

    /// Hace falta otro cuadro ya mismo, sin esperar.
    fn movida(&self) -> bool { self.agarra.is_some() || self.vel.abs() > 1e-3 || (self.acerco - self.meta).abs() > 1e-3 || self.luz.is_some_and(|l| l.iter().zip(luz(self.momento)).any(|(a, b)| (a - b).abs() > 4e-3)) }

    pub fn pedir(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.visible || (self.imagen.is_some() && !w.is_window_active() && !self.movida()) { return; }
        let (s, e) = (self.caja.get().size, w.scale_factor());
        let par = |x: Pixels| ((f32::from(x) * e / 2.).round() as usize * 2).min(8192);
        let (ancho, alto) = (par(s.width), par(s.height));
        if ancho < 16 || alto < 16 { return; }
        let Some(mut motor) = self.motor.take() else { self.espera = true; return };
        self.espera = false;
        let quieto = cx.reduce_motion();
        let dt = self.ultimo.elapsed().as_secs_f32().min(0.1);
        self.ultimo = Instant::now();
        if self.agarra.is_none() { self.giro += self.vel * dt * 20.; self.vel *= 0.93f32.powf(dt * 60.); }
        self.acerco = if quieto { self.meta } else { mezcla(self.acerco, self.meta, (dt * 12.).min(1.)) };
        if self.meta == 1. { self.alza *= (1. - dt * 6.).max(0.); }
        let va = luz(self.momento);
        let l = match self.luz { Some(a) if !quieto => std::array::from_fn(|i| mezcla(a[i], va[i], (dt * 3.5).min(1.))), _ => va };
        self.luz = Some(l);
        let fondo: V3 = [0x15 as f32 / 255., 0x14 as f32 / 255., 0x1e as f32 / 255.];
        let q = Cuadro { ancho, alto, radio: 28. * e, fondo, luz: l, anio: self.anio, flores: self.flores, giro: self.giro, alza: self.alza, acerco: self.acerco, tiempo: self.inicio.elapsed().as_secs_f32(), quieto };
        cx.spawn_in(w, async move |yo, cx| {
            let (motor, r, tardo) = cx.background_spawn(async move { let t = Instant::now(); let r = motor.dibujar(&q); (motor, r, t.elapsed()) }).await;
            let _ = yo.update_in(cx, |b, w, cx| {
                b.motor = Some(motor);
                match r { Ok(i) => b.imagen = Some(i), Err(e) => { eprintln!("Bonsái: {e}"); b.fallo = Some(e); return; } }
                (b.cuadros, b.tardo) = (b.cuadros + 1, b.tardo + tardo);
                cx.notify();
                if b.espera || b.movida() { let yo = cx.weak_entity(); w.on_next_frame(move |w, cx| { let _ = yo.update(cx, |b, cx| b.pedir(w, cx)); }); }
                else if !quieto { b.luego(w, cx); }
            });
        }).detach();
    }
    fn luego(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.turno += 1;
        let (n, falta) = (self.turno, QUIETO.saturating_sub(self.ultimo.elapsed()));
        cx.spawn_in(w, async move |yo, cx| { cx.background_executor().timer(falta).await; let _ = yo.update_in(cx, |b, w, cx| if b.turno == n && b.motor.is_some() { b.pedir(w, cx) }); }).detach();
    }
}

impl Render for Bonsai {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (caja, yo) = (self.caja.clone(), cx.weak_entity());
        let l = luz(self.momento);
        let c = |i: usize| Rgba { r: l[i], g: l[i + 1], b: l[i + 2], a: 1. };
        let _ = w;
        div().id("bonsai").debug_selector(|| "bonsai".into()).relative().size_full().cursor(if self.agarra.is_some() { CursorStyle::ClosedHand } else { CursorStyle::OpenHand })
            .when(self.imagen.is_none(), |d| d.rounded(px(28.)).bg(linear_gradient(180., linear_color_stop(c(13), 0.), linear_color_stop(c(16), 0.78))))
            .child(canvas(move |b, w, cx| if caja.replace(b).size != b.size { let yo = yo.clone(); w.defer(cx, move |w, cx| { let _ = yo.update(cx, |b, cx| b.pedir(w, cx)); }); }, |_, _, _, _| {}).absolute().size_full())
            .children(self.imagen.as_ref().map(|i| surface(i.0.clone()).object_fit(ObjectFit::Fill).absolute().size_full()))
            .on_mouse_down(MouseButton::Left, cx.listener(|b, e: &MouseDownEvent, w, cx| { if e.click_count == 2 { b.acercar(if b.meta > 1.03 { 1. } else { 2.3 }, w, cx); } b.agarra = Some(e.position); b.vel = 0.; cx.notify(); }))
            .on_mouse_move(cx.listener(|b, e: &MouseMoveEvent, w, cx| {
                let Some(a) = b.agarra else { return };
                if e.pressed_button != Some(MouseButton::Left) { b.agarra = None; return; }
                let (d, k) = (e.position - a, 0.007 / b.acerco.sqrt());
                b.agarra = Some(e.position); b.giro -= f32::from(d.x) * k; b.vel = -f32::from(d.x) * k;
                if b.meta > 1.03 { b.alza = (b.alza + f32::from(d.y) * 0.005).clamp(-0.3, 0.75); }
                b.pedir(w, cx);
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|b, _: &MouseUpEvent, w, cx| { b.agarra = None; b.pedir(w, cx); cx.notify(); }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|b, _: &MouseUpEvent, _, _| b.agarra = None))
            .on_pinch(cx.listener(|b, e: &PinchEvent, w, cx| { let z = b.meta * (1. + e.delta); b.acercar(if z < 1.05 && e.delta < 0. { 1. } else { z }, w, cx); }))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use core::prelude::v1::test;

    #[gpui::test]
    fn se_gira_con_el_raton_y_el_doble_clic_acerca(cx: &mut TestAppContext) {
        let (b, cx) = cx.add_window_view(|w, cx| Bonsai::nuevo(Momento::Dia, w, cx));
        cx.run_until_parked();
        let (c, nada) = (cx.debug_bounds("bonsai").unwrap().center(), Modifiers::default());
        cx.simulate_mouse_down(c, MouseButton::Left, nada);
        cx.simulate_mouse_move(c + point(px(100.), px(40.)), MouseButton::Left, nada);
        cx.simulate_mouse_up(c + point(px(100.), px(40.)), MouseButton::Left, nada);
        b.read_with(cx, |b, _| { assert!(b.giro < -0.5, "giró {}", b.giro); assert_eq!(b.alza, 0., "de lejos no se inclina"); assert!(b.agarra.is_none()); });
        let doble = |cx: &mut VisualTestContext| { cx.simulate_event(MouseDownEvent { position: c, button: MouseButton::Left, click_count: 2, ..Default::default() }); cx.simulate_mouse_up(c, MouseButton::Left, nada); };
        doble(cx);
        assert_eq!(b.read_with(cx, |b, _| b.meta), 2.3);
        doble(cx);
        assert_eq!(b.read_with(cx, |b, _| b.meta), 1.);
    }
}
