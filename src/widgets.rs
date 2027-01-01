//! The pieces every screen is built from: colors, cards, buttons, bars, rings and tables.
use crate::data::Tone;
use gpui::{prelude::*, *};

pub const BACKGROUND: u32 = 0x15141e;
pub const BLACK: u32 = 0x0c0b12;
pub const INK: u32 = 0x17151c;
pub const LIGHT: u32 = 0xf0edf7;
pub const MUTED: u32 = 0xa7a2b8;
pub const LINE: u32 = 0x34313f;
pub const YELLOW: u32 = 0xf7d560;
pub const PINK: u32 = 0xf5b8dc;
pub const BLUE: u32 = 0xb5cbf5;
pub const GREEN: u32 = 0xa9c46c;
pub const LILAC: u32 = 0xcdbdf0;
pub const CORAL: u32 = 0xff8f6b;
pub const UP: u32 = 0x9fdc8c;
pub const DOWN: u32 = 0xff9d9d;
pub const SERIES: [u32; 6] = [BLUE, GREEN, PINK, CORAL, YELLOW, 0xb79be8];

/// A card's colors: background, text, soft text and lines.
#[derive(Clone, Copy)]
pub struct Skin { pub background: Rgba, pub text: Rgba, pub soft: Rgba, pub line: Rgba }
impl Tone {
    pub fn color(self) -> u32 { match self { Self::Yellow => YELLOW, Self::Pink => PINK, Self::Blue => BLUE, Self::Green => GREEN, Self::Lilac => LILAC, Self::Dark => 0x2c2940, Self::Card => 0x211f2d } }
    pub fn is_light(self) -> bool { !matches!(self, Self::Dark | Self::Card) }
    pub fn skin(self) -> Skin {
        if self.is_light() { Skin { background: rgb(self.color()), text: rgb(INK), soft: rgba(0x17151cc4), line: rgba(0x17151c26) } }
        else { Skin { background: rgb(self.color()), text: rgb(LIGHT), soft: rgb(MUTED), line: rgb(LINE) } }
    }
}

