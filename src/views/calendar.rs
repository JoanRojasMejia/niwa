//! Calendar: today, tomorrow and later, the whole month, and what is coming or the day you open.
use crate::{data::{*, Task}, dates::{self, Day}, widgets::*, dashboard::*, format::*};
use gpui::{prelude::*, *};

impl Dashboard {
    pub fn calendar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, h, r) = (self.d.clone(), self.today_day(), Tone::Pink);
        let (a, m) = { let (a, m, _) = dates::parse(&format!("{}-01", self.cal)).map_or((2027, 1, 1), dates::parts); (a, m) };
        let arrow = |id: &'static str, s: &'static str, n: i64, cx: &mut Context<Self>| button(id, Tone::Card, s).on_click(cx.listener(move |t, _, _, cx| { t.cal = dates::shift_month(&t.cal, n); t.open_day = None; cx.notify(); }));
        let head = header(format!("{} {a}", capitalize(dates::MONTHS[m as usize - 1]))).child(div().flex().gap(px(12.)).child(arrow("previous", "←", -1, cx)).child(arrow("next", "→", 1, cx)));

        // the selected day
        let tabs = [(When::Today, "Hoy"), (When::Tomorrow, "Mañana"), (When::Later, "Después")].map(|(c, n)| {
            let on = self.when == c;
            div().id(n).h(px(40.)).px(px(16.)).rounded_full().flex().items_center().font_weight(FontWeight::MEDIUM).cursor_pointer().when(on, |d| d.bg(rgb(INK)).text_color(rgb(0xffffff))).child(n).on_click(cx.listener(move |t, _, _, cx| t.view_for(c, cx)))
        });
        let k = if self.when == When::Today { h } else { h + 1 };
        let mut rows: Vec<Div> = vec![];
        if self.when != When::Later {
            for c in d.events_on(k) {
                let time = if c.holiday { "Festivo".into() } else if c.value.is_some() { "Pago".into() } else if c.time.is_empty() { "Todo el día".into() } else { c.time.clone() };
                rows.push(list_row(r, rows.is_empty()).child(div().w(px(190.)).flex_none().font_weight(FontWeight::SEMIBOLD).text_size(px(15.)).child(time)).child(div().flex_1().min_w_0().child(c.title.clone()).children(c.place.clone().map(|l| soft(r, l)))).children(c.value.map(|v| strong(pesos(v)))));
            }
        }
        let date = |t: &Task| t.date.as_deref().and_then(dates::parse);
        let mut ts: Vec<&Task> = d.tasks.iter().filter(|t| match (self.when, date(t)) { (When::Today, Some(f)) => f == h || (f < h && !t.done), (When::Tomorrow, Some(f)) => f == h + 1, (When::Later, f) => f.is_none_or(|f| f > h + 1), _ => false }).collect();
        ts.sort_by_key(|t| (t.done, date(t).unwrap_or(i64::MAX)));
        for t in ts { let p = rows.is_empty(); rows.push(self.task(t, r, p, cx)); }
        if rows.is_empty() { rows.push(list_row(r, true).child(match self.when { When::Today => "Nada para hoy. Disfruta el día.", When::Tomorrow => "Nada para mañana todavía.", When::Later => "Nada pendiente para después." })); }
        let areas = div().flex().flex_wrap().gap(px(8.)).children(AREAS.map(|x| choice(x, self.area == x, x).on_click(cx.listener(move |t, _, _, cx| { t.area = x; cx.notify(); }))));
        let day = card(r, 12).child(row().child(h2("Tu día a día")).child(div().flex().children(tabs))).child(div().flex().flex_col().children(rows)).child(areas)
            .child(self.form(Field::Task, None, "add", r, "Agregar", cx));

        // the month
        let (one, n) = (dates::from_parts(a, m, 1), dates::from_parts(if m == 12 { a + 1 } else { a }, m % 12 + 1, 1) - dates::from_parts(a, m, 1));
        let events = d.events();
        let mark = |t: Tone, s: String| div().px(px(6.)).py(px(1.)).rounded(px(6.)).bg(if t == Tone::Dark { rgb(0x4a465c) } else { rgb(t.color()) }).text_color(t.skin().text).text_size(px(11.5)).line_height(px(16.)).truncate().child(s);
        let days = (0..n).map(|i| {
            let k = one + i;
            let mut v: Vec<(Tone, String)> = events.iter().filter(|c| !c.holiday && c.date <= k && k <= c.until.unwrap_or(c.date)).map(|c| (c.tone, c.title.clone())).collect();
            v.extend(d.tasks.iter().filter(|t| !t.done && date(t) == Some(k)).map(|t| (tone_of(&t.area), t.text.clone())));
            v.extend(d.classes(k).into_iter().map(|c| (c.tone, c.short_name.unwrap_or(c.title))));
            // a holiday is part of the day itself, not one more thing to do
            let holiday = events.iter().find(|c| c.holiday && c.date == k).map(|c| c.title.clone());
            let (room, color) = if holiday.is_some() { (3, YELLOW) } else { (4, LIGHT) };
            let extra = v.len().saturating_sub(room);
            let (on, name) = (self.open_day == Some(k), format!("day-{}", i + 1));
            div().id(SharedString::from(name.clone())).debug_selector(move || name).cursor_pointer().on_click(cx.listener(move |t, _, _, cx| { t.open_day = (!on).then_some(k); t.reveal_day(); cx.notify(); }))
                .min_w_0().min_h(px(96.)).p(px(6.)).rounded(px(12.)).border_2().border_color(rgb(if on { YELLOW } else if k == h { LIGHT } else { BACKGROUND })).bg(rgb(if on { 0x2c2940 } else { BACKGROUND })).when(!on, |d| d.hover(|s| s.bg(rgb(0x1d1b29)))).flex().flex_col().gap(px(3.)).when(i == 0, |d| d.col_start((dates::weekday(k) as i16 + 6) % 7 + 1))
                .child(div().text_size(px(14.)).line_height(px(18.)).font_weight(FontWeight::MEDIUM).text_color(rgb(color)).child((i + 1).to_string())).children(holiday.map(|s| div().text_size(px(11.5)).line_height(px(16.)).text_color(rgba(0xf7d560b0)).truncate().child(s))).children(v.into_iter().take(if extra > 0 { room - 1 } else { room }).map(|(t, s)| mark(t, s))).when(extra > 0, |d| d.child(div().text_size(px(11.5)).line_height(px(16.)).text_color(rgb(MUTED)).child(format!("{} más", extra + 1))))
        });
        let top = self.month_top.clone();
        let next = events.iter().find(|c| c.holiday && c.date >= h).map(|c| { let f = dates::iso(c.date); soft(Tone::Card, format!("Próximo festivo: {}, {} {}, {}", c.title, dates::WEEKDAYS[dates::weekday(c.date)], dates::short(&f), dates::when(&f, h))) });
        let month = card(Tone::Card, 8).relative().child(canvas(move |b, _, _| top.set(b.top()), |_, _, _, _| {}).absolute().top_0().left_0().size(px(1.))).child(div().grid().grid_cols(7).gap(px(6.)).children(dates::MONDAY_FIRST.map(|s| div().text_center().text_size(px(13.)).text_color(rgb(MUTED)).child(s))).children(days)).children(next);

        let t = Tone::Card;
        let coming = events.iter().filter(|c| c.until.unwrap_or(c.date) >= h && !c.holiday).take(9).enumerate().map(|(i, c)| {
            let f = dates::iso(c.date);
            let due = match c.until { Some(z) => format!("Del {} al {}", dates::short(&f), dates::short(&dates::iso(z))), None => [dates::short(&f), dates::when(&f, h), c.time.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ") };
            list_row(t, i == 0).child(div().flex_none().w(px(11.)).h(px(34.)).rounded(px(6.)).bg(rgb(c.tone.color()))).child(div().flex_1().min_w_0().child(c.title.clone()).child(soft(t, due))).children(c.value.map(|v| div().flex_none().child(millions(v))))
        });
        let coming = if let Some(k) = self.open_day { self.day_detail(k, cx) } else { card(t, 4).child(h2("Lo que viene")).child(div().flex().flex_col().children(coming)) };
        div().child(head).children(self.source_notice(&["google"])).child(grid().child(day).child(month).child(coming)).into_any_element()
    }

    /// Everything on one day: events, classes and tasks, including the ones already done.
    fn day_detail(&self, k: Day, cx: &mut Context<Self>) -> Div {
        let (t, h, f) = (Tone::Card, self.today_day(), dates::iso(k));
        let dot = |c: Tone| div().flex_none().w(px(11.)).h(px(34.)).rounded(px(6.)).bg(rgb(if c == Tone::Dark { 0x6a6580 } else { c.color() }));
        let mut rows: Vec<Div> = vec![];
        for c in self.d.events_on(k) {
            let time = match c.until { Some(z) => format!("Del {} al {}", dates::short(&dates::iso(c.date)), dates::short(&dates::iso(z))), None if c.holiday => "Festivo".into(), None if c.time.is_empty() => String::new(), None => c.time.clone() };
            let more = [time, c.place.clone().unwrap_or_default()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            rows.push(list_row(t, rows.is_empty()).child(dot(c.tone)).child(div().flex_1().min_w_0().child(c.title.clone()).when(!more.is_empty(), |d| d.child(soft(t, more)))).children(c.value.map(|v| div().flex_none().child(millions(v)))));
        }
        let mut tasks: Vec<&Task> = self.d.tasks.iter().filter(|x| x.date.as_deref() == Some(f.as_str())).collect();
        tasks.sort_by_key(|x| x.done);
        for x in tasks {
            rows.push(list_row(t, rows.is_empty()).child(self.checkbox(x, "detail", t, cx)).child(div().flex_1().min_w_0().child(div().when(x.done, |d| d.line_through().opacity(0.6)).child(x.text.clone())).child(soft(t, x.area.clone()))));
        }
        if rows.is_empty() { rows.push(list_row(t, true).child(soft(t, "No tienes nada ese día."))); }
        let close = close_button("close-day", t).on_click(cx.listener(|t, _, _, cx| { t.open_day = None; cx.notify(); }));
        card(t, 4).debug_selector(|| "day-detail".into())
            .child(row().items_start().child(two(h2(format!("{} {}", capitalize(dates::WEEKDAYS[dates::weekday(k)]), dates::short(&f))), soft(t, capitalize(&dates::when(&f, h))))).child(close))
            .child(div().flex().flex_col().children(rows))
    }
}
