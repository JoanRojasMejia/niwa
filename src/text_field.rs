//! A single-line text field. Based on GPUI's `input.rs` example (Apache-2.0), with what this dashboard needs.
use gpui::{prelude::*, *};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

actions!(key, [Backspace, DeleteForward, MoveLeft, MoveRight, SelectLeft, SelectRight, SelectAll, Home, End, Paste, Cut, CopyText, Submit, Dismiss, Next, Previous]);
pub fn keys() -> Vec<KeyBinding> {
    let c = Some("TextField");
    vec![KeyBinding::new("backspace", Backspace, c), KeyBinding::new("delete", DeleteForward, c), KeyBinding::new("left", MoveLeft, c), KeyBinding::new("right", MoveRight, c), KeyBinding::new("shift-left", SelectLeft, c), KeyBinding::new("shift-right", SelectRight, c),
        KeyBinding::new("cmd-a", SelectAll, c), KeyBinding::new("home", Home, c), KeyBinding::new("end", End, c), KeyBinding::new("cmd-left", Home, c), KeyBinding::new("cmd-right", End, c), KeyBinding::new("cmd-v", Paste, c), KeyBinding::new("cmd-x", Cut, c), KeyBinding::new("cmd-c", CopyText, c),
        KeyBinding::new("enter", Submit, c), KeyBinding::new("escape", Dismiss, None), KeyBinding::new("tab", Next, c), KeyBinding::new("shift-tab", Previous, c)]
}

