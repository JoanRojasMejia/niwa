//! Today: a glance. Each card has a title, a number, a drawing and at most one short sentence.
use crate::{data::*, dates, widgets::*, dashboard::*, format::*};
use gpui::{prelude::*, *};

fn stage(g: f32) -> &'static str { match g { g if g < 0.08 => "Brote", g if g < 0.25 => "Echa raíces", g if g < 0.45 => "Primeras ramas", g if g < 0.7 => "Copa llena", g if g < 0.88 => "Primeras flores", _ => "En flor" } }

impl Dashboard {
    fn cover(&self, cx: &mut Context<Self>) -> Div {
        let (b, h) = (self.bonsai.read(cx), dates::now());
        use crate::bonsai::renderer::Moment::*;
        let night = b.moment == Night;
        let greeting = match b.moment { Night => "Buenas noches", Dawn => "Buenos días", Day if h < 12. => "Buenos días", _ => "Buenas tardes" };
        let (k, n) = (self.today_day(), self.d.health.month);
        div().relative().w_full().h(px(440.)).child(div().absolute().size_full().child(self.bonsai.clone()))
            .child(div().absolute().left(px(30.)).top(px(26.)).w(px(520.)).text_color(if night { rgb(0xffffff) } else { rgb(INK) })
                .child(title(format!("{greeting}, {}", self.d.name))).child(div().mt(px(8.)).text_size(px(17.)).child(format!("{} {}", capitalize(dates::WEEKDAYS[dates::weekday(k)]), dates::short(&self.d.today)))))
            .child(div().absolute().left(px(24.)).bottom(px(24.)).bg(rgba(0xffffffe6)).text_color(rgb(INK)).rounded(px(24.)).px(px(18.)).py(px(14.)).child(h2(stage(b.year)))
                .when(n > 0, |d| d.child(div().text_size(px(14.)).line_height(px(20.)).text_color(rgb(0x575263)).child(format!("{} por tus entrenos", count_of(n, "flor", "flores"))))))
    }

    pub fn today(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, k) = (self.d.clone(), self.today_day());
        // each card opens its section
        let t = |s: Section, i: usize, tone: Tone, h: &str, n: String, p: String, drawing: Option<Div>, cx: &mut Context<Self>| {
            card(tone, 3).id(("t", i)).min_h(px(176.)).cursor_pointer().hover(|s| s.opacity(0.92)).child(h2(h.to_string())).child(div().flex().flex_col().child(big(n)).when(!p.is_empty(), |d| d.child(soft(tone, p).truncate()))).children(drawing)
                .on_click(cx.listener(move |t, _, w, cx| t.go(s, w, cx)))
        };
        let footer = |tone, s: String| div().mt_auto().flex().child(pill(tone, s));
        let mut v: Vec<Stateful<Div>> = vec![];

