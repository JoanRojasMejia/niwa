//! Money and Investments. No money moves from here: you only correct what the app has on record.
use crate::{data::*, dates, widgets::*, dashboard::*, format::*};
use gpui::{prelude::*, *};
use std::collections::{BTreeMap, BTreeSet};

fn bars(t: Tone, mut v: Vec<(String, f64)>, total: f64) -> Div {
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    div().flex().flex_col().gap(px(13.)).children(v.into_iter().enumerate().map(|(i, (k, n))| div().flex().items_center().gap(px(14.)).child(div().w(relative(0.3)).flex_none().child(k)).child(div().flex_1().child(bar(t, 12., [((n / total.max(1.)).max(0.02) as f32, SERIES[i % 6])]))).child(strong(pesos(n)).w(px(104.)).flex_none().text_right())))
}

impl Dashboard {
    pub fn money(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, y, t, r) = (self.d.clone(), Tone::Yellow, Tone::Card, Tone::Pink);
        let mut by_month: BTreeMap<&str, f64> = BTreeMap::new();
        for c in &d.purchases { *by_month.entry(&c.m).or_default() += c.v; }
        let all: BTreeSet<&str> = d.months.iter().map(|m| m.key.as_str()).chain(by_month.keys().copied()).collect();
        if all.is_empty() { return div().child(header("Dinero")).child(grid().child(card(y, 12).child(h2("No pude leer tus finanzas")))).into_any_element(); }
        let pick = |k: String, d: Stateful<Div>, cx: &mut Context<Self>| d.cursor_pointer().on_click(cx.listener(move |t, _, _, cx| { t.month = k.clone(); cx.notify(); }));
        let tabs: Vec<_> = d.months.iter().rev().take(6).rev().map(|m| { let on = m.key == self.month; let b = div().id(SharedString::from(format!("m{}", m.key))).h(px(40.)).px(px(15.)).rounded_full().flex().items_center().font_weight(FontWeight::MEDIUM).map(|d| if on { d.bg(rgb(YELLOW)).text_color(rgb(INK)) } else { d.bg(rgb(0x2c2940)) }).child(capitalize(dates::month(&m.key))); pick(m.key.clone(), b, cx) }).collect();
        let summary = d.months.iter().find(|m| m.key == self.month).map(|m| [
            card(y, 4).child(h2("Te sobra")).child(big(pesos(m.income - m.expenses))).child(soft(y, format!("Entran {} y salen {}, según tu nota.", pesos(m.income), pesos(m.expenses))).mt_auto()),
            card(t, 8).child(h2(format!("A dónde va tu nómina de {}", dates::month(&m.key)))).child(bars(t, m.sections.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect(), m.income)),
        ]);
        let cm = if by_month.contains_key(self.month.as_str()) { self.month.as_str() } else { by_month.keys().last().copied().unwrap_or("") }.to_string();
        let mx = by_month.values().copied().fold(1., f64::max);
        let cols: Vec<_> = by_month.iter().rev().take(12).rev().map(|(k, v)| {
            let on = *k == cm;
            let b = div().id(SharedString::from(format!("c{k}"))).flex_1().flex().flex_col().items_center().gap(px(5.)).hover(|s| s.opacity(0.8)).child(div().text_size(px(14.)).child(short(v / 1e6, 1))).child(div().w_full().h(px((v / mx * 140.).max(3.) as f32)).rounded(px(10.)).bg(rgb(if on { CORAL } else { BLUE }))).child(div().text_size(px(13.5)).when(on, |d| d.font_weight(FontWeight::BOLD)).child(dates::month(k).chars().take(3).collect::<String>()));
            pick(k.to_string(), b, cx)
        }).collect();
        let mut month_purchases: Vec<&Purchase> = d.purchases.iter().filter(|c| c.m == cm).collect();
        let mut cat: BTreeMap<&str, f64> = BTreeMap::new();
        for c in &month_purchases { *cat.entry(&c.k).or_default() += c.v; }
        let mut cat: Vec<_> = cat.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        cat.sort_by(|a, b| b.1.total_cmp(&a.1)); cat.truncate(6);
        let until = month_purchases.iter().map(|c| c.f.as_str()).max().filter(|f| f.get(8..10).and_then(|x| x.parse::<u32>().ok()).is_some_and(|x| x < 24)).map(dates::short);
        month_purchases.sort_by(|a, b| b.v.total_cmp(&a.v));
        let years: BTreeSet<&str> = by_month.keys().filter_map(|k| k.get(..4)).collect();
        let year = if years.len() == 1 { years.iter().map(|a| format!(" en {a}")).collect() } else { String::new() };
        let expenses = (!by_month.is_empty()).then(|| [
            card(t, 7).child(h2(format!("Compras con tarjeta{year}"))).child(div().mt_auto().h(px(196.)).flex().items_end().gap(px(10.)).children(cols)).child(soft(t, "En millones. Sale de tus extractos y no incluye débito.")),
            card(t, 5).child(h2(format!("En qué gastaste en {}", dates::month(&cm)))).child(bars(t, cat, *by_month.get(cm.as_str()).unwrap_or(&1.))).children(until.map(|f| soft(t, format!("Mes incompleto: hay compras hasta el {f}.")).mt_auto())),
        ]);
        let owed = (!d.owed_to_me.is_empty()).then(|| card(r, 12).child(row().child(h2("Te deben")).child(strong(pesos(d.owed_to_me.iter().map(|x| x.pending).sum())))).child(div().flex().flex_col().children(d.owed_to_me.iter().enumerate().map(|(i, x)| list_row(r, i == 0).justify_between().child(x.person.clone()).child(strong(pesos(x.pending)))))));
        let biggest = (!month_purchases.is_empty()).then(|| card(t, 12).child(h2(format!("Las compras más grandes de {}", dates::month(&cm)))).child(div().flex().flex_col().children(month_purchases.iter().take(8).enumerate().map(|(i, c)| list_row(t, i == 0).child(pill(t, c.f.get(8..10).unwrap_or("").to_string()).self_center().w(px(40.)).text_center()).child(div().flex_1().min_w_0().child(c.c.clone()).child(soft(t, format!("{}, {}", c.k, c.b)))).child(strong(pesos(c.v)))))));
        div().child(header("Dinero").child(div().flex().gap(px(8.)).children(tabs))).child(grid().children(summary.into_iter().flatten()).children(expenses.into_iter().flatten()).children(owed).children(biggest)).into_any_element()
    }

    /// By app: name, value, gain over what was put in, and color.
    pub fn by_app(&self) -> Vec<(String, f64, Option<(f64, f64)>, u32)> {
        let mut v: Vec<(String, f64, f64, f64)> = vec![];
        for p in &self.d.positions {
            let i = v.iter().position(|x| x.0 == p.app).unwrap_or_else(|| { v.push((p.app.clone(), 0., 0., 0.)); v.len() - 1 });
            let x = p.cop.unwrap_or(0.);
            v[i].1 += x;
            if let Some(c) = p.cost_cop.filter(|c| *c > 0.) { v[i].2 += c; v[i].3 += x - c; }
        }
        v.into_iter().enumerate().map(|(i, (n, x, c, g))| { (n, x, (c > 0.).then(|| (g, g / c)), SERIES[i % SERIES.len()]) }).collect()
    }

    fn line(&self, cx: &mut Context<Self>) -> Div {
        let s = self.d.series.clone();
        if s.len() < 2 { return div().child("Todavía no hay historia para dibujar."); }
        let (mn, mx) = s.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x.1), b.max(x.1)));
        let (n, i) = (s.len(), self.point.unwrap_or(s.len() - 1).min(s.len() - 1));
        let (bounds, v) = (self.chart_bounds.clone(), s.iter().map(|x| ((x.1 - mn) / (mx - mn).max(1.)) as f32).collect::<Vec<_>>());
        let drawing = canvas(move |b, _, _| bounds.set(b), move |b, _, w, _| {
            let q = |i: usize| point(b.left() + px(8.) + (b.size.width - px(16.)) * (i as f32 / (n - 1) as f32), b.bottom() - px(8.) - (b.size.height - px(16.)) * v[i]);
            let mut t = PathBuilder::stroke(px(3.5));
            for i in 0..n { if i == 0 { t.move_to(q(i)) } else { t.line_to(q(i)) } }
            if let Ok(t) = t.build() { w.paint_path(t, rgb(0x6f97e6)); }
            let p = q(i);
            w.paint_quad(fill(Bounds::new(point(p.x - px(0.5), b.top()), size(px(1.), b.size.height)), rgba(0xf0edf766)));
            w.paint_quad(fill(Bounds::centered_at(p, size(px(18.), px(18.))), rgb(0x211f2d)).corner_radii(px(9.)));
            w.paint_quad(fill(Bounds::centered_at(p, size(px(12.), px(12.))), rgb(CORAL)).corner_radii(px(6.)));
        }).size_full();
        div().flex().flex_col().gap(px(8.)).child(div().text_right().font_weight(FontWeight::SEMIBOLD).child(format!("{}, {}", pesos(s[i].1), dates::short(&s[i].0))))
            .child(div().id("line").w_full().h(px(200.)).child(drawing)
                .on_mouse_move(cx.listener(move |t, e: &MouseMoveEvent, _, cx| { let b = t.chart_bounds.get(); let x = f32::from(e.position.x - b.left() - px(8.)) / f32::from(b.size.width - px(16.)).max(1.); let i = Some((x.clamp(0., 1.) * (n - 1) as f32).round() as usize); if t.point != i { t.point = i; cx.notify(); } }))
                .on_hover(cx.listener(|t, inside: &bool, _, cx| if !inside { t.point = None; cx.notify(); })))
            .child(row().child(soft(Tone::Card, dates::short(&s[0].0))).child(soft(Tone::Card, dates::short(&s[n - 1].0))))
    }

    /// The dialog to correct an investment.
    pub fn edit_dialog(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (p, t) = (self.editing.as_ref().and_then(|id| self.d.positions.iter().find(|p| p.id == *id))?, Tone::Lilac);
        let cash = p.kind == "efectivo";
        let what = match p.kind.as_str() { "accion" => "Escribe cuántas acciones tienes.".into(), "cripto" => "Escribe cuánto tienes, por ejemplo 0,0025.".into(), "fondo" => format!("Escribe el saldo en pesos que ves en {}. Desde ahí se actualiza solo con el valor diario del fondo.", p.app), _ => format!("Escribe el saldo en {}.", if p.currency == "USD" { "dólares" } else { "pesos" }) };
        let question = |s: &'static str, c: Field| div().flex().flex_col().gap(px(6.)).child(div().font_weight(FontWeight::MEDIUM).child(s)).child(div().flex().child(self.field(c)));
        Some(div().absolute().inset_0().bg(rgba(0x0c0b12b3)).occlude().flex().items_center().justify_center().child(card(t, 1).w(px(460.)).gap(px(16.)).child(h2(format!("{}, {}", p.name, p.app))).child(soft(t, what))
            .child(question("¿Cuánto tienes hoy?", Field::Amount)).child(question(if cash { "¿Cuánto has puesto, sin contar intereses?" } else { "¿Cuánto pagaste en total?" }, Field::Cost)).when(cash, |d| d.child(question("¿Cuánto crece al año, en %?", Field::Rate)))
            .child(div().flex().justify_end().gap(px(8.)).child(choice("cancel", false, "Cancelar").h(px(44.)).on_click(cx.listener(|t, _, _, cx| { t.editing = None; cx.notify(); }))).child(button("save", t, "Guardar").on_click(cx.listener(|t, _, _, cx| t.submit(Field::Amount, cx)))))))
    }

    pub fn investments(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, o, t, v) = (self.d.clone(), Tone::Dark, Tone::Card, Tone::Green);
        let trm = d.trm.filter(|x| *x > 0.);
        let (cost, gain) = d.positions.iter().filter_map(|p| Some((p.cost_cop.filter(|c| *c > 0.)?, p.cop?))).fold((0., 0.), |(c, g), (k, x)| (c + k, g + x - k));
        let day: f64 = d.positions.iter().filter_map(|p| p.day).sum();
        let apps = self.by_app();
        let total = card(o, 5).child(h2("Total entre tus apps")).child(big(pesos(d.total))).children(trm.map(|x| soft(o, format!("{} con la TRM de {}", dollars(d.total / x), pesos(x)))))
            .when(cost > 0., |e| e.child(div().flex().gap(px(6.)).child(up_or_down(o, gain, format!("{} ({})", pesos(gain.abs()), percent(gain / cost)))).child(if gain < 0. { "menos de lo que pusiste" } else { "más de lo que pusiste" })))
            .when(day != 0., |e| e.child(up_or_down(o, day, format!("{} en el último día", pesos(day.abs()))))).child(div().mt_auto().child(bar(o, 22., apps.iter().map(|a| ((a.1 / d.total.max(1.)) as f32, a.3)))))
            .child(div().flex().flex_col().gap(px(5.)).children(apps.into_iter().map(|(n, x, g, c)| row().child(div().flex().items_center().gap(px(9.)).child(div().size(px(12.)).rounded(px(4.)).bg(rgb(c))).child(n)).child(div().flex().gap(px(8.)).child(pesos(x)).children(g.map(|g| up_or_down(o, g.0, percent(g.1))))))));
        // cash does not go up or down, so it is left out of the line
        let tracked: Vec<&str> = d.positions.iter().filter(|p| p.ticker.is_some()).map(|p| p.name.as_str()).collect();
        let line = card(t, 7).child(h2("Lo que sube y baja, día a día")).child(self.line(cx)).child(soft(t, format!("{}. Pasa el cursor para ver cada día.", if tracked.is_empty() { "En pesos con la TRM de hoy".into() } else { format!("{}, en pesos con la TRM de hoy", tracked.join(", ")) })).mt_auto());
        let growing: Vec<_> = d.positions.iter().filter_map(|p| Some((p.app.clone(), p.native.filter(|n| *n > 0.)?, p.rate.filter(|t| *t > 0.)?))).collect();
        let earnings = trm.filter(|_| !growing.is_empty()).map(|trm| {
            let f = |n: f64| growing.iter().map(|c| c.1 * ((1. + c.2).powf(1. / n) - 1.)).sum::<f64>();
            card(v, 12).child(row().child(h2("Tus dólares que crecen solos")).child(dollars(growing.iter().map(|c| c.1).sum()))).child(div().grid().grid_cols(3).gap(px(16.)).children([(f(365.), "Al día"), (f(12.), "Al mes"), (f(1.), "Al año")].map(|(n, s)| two(big(dollars(n)), soft(v, format!("{s}, {}", pesos(n * trm)))))))
                .child(soft(v, format!("{}. Es un cálculo con la tasa de hoy, si no retiras nada.", growing.iter().map(|c| format!("{} al {} anual", c.0, percent(c.2))).collect::<Vec<_>>().join(" y "))))
        });
        let w = [4.2, 1.6, 2., 2., 2., 1.1];
        let rows = d.positions.iter().map(|p| {
            let amount = if p.kind == "efectivo" { String::new() } else { p.amount.map_or(String::new(), |c| short(c, 6)) };
            let price = match (p.rate, p.price) { (Some(x), _) if x > 0. => div().child(format!("{} anual", percent(x))), (_, Some(x)) => div().child(currency(x, &p.currency)), _ => div() };
            let pct = p.day_pct.map(|x| up_or_down(t, x, format!("{}%", short(x.abs(), 1))).text_size(px(14.)));
            let value = div().flex().flex_col().items_end().child(p.cop.map_or("Falta".into(), pesos)).when(p.currency == "USD", |e| e.children(p.native.map(|n| soft(t, dollars(n)))));
            let g = p.gain.map_or(div(), |g| div().flex().flex_col().items_end().child(up_or_down(t, g, currency(g.abs(), &p.currency))).children(p.cost.filter(|c| *c > 0.).map(|c| soft(t, percent(g / c)))));
            cells(&w, [two(div().child(p.name.clone()), soft(t, p.app.clone())).into_any_element(), div().child(amount).into_any_element(), div().flex().flex_col().items_end().child(price).children(pct).into_any_element(), value.into_any_element(), g.into_any_element(), div().child({ let id = p.id.clone(); quiet_button(format!("edit-{}", p.id), "Editar").on_click(cx.listener(move |t, _, w, cx| t.edit(&id, w, cx))) }).into_any_element()]).py(px(10.)).border_t_1().border_color(rgb(LINE))
        });
        let table = card(t, 12).child(h2("Cada inversión")).child(div().flex().flex_col().child(cells(&w, ["Inversión", "Cantidad", "Precio", "Valor", "Ganancia", ""].map(|x| soft(t, x).into_any_element())).pb(px(8.))).children(rows)).child(soft(t, "La ganancia compara con lo que pusiste, al dólar de hoy: no cuenta si el dólar subió o bajó."));
        div().child(header("Inversiones")).child(grid().child(total).child(line).children(earnings).child(table)).into_any_element()
    }
}
