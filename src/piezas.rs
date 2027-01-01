//! Las piezas con las que se arman todas las pantallas: colores, tarjetas, botones, barras, anillos y tablas.
use crate::datos::Tono;
use gpui::{prelude::*, *};

pub const FONDO: u32 = 0x15141e;
pub const NEGRO: u32 = 0x0c0b12;
pub const TINTA: u32 = 0x17151c;
pub const CLARO: u32 = 0xf0edf7;
pub const APAGADO: u32 = 0xa7a2b8;
pub const LINEA: u32 = 0x34313f;
pub const AMARILLO: u32 = 0xf7d560;
pub const ROSA: u32 = 0xf5b8dc;
pub const AZUL: u32 = 0xb5cbf5;
pub const VERDE: u32 = 0xa9c46c;
pub const LILA: u32 = 0xcdbdf0;
pub const CORAL: u32 = 0xff8f6b;
pub const SUBE: u32 = 0x9fdc8c;
pub const BAJA: u32 = 0xff9d9d;
pub const SERIE: [u32; 6] = [AZUL, VERDE, ROSA, CORAL, AMARILLO, 0xb79be8];

/// Colores de una tarjeta: fondo, letra, letra suave y líneas.
#[derive(Clone, Copy)]
pub struct Piel { pub fondo: Rgba, pub letra: Rgba, pub suave: Rgba, pub linea: Rgba }
impl Tono {
    pub fn color(self) -> u32 { match self { Self::Amarillo => AMARILLO, Self::Rosa => ROSA, Self::Azul => AZUL, Self::Verde => VERDE, Self::Lila => LILA, Self::Oscuro => 0x2c2940, Self::Tarjeta => 0x211f2d } }
    pub fn claro(self) -> bool { !matches!(self, Self::Oscuro | Self::Tarjeta) }
    pub fn piel(self) -> Piel {
        if self.claro() { Piel { fondo: rgb(self.color()), letra: rgb(TINTA), suave: rgba(0x17151cc4), linea: rgba(0x17151c26) } }
        else { Piel { fondo: rgb(self.color()), letra: rgb(CLARO), suave: rgb(APAGADO), linea: rgb(LINEA) } }
    }
}