        let s = &d.health;
        if s.hevy || s.watch {
            let mon = dates::monday_of(k);
            let seven = div().mt_auto().flex().gap(px(6.)).children((0..7).map(|i| {
                let (x, on) = (mon + i, s.trained.contains(&dates::iso(mon + i)));
                div().flex_1().h(px(26.)).rounded(px(8.)).bg(if on { rgb(YELLOW) } else { rgba(0xffffff1f) }).when(x == k, |d| d.border_2().border_color(rgb(LIGHT))).flex().items_center().justify_center().when(on, |d| d.child(icon("check", 15., rgb(INK))))
            }));
            v.push(t(Section::Health, 0, Tone::Dark, "Entrenos", count_of(s.week, "día", "días"), "Esta semana".into(), Some(seven), cx));
        }
        if let Some((u, e)) = s.last.as_ref().and_then(|u| Some((u, u.exercises.iter().filter(|e| e.kg.is_some_and(|k| k > 0.)).max_by(|a, b| a.kg.partial_cmp(&b.kg).unwrap_or(std::cmp::Ordering::Equal))?))) {
            let name = e.name.split(" (").next().unwrap_or("").to_string();
            v.push(t(Section::Health, 1, Tone::Blue, "Fuerza", format!("{} kg", short(e.kg.unwrap_or(0.), 1)), name, Some(footer(Tone::Blue, if e.record { "Récord".into() } else { self.day_label(&u.date) })), cx));
        }
        let last = |c: &str| [k, k - 1].into_iter().find_map(|x| Some((x, d.measure(x, c)?)));
        if let Some((x, h)) = last("sueno") {
            let v7: Vec<f64> = (0..7).map(|i| d.measure(k - 6 + i, "sueno").unwrap_or(0.)).collect();
            let mx = v7.iter().copied().fold(8., f64::max);
            v.push(t(Section::Health, 2, Tone::Lilac, "Sueño", hours(h), self.day_label(&dates::iso(x)), Some(columns(Tone::Lilac, v7.into_iter().map(|h| ((h / mx) as f32, h >= 7.)))), cx));
        }
        if let Some((x, p)) = last("pasos") { v.push(t(Section::Health, 3, Tone::Yellow, "Pasos", number(p, 0), self.day_label(&dates::iso(x)), Some(ring(Tone::Yellow, (p / 8000.) as f32, "de 8.000")), cx)); }
        let j = d.jira.open.len();
        let points = div().mt_auto().flex().gap(px(7.)).children((0..j.min(10)).map(|_| div().size(px(12.)).rounded_full().bg(rgb(YELLOW))));
        v.push(t(Section::Work, 4, Tone::Dark, "Trabajo", j.to_string(), if j == 1 { "HU abierta" } else { "HUs abiertas" }.into(), Some(points), cx));
        if let (Some(u), Some(p)) = (&d.university, d.average()) {
            let c = u.history.iter().map(|h| h.credits).sum::<i64>() as f32 / u.required.max(1) as f32;
            v.push(t(Section::Education, 5, Tone::Green, "Universidad", number(p, 2), "Promedio".into(), Some(ring(Tone::Green, c, format!("{}% de la carrera", (c * 100.).round()))), cx));
        }
        let (n, a) = (d.goals.len(), d.goals.iter().map(|m| m.progress).sum::<f64>() / d.goals.len().max(1) as f64);
        v.push(t(Section::Goals, 6, Tone::Pink, "Metas", format!("{}%", a.round()), count_of(n, "meta", "metas"), Some(ring(Tone::Pink, a as f32 / 100., "")), cx));
        let q = d.in_transit();
        if let Some(p) = q.first() {
            let due = p.arrives.as_deref().map_or("En camino".into(), |f| format!("{} {}", if dates::parse(f).is_some_and(|x| x < k) { "Debía llegar" } else { "Llega" }, dates::when(f, k)));
            v.push(t(Section::Packages, 7, Tone::Blue, "Paquetes", q.len().to_string(), due, Some(columns(Tone::Blue, q.iter().take(7).map(|p| ([0.3, 0.55, 0.8][p.status.min(2)], true)))), cx));
        }
        v.push(t(Section::Investments, 8, Tone::Card, "Inversiones", pesos(d.total), "Entre tus apps".into(), Some(div().mt_auto().child(bar(Tone::Card, 20., self.by_app().into_iter().map(|a| ((a.1 / d.total.max(1.)) as f32, a.3))))), cx));
        if let Some(p) = d.events().into_iter().find(|c| c.value.is_some() && c.date >= k) { v.push(t(Section::Money, 9, Tone::Yellow, "Próximo pago", pesos(p.value.unwrap_or(0.)), p.title.clone(), Some(footer(Tone::Yellow, capitalize(&dates::when(&dates::iso(p.date), k)))), cx)); }
        if let Some(m) = d.months.iter().find(|m| m.key == self.month) {
            let s = m.income - m.expenses;
            v.push(t(Section::Money, 10, Tone::Blue, "Te sobra", pesos(s), capitalize(dates::month(&m.key)), Some(div().mt_auto().child(bar(Tone::Blue, 16., [((s / m.income.max(1.)) as f32, INK)]))), cx));
        }
        // the last card fills what is left of its row
        let left_over = (4 - (v.len() + 2) % 4) % 4;
        if let Some(u) = v.pop() { v.push(u.col_span(3 + 3 * left_over as u16)); }

        let r = Tone::Pink;
        let pending: Vec<_> = d.tasks.iter().filter(|t| !t.done && t.date.as_deref().and_then(dates::parse).is_some_and(|f| f <= k)).collect();
        let events: Vec<_> = d.events_on(k).into_iter().filter(|c| c.value.is_none()).collect();
        let total = pending.len() + events.len();
        let mut rows: Vec<Div> = pending.iter().take(3).enumerate().map(|(i, t)| list_row(r, i == 0).child(self.checkbox(t, "c", r, cx)).child(div().flex_1().truncate().child(t.text.clone()))).collect();
        for c in events.iter().take(3 - rows.len()) { let p = rows.is_empty(); let h = if c.holiday { "Festivo".into() } else { c.time.clone() }; rows.push(list_row(r, p).child(div().flex_1().truncate().child(c.short_name.clone().unwrap_or(c.title.clone()))).when(!h.is_empty(), |d| d.child(pill(r, h)))); }
        if rows.is_empty() { rows.push(list_row(r, true).child("Todo al día")); }
        let day = card(r, 6).id("day").min_h(px(176.)).gap(px(4.)).child(row().child(h2("Tu día")).child(div().id("more").size(px(40.)).rounded_full().bg(rgb(INK)).text_color(rgb(0xffffff)).flex().items_center().justify_center().text_size(px(22.)).cursor_pointer().child("+").on_click(cx.listener(|t, _, w, cx| { t.view_for(When::Today, cx); t.go(Section::Calendar, w, cx); let f = t.field(Field::Task).focus_handle(cx); w.focus(&f, cx); }))))
            .child(div().flex().flex_col().children(rows)).when(total > 3, |d| d.child(soft(r, format!("{} más", total - 3)).mt_auto()));
        div().flex().flex_col().gap(px(16.)).child(self.cover(cx)).child(grid().child(day).children(v)).into_any_element()
    }
}
