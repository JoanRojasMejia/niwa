//! Work and University.
use crate::{data::*, dates, widgets::*, dashboard::*, format::*};
use gpui::{prelude::*, *};

impl Dashboard {
    fn issue(&self, x: &Issue, t: Tone, first: bool, detail: String, end: Option<Div>, start: Option<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let url = format!("{}/browse/{}", self.d.jira.site, x.key);
        list_row(t, first).id(SharedString::from(x.key.clone())).cursor_pointer().hover(|s| s.opacity(0.8)).children(start).child(div().flex_1().min_w_0().child(x.title.clone()).child(soft(t, detail))).children(end)
            .on_click(cx.listener(move |_, _, _, cx| if url.starts_with("https://") { cx.open_url(&url) }))
    }
    pub fn work(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, o, a, t) = (self.d.clone(), Tone::Dark, Tone::Blue, Tone::Card);
        let open: Vec<_> = d.jira.open.iter().enumerate().map(|(i, x)| self.issue(x, o, i == 0, format!("{}, sin cambios desde el {}", x.key, dates::short(&x.moved_at)), Some(pill(o, x.status.clone())), None, cx)).collect();
        let others: Vec<_> = d.tasks.iter().filter(|t| t.area == "Trabajo" && !t.done).enumerate().map(|(i, x)| self.task(x, a, i == 0, cx)).collect();
        let done: Vec<_> = d.jira.done.iter().map(|x| self.issue(x, t, false, x.key.clone(), None, Some(div().w(px(130.)).flex_none().flex().child(pill(t, dates::short(&x.moved_at)))), cx)).collect();
        let nothing = |v: bool, s: &'static str| v.then(|| div().py(px(10.)).child(s));
        div().child(header("Trabajo")).children(self.source_notice(&["jira"])).child(grid()
            .child(card(o, 7).child(row().child(h2("Tus HUs abiertas")).child(pill(o, open.len().to_string()))).children(nothing(open.is_empty(), "No tienes HUs abiertas.")).child(div().flex().flex_col().children(open)))
            .child(card(a, 5).child(h2("Otras cosas del trabajo")).children(nothing(others.is_empty(), "Nada anotado.")).child(div().flex().flex_col().children(others)).child(div().mt_auto().child(self.form(Field::Work, None, "add-work", a, "Agregar", cx))))
            .child(card(t, 12).child(h2("Lo último que terminaste")).child(div().grid().grid_cols(2).gap_x(px(28.)).children(done)))).into_any_element()
    }

    pub fn education(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(u) = &self.d.university else { return header("Universidad").into_any_element() };
        let completed: i64 = u.history.iter().map(|h| h.credits).sum();
        let final_grade = |n: &Grade| u.history.iter().find(|h| h.code == n.code && h.term == u.term).map(|h| h.grade);
        let p = completed as f32 / u.required.max(1) as f32;
        let grade = |x: Option<f64>, n| x.map_or(String::new(), |x| number(x, n));
        let (v, a, o, t) = (Tone::Green, Tone::Yellow, Tone::Dark, Tone::Card);
        let summary = [
            card(v, 4).child(h2("Promedio acumulado")).child(big(grade(self.d.average(), 2))).child(soft(v, u.degree.clone()).mt_auto()),
            card(a, 4).child(h2(format!("Semestre {}", u.term))).child(big(grade(average(u.grades.iter().filter_map(|n| Some((final_grade(n)?, n.credits)))), 2))).child(soft(a, format!("{}, {} créditos", count_of(u.grades.len(), "materia", "materias"), u.grades.iter().map(|n| n.credits).sum::<i64>())).mt_auto()),
            card(o, 4).child(h2("Avance de la carrera")).child(big(format!("{}%", (p * 100.).round()))).child(bar(o, 16., [(p, YELLOW)]).mt_auto()).child(soft(o, format!("{completed} de {} créditos", u.required))),
        ];
        let tones = [Tone::Blue, Tone::Yellow, Tone::Pink, Tone::Lilac, Tone::Green];
        let week = (1..=6).map(|d| {
            let mut c: Vec<_> = u.classes.iter().enumerate().flat_map(|(j, c)| c.slots.iter().filter(move |f| f.0 == d).map(move |f| (f.1, f.2, c, j))).collect();
            c.sort_by_key(|x| x.0);
            div().min_w_0().flex().flex_col().gap(px(8.)).child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(capitalize(dates::WEEKDAYS[d]))).children(c.into_iter().map(|(x, y, c, j)| {
                let p = tones[j % 5].skin();
                div().p(px(10.)).rounded(px(14.)).bg(p.background).text_color(p.text).text_size(px(15.)).line_height(px(20.)).font_weight(FontWeight::MEDIUM).child(c.name.clone()).child(div().mt(px(4.)).text_size(px(13.)).line_height(px(18.)).font_weight(FontWeight::NORMAL).child(format!("{} a {}", dates::time(x * 60), dates::time(y * 60))).children(c.room.clone()))
            }))
        });
        let schedule = card(t, 12).child(row().child(h2(format!("Tu horario {}", u.next_term))).child(soft(t, format!("{}, {} créditos", count_of(u.classes.len(), "materia", "materias"), u.classes.iter().map(|c| c.credits).sum::<i64>())))).child(div().grid().grid_cols(6).gap(px(10.)).children(week));
        // the dates are only asked for if they are missing or the term is already over
        let term_dates = (u.begin.is_none() || u.end.as_ref().is_none_or(|f| self.d.today > *f)).then(|| card(a, 12).child(h2("¿Cuándo empieza y termina el semestre?")).child(soft(a, "Con esas fechas, tus clases aparecen en Agenda y en Hoy.")).child(div().flex().gap(px(8.)).child(div().w(px(220.)).flex().child(self.field(Field::From))).child(div().w(px(220.)).flex().child(self.field(Field::To))).child(button("save-term", a, "Guardar fechas").on_click(cx.listener(|t, _, _, cx| t.submit(Field::From, cx))))));
        let links = [("notas", "Ver notas"), ("horario", "Ver horario")].into_iter().filter_map(|(k, s)| Some((k, s, u.links.get(k).filter(|e| e.starts_with("https://"))?.clone()))).map(|(k, s, e)| button(k, t, s).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&e)))).collect::<Vec<_>>();
        // without grades per cutoff, those three columns are unnecessary
        let cuts = u.grades.iter().any(|n| n.m1.or(n.m2).or(n.m3).is_some());
        let visible_columns = |v: Vec<AnyElement>| v.into_iter().enumerate().filter(move |(i, _)| cuts || *i == 0 || *i == 4).map(|x| x.1);
        let widths: &[f32] = if cuts { &[5., 1.3, 1.3, 1.3, 1.5] } else { &[5., 1.5] };
        let head = cells(widths, visible_columns(["Materia", "Corte 1", "Corte 2", "Corte 3", "Definitiva"].map(|s| soft(t, s).into_any_element()).into()));
        let rows = u.grades.iter().map(|n| {
            let c = |x: Option<f64>| div().child(x.map_or(String::new(), |x| number(x, if (x * 10.).fract().abs() > 1e-3 && (x * 10.).fract().abs() < 0.999 { 2 } else { 1 }))).into_any_element();
            cells(widths, visible_columns(vec![two(div().child(n.course.clone()), soft(t, format!("{} créditos", n.credits))).into_any_element(), c(n.m1), c(n.m2), c(n.m3), strong(grade(final_grade(n), 1)).text_size(px(18.)).into_any_element()])).py(px(10.)).border_t_1().border_color(rgb(LINE))
        });
        div().child(header("Universidad").child(div().flex().gap(px(8.)).children(links))).child(grid().children(summary).children(term_dates).child(schedule).child(card(t, 12).child(h2(format!("Notas de {}", u.term))).child(div().flex().flex_col().child(head.pb(px(8.))).children(rows)))).into_any_element()
    }
}
