//! The bonsai card: asks the renderer for frames on another thread and responds to the mouse.
use super::{math::{mix, V3}, renderer::{light, Frame, Bitmap, Light, Moment, Renderer}};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, time::{Duration, Instant}};

const IDLE: Duration = Duration::from_millis(33); // 30 frames per second while nobody touches it

pub struct Bonsai {
    engine: Option<Renderer>,
    image: Option<Bitmap>,
    failure: Option<String>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    pub year: f32,
    pub flowers: usize,
    pub moment: Moment,
    visible: bool,
    light: Option<Light>,
    turn: f32, speed: f32, tilt: f32, zoom: f32, target_zoom: f32,
    grab: Option<Point<Pixels>>,
    started: Instant,
    last: Instant,
    ticket: usize,
    wait: bool,
    pub frames: usize,
    pub took: Duration,
}

impl Bonsai {
    pub fn new(moment: Moment, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let t = Instant::now();
        cx.spawn_in(w, async move |this, cx| {
            let m = cx.background_spawn(async { Renderer::new() }).await;
            let _ = this.update_in(cx, |b, w, cx| { match m { Ok(m) => b.engine = Some(m), Err(e) => { eprintln!("Bonsai: {e}"); b.failure = Some(e) } } b.request(w, cx); cx.notify(); });
        }).detach();
        cx.observe_window_activation(w, |b, w, cx| b.request(w, cx)).detach();
        Self { engine: None, image: None, failure: None, bounds: Rc::default(), year: 0., flowers: 0, moment, visible: true, light: None, turn: 0., speed: 0., tilt: 0., zoom: 1., target_zoom: 1., grab: None, started: t, last: t, ticket: 0, wait: false, frames: 0, took: Duration::ZERO }
    }
    pub fn set_visible(&mut self, on: bool, w: &mut Window, cx: &mut Context<Self>) { if self.visible != on { self.visible = on; if on { self.request(w, cx); } } }
    pub fn ready(&self) -> bool { self.image.is_some() }
    fn zoom_by(&mut self, z: f32, w: &mut Window, cx: &mut Context<Self>) { self.target_zoom = z.clamp(1., 3.4); self.request(w, cx); }

    /// Another frame is needed right away, without waiting.
    fn is_moving(&self) -> bool { self.grab.is_some() || self.speed.abs() > 1e-3 || (self.zoom - self.target_zoom).abs() > 1e-3 || self.light.is_some_and(|l| l.iter().zip(light(self.moment)).any(|(a, b)| (a - b).abs() > 4e-3)) }

    pub fn request(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.visible || (self.image.is_some() && !w.is_window_active() && !self.is_moving()) { return; }
        let (s, e) = (self.bounds.get().size, w.scale_factor());
        let even = |x: Pixels| ((f32::from(x) * e / 2.).round() as usize * 2).min(8192);
        let (width, height) = (even(s.width), even(s.height));
        if width < 16 || height < 16 { return; }
        let Some(mut engine) = self.engine.take() else { self.wait = true; return };
        self.wait = false;
        let reduce_motion = cx.reduce_motion();
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        if self.grab.is_none() { self.turn += self.speed * dt * 20.; self.speed *= 0.93f32.powf(dt * 60.); }
        self.zoom = if reduce_motion { self.target_zoom } else { mix(self.zoom, self.target_zoom, (dt * 12.).min(1.)) };
        if self.target_zoom == 1. { self.tilt *= (1. - dt * 6.).max(0.); }
        let target_light = light(self.moment);
        let l = match self.light { Some(a) if !reduce_motion => std::array::from_fn(|i| mix(a[i], target_light[i], (dt * 3.5).min(1.))), _ => target_light };
        self.light = Some(l);
        let background: V3 = [0x15 as f32 / 255., 0x14 as f32 / 255., 0x1e as f32 / 255.];
        let q = Frame { width, height, radius: 28. * e, background, light: l, year: self.year, flowers: self.flowers, turn: self.turn, tilt: self.tilt, zoom: self.zoom, elapsed: self.started.elapsed().as_secs_f32(), reduce_motion };
        cx.spawn_in(w, async move |this, cx| {
            let (engine, r, took) = cx.background_spawn(async move { let t = Instant::now(); let r = engine.draw(&q); (engine, r, t.elapsed()) }).await;
            let _ = this.update_in(cx, |b, w, cx| {
                b.engine = Some(engine);
                match r { Ok(i) => b.image = Some(i), Err(e) => { eprintln!("Bonsai: {e}"); b.failure = Some(e); return; } }
                (b.frames, b.took) = (b.frames + 1, b.took + took);
                cx.notify();
                if b.wait || b.is_moving() { let this = cx.weak_entity(); w.on_next_frame(move |w, cx| { let _ = this.update(cx, |b, cx| b.request(w, cx)); }); }
                else if !reduce_motion { b.later(w, cx); }
            });
        }).detach();
    }
    fn later(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.ticket += 1;
        let (n, missing) = (self.ticket, IDLE.saturating_sub(self.last.elapsed()));
        cx.spawn_in(w, async move |this, cx| { cx.background_executor().timer(missing).await; let _ = this.update_in(cx, |b, w, cx| if b.ticket == n && b.engine.is_some() { b.request(w, cx) }); }).detach();
    }
}