/// Enter was pressed. The listener reads the text and decides whether to clear it.
pub struct Submitted;
pub struct TextField { id: &'static str, max_len: usize, focus: FocusHandle, text: SharedString, placeholder: SharedString, selection: Range<usize>, reversed: bool, marked: Option<Range<usize>>, line: Option<ShapedLine>, bounds: Option<Bounds<Pixels>>, dragging: bool }
impl EventEmitter<Submitted> for TextField {}

impl TextField {
    pub fn new(id: &'static str, placeholder: &str, max_len: usize, cx: &mut Context<Self>) -> Self { Self { id, max_len, focus: cx.focus_handle().tab_stop(true), text: "".into(), placeholder: placeholder.to_string().into(), selection: 0..0, reversed: false, marked: None, line: None, bounds: None, dragging: false } }
    pub fn placeholder(&mut self, p: &str) { self.placeholder = p.to_string().into(); }
    pub fn value(&self) -> &str { self.text.trim() }
    /// Replaces the text and leaves the cursor at the end.
    pub fn set(&mut self, t: &str) { self.text = t.to_string().into(); (self.selection, self.reversed, self.marked) = (t.len()..t.len(), false, None); }
    fn cursor(&self) -> usize { if self.reversed { self.selection.start } else { self.selection.end } }
    fn go(&mut self, i: usize, w: &Window, cx: &mut Context<Self>) { self.selection = i..i; self.reversed = false; w.notify_text_selection_changed(&self.focus); cx.notify(); }
    fn pick(&mut self, i: usize, w: &Window, cx: &mut Context<Self>) {
        if self.reversed { self.selection.start = i } else { self.selection.end = i }
        if self.selection.end < self.selection.start { self.reversed = !self.reversed; self.selection = self.selection.end..self.selection.start; }
        w.notify_text_selection_changed(&self.focus); cx.notify();
    }
    fn before(&self, i: usize) -> usize { self.text.grapheme_indices(true).rev().find_map(|(k, _)| (k < i).then_some(k)).unwrap_or(0) }
    fn after(&self, i: usize) -> usize { self.text.grapheme_indices(true).find_map(|(k, _)| (k > i).then_some(k)).unwrap_or(self.text.len()) }
    fn index_at(&self, p: Point<Pixels>) -> usize { match (&self.bounds, &self.line) { (Some(c), Some(l)) if !self.text.is_empty() => l.closest_index_for_x(p.x - c.left()), _ => 0 } }
    fn backspace(&mut self, _: &Backspace, w: &mut Window, cx: &mut Context<Self>) { if self.selection.is_empty() { self.pick(self.before(self.cursor()), w, cx); } self.replace_text_in_range(None, "", w, cx); }
    fn delete_forward(&mut self, _: &DeleteForward, w: &mut Window, cx: &mut Context<Self>) { if self.selection.is_empty() { self.pick(self.after(self.cursor()), w, cx); } self.replace_text_in_range(None, "", w, cx); }
    fn move_left(&mut self, _: &MoveLeft, w: &mut Window, cx: &mut Context<Self>) { let i = if self.selection.is_empty() { self.before(self.cursor()) } else { self.selection.start }; self.go(i, w, cx); }
    fn move_right(&mut self, _: &MoveRight, w: &mut Window, cx: &mut Context<Self>) { let i = if self.selection.is_empty() { self.after(self.cursor()) } else { self.selection.end }; self.go(i, w, cx); }
    fn select_left(&mut self, _: &SelectLeft, w: &mut Window, cx: &mut Context<Self>) { self.pick(self.before(self.cursor()), w, cx); }
    fn select_right(&mut self, _: &SelectRight, w: &mut Window, cx: &mut Context<Self>) { self.pick(self.after(self.cursor()), w, cx); }
    fn select_all(&mut self, _: &SelectAll, w: &mut Window, cx: &mut Context<Self>) { self.go(0, w, cx); self.pick(self.text.len(), w, cx); }
    fn home(&mut self, _: &Home, w: &mut Window, cx: &mut Context<Self>) { self.go(0, w, cx); }
    fn end(&mut self, _: &End, w: &mut Window, cx: &mut Context<Self>) { self.go(self.text.len(), w, cx); }
    fn paste(&mut self, _: &Paste, w: &mut Window, cx: &mut Context<Self>) { if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) { self.replace_text_in_range(None, &t.replace(['\n', '\r'], " "), w, cx); } }
    fn copy(&mut self, _: &CopyText, _: &mut Window, cx: &mut Context<Self>) { if !self.selection.is_empty() { cx.write_to_clipboard(ClipboardItem::new_string(self.text[self.selection.clone()].to_string())); } }
    fn cut(&mut self, _: &Cut, w: &mut Window, cx: &mut Context<Self>) { if !self.selection.is_empty() { self.copy(&CopyText, w, cx); self.replace_text_in_range(None, "", w, cx); } }
    fn mouse_down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) { self.dragging = true; w.focus(&self.focus, cx); let i = self.index_at(e.position); if e.modifiers.shift { self.pick(i, w, cx) } else { self.go(i, w, cx) } }
    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) { self.dragging = false; }
    fn mouse_move(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) { if self.dragging { self.pick(self.index_at(e.position), w, cx); } }
    fn a16(&self, r: &Range<usize>) -> Range<usize> { let f = |i: usize| self.text[..i].encode_utf16().count(); f(r.start)..f(r.end) }
    fn a8(&self, r: &Range<usize>) -> Range<usize> { from_utf16(&self.text, r.start)..from_utf16(&self.text, r.end) }
    fn change(&mut self, r16: Option<Range<usize>>, new_text: &str) -> usize {
        let r = r16.as_ref().map(|r| self.a8(r)).or(self.marked.clone()).unwrap_or(self.selection.clone());
        let room = self.max_len.saturating_sub(self.text.chars().count() - self.text[r.clone()].chars().count());
        let new_text: String = new_text.chars().take(room).collect();
        self.text = format!("{}{new_text}{}", &self.text[..r.start], &self.text[r.end..]).into();
        self.selection = r.start + new_text.len()..r.start + new_text.len(); self.reversed = false;
        r.start
    }
}
fn from_utf16(s: &str, n: usize) -> usize { let mut k = 0; for (i, c) in s.char_indices() { if k >= n { return i; } k += c.len_utf16(); } s.len() }

impl EntityInputHandler for TextField {
    fn text_for_range(&mut self, r: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> { let r = self.a8(&r); actual.replace(self.a16(&r)); Some(self.text[r].to_string()) }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> { Some(UTF16Selection { range: self.a16(&self.selection), reversed: self.reversed }) }
    fn set_selected_text_range(&mut self, r: Range<usize>, w: &mut Window, cx: &mut Context<Self>) { self.selection = self.a8(&r); self.reversed = false; w.notify_text_selection_changed(&self.focus); cx.notify(); }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> { Some(self.text.encode_utf16().count()) }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> { self.marked.as_ref().map(|r| self.a16(r)) }
    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) { self.marked = None; w.notify_text_input_changed(&self.focus); cx.notify(); }
    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, t: &str, w: &mut Window, cx: &mut Context<Self>) { self.change(r, t); self.marked = None; w.notify_text_input_changed(&self.focus); cx.notify(); }
    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, t: &str, new_text: Option<Range<usize>>, w: &mut Window, cx: &mut Context<Self>) {
        let a = self.change(r, t); let b = self.selection.end;
        self.marked = (b > a).then_some(a..b);
        if let Some(n) = new_text { let s = self.text[a..b].to_string(); self.selection = a + from_utf16(&s, n.start)..a + from_utf16(&s, n.end); }
        w.notify_text_input_changed(&self.focus); cx.notify();
    }
    fn bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> { let l = self.line.as_ref()?; let r = self.a8(&r); Some(Bounds::from_corners(point(b.left() + l.x_for_index(r.start), b.top()), point(b.left() + l.x_for_index(r.end), b.bottom()))) }
    fn selection_bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, w: &mut Window, cx: &mut Context<Self>) -> Vec<Bounds<Pixels>> { self.bounds_for_range(r, b, w, cx).into_iter().collect() }
    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> { let i = self.index_at(p); Some(self.a16(&(i..i)).start) }
}

