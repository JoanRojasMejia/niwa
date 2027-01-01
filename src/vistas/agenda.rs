//! Agenda: lo de hoy, mañana y después, el mes completo y lo que viene.
use crate::{datos::*, fechas, piezas::*, tablero::*, texto::*};
use gpui::{prelude::*, *};

const AREAS: [&str; 6] = ["Personal", "Trabajo", "Universidad", "Salud", "Dinero", "Moto"];

impl Tablero {
    pub fn agenda(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, h, r) = (self.d.clone(), self.hoy_es(), Tono::Rosa);
        let (a, m) = { let (a, m, _) = fechas::leer(&format!("{}-01", self.cal)).map_or((2027, 1, 1), fechas::partes); (a, m) };
        let flecha = |id: &'static str, s: &'static str, n: i64, cx: &mut Context<Self>| boton(id, Tono::Tarjeta, s).on_click(cx.listener(move |t, _, _, cx| { t.cal = fechas::mover_mes(&t.cal, n); cx.notify(); }));
        let cabeza = encabezado(format!("{} {a}", mayuscula(fechas::MESES[m as usize - 1]))).child(div().flex().gap(px(12.)).child(flecha("antes", "←", -1, cx)).child(flecha("sigue", "→", 1, cx)));

        // el día elegido
        let pest = [(Cuando::Hoy, "Hoy"), (Cuando::Manana, "Mañana"), (Cuando::Despues, "Después")].map(|(c, n)| {
            let si = self.cuando == c;
            div().id(n).h(px(40.)).px(px(16.)).rounded_full().flex().items_center().font_weight(FontWeight::MEDIUM).cursor_pointer().when(si, |d| d.bg(rgb(TINTA)).text_color(rgb(0xffffff))).child(n).on_click(cx.listener(move |t, _, _, cx| t.ver_para(c, cx)))
        });
        let k = if self.cuando == Cuando::Hoy { h } else { h + 1 };
        let mut filas: Vec<Div> = vec![];
        if self.cuando != Cuando::Despues {
            for c in d.del_dia(k) {
                let hora = if c.festivo { "Festivo".into() } else if c.valor.is_some() { "Pago".into() } else if c.hora.is_empty() { "Todo el día".into() } else { c.hora.clone() };
                filas.push(renglon(r, filas.is_empty()).child(div().w(px(190.)).flex_none().font_weight(FontWeight::SEMIBOLD).text_size(px(15.)).child(hora)).child(div().flex_1().min_w_0().child(c.titulo.clone()).children(c.lugar.clone().map(|l| suave(r, l)))).children(c.valor.map(|v| fuerte(pesos(v)))));
            }
        }
        let fecha = |t: &Tarea| t.fecha.as_deref().and_then(fechas::leer);
        let mut ts: Vec<&Tarea> = d.tareas.iter().filter(|t| match (self.cuando, fecha(t)) { (Cuando::Hoy, Some(f)) => f == h || (f < h && !t.hecha), (Cuando::Manana, Some(f)) => f == h + 1, (Cuando::Despues, f) => f.is_none_or(|f| f > h + 1), _ => false }).collect();
        ts.sort_by_key(|t| (t.hecha, fecha(t).unwrap_or(i64::MAX)));
        for t in ts { let p = filas.is_empty(); filas.push(self.tarea(t, r, p, cx)); }
        if filas.is_empty() { filas.push(renglon(r, true).child(match self.cuando { Cuando::Hoy => "Nada para hoy. Disfruta el día.", Cuando::Manana => "Nada para mañana todavía.", Cuando::Despues => "Nada pendiente para después." })); }
        let areas = div().flex().flex_wrap().gap(px(8.)).children(AREAS.map(|x| {
            let si = self.area == x;
            div().id(x).h(px(36.)).px(px(14.)).rounded_full().flex().items_center().text_size(px(15.)).font_weight(FontWeight::MEDIUM).cursor_pointer().map(|d| if si { d.bg(rgb(TINTA)).text_color(rgb(0xffffff)) } else { d.bg(rgba(0x17151c1a)) }).child(x).on_click(cx.listener(move |t, _, _, cx| { t.area = x; cx.notify(); }))
        }));
        let dia = tarjeta(r, 12).child(fila().child(h2("Tu día a día")).child(div().flex().children(pest))).child(div().flex().flex_col().children(filas)).child(areas)
            .child(div().flex().gap(px(8.)).child(self.campo.clone()).child(boton("agrega", r, "Agregar").on_click(cx.listener(|t, _, _, cx| t.campo.update(cx, |c, cx| c.enviar(cx))))));