pub fn card(t: Tone, width: u16) -> Div {
    let p = t.skin();
    div().col_span(width).min_w_0().bg(p.background).text_color(p.text).rounded(px(24.)).p(px(22.)).flex().flex_col().gap(px(12.))
}
pub fn grid() -> Div { div().grid().grid_cols(12).gap(px(16.)).w_full() }
pub fn title(s: impl Into<SharedString>) -> Div { div().text_size(px(48.)).line_height(px(52.)).font_weight(FontWeight::SEMIBOLD).child(s.into()) }
pub fn header(s: impl Into<SharedString>) -> Div { div().flex().items_center().justify_between().px(px(4.)).pt(px(8.)).pb(px(20.)).child(title(s)) }
pub fn h2(s: impl Into<SharedString>) -> Div { div().text_size(px(19.)).line_height(px(25.)).font_weight(FontWeight::SEMIBOLD).child(s.into()) }
pub fn big(s: impl Into<SharedString>) -> Div { div().text_size(px(37.)).line_height(px(40.)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(s.into()) }
pub fn soft(t: Tone, s: impl Into<SharedString>) -> Div { div().text_size(px(15.)).line_height(px(21.)).text_color(t.skin().soft).child(s.into()) }
pub fn strong(s: impl Into<SharedString>) -> Div { div().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(s.into()) }
pub fn row() -> Div { div().flex().items_center().justify_between().gap(px(12.)) }
pub fn pill(t: Tone, s: impl Into<SharedString>) -> Div {
    div().flex_none().self_start().px(px(11.)).py(px(3.)).rounded_full().bg(if t.is_light() { rgba(0x17151c24) } else { rgba(0xffffff1f) }).text_size(px(13.5)).line_height(px(19.)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().child(s.into())
}
/// A list row, with a line above except for the first.
pub fn list_row(t: Tone, first: bool) -> Div { div().flex().items_center().gap(px(12.)).py(px(10.)).min_w_0().when(!first, |d| d.border_t_1().border_color(t.skin().line)) }
pub fn button(id: impl Into<ElementId>, t: Tone, s: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    let name = id.clone();
    let (f, l) = if t.is_light() { (INK, 0xffffff) } else { (YELLOW, INK) };
    div().id(id).debug_selector(move || name.to_string()).flex_none().h(px(44.)).px(px(18.)).flex().items_center().justify_center().rounded_full().bg(rgb(f)).text_color(rgb(l)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().cursor_pointer().hover(|s| s.opacity(0.88)).child(s.into())
}
/// The × that removes something.
pub fn close_button(id: impl Into<SharedString>, t: Tone) -> Stateful<Div> {
    let id = id.into();
    let (n, p) = (id.to_string(), t.skin());
    div().id(id).debug_selector(move || n).flex_none().size(px(32.)).rounded_full().flex().items_center().justify_center().text_size(px(20.)).line_height(px(20.)).text_color(p.soft).cursor_pointer().hover(move |s| s.bg(p.line).text_color(p.text)).child("×")
}
/// An option you pick by clicking it.
pub fn choice(id: impl Into<SharedString>, on: bool, s: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    let n = id.to_string();
    div().id(id).debug_selector(move || n).h(px(38.)).px(px(15.)).rounded_full().flex().items_center().text_size(px(15.)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().cursor_pointer().map(|d| if on { d.bg(rgb(INK)).text_color(rgb(0xffffff)) } else { d.bg(rgba(0x17151c1a)).hover(|s| s.bg(rgba(0x17151c30))) }).child(s.into())
}
/// A small, quiet button for dark cards.
pub fn quiet_button(id: impl Into<SharedString>, s: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    let n = id.to_string();
    div().id(id).debug_selector(move || n).h(px(34.)).px(px(14.)).rounded_full().flex().items_center().justify_center().text_size(px(15.)).whitespace_nowrap().bg(rgba(0xffffff1f)).hover(|s| s.bg(rgba(0xffffff33))).cursor_pointer().child(s.into())
}
pub fn up_or_down(t: Tone, n: f64, s: String) -> Div {
    let c = if t.is_light() { if n < 0. { 0x9c2424 } else { 0x1f5c2a } } else if n < 0. { DOWN } else { UP };
    div().whitespace_nowrap().text_color(rgb(c)).child(format!("{} {s}", if n < 0. { "▼" } else { "▲" }))
}

pub fn bar(t: Tone, height: f32, parts: impl IntoIterator<Item = (f32, u32)>) -> Div {
    // GPUI clips to rectangles, so the first and last parts are rounded instead
    let (v, r) = (parts.into_iter().collect::<Vec<_>>(), px(height / 2.));
    let n = v.len();
    div().w_full().h(px(height)).rounded_full().overflow_hidden().flex().bg(if t.is_light() { rgba(0x17151c26) } else { rgba(0xffffff1c) })
        .children(v.into_iter().enumerate().map(|(i, (p, c))| div().h_full().flex_none().w(relative(p.clamp(0., 1.))).bg(rgb(c)).when(i == 0, |d| d.rounded_l(r)).when(i + 1 == n, |d| d.rounded_r(r))))
}
/// Small columns: height goes from 0 to 1, and the marked ones look stronger.
pub fn columns(t: Tone, v: impl IntoIterator<Item = (f32, bool)>) -> Div {
    let (on, off) = if t.is_light() { (rgb(INK), rgba(0x17151c30)) } else { (rgb(YELLOW), rgba(0xffffff26)) };
    div().mt_auto().h(px(46.)).w_full().flex().items_end().gap(px(4.)).children(v.into_iter().map(move |(h, m)| div().flex_1().max_w(px(30.)).h(px((46. * h.clamp(0., 1.)).max(3.))).rounded(px(5.)).bg(if m { on } else { off })))
}
pub fn ring(t: Tone, p: f32, text: impl Into<SharedString>) -> Div {
    let (on, off) = (if t.is_light() { rgb(INK) } else { rgb(YELLOW) }, t.skin().line);
    div().mt_auto().flex().items_center().gap(px(12.)).child(canvas(|_, _, _| {}, move |b, _, w, _| {
        let (c, r) = (b.center(), b.size.width / 2. - px(4.5));
        for (until, color) in [(1., off), (p.clamp(0., 1.), on)] {
            if until <= 0. { continue; }
            let mut t = PathBuilder::stroke(px(9.));
            let n = (64. * until).ceil().max(2.) as usize;
            for i in 0..=n {
                let a = (i as f32 / n as f32 * until - 0.25) * std::f32::consts::TAU;
                let q = point(c.x + r * a.cos(), c.y + r * a.sin());
                if i == 0 { t.move_to(q) } else { t.line_to(q) }
            }
            if let Ok(t) = t.build() { w.paint_path(t, color); }
        }
    }).size(px(50.)).flex_none()).child(div().text_size(px(15.)).child(text.into()))
}
/// A table's header; each column has its relative width, and the first is left-aligned.
pub fn cells(widths: &[f32], v: impl IntoIterator<Item = AnyElement>) -> Div {
    div().flex().items_center().gap(px(12.)).children(v.into_iter().zip(widths.to_vec()).enumerate().map(move |(i, (e, p))| {
        let mut c = div().flex_basis(px(0.)).min_w_0().flex().flex_col().when(i > 0, |d| d.items_end().text_right()).child(e);
        c.style().flex_grow = Some(p);
        c
    }))
}
pub fn two(a: impl IntoElement, b: impl IntoElement) -> Div { div().min_w_0().flex().flex_col().child(a).child(b) }

const ICONS: [(&str, &str); 11] = [
    ("today", "M3 11 12 4l9 7v9H3z"), ("calendar", "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4"), ("work", "M4 8h16v11H4zM9 8V5h6v3M4 13h16"), ("university", "M2 9l10-5 10 5-10 5zM6 11v6c4 3 8 3 12 0v-6"),
    ("health", "M12 20S4 15 4 9a4 4 0 0 1 8-1 4 4 0 0 1 8 1c0 6-8 11-8 11z"), ("goals", "M6 21V4h11l-2 4 2 4H6"), ("packages", "M4 8l8-4 8 4v9l-8 4-8-4zM4 8l8 4 8-4M12 12v9"), ("vision", "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15 9h.01"),
    ("money", "M3 7h18v12H3zM3 11h18M15 15h3"), ("investments", "M4 18l5-6 4 3 7-9M15 6h5v5"), ("check", "M5 12.5l4.5 4.5L19 7.5"),
];
pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        Ok(ICONS.iter().find(|i| i.0 == path).map(|i| format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='{}' fill='none' stroke='#000' stroke-width='{}' stroke-linecap='round' stroke-linejoin='round'/></svg>", i.1, if i.0 == "check" { 3. } else { 1.9 }).into_bytes().into()))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> { Ok(ICONS.iter().map(|i| i.0.into()).collect()) }
}
pub fn icon(n: &'static str, side: f32, c: impl Into<Hsla>) -> Svg { svg().path(n).size(px(side)).flex_none().text_color(c.into()) }