impl Focusable for TextField { fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() } }
impl Render for TextField {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (this, focused) = (cx.entity(), self.focus.is_focused(w));
        let line = canvas(move |b, w, cx| {
            let c = this.read(cx); let e = w.text_style(); let empty = c.text.is_empty();
            let (t, color) = if empty { (c.placeholder.clone(), e.color.opacity(0.6)) } else { (c.text.clone(), e.color) };
            let run = |len, sub| TextRun { len, font: e.font(), color, background_color: None, underline: sub, strikethrough: None };
            let m = if empty { 0..0 } else { c.marked.clone().unwrap_or(0..0) };
            let sub = Some(UnderlineStyle { color: Some(color), thickness: px(1.), wavy: false });
            let runs: Vec<_> = [run(m.start, None), run(m.end - m.start, sub), run(t.len() - m.end, None)].into_iter().filter(|t| t.len > 0).collect();
            let l = w.text_system().shape_line(t, e.font_size.to_pixels(w.rem_size()), &runs, None);
            let (r, cur) = (c.selection.clone(), c.cursor());
            let field = |a: Pixels, z: Pixels| Bounds::from_corners(point(b.left() + a, b.top()), point(b.left() + z, b.bottom()));
            let mark = if r.is_empty() { let x = if empty { px(0.) } else { l.x_for_index(cur) }; fill(field(x, x + px(2.)), e.color) } else { fill(field(l.x_for_index(r.start), l.x_for_index(r.end)), e.color.opacity(0.22)) };
            (this.clone(), l, mark, empty)
        }, move |b, (this, l, mark, empty), w, cx| {
            let focus = this.read(cx).focus.clone();
            w.handle_input(&focus, ElementInputHandler::new(b, this.clone()), cx);
            if focus.is_focused(w) { w.paint_quad(mark); }
            let _ = l.paint(b.origin, w.line_height(), TextAlign::Left, None, w, cx);
            this.update(cx, |c, _| { c.line = (!empty).then_some(l); c.bounds = Some(b); });
        }).w_full().h(px(24.));
        let id = self.id;
        div().id(id).debug_selector(move || id.into()).key_context("TextField").track_focus(&self.focus).cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace)).on_action(cx.listener(Self::delete_forward)).on_action(cx.listener(Self::move_left)).on_action(cx.listener(Self::move_right)).on_action(cx.listener(Self::select_left)).on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all)).on_action(cx.listener(Self::home)).on_action(cx.listener(Self::end)).on_action(cx.listener(Self::paste)).on_action(cx.listener(Self::copy)).on_action(cx.listener(Self::cut))
            .on_action(cx.listener(|c, _: &Submit, _, cx| if c.marked.is_none() { cx.emit(Submitted) })).on_action(|_: &Next, w, cx| w.focus_next(cx)).on_action(|_: &Previous, w, cx| w.focus_prev(cx))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down)).on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up)).on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up)).on_mouse_move(cx.listener(Self::mouse_move))
            .flex_1().min_w_0().h(px(44.)).px(px(14.)).rounded(px(14.)).bg(rgba(0xffffffb8)).border_2().border_color(if focused { rgba(0x17151cff) } else { rgba(0x17151c1f) }).flex().items_center().overflow_hidden().text_color(rgb(crate::widgets::INK)).line_height(px(24.))
            .child(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test; // `gpui::*` brings in another `test`
    #[test]
    fn accents_and_emoji_do_not_split_text() {
        let s = "añ🌱o";
        assert_eq!([from_utf16(s, 0), from_utf16(s, 2), from_utf16(s, 4), from_utf16(s, 99)], [0, 3, 7, 8]);
    }
}
