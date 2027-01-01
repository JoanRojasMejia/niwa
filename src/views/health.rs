//! Health: workouts from Hevy and metrics from the watch.
use crate::{data::*, dates, widgets::*, dashboard::*, format::*};
use gpui::{prelude::*, *};

fn set_label(e: &Lift) -> (String, String) {
    let n = |x: Option<f64>| x.filter(|x| *x > 0.);
    match (n(e.kg), n(e.reps), n(e.secs), n(e.m)) {
        (Some(k), r, ..) => (format!("{} kg", short(k, 1)), r.map_or(String::new(), |r| format!("× {r}"))),
        (_, Some(r), ..) => (format!("{r}"), "repeticiones".into()),
        (_, _, Some(s), _) => (format!("{}", (s / 60.).round().max(1.)), "min".into()),
        (.., Some(m)) => (short(m / 1000., 1), "km".into()),
        _ => ("Hecho".into(), String::new()),
    }
}
/// `date` is the workout's: the year of `since` is only mentioned if it is a different one.
fn comparison(e: &Lift, date: &str) -> String {
    let Some(a) = &e.before else { return "Primera vez".into() };
    let (k, r) = (e.kg.unwrap_or(0.) - a.kg.unwrap_or(0.), e.reps.unwrap_or(0.) - a.reps.unwrap_or(0.));
    let n = if k != 0. { k } else { r };
    if n == 0. {
        return match &e.since {
            Some(d) if e.kg.is_some_and(|k| k > 0.) => format!("Mismo peso desde el {}{}", dates::short(d), if d.get(..4) == date.get(..4) { String::new() } else { format!(" de {}", d.get(..4).unwrap_or("")) }),
            _ => "Igual que la vez anterior".into(),
        };
    }
    format!("{} {} {}", if n > 0. { "▲" } else { "▼" }, short(n.abs(), 1), if k != 0. { "kg" } else if n.abs() == 1. { "repetición" } else { "repeticiones" })
}

/// How a watch metric is shown.
struct Metric { name: &'static str, key: &'static str, tone: Tone, width: u16, write: fn(f64) -> String, goal: Option<f64>, note: &'static str }

impl Dashboard {
    fn measure(&self, m: &Metric) -> Option<Div> {
        let h = self.today_day();
        let v: Vec<Option<f64>> = (0..14).map(|i| self.d.measure(h - 13 + i, m.key)).collect();
        let i = v.iter().rposition(Option::is_some)?;
        let u: Vec<f64> = v.iter().flatten().copied().collect();
        let (mx, mn) = (u.iter().copied().fold(f64::MIN, f64::max), if m.goal.is_some() { 0. } else { u.iter().copied().fold(f64::MAX, f64::min) * 0.9 });
        let note = format!("{}Promedio: {}", m.note, (m.write)(u.iter().sum::<f64>() / u.len() as f64));
        Some(card(m.tone, m.width).child(row().child(h2(m.name)).child(soft(m.tone, self.day_label(&dates::iso(h - 13 + i as i64))))).child(big((m.write)(v[i]?))).child(soft(m.tone, note))
            .child(columns(m.tone, v.iter().map(|x| x.map_or((0., false), |x| ((((x - mn) / (mx - mn).max(1e-9)) as f32).max(0.08), m.goal.is_none_or(|g| x >= g)))))))
    }

