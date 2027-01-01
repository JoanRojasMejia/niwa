//! Hoy: un vistazo. Cada tarjeta lleva un título, un número, un dibujo y a lo sumo una frase corta.
use crate::{datos::*, fechas, piezas::*, tablero::*, texto::*};
use gpui::{prelude::*, *};

fn etapa(g: f32) -> &'static str { match g { g if g < 0.08 => "Brote", g if g < 0.25 => "Echa raíces", g if g < 0.45 => "Primeras ramas", g if g < 0.7 => "Copa llena", g if g < 0.88 => "Primeras flores", _ => "En flor" } }

impl Tablero {
    fn portada(&self, cx: &mut Context<Self>) -> Div {
        let (b, h) = (self.bonsai.read(cx), fechas::ahora());
        use crate::bonsai::motor::Momento::*;
        let noche = b.momento == Noche;
        let saludo = match b.momento { Noche => "Buenas noches", Alba => "Buenos días", Dia if h < 12. => "Buenos días", _ => "Buenas tardes" };
        let (k, n) = (self.hoy_es(), self.d.salud.mes);
        div().relative().w_full().h(px(440.)).child(div().absolute().size_full().child(self.bonsai.clone()))
            .child(div().absolute().left(px(30.)).top(px(26.)).w(px(520.)).text_color(if noche { rgb(0xffffff) } else { rgb(TINTA) })
                .child(titulo(format!("{saludo}, {}", self.d.nombre))).child(div().mt(px(8.)).text_size(px(17.)).child(format!("{} {}", mayuscula(fechas::SEMANA[fechas::dia_semana(k)]), fechas::corta(&self.d.hoy)))))
            .child(div().absolute().left(px(24.)).bottom(px(24.)).bg(rgba(0xffffffe6)).text_color(rgb(TINTA)).rounded(px(24.)).px(px(18.)).py(px(14.)).child(h2(etapa(b.anio)))
                .when(n > 0, |d| d.child(div().text_size(px(14.)).line_height(px(20.)).text_color(rgb(0x575263)).child(format!("{} por tus entrenos", cuantos(n, "flor", "flores"))))))
    }

    pub fn hoy(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, k) = (self.d.clone(), self.hoy_es());
        // cada tarjeta abre su sección
        let t = |s: Seccion, i: usize, tono: Tono, h: &str, n: String, p: String, dibujo: Option<Div>, cx: &mut Context<Self>| {
            tarjeta(tono, 3).id(("t", i)).min_h(px(176.)).cursor_pointer().hover(|s| s.opacity(0.92)).child(h2(h.to_string())).child(div().flex().flex_col().child(grande(n)).when(!p.is_empty(), |d| d.child(suave(tono, p).truncate()))).children(dibujo)
                .on_click(cx.listener(move |t, _, w, cx| t.ir(s, w, cx)))
        };
        let pie = |tono, s: String| div().mt_auto().flex().child(pildora(tono, s));
        let mut v: Vec<Stateful<Div>> = vec![];

