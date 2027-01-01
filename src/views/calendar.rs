//! Calendar: today, tomorrow and later, the whole month and what is coming.
use crate::{data::{*, Task}, dates, widgets::*, dashboard::*, format::*};
use gpui::{prelude::*, *};

impl Dashboard {
    pub fn calendar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, h, r) = (self.d.clone(), self.today_day(), Tone::Pink);
        let (a, m) = { let (a, m, _) = dates::parse(&format!("{}-01", self.cal)).map_or((2027, 1, 1), dates::parts); (a, m) };
        let arrow = |id: &'static str, s: &'static str, n: i64, cx: &mut Context<Self>| button(id, Tone::Card, s).on_click(cx.listener(move |t, _, _, cx| { t.cal = dates::shift_month(&t.cal, n); cx.notify(); }));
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
            let mut v: Vec<(Tone, String)> = events.iter().filter(|c| c.date <= k && k <= c.until.unwrap_or(c.date)).map(|c| (c.tone, c.title.clone())).collect();
            v.extend(d.tasks.iter().filter(|t| !t.done && date(t) == Some(k)).map(|t| (tone_of(&t.area), t.text.clone())));
            v.extend(d.classes(k).into_iter().map(|c| (c.tone, c.short_name.unwrap_or(c.title))));
            let extra = v.len().saturating_sub(4);
            div().min_w_0().min_h(px(96.)).p(px(6.)).rounded(px(12.)).bg(rgb(BACKGROUND)).flex().flex_col().gap(px(3.)).when(k == h, |d| d.border_2().border_color(rgb(LIGHT))).when(i == 0, |d| d.col_start((dates::weekday(k) as i16 + 6) % 7 + 1))
                .child(div().text_size(px(14.)).line_height(px(18.)).font_weight(FontWeight::MEDIUM).child((i + 1).to_string())).children(v.into_iter().take(if extra > 0 { 3 } else { 4 }).map(|(t, s)| mark(t, s))).when(extra > 0, |d| d.child(div().text_size(px(11.5)).line_height(px(16.)).text_color(rgb(MUTED)).child(format!("{} más", extra + 1))))
        });
        let month = card(Tone::Card, 8).child(div().grid().grid_cols(7).gap(px(6.)).children(dates::MONDAY_FIRST.map(|s| div().text_center().text_size(px(13.)).text_color(rgb(MUTED)).child(s))).children(days));

        let t = Tone::Card;
        let coming = events.iter().filter(|c| c.until.unwrap_or(c.date) >= h && !c.holiday).take(9).enumerate().map(|(i, c)| {
            let f = dates::iso(c.date);
            let due = match c.until { Some(z) => format!("Del {} al {}", dates::short(&f), dates::short(&dates::iso(z))), None => [dates::short(&f), dates::when(&f, h), c.time.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ") };
            list_row(t, i == 0).child(div().flex_none().w(px(11.)).h(px(34.)).rounded(px(6.)).bg(rgb(c.tone.color()))).child(div().flex_1().min_w_0().child(c.title.clone()).child(soft(t, due))).children(c.value.map(|v| div().flex_none().child(millions(v))))
        });
        let coming = card(t, 4).child(h2("Lo que viene")).child(div().flex().flex_col().children(coming));
        let holiday: Vec<_> = events.iter().filter(|c| c.holiday && c.date >= h).collect();
        let holiday = (!holiday.is_empty()).then(|| card(Tone::Yellow, 12).child(h2("Festivos de Colombia")).child(div().grid().grid_cols(4).gap(px(16.)).children(holiday.iter().map(|c| two(strong(dates::short(&dates::iso(c.date))), div().child(c.title.clone())).child(soft(Tone::Yellow, capitalize(dates::WEEKDAYS[dates::weekday(c.date)])))))));
        div().child(head).children(self.source_notice(&["google"])).child(grid().child(day).child(month).child(coming).children(holiday)).into_any_element()
    }
}
