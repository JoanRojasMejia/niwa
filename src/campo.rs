//! Un campo de texto de una línea. Parte del ejemplo `input.rs` de GPUI (Apache-2.0), con lo que este tablero necesita.
use gpui::{prelude::*, *};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

actions!(campo, [Borrar, BorrarAdelante, Izquierda, Derecha, ElegirIzquierda, ElegirDerecha, ElegirTodo, Inicio, Fin, Pegar, Cortar, Copiar, Enviar, Salir, Siguiente, Anterior]);
pub fn teclas() -> Vec<KeyBinding> {
    let c = Some("Campo");
    vec![KeyBinding::new("backspace", Borrar, c), KeyBinding::new("delete", BorrarAdelante, c), KeyBinding::new("left", Izquierda, c), KeyBinding::new("right", Derecha, c), KeyBinding::new("shift-left", ElegirIzquierda, c), KeyBinding::new("shift-right", ElegirDerecha, c),
        KeyBinding::new("cmd-a", ElegirTodo, c), KeyBinding::new("home", Inicio, c), KeyBinding::new("end", Fin, c), KeyBinding::new("cmd-left", Inicio, c), KeyBinding::new("cmd-right", Fin, c), KeyBinding::new("cmd-v", Pegar, c), KeyBinding::new("cmd-x", Cortar, c), KeyBinding::new("cmd-c", Copiar, c),
        KeyBinding::new("enter", Enviar, c), KeyBinding::new("escape", Salir, None), KeyBinding::new("tab", Siguiente, c), KeyBinding::new("shift-tab", Anterior, c)]
}