    /// The week's habits. The ones that depend on Hevy or the watch are marked automatically.
    fn habits(&self, cx: &mut Context<Self>) -> Div {
        let (y, h, d) = (Tone::Green, self.today_day(), &self.d);
        let (mon, p) = (dates::monday_of(h), y.skin());
        let day = |c: Stateful<Div>| c.w(px(52.)).h(px(34.)).flex_none().rounded(px(11.)).flex().items_center().justify_center();
        let head = div().flex().items_center().gap(px(8.)).child(div().flex_1()).children(dates::MONDAY_FIRST.map(|s| div().w(px(52.)).flex_none().text_center().text_size(px(13.)).text_color(p.soft).child(s))).child(div().w(px(32.)).flex_none());
        let rows = d.habits.list.iter().map(|x| div().flex().items_center().gap(px(8.)).child(div().flex_1().min_w_0().child(x.name.clone())).children((0..7).map(|i| {
            let (k, f) = (mon + i, dates::iso(mon + i));
            let auto_done = d.auto_done(x, &f);
            let on = auto_done || d.habits.marks.get(&f).is_some_and(|m| m.contains(&x.id));
            let (id, name) = (x.id.clone(), format!("habit-{}-{i}", x.id));
            let n = name.clone();
            day(div().id(SharedString::from(name)).debug_selector(move || n)).when(k == h, |d| d.border_2().border_color(p.text)).map(|d| if on { d.bg(rgb(INK)).child(icon("check", 17., rgb(0xffffff))) } else { d.bg(rgba(0x17151c1f)) })
                .map(|d| if k > h { d.opacity(0.45) } else if auto_done { d } else { d.cursor_pointer().on_click(cx.listener(move |t, _, _, cx| t.change(Change::ToggleHabit { id: id.clone(), day: f.clone() }, cx))) })
        })).child(self.remove_button(format!("x-{}", x.id), y, Change::RemoveHabit(x.id.clone()), cx))).collect::<Vec<_>>();
        let ideas: Vec<_> = ["Entrenar", "Caminar 8.000 pasos", "Dormir 7 horas", "Tomar agua", "Comer fruta o verdura", "Leer un rato", "Estirar"].into_iter().filter(|i| d.habits.list.len() < 6 && !d.habits.list.iter().any(|x| x.name == *i))
            .map(|i| choice(format!("idea-{i}"), false, format!("+ {i}")).on_click(cx.listener(move |t, _, _, cx| { t.fill_field(Field::Habit, i, cx); t.submit(Field::Habit, cx); }))).collect();
        card(y, 12).child(h2("Tus hábitos esta semana")).map(|t| if rows.is_empty() { t.child("Todavía no tienes hábitos. Toca una idea o escribe el tuyo.") } else { t.child(head).children(rows) })
            .when(d.health.hevy || d.health.watch, |t| t.child(soft(y, "Entrenar, moverte, los pasos y dormir se marcan solos con tus datos.")))
            .when(!ideas.is_empty(), |t| t.child(div().flex().flex_wrap().gap(px(8.)).children(ideas))).child(self.form(Field::Habit, None, "add-habit", y, "Agregar", cx))
    }
    /// How you feel, how long you slept if the watch did not say, and your last weight.
    fn mood(&self, width: u16, cx: &mut Context<Self>) -> Div {
        let (y, d) = (Tone::Yellow, &self.d);
        let today = d.habits.days.get(&d.today).cloned().unwrap_or_default();
        let mood = ["Mal", "Regular", "Normal", "Bien", "Muy bien"].into_iter().enumerate().map(|(i, s)| { let n = i as f64 + 1.; choice(format!("mood-{}", i + 1), today.mood == Some(n), s).on_click(cx.listener(move |t, _, _, cx| t.change(Change::Mood(n), cx))) }).collect::<Vec<_>>();
        let sleep = d.measure(self.today_day(), "sueno").is_none().then(|| (4..=9).map(|i| { let n = f64::from(i); choice(format!("sleep-{i}"), today.sleep == Some(n), match i { 4 => "4 o menos".into(), 9 => "9 o más".into(), i => i.to_string() }).on_click(cx.listener(move |t, _, _, cx| t.change(Change::Sleep(n), cx))) }).collect::<Vec<_>>());
        let kg = |n: f64| format!("{} kg", short(n, 1));
        let weight = d.health.weight.last().map(|u| { let p = &d.health.weight[0]; soft(y, format!("Tu último peso: {}, {}.{}", kg(u.1), dates::short(&u.0), if d.health.weight.len() > 1 { format!(" Empezaste en {} el {}.", kg(p.1), dates::short(&p.0)) } else { String::new() })).mt_auto() });
        let group = |v: Vec<Stateful<Div>>| div().flex().flex_wrap().gap(px(8.)).children(v);
        card(y, width).child(h2("¿Cómo te sientes hoy?")).child(group(mood)).children(sleep.map(|v| div().flex().flex_col().gap(px(12.)).child(h2("¿Cuántas horas dormiste?")).child(group(v)))).children(weight)
    }
    fn health_events(&self, width: u16, cx: &mut Context<Self>) -> Div {
        let r = Tone::Pink;
        let v: Vec<_> = self.d.tasks.iter().filter(|t| t.area == "Salud" && !t.done).enumerate().map(|(i, t)| self.task(t, r, i == 0, cx)).collect();
        card(r, width).child(h2("Citas y pendientes")).map(|t| if v.is_empty() { t.child("Sin citas ni pendientes de salud.") } else { t.child(div().flex().flex_col().children(v)) }).child(div().mt_auto().child(self.form(Field::Event, Some(Field::EventDate), "add-event", r, "Agregar", cx)))
    }