        let s = &d.salud;
        if s.hevy || s.reloj {
            let lu = fechas::lunes_de(k);
            let siete = div().mt_auto().flex().gap(px(6.)).children((0..7).map(|i| {
                let (x, si) = (lu + i, s.entrenados.contains(&fechas::iso(lu + i)));
                div().flex_1().h(px(26.)).rounded(px(8.)).bg(if si { rgb(AMARILLO) } else { rgba(0xffffff1f) }).when(x == k, |d| d.border_2().border_color(rgb(CLARO))).flex().items_center().justify_center().when(si, |d| d.child(icono("listo", 15., rgb(TINTA))))
            }));
            v.push(t(Seccion::Salud, 0, Tono::Oscuro, "Entrenos", cuantos(s.semana, "día", "días"), "Esta semana".into(), Some(siete), cx));
        }
        if let Some((u, e)) = s.ultimo.as_ref().and_then(|u| Some((u, u.ejercicios.iter().filter(|e| e.kg.is_some_and(|k| k > 0.)).max_by(|a, b| a.kg.partial_cmp(&b.kg).unwrap_or(std::cmp::Ordering::Equal))?))) {
            let nombre = e.nombre.split(" (").next().unwrap_or("").to_string();
            v.push(t(Seccion::Salud, 1, Tono::Azul, "Fuerza", format!("{} kg", corto(e.kg.unwrap_or(0.), 1)), nombre, Some(pie(Tono::Azul, if e.record { "Récord".into() } else { self.nombre_de(&u.fecha) })), cx));
        }
        let ultima = |c: &str| [k, k - 1].into_iter().find_map(|x| Some((x, d.medida(x, c)?)));
        if let Some((x, h)) = ultima("sueno") {
            let v7: Vec<f64> = (0..7).map(|i| d.medida(k - 6 + i, "sueno").unwrap_or(0.)).collect();
            let mx = v7.iter().copied().fold(8., f64::max);
            v.push(t(Seccion::Salud, 2, Tono::Lila, "Sueño", horas(h), self.nombre_de(&fechas::iso(x)), Some(columnas(Tono::Lila, v7.into_iter().map(|h| ((h / mx) as f32, h >= 7.)))), cx));
        }
        if let Some((x, p)) = ultima("pasos") { v.push(t(Seccion::Salud, 3, Tono::Amarillo, "Pasos", numero(p, 0), self.nombre_de(&fechas::iso(x)), Some(anillo(Tono::Amarillo, (p / 8000.) as f32, "de 8.000")), cx)); }
        let j = d.jira.abiertas.len();
        let puntos = div().mt_auto().flex().gap(px(7.)).children((0..j.min(10)).map(|_| div().size(px(12.)).rounded_full().bg(rgb(AMARILLO))));
        v.push(t(Seccion::Trabajo, 4, Tono::Oscuro, "Trabajo", j.to_string(), if j == 1 { "HU abierta" } else { "HUs abiertas" }.into(), Some(puntos), cx));
        if let (Some(u), Some(p)) = (&d.uni, d.promedio()) {
            let c = u.historial.iter().map(|h| h.creditos).sum::<i64>() as f32 / u.requeridos.max(1) as f32;
            v.push(t(Seccion::Universidad, 5, Tono::Verde, "Universidad", numero(p, 2), "Promedio".into(), Some(anillo(Tono::Verde, c, format!("{}% de la carrera", (c * 100.).round()))), cx));
        }
        let (n, a) = (d.metas.len(), d.metas.iter().map(|m| m.avance).sum::<f64>() / d.metas.len().max(1) as f64);
        v.push(t(Seccion::Metas, 6, Tono::Rosa, "Metas", format!("{}%", a.round()), cuantos(n, "meta", "metas"), Some(anillo(Tono::Rosa, a as f32 / 100., "")), cx));
        let q = d.en_camino();
        if let Some(p) = q.first() {
            let cu = p.llega.as_deref().map_or("En camino".into(), |f| format!("{} {}", if fechas::leer(f).is_some_and(|x| x < k) { "Debía llegar" } else { "Llega" }, fechas::cuando(f, k)));
            v.push(t(Seccion::Paquetes, 7, Tono::Azul, "Paquetes", q.len().to_string(), cu, Some(columnas(Tono::Azul, q.iter().take(7).map(|p| ([0.3, 0.55, 0.8][p.estado.min(2)], true)))), cx));
        }
        v.push(t(Seccion::Inversiones, 8, Tono::Tarjeta, "Inversiones", pesos(d.total), "Entre tus apps".into(), Some(div().mt_auto().child(barra(Tono::Tarjeta, 20., self.por_app().into_iter().map(|a| ((a.1 / d.total.max(1.)) as f32, a.3))))), cx));
        if let Some(p) = d.citas().into_iter().find(|c| c.valor.is_some() && c.fecha >= k) { v.push(t(Seccion::Dinero, 9, Tono::Amarillo, "Próximo pago", pesos(p.valor.unwrap_or(0.)), p.titulo.clone(), Some(pie(Tono::Amarillo, mayuscula(&fechas::cuando(&fechas::iso(p.fecha), k)))), cx)); }
        if let Some(m) = d.meses.iter().find(|m| m.key == self.mes) {
            let s = m.ingresos - m.gastos;
            v.push(t(Seccion::Dinero, 10, Tono::Azul, "Te sobra", pesos(s), mayuscula(fechas::mes(&m.key)), Some(div().mt_auto().child(barra(Tono::Azul, 16., [((s / m.ingresos.max(1.)) as f32, TINTA)]))), cx));
        }
        // la última tarjeta llena lo que quede de su renglón
        let sobra = (4 - (v.len() + 2) % 4) % 4;
        if let Some(u) = v.pop() { v.push(u.col_span(3 + 3 * sobra as u16)); }

        let r = Tono::Rosa;
        let pend: Vec<_> = d.tareas.iter().filter(|t| !t.hecha && t.fecha.as_deref().and_then(fechas::leer).is_some_and(|f| f <= k)).collect();
        let citas: Vec<_> = d.del_dia(k).into_iter().filter(|c| c.valor.is_none()).collect();
        let total = pend.len() + citas.len();
        let mut filas: Vec<Div> = pend.iter().take(3).enumerate().map(|(i, t)| renglon(r, i == 0).child(self.casilla(t, r, cx)).child(div().flex_1().truncate().child(t.texto.clone()))).collect();
        for c in citas.iter().take(3 - filas.len()) { let p = filas.is_empty(); let h = if c.festivo { "Festivo".into() } else { c.hora.clone() }; filas.push(renglon(r, p).child(div().flex_1().truncate().child(c.corto.clone().unwrap_or(c.titulo.clone()))).when(!h.is_empty(), |d| d.child(pildora(r, h)))); }
        if filas.is_empty() { filas.push(renglon(r, true).child("Todo al día")); }
        let dia = tarjeta(r, 6).id("dia").min_h(px(176.)).gap(px(4.)).child(fila().child(h2("Tu día")).child(div().id("mas").size(px(40.)).rounded_full().bg(rgb(TINTA)).text_color(rgb(0xffffff)).flex().items_center().justify_center().text_size(px(22.)).cursor_pointer().child("+").on_click(cx.listener(|t, _, w, cx| { t.ver_para(Cuando::Hoy, cx); t.ir(Seccion::Agenda, w, cx); let f = t.caja(Caja::Tarea).focus_handle(cx); w.focus(&f, cx); }))))
            .child(div().flex().flex_col().children(filas)).when(total > 3, |d| d.child(suave(r, format!("{} más", total - 3)).mt_auto()));
        div().flex().flex_col().gap(px(16.)).child(self.portada(cx)).child(rejilla().child(dia).children(v)).into_any_element()
    }
}