/// Se tocó Enter. Quien escucha lee el texto y decide si lo borra.
pub struct Enviado;
pub struct Campo { id: &'static str, maximo: usize, foco: FocusHandle, texto: SharedString, pista: SharedString, elegido: Range<usize>, al_reves: bool, marcado: Option<Range<usize>>, linea: Option<ShapedLine>, caja: Option<Bounds<Pixels>>, arrastra: bool }
impl EventEmitter<Enviado> for Campo {}

impl Campo {
    pub fn nuevo(id: &'static str, pista: &str, maximo: usize, cx: &mut Context<Self>) -> Self { Self { id, maximo, foco: cx.focus_handle().tab_stop(true), texto: "".into(), pista: pista.to_string().into(), elegido: 0..0, al_reves: false, marcado: None, linea: None, caja: None, arrastra: false } }
    pub fn pista(&mut self, p: &str) { self.pista = p.to_string().into(); }
    pub fn valor(&self) -> &str { self.texto.trim() }
    /// Cambia el texto y deja el cursor al final.
    pub fn poner(&mut self, t: &str) { self.texto = t.to_string().into(); (self.elegido, self.al_reves, self.marcado) = (t.len()..t.len(), false, None); }
    fn cursor(&self) -> usize { if self.al_reves { self.elegido.start } else { self.elegido.end } }
    fn ir(&mut self, i: usize, w: &Window, cx: &mut Context<Self>) { self.elegido = i..i; self.al_reves = false; w.notify_text_selection_changed(&self.foco); cx.notify(); }
    fn elegir(&mut self, i: usize, w: &Window, cx: &mut Context<Self>) {
        if self.al_reves { self.elegido.start = i } else { self.elegido.end = i }
        if self.elegido.end < self.elegido.start { self.al_reves = !self.al_reves; self.elegido = self.elegido.end..self.elegido.start; }
        w.notify_text_selection_changed(&self.foco); cx.notify();
    }
    fn antes(&self, i: usize) -> usize { self.texto.grapheme_indices(true).rev().find_map(|(k, _)| (k < i).then_some(k)).unwrap_or(0) }
    fn despues(&self, i: usize) -> usize { self.texto.grapheme_indices(true).find_map(|(k, _)| (k > i).then_some(k)).unwrap_or(self.texto.len()) }
    fn donde(&self, p: Point<Pixels>) -> usize { match (&self.caja, &self.linea) { (Some(c), Some(l)) if !self.texto.is_empty() => l.closest_index_for_x(p.x - c.left()), _ => 0 } }
    fn borrar(&mut self, _: &Borrar, w: &mut Window, cx: &mut Context<Self>) { if self.elegido.is_empty() { self.elegir(self.antes(self.cursor()), w, cx); } self.replace_text_in_range(None, "", w, cx); }
    fn borrar_adelante(&mut self, _: &BorrarAdelante, w: &mut Window, cx: &mut Context<Self>) { if self.elegido.is_empty() { self.elegir(self.despues(self.cursor()), w, cx); } self.replace_text_in_range(None, "", w, cx); }
    fn izquierda(&mut self, _: &Izquierda, w: &mut Window, cx: &mut Context<Self>) { let i = if self.elegido.is_empty() { self.antes(self.cursor()) } else { self.elegido.start }; self.ir(i, w, cx); }
    fn derecha(&mut self, _: &Derecha, w: &mut Window, cx: &mut Context<Self>) { let i = if self.elegido.is_empty() { self.despues(self.cursor()) } else { self.elegido.end }; self.ir(i, w, cx); }
    fn elegir_izquierda(&mut self, _: &ElegirIzquierda, w: &mut Window, cx: &mut Context<Self>) { self.elegir(self.antes(self.cursor()), w, cx); }
    fn elegir_derecha(&mut self, _: &ElegirDerecha, w: &mut Window, cx: &mut Context<Self>) { self.elegir(self.despues(self.cursor()), w, cx); }
    fn todo(&mut self, _: &ElegirTodo, w: &mut Window, cx: &mut Context<Self>) { self.ir(0, w, cx); self.elegir(self.texto.len(), w, cx); }
    fn inicio(&mut self, _: &Inicio, w: &mut Window, cx: &mut Context<Self>) { self.ir(0, w, cx); }
    fn fin(&mut self, _: &Fin, w: &mut Window, cx: &mut Context<Self>) { self.ir(self.texto.len(), w, cx); }
    fn pegar(&mut self, _: &Pegar, w: &mut Window, cx: &mut Context<Self>) { if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) { self.replace_text_in_range(None, &t.replace(['\n', '\r'], " "), w, cx); } }
    fn copiar(&mut self, _: &Copiar, _: &mut Window, cx: &mut Context<Self>) { if !self.elegido.is_empty() { cx.write_to_clipboard(ClipboardItem::new_string(self.texto[self.elegido.clone()].to_string())); } }
    fn cortar(&mut self, _: &Cortar, w: &mut Window, cx: &mut Context<Self>) { if !self.elegido.is_empty() { self.copiar(&Copiar, w, cx); self.replace_text_in_range(None, "", w, cx); } }
    fn baja(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) { self.arrastra = true; w.focus(&self.foco, cx); let i = self.donde(e.position); if e.modifiers.shift { self.elegir(i, w, cx) } else { self.ir(i, w, cx) } }
    fn sube(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) { self.arrastra = false; }
    fn mueve(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) { if self.arrastra { self.elegir(self.donde(e.position), w, cx); } }
    fn a16(&self, r: &Range<usize>) -> Range<usize> { let f = |i: usize| self.texto[..i].encode_utf16().count(); f(r.start)..f(r.end) }
    fn a8(&self, r: &Range<usize>) -> Range<usize> { de_utf16(&self.texto, r.start)..de_utf16(&self.texto, r.end) }
    fn cambiar(&mut self, r16: Option<Range<usize>>, nuevo: &str) -> usize {
        let r = r16.as_ref().map(|r| self.a8(r)).or(self.marcado.clone()).unwrap_or(self.elegido.clone());
        let libre = self.maximo.saturating_sub(self.texto.chars().count() - self.texto[r.clone()].chars().count());
        let nuevo: String = nuevo.chars().take(libre).collect();
        self.texto = format!("{}{nuevo}{}", &self.texto[..r.start], &self.texto[r.end..]).into();
        self.elegido = r.start + nuevo.len()..r.start + nuevo.len(); self.al_reves = false;
        r.start
    }
}
fn de_utf16(s: &str, n: usize) -> usize { let mut k = 0; for (i, c) in s.char_indices() { if k >= n { return i; } k += c.len_utf16(); } s.len() }

impl EntityInputHandler for Campo {
    fn text_for_range(&mut self, r: Range<usize>, real: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> { let r = self.a8(&r); real.replace(self.a16(&r)); Some(self.texto[r].to_string()) }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> { Some(UTF16Selection { range: self.a16(&self.elegido), reversed: self.al_reves }) }
    fn set_selected_text_range(&mut self, r: Range<usize>, w: &mut Window, cx: &mut Context<Self>) { self.elegido = self.a8(&r); self.al_reves = false; w.notify_text_selection_changed(&self.foco); cx.notify(); }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> { Some(self.texto.encode_utf16().count()) }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> { self.marcado.as_ref().map(|r| self.a16(r)) }
    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) { self.marcado = None; w.notify_text_input_changed(&self.foco); cx.notify(); }
    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, t: &str, w: &mut Window, cx: &mut Context<Self>) { self.cambiar(r, t); self.marcado = None; w.notify_text_input_changed(&self.foco); cx.notify(); }
    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, t: &str, nuevo: Option<Range<usize>>, w: &mut Window, cx: &mut Context<Self>) {
        let a = self.cambiar(r, t); let b = self.elegido.end;
        self.marcado = (b > a).then_some(a..b);
        if let Some(n) = nuevo { let s = self.texto[a..b].to_string(); self.elegido = a + de_utf16(&s, n.start)..a + de_utf16(&s, n.end); }
        w.notify_text_input_changed(&self.foco); cx.notify();
    }
    fn bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> { let l = self.linea.as_ref()?; let r = self.a8(&r); Some(Bounds::from_corners(point(b.left() + l.x_for_index(r.start), b.top()), point(b.left() + l.x_for_index(r.end), b.bottom()))) }
    fn selection_bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, w: &mut Window, cx: &mut Context<Self>) -> Vec<Bounds<Pixels>> { self.bounds_for_range(r, b, w, cx).into_iter().collect() }
    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> { let i = self.donde(p); Some(self.a16(&(i..i)).start) }
}