pub fn tarjeta(t: Tono, ancho: u16) -> Div {
    let p = t.piel();
    div().col_span(ancho).min_w_0().bg(p.fondo).text_color(p.letra).rounded(px(24.)).p(px(22.)).flex().flex_col().gap(px(12.))
}
pub fn rejilla() -> Div { div().grid().grid_cols(12).gap(px(16.)).w_full() }
pub fn titulo(s: impl Into<SharedString>) -> Div { div().text_size(px(48.)).line_height(px(52.)).font_weight(FontWeight::SEMIBOLD).child(s.into()) }
pub fn encabezado(s: impl Into<SharedString>) -> Div { div().flex().items_center().justify_between().px(px(4.)).pt(px(8.)).pb(px(20.)).child(titulo(s)) }
pub fn h2(s: impl Into<SharedString>) -> Div { div().text_size(px(19.)).line_height(px(25.)).font_weight(FontWeight::SEMIBOLD).child(s.into()) }
pub fn grande(s: impl Into<SharedString>) -> Div { div().text_size(px(37.)).line_height(px(40.)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(s.into()) }
pub fn suave(t: Tono, s: impl Into<SharedString>) -> Div { div().text_size(px(15.)).line_height(px(21.)).text_color(t.piel().suave).child(s.into()) }
pub fn fuerte(s: impl Into<SharedString>) -> Div { div().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(s.into()) }
pub fn fila() -> Div { div().flex().items_center().justify_between().gap(px(12.)) }
pub fn pildora(t: Tono, s: impl Into<SharedString>) -> Div {
    div().flex_none().self_start().px(px(11.)).py(px(3.)).rounded_full().bg(if t.claro() { rgba(0x17151c24) } else { rgba(0xffffff1f) }).text_size(px(13.5)).line_height(px(19.)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().child(s.into())
}
/// Un renglón de lista, con su línea arriba salvo el primero.
pub fn renglon(t: Tono, primero: bool) -> Div { div().flex().items_center().gap(px(12.)).py(px(10.)).min_w_0().when(!primero, |d| d.border_t_1().border_color(t.piel().linea)) }
pub fn boton(id: impl Into<ElementId>, t: Tono, s: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    let nombre = id.clone();
    let (f, l) = if t.claro() { (TINTA, 0xffffff) } else { (AMARILLO, TINTA) };
    div().id(id).debug_selector(move || nombre.to_string()).flex_none().h(px(44.)).px(px(18.)).flex().items_center().justify_center().rounded_full().bg(rgb(f)).text_color(rgb(l)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().cursor_pointer().hover(|s| s.opacity(0.88)).child(s.into())
}
/// La × para quitar algo.
pub fn equis(id: impl Into<SharedString>, t: Tono) -> Stateful<Div> {
    let id = id.into();
    let (n, p) = (id.to_string(), t.piel());
    div().id(id).debug_selector(move || n).flex_none().size(px(32.)).rounded_full().flex().items_center().justify_center().text_size(px(20.)).line_height(px(20.)).text_color(p.suave).cursor_pointer().hover(move |s| s.bg(p.linea).text_color(p.letra)).child("×")
}
/// Una opción que se elige tocándola.
pub fn opcion(id: impl Into<SharedString>, si: bool, s: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    let n = id.to_string();
    div().id(id).debug_selector(move || n).h(px(38.)).px(px(15.)).rounded_full().flex().items_center().text_size(px(15.)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().cursor_pointer().map(|d| if si { d.bg(rgb(TINTA)).text_color(rgb(0xffffff)) } else { d.bg(rgba(0x17151c1a)).hover(|s| s.bg(rgba(0x17151c30))) }).child(s.into())
}
/// Un botón pequeño que no llama la atención, para tarjetas oscuras.
pub fn ligero(id: impl Into<SharedString>, s: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    let n = id.to_string();
    div().id(id).debug_selector(move || n).h(px(34.)).px(px(14.)).rounded_full().flex().items_center().justify_center().text_size(px(15.)).whitespace_nowrap().bg(rgba(0xffffff1f)).hover(|s| s.bg(rgba(0xffffff33))).cursor_pointer().child(s.into())
}
pub fn sube_o_baja(t: Tono, n: f64, s: String) -> Div {
    let c = if t.claro() { if n < 0. { 0x9c2424 } else { 0x1f5c2a } } else if n < 0. { BAJA } else { SUBE };
    div().whitespace_nowrap().text_color(rgb(c)).child(format!("{} {s}", if n < 0. { "▼" } else { "▲" }))
}

pub fn barra(t: Tono, alto: f32, partes: impl IntoIterator<Item = (f32, u32)>) -> Div {
    // GPUI recorta en rectángulo, así que se redondean la primera y la última parte
    let (v, r) = (partes.into_iter().collect::<Vec<_>>(), px(alto / 2.));
    let n = v.len();
    div().w_full().h(px(alto)).rounded_full().overflow_hidden().flex().bg(if t.claro() { rgba(0x17151c26) } else { rgba(0xffffff1c) })
        .children(v.into_iter().enumerate().map(|(i, (p, c))| div().h_full().flex_none().w(relative(p.clamp(0., 1.))).bg(rgb(c)).when(i == 0, |d| d.rounded_l(r)).when(i + 1 == n, |d| d.rounded_r(r))))
}
/// Columnas pequeñas: la altura va de 0 a 1 y las marcadas se ven más fuertes.
pub fn columnas(t: Tono, v: impl IntoIterator<Item = (f32, bool)>) -> Div {
    let (si, no) = if t.claro() { (rgb(TINTA), rgba(0x17151c30)) } else { (rgb(AMARILLO), rgba(0xffffff26)) };
    div().mt_auto().h(px(46.)).w_full().flex().items_end().gap(px(4.)).children(v.into_iter().map(move |(h, m)| div().flex_1().max_w(px(30.)).h(px((46. * h.clamp(0., 1.)).max(3.))).rounded(px(5.)).bg(if m { si } else { no })))
}
pub fn anillo(t: Tono, p: f32, texto: impl Into<SharedString>) -> Div {
    let (si, no) = (if t.claro() { rgb(TINTA) } else { rgb(AMARILLO) }, t.piel().linea);
    div().mt_auto().flex().items_center().gap(px(12.)).child(canvas(|_, _, _| {}, move |b, _, w, _| {
        let (c, r) = (b.center(), b.size.width / 2. - px(4.5));
        for (hasta, color) in [(1., no), (p.clamp(0., 1.), si)] {
            if hasta <= 0. { continue; }
            let mut t = PathBuilder::stroke(px(9.));
            let n = (64. * hasta).ceil().max(2.) as usize;
            for i in 0..=n {
                let a = (i as f32 / n as f32 * hasta - 0.25) * std::f32::consts::TAU;
                let q = point(c.x + r * a.cos(), c.y + r * a.sin());
                if i == 0 { t.move_to(q) } else { t.line_to(q) }
            }
            if let Ok(t) = t.build() { w.paint_path(t, color); }
        }
    }).size(px(50.)).flex_none()).child(div().text_size(px(15.)).child(texto.into()))
}
/// Encabezado de una tabla; cada columna lleva su ancho relativo y la primera va a la izquierda.
pub fn celdas(pesos: &[f32], v: impl IntoIterator<Item = AnyElement>) -> Div {
    div().flex().items_center().gap(px(12.)).children(v.into_iter().zip(pesos.to_vec()).enumerate().map(move |(i, (e, p))| {
        let mut c = div().flex_basis(px(0.)).min_w_0().flex().flex_col().when(i > 0, |d| d.items_end().text_right()).child(e);
        c.style().flex_grow = Some(p);
        c
    }))
}
pub fn dos(a: impl IntoElement, b: impl IntoElement) -> Div { div().min_w_0().flex().flex_col().child(a).child(b) }

const ICONOS: [(&str, &str); 11] = [
    ("hoy", "M3 11 12 4l9 7v9H3z"), ("agenda", "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4"), ("trabajo", "M4 8h16v11H4zM9 8V5h6v3M4 13h16"), ("universidad", "M2 9l10-5 10 5-10 5zM6 11v6c4 3 8 3 12 0v-6"),
    ("salud", "M12 20S4 15 4 9a4 4 0 0 1 8-1 4 4 0 0 1 8 1c0 6-8 11-8 11z"), ("metas", "M6 21V4h11l-2 4 2 4H6"), ("paquetes", "M4 8l8-4 8 4v9l-8 4-8-4zM4 8l8 4 8-4M12 12v9"), ("vision", "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15 9h.01"),
    ("dinero", "M3 7h18v12H3zM3 11h18M15 15h3"), ("inversiones", "M4 18l5-6 4 3 7-9M15 6h5v5"), ("listo", "M5 12.5l4.5 4.5L19 7.5"),
];
pub struct Recursos;
impl AssetSource for Recursos {
    fn load(&self, ruta: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        Ok(ICONOS.iter().find(|i| i.0 == ruta).map(|i| format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='{}' fill='none' stroke='#000' stroke-width='{}' stroke-linecap='round' stroke-linejoin='round'/></svg>", i.1, if i.0 == "listo" { 3. } else { 1.9 }).into_bytes().into()))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> { Ok(ICONOS.iter().map(|i| i.0.into()).collect()) }
}
pub fn icono(n: &'static str, lado: f32, c: impl Into<Hsla>) -> Svg { svg().path(n).size(px(lado)).flex_none().text_color(c.into()) }
