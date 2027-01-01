//! Goals, Packages and Vision.
use crate::{data::*, dates, widgets::*, dashboard::*, format::*};
use gpui::{prelude::*, *};

const STEPS: [&str; 4] = ["Confirmado", "Enviado", "En Colombia", "Entregado"];

impl Dashboard {
    pub fn goals(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, y) = (self.d.clone(), Tone::Yellow);
        let step = |id: String, s: &'static str, m: &Goal, n: f64, cx: &mut Context<Self>| { let (k, v) = (m.id.clone(), m.progress + n); div().debug_selector(|| id.clone()).id(SharedString::from(id.clone())).size(px(36.)).flex_none().rounded_full().bg(rgba(0x17151c1f)).hover(|s| s.bg(rgba(0x17151c38))).flex().items_center().justify_center().text_size(px(20.)).cursor_pointer().child(s).on_click(cx.listener(move |t, _, _, cx| t.change(Change::Progress(k.clone(), v), cx))) };
        let rows: Vec<_> = d.goals.iter().enumerate().map(|(i, m)| list_row(y, i == 0).child(div().w(px(104.)).flex_none().flex().child(pill(y, m.area.clone()))).child(div().flex_1().min_w_0().child(div().when(m.progress >= 100., |d| d.line_through()).child(m.text.clone())).children(m.date.as_deref().map(|f| soft(y, format!("Para el {}", dates::short(f))))))
            .child(step(format!("-{}", m.id), "−", m, -5., cx)).child(div().w(px(180.)).flex_none().child(bar(y, 16., [((m.progress / 100.) as f32, INK)]))).child(step(format!("+{}", m.id), "+", m, 5., cx)).child(div().w(px(52.)).flex_none().text_right().font_weight(FontWeight::SEMIBOLD).child(format!("{}%", m.progress.round()))).child(self.remove_button(format!("x-{}", m.id), y, Change::RemoveGoal(m.id.clone()), cx))).collect();
        let areas = div().flex().flex_wrap().gap(px(8.)).children(AREAS.map(|x| choice(format!("goal-area-{x}"), self.goal_area == x, x).on_click(cx.listener(move |t, _, _, cx| { t.goal_area = x; cx.notify(); }))));
        let new = div().flex().flex_col().gap(px(12.)).child(areas).child(self.form(Field::Goal, Some(Field::GoalDate), "add-goal", y, "Agregar", cx));
        let degree = d.university.as_ref().map(|u| { let c: i64 = u.history.iter().map(|h| h.credits).sum(); card(Tone::Blue, 12).child(row().child(h2(format!("Terminar {}", u.degree))).child(format!("{c} de {} créditos", u.required))).child(bar(Tone::Blue, 20., [(c as f32 / u.required.max(1) as f32, INK)])) });
        let loan = (!d.installments.is_empty()).then(|| card(Tone::Pink, 12).child(row().child(h2("Préstamo de la matrícula")).child(format!("{} de {} cuotas", d.installments.iter().filter(|c| c.paid).count(), d.installments.len()))).child(big(format!("Te faltan {}", pesos(d.installments.iter().filter(|c| !c.paid).map(|c| c.value).sum()))))
            .child(div().flex().gap(px(8.)).children(d.installments.iter().map(|c| div().flex_1().h(px(38.)).rounded(px(12.)).flex().items_center().justify_center().font_weight(FontWeight::SEMIBOLD).map(|e| if c.paid { e.bg(rgb(INK)).text_color(rgb(0xffffff)) } else { e.bg(rgba(0x17151c24)) }).child(c.n.to_string())))));
        let (_, month, _) = dates::parts(self.today_day());
        let (year, ..) = dates::parts(self.today_day());
        let funds = d.funds.iter().enumerate().map(|(i, f)| {
            let t = [Tone::Blue, Tone::Yellow, Tone::Green, Tone::Pink][i % 4];
            let missing = (f.amount_due - f.balance).max(0.);
            let n = dates::parse(&f.date).map_or(1, |x| { let (a, m, _) = dates::parts(x); ((a - year) * 12 + m - month).max(1) });
            card(t, 6).child(row().child(h2(f.name.clone())).child(dates::short(&f.date))).child(big(pesos(f.balance))).child(bar(t, 16., [((f.balance / f.amount_due.max(1.)) as f32, INK)])).child(soft(t, if missing > 0. { format!("Meta: {}. Aparta {} al mes para llegar a tiempo.", pesos(f.amount_due), pesos(missing / n as f64)) } else { format!("Meta: {}. Ya la completaste.", pesos(f.amount_due)) }))
        });
        div().child(header("Metas")).child(grid().child(card(y, 12).child(h2("Tus metas de 2027")).child(div().flex().flex_col().when(rows.is_empty(), |d| d.child("¿Qué quieres lograr este año?")).children(rows)).child(new)).children(degree).children(loan).children(funds)).into_any_element()
    }

    pub fn packages(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, h) = (self.d.clone(), self.today_day());
        let q: Vec<_> = d.in_transit().into_iter().cloned().collect();
        let coming: Vec<_> = q.iter().enumerate().map(|(i, p)| {
            let t = [Tone::Blue, Tone::Yellow, Tone::Pink, Tone::Green][i % 4];
            let due = p.arrives.as_deref().map_or("La tienda aún no la da".into(), |f| format!("{} {}", if dates::parse(f).is_some_and(|x| x < h) { "Debía llegar" } else { "Llega a más tardar" }, dates::when(f, h)));
            let steps = div().flex().gap(px(6.)).children(STEPS.iter().enumerate().map(|(n, s)| div().flex_1().min_w_0().flex().flex_col().gap(px(6.)).child(div().h(px(8.)).rounded_full().bg(if n <= p.status { rgb(INK) } else { rgba(0x17151c2b) })).child(div().text_size(px(13.)).line_height(px(18.)).truncate().when(n == p.status, |d| d.font_weight(FontWeight::SEMIBOLD)).child(*s))));
            let url = (p.store == "AliExpress" && !p.order_id.is_empty() && p.order_id.bytes().all(|b| b.is_ascii_digit())).then(|| format!("https://www.aliexpress.com/p/order/detail.html?orderId={}", p.order_id));
            card(t, 6).child(h2(p.text.clone())).child(two(big(p.arrives.as_deref().map_or("Sin fecha".into(), dates::short)), soft(t, due))).child(steps).children(url.map(|u| div().mt_auto().flex().child(button(("ali", i), t, "Ver en AliExpress").on_click(cx.listener(move |_, _, _, cx| cx.open_url(&u))))))
        }).collect();
        let v = Tone::Green;
        let already: Vec<_> = d.packages.iter().filter(|p| p.status == 3).enumerate().map(|(i, p)| list_row(v, i == 0).child(div().flex_1().child(p.text.clone())).children(p.moved_at.as_deref().map(|f| pill(v, dates::short(f))))).collect();
        div().child(header("Paquetes")).child(grid().when(coming.is_empty(), |g| g.child(card(Tone::Blue, 12).child(h2("No esperas ningún paquete")))).children(coming).when(!already.is_empty(), |g| g.child(card(v, 12).child(h2("Ya llegaron")).child(div().flex().flex_col().children(already))))).into_any_element()
    }

    pub fn vision(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tones = [Tone::Yellow, Tone::Pink, Tone::Blue, Tone::Green, Tone::Lilac];
        let quote = |i: usize, s: String| card(tones[i % 5], 4).relative().min_h(px(250.)).justify_center().child(div().text_size(px(27.)).line_height(px(33.)).font_weight(FontWeight::SEMIBOLD).child(s));
        let v: Vec<Div> = self.d.vision.iter().rev().enumerate().map(|(i, v)| {
            let x = self.remove_button(format!("x-{}", v.id), tones[i % 5], Change::RemoveVision(v.id.clone()), cx).absolute().top(px(12.)).right(px(12.));
            match (v.photo, self.photos.get(&v.id)) {
                (true, Some(f)) => div().col_span(4).min_w_0().h(px(300.)).relative().child(img(f.clone()).size_full().object_fit(ObjectFit::Cover).rounded(px(24.))).children(v.text.clone().filter(|t| !t.is_empty()).map(|t| div().absolute().left(px(14.)).bottom(px(14.)).px(px(14.)).py(px(8.)).rounded(px(14.)).bg(rgba(0xffffffe6)).text_color(rgb(INK)).child(t))).child(x.bg(rgba(0xffffffd9)).text_color(rgb(INK))),
                (true, None) => card(Tone::Card, 4).relative().h(px(300.)).child(x),
                _ => quote(i, v.text.clone().unwrap_or_default()).child(x),
            }
        }).collect();
        let empty = ["Un lugar que quieras conocer", "Algo que quieras lograr", "Las personas con las que quieres estar"];
        let l = Tone::Lilac;
        // photos can also be dropped on top
        div().id("vision-board").child(header("Vision board").child(button("upload-photos", Tone::Card, "Subir fotos").on_click(cx.listener(|t, _, _, cx| t.pick_photos(cx)))))
            .child(grid().child(card(l, 12).child(self.form(Field::Quote, None, "add-quote", l, "Agregar frase", cx))).map(|g| if v.is_empty() { g.children(empty.iter().enumerate().map(|(i, s)| quote(i, s.to_string()))) } else { g.children(v) }))
            .on_drop(cx.listener(|t, f: &ExternalPaths, _, cx| t.upload(f.paths().to_vec(), cx))).into_any_element()
    }
}