impl Focusable for Campo { fn focus_handle(&self, _: &App) -> FocusHandle { self.foco.clone() } }
impl Render for Campo {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (yo, con_foco) = (cx.entity(), self.foco.is_focused(w));
        let linea = canvas(move |b, w, cx| {
            let c = yo.read(cx); let e = w.text_style(); let vacio = c.texto.is_empty();
            let (t, color) = if vacio { (c.pista.clone(), e.color.opacity(0.6)) } else { (c.texto.clone(), e.color) };
            let tramo = |len, sub| TextRun { len, font: e.font(), color, background_color: None, underline: sub, strikethrough: None };
            let m = if vacio { 0..0 } else { c.marcado.clone().unwrap_or(0..0) };
            let sub = Some(UnderlineStyle { color: Some(color), thickness: px(1.), wavy: false });
            let tramos: Vec<_> = [tramo(m.start, None), tramo(m.end - m.start, sub), tramo(t.len() - m.end, None)].into_iter().filter(|t| t.len > 0).collect();
            let l = w.text_system().shape_line(t, e.font_size.to_pixels(w.rem_size()), &tramos, None);
            let (r, cur) = (c.elegido.clone(), c.cursor());
            let de = |a: Pixels, z: Pixels| Bounds::from_corners(point(b.left() + a, b.top()), point(b.left() + z, b.bottom()));
            let marca = if r.is_empty() { let x = if vacio { px(0.) } else { l.x_for_index(cur) }; fill(de(x, x + px(2.)), e.color) } else { fill(de(l.x_for_index(r.start), l.x_for_index(r.end)), e.color.opacity(0.22)) };
            (yo.clone(), l, marca, vacio)
        }, move |b, (yo, l, marca, vacio), w, cx| {
            let foco = yo.read(cx).foco.clone();
            w.handle_input(&foco, ElementInputHandler::new(b, yo.clone()), cx);
            if foco.is_focused(w) { w.paint_quad(marca); }
            let _ = l.paint(b.origin, w.line_height(), TextAlign::Left, None, w, cx);
            yo.update(cx, |c, _| { c.linea = (!vacio).then_some(l); c.caja = Some(b); });
        }).w_full().h(px(24.));
        let id = self.id;
        div().id(id).debug_selector(move || id.into()).key_context("Campo").track_focus(&self.foco).cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::borrar)).on_action(cx.listener(Self::borrar_adelante)).on_action(cx.listener(Self::izquierda)).on_action(cx.listener(Self::derecha)).on_action(cx.listener(Self::elegir_izquierda)).on_action(cx.listener(Self::elegir_derecha))
            .on_action(cx.listener(Self::todo)).on_action(cx.listener(Self::inicio)).on_action(cx.listener(Self::fin)).on_action(cx.listener(Self::pegar)).on_action(cx.listener(Self::copiar)).on_action(cx.listener(Self::cortar))
            .on_action(cx.listener(|c, _: &Enviar, _, cx| if c.marcado.is_none() { cx.emit(Enviado) })).on_action(|_: &Siguiente, w, cx| w.focus_next(cx)).on_action(|_: &Anterior, w, cx| w.focus_prev(cx))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::baja)).on_mouse_up(MouseButton::Left, cx.listener(Self::sube)).on_mouse_up_out(MouseButton::Left, cx.listener(Self::sube)).on_mouse_move(cx.listener(Self::mueve))
            .flex_1().min_w_0().h(px(44.)).px(px(14.)).rounded(px(14.)).bg(rgba(0xffffffb8)).border_2().border_color(if con_foco { rgba(0x17151cff) } else { rgba(0x17151c1f) }).flex().items_center().overflow_hidden().text_color(rgb(crate::piezas::TINTA)).line_height(px(24.))
            .child(linea)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use core::prelude::v1::test; // `gpui::*` trae otro `test`
    #[test]
    fn las_tildes_y_los_emojis_no_parten_el_texto() {
        let s = "añ🌱o";
        assert_eq!([de_utf16(s, 0), de_utf16(s, 2), de_utf16(s, 4), de_utf16(s, 99)], [0, 3, 7, 8]);
    }
}