        // el mes
        let (uno, n) = (fechas::de_partes(a, m, 1), fechas::de_partes(if m == 12 { a + 1 } else { a }, m % 12 + 1, 1) - fechas::de_partes(a, m, 1));
        let citas = d.citas();
        let marca = |t: Tono, s: String| div().px(px(6.)).py(px(1.)).rounded(px(6.)).bg(if t == Tono::Oscuro { rgb(0x4a465c) } else { rgb(t.color()) }).text_color(t.piel().letra).text_size(px(11.5)).line_height(px(16.)).truncate().child(s);
        let dias = (0..n).map(|i| {
            let k = uno + i;
            let mut v: Vec<(Tono, String)> = citas.iter().filter(|c| c.fecha <= k && k <= c.hasta.unwrap_or(c.fecha)).map(|c| (c.tono, c.titulo.clone())).collect();
            v.extend(d.tareas.iter().filter(|t| !t.hecha && fecha(t) == Some(k)).map(|t| (tono_de(&t.area), t.texto.clone())));
            v.extend(d.clases(k).into_iter().map(|c| (c.tono, c.corto.unwrap_or(c.titulo))));
            let mas = v.len().saturating_sub(4);
            div().min_w_0().min_h(px(96.)).p(px(6.)).rounded(px(12.)).bg(rgb(FONDO)).flex().flex_col().gap(px(3.)).when(k == h, |d| d.border_2().border_color(rgb(CLARO))).when(i == 0, |d| d.col_start((fechas::dia_semana(k) as i16 + 6) % 7 + 1))
                .child(div().text_size(px(14.)).line_height(px(18.)).font_weight(FontWeight::MEDIUM).child((i + 1).to_string())).children(v.into_iter().take(if mas > 0 { 3 } else { 4 }).map(|(t, s)| marca(t, s))).when(mas > 0, |d| d.child(div().text_size(px(11.5)).line_height(px(16.)).text_color(rgb(APAGADO)).child(format!("{} más", mas + 1))))
        });
        let mes = tarjeta(Tono::Tarjeta, 8).child(div().grid().grid_cols(7).gap(px(6.)).children(fechas::LUNES_PRIMERO.map(|s| div().text_center().text_size(px(13.)).text_color(rgb(APAGADO)).child(s))).children(dias));

        let t = Tono::Tarjeta;
        let viene = citas.iter().filter(|c| c.hasta.unwrap_or(c.fecha) >= h && !c.festivo).take(9).enumerate().map(|(i, c)| {
            let f = fechas::iso(c.fecha);
            let cu = match c.hasta { Some(z) => format!("Del {} al {}", fechas::corta(&f), fechas::corta(&fechas::iso(z))), None => [fechas::corta(&f), fechas::cuando(&f, h), c.hora.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ") };
            renglon(t, i == 0).child(div().flex_none().w(px(11.)).h(px(34.)).rounded(px(6.)).bg(rgb(c.tono.color()))).child(div().flex_1().min_w_0().child(c.titulo.clone()).child(suave(t, cu))).children(c.valor.map(|v| div().flex_none().child(millones(v))))
        });
        let viene = tarjeta(t, 4).child(h2("Lo que viene")).child(div().flex().flex_col().children(viene));
        let fest: Vec<_> = citas.iter().filter(|c| c.festivo && c.fecha >= h).collect();
        let fest = (!fest.is_empty()).then(|| tarjeta(Tono::Amarillo, 12).child(h2("Festivos de Colombia")).child(div().grid().grid_cols(4).gap(px(16.)).children(fest.iter().map(|c| dos(fuerte(fechas::corta(&fechas::iso(c.fecha))), div().child(c.titulo.clone())).child(suave(Tono::Amarillo, mayuscula(fechas::SEMANA[fechas::dia_semana(c.fecha)])))))));
        div().child(cabeza).child(rejilla().child(dia).child(mes).child(viene).children(fest)).into_any_element()
    }
}