    pub fn health(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let a = if self.d.measure(self.today_day(), "sueno").is_some() { 5 } else { 6 };
        let (habits, mood, events) = (self.habits(cx), self.mood(a, cx), self.health_events(12 - a, cx));
        let (s, h) = (&self.d.health, self.today_day());
        let (o, t, a) = (Tone::Dark, Tone::Card, Tone::Blue);
        let mon = dates::monday_of(h);
        let seven = div().flex().gap(px(8.)).children((0..7).map(|i| {
            let on = s.trained.contains(&dates::iso(mon + i));
            div().flex_1().flex().flex_col().items_center().gap(px(5.)).child(div().w_full().h(px(38.)).rounded(px(12.)).bg(if on { rgb(YELLOW) } else { rgba(0xffffff1f) }).when(mon + i == h, |d| d.border_2().border_color(rgb(LIGHT))).flex().items_center().justify_center().when(on, |d| d.child(icon("check", 19., rgb(INK))))).child(soft(o, dates::MONDAY_FIRST[i as usize]).text_size(px(13.)))
        }));
        let week = card(o, 5).child(row().child(h2("Esta semana")).when(s.streak > 1, |d| d.child(pill(o, format!("{} semanas seguidas", s.streak)).bg(rgb(YELLOW)).text_color(rgb(INK))))).child(big(count_of(s.week, "día entrenado", "días entrenados"))).child(seven)
            .child(soft(o, format!("{} en los últimos 30 días, {} en tu bonsái. {} en {}.", s.month, if s.month == 1 { "una flor".into() } else { format!("{} flores", s.month) }, s.year, self.d.today.get(..4).unwrap_or(""))).mt_auto());
        let mx = s.weeks.iter().map(|x| x.days).max().unwrap_or(0).max(4) as f32;
        let weeks = card(t, 7).child(h2("Días entrenados por semana")).child(div().mt_auto().h(px(186.)).flex().items_end().gap(px(10.)).children(s.weeks.iter().map(|x| {
            let n = dates::parse(&x.monday).map_or(String::new(), |k| { let (_, m, d) = dates::parts(k); format!("{d} {}", dates::MONTHS[m as usize - 1].chars().take(3).collect::<String>()) });
            div().flex_1().flex().flex_col().items_center().gap(px(5.)).child(div().text_size(px(14.)).child(if x.days > 0 { x.days.to_string() } else { String::new() })).child(div().w_full().h(px((x.days as f32 / mx * 126.).max(3.))).rounded(px(9.)).bg(if x.days > 0 { rgb(GREEN) } else { rgb(LINE) })).child(soft(t, n).text_size(px(12.)).whitespace_nowrap())
        })));
        let last = s.last.as_ref().map(|u| card(a, 12).child(h2("Tu último entrenamiento")).child(soft(a, format!("{}, {}. El peso más alto de cada ejercicio, frente a la vez anterior.", u.title, self.day_label(&u.date).to_lowercase())))
            .child(div().grid().grid_cols(3).gap(px(10.)).children(u.exercises.iter().take(9).map(|e| { let (n, r) = set_label(e); div().min_w_0().p(px(14.)).rounded(px(16.)).bg(rgba(0x17151c12)).flex().flex_col().gap(px(2.)).child(div().truncate().child(e.name.clone()))
                .child(div().flex().items_baseline().gap(px(6.)).child(div().text_size(px(25.)).line_height(px(32.)).font_weight(FontWeight::SEMIBOLD).child(n)).child(strong(r))).child(div().flex().items_center().gap(px(7.)).when(e.record, |d| d.child(pill(a, "Récord").bg(rgb(INK)).text_color(rgb(0xffffff)))).child(soft(a, comparison(e, &u.date)))) }))));
        let int = |x: f64| number(x, 0);
        let metrics = [
            Metric { name: "Sueño", key: "sueno", tone: Tone::Lilac, width: 3, write: hours, goal: Some(7.), note: "Oscuro: 7 horas o más. " },
            Metric { name: "Pasos", key: "pasos", tone: Tone::Blue, width: 3, write: int, goal: Some(8000.), note: "Oscuro: 8.000 o más. " },
            Metric { name: "Ejercicio", key: "ejercicio", tone: Tone::Green, width: 3, write: minutes, goal: Some(30.), note: "Oscuro: 30 minutos o más. " },
            Metric { name: "Pulso en reposo", key: "reposo", tone: Tone::Pink, width: 3, write: |x| format!("{} lpm", x.round()), goal: None, note: "" },
            Metric { name: "Calorías activas", key: "kcal", tone: Tone::Yellow, width: 4, write: int, goal: None, note: "" },
            Metric { name: "Variabilidad del pulso", key: "vfc", tone: Tone::Blue, width: 4, write: |x| format!("{} ms", x.round()), goal: None, note: "" },
            Metric { name: "Capacidad cardio", key: "vo2", tone: Tone::Green, width: 4, write: |x| number(x, 1), goal: None, note: "" },
        ];
        let w = [4., 2.2, 2.2, 1.8];
        let kg = |x: &LiftSet| two(div().whitespace_nowrap().child(format!("{} kg × {}", short(x.kg, 1), x.reps)), soft(t, dates::short(&x.date))).into_any_element();
        let strength = (!s.exercises.is_empty()).then(|| card(t, 8).child(h2("Cómo vas en cada ejercicio")).child(div().flex().flex_col().child(cells(&w, ["Ejercicio", "Última vez", "Tu mejor serie", "Fuerza"].map(|x| soft(t, x).into_any_element())).pb(px(8.))).children(s.exercises.iter().map(|x| {
            let c = match x.change { None => soft(t, "Una sola vez"), Some(0.) => div().child("Igual"), Some(n) => up_or_down(t, n, format!("{}%", n.abs())) };
            cells(&w, [two(div().child(x.name.clone()), soft(t, format!("{} en 3 meses", count_of(x.n, "vez", "veces")))).into_any_element(), kg(&x.last), kg(&x.best), c.into_any_element()]).py(px(10.)).border_t_1().border_color(rgb(LINE))
        }))).child(soft(t, "La fuerza se estima con el peso y las repeticiones de tu mejor serie de cada día.")));
        let m0 = s.muscles.first().map_or(1., |m| m.1.max(1.));
        let muscles = (!s.muscles.is_empty()).then(|| card(t, 4).child(h2("Lo que más trabajas")).child(div().flex().flex_col().gap(px(14.)).children(s.muscles.iter().take(8).enumerate().map(|(i, (n, v))| div().flex().flex_col().gap(px(6.)).child(row().child(n.clone()).child(soft(t, format!("{v} series")))).child(bar(t, 10., [((v / m0) as f32, SERIES[i % 6])]))))).child(soft(t, format!("{} series en las últimas 4 semanas.", s.muscles.iter().map(|m| m.1).sum::<f64>())).mt_auto()));
        let list = (!s.list.is_empty()).then(|| card(t, 12).child(h2("Tus últimos entrenamientos")).child(div().grid().grid_cols(2).gap_x(px(28.)).children(s.list.iter().take(8).map(|x| {
            let n = |v: Option<f64>| v.filter(|v| *v > 0.);
            let details = [n(x.min).map(minutes), n(x.exercises).map(|e| format!("{e} ejercicios, {} series", x.sets.unwrap_or(0.))), n(x.kg).map(|k| format!("{} kg en total", number(k, 0))), n(x.km).map(|k| format!("{} km", short(k, 2))), n(x.kcal).map(|k| format!("{} calorías", number(k, 0)))].into_iter().flatten().collect::<Vec<_>>().join(", ");
            list_row(t, false).child(div().w(px(130.)).flex_none().flex().child(pill(t, dates::short(&x.date)))).child(div().flex_1().min_w_0().child(x.title.clone()).child(soft(t, details))).child(soft(t, x.app.clone()).flex_none())
        }))));
        div().child(header("Salud")).children(self.source_notice(&["hevy", "reloj"])).child(grid().child(week).child(weeks).children(last).children(metrics.iter().filter_map(|m| self.measure(m))).child(habits).child(mood).child(events).children(strength).children(muscles).children(list)).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test; // `gpui::*` brings in another `test`
    #[test]
    fn compares_with_the_previous_time() {
        let e = |kg, reps, a: Option<(f64, f64)>| Lift { kg: Some(kg), reps: Some(reps), before: a.map(|(k, r)| PastSet { kg: Some(k), reps: Some(r) }), ..Default::default() };
        let comparison = |e: &Lift| super::comparison(e, "2027-03-01");
        let since = |f: &str| Lift { since: Some(f.into()), ..e(50., 8., Some((50., 8.))) };
        assert_eq!([comparison(&since("2027-02-03")), comparison(&since("2026-02-03"))], ["Mismo peso desde el 3 de febrero", "Mismo peso desde el 3 de febrero de 2026"]);
        assert_eq!(comparison(&e(50., 8., None)), "Primera vez");
        assert_eq!(comparison(&e(52.5, 8., Some((50., 8.)))), "▲ 2,5 kg");
        assert_eq!(comparison(&e(50., 7., Some((50., 8.)))), "▼ 1 repetición");
        assert_eq!(comparison(&e(50., 8., Some((50., 8.)))), "Igual que la vez anterior");
        assert_eq!(set_label(&e(50., 8., None)), ("50 kg".into(), "× 8".into()));
        assert_eq!(set_label(&Lift { secs: Some(90.), ..Default::default() }), ("2".into(), "min".into()));
    }
}