impl Render for Bonsai {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bounds, this) = (self.bounds.clone(), cx.weak_entity());
        let l = light(self.moment);
        let c = |i: usize| Rgba { r: l[i], g: l[i + 1], b: l[i + 2], a: 1. };
        let _ = w;
        div().id("bonsai").debug_selector(|| "bonsai".into()).relative().size_full().cursor(if self.grab.is_some() { CursorStyle::ClosedHand } else { CursorStyle::OpenHand })
            .when(self.image.is_none(), |d| d.rounded(px(28.)).bg(linear_gradient(180., linear_color_stop(c(13), 0.), linear_color_stop(c(16), 0.78))))
            .child(canvas(move |b, w, cx| if bounds.replace(b).size != b.size { let this = this.clone(); w.defer(cx, move |w, cx| { let _ = this.update(cx, |b, cx| b.request(w, cx)); }); }, |_, _, _, _| {}).absolute().size_full())
            .children(self.image.as_ref().map(|i| surface(i.0.clone()).object_fit(ObjectFit::Fill).absolute().size_full()))
            .on_mouse_down(MouseButton::Left, cx.listener(|b, e: &MouseDownEvent, w, cx| { if e.click_count == 2 { b.zoom_by(if b.target_zoom > 1.03 { 1. } else { 2.3 }, w, cx); } b.grab = Some(e.position); b.speed = 0.; cx.notify(); }))
            .on_mouse_move(cx.listener(|b, e: &MouseMoveEvent, w, cx| {
                let Some(a) = b.grab else { return };
                if e.pressed_button != Some(MouseButton::Left) { b.grab = None; return; }
                let (d, k) = (e.position - a, 0.007 / b.zoom.sqrt());
                b.grab = Some(e.position); b.turn -= f32::from(d.x) * k; b.speed = -f32::from(d.x) * k;
                if b.target_zoom > 1.03 { b.tilt = (b.tilt + f32::from(d.y) * 0.005).clamp(-0.3, 0.75); }
                b.request(w, cx);
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|b, _: &MouseUpEvent, w, cx| { b.grab = None; b.request(w, cx); cx.notify(); }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|b, _: &MouseUpEvent, _, _| b.grab = None))
            .on_pinch(cx.listener(|b, e: &PinchEvent, w, cx| { let z = b.target_zoom * (1. + e.delta); b.zoom_by(if z < 1.05 && e.delta < 0. { 1. } else { z }, w, cx); }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[gpui::test]
    fn drag_rotates_and_double_click_zooms(cx: &mut TestAppContext) {
        let (b, cx) = cx.add_window_view(|w, cx| Bonsai::new(Moment::Day, w, cx));
        cx.run_until_parked();
        let (c, nothing) = (cx.debug_bounds("bonsai").unwrap().center(), Modifiers::default());
        cx.simulate_mouse_down(c, MouseButton::Left, nothing);
        cx.simulate_mouse_move(c + point(px(100.), px(40.)), MouseButton::Left, nothing);
        cx.simulate_mouse_up(c + point(px(100.), px(40.)), MouseButton::Left, nothing);
        b.read_with(cx, |b, _| { assert!(b.turn < -0.5, "turned {}", b.turn); assert_eq!(b.tilt, 0., "it does not tilt from afar"); assert!(b.grab.is_none()); });
        let double = |cx: &mut VisualTestContext| { cx.simulate_event(MouseDownEvent { position: c, button: MouseButton::Left, click_count: 2, ..Default::default() }); cx.simulate_mouse_up(c, MouseButton::Left, nothing); };
        double(cx);
        assert_eq!(b.read_with(cx, |b, _| b.target_zoom), 2.3);
        double(cx);
        assert_eq!(b.read_with(cx, |b, _| b.target_zoom), 1.);
    }
}
