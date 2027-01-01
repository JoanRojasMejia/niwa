//! Trabajo y Universidad.
use crate::{datos::*, fechas, piezas::*, tablero::*, texto::*};
use gpui::{prelude::*, *};

impl Tablero {
    fn hu(&self, x: &Hu, t: Tono, primero: bool, detalle: String, fin: Option<Div>, ini: Option<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let url = format!("{}/browse/{}", self.d.jira.sitio, x.clave);
        renglon(t, primero).id(SharedString::from(x.clave.clone())).cursor_pointer().hover(|s| s.opacity(0.8)).children(ini).child(div().flex_1().min_w_0().child(x.titulo.clone()).child(suave(t, detalle))).children(fin)
            .on_click(cx.listener(move |_, _, _, cx| if url.starts_with("https://") { cx.open_url(&url) }))
    }
    pub fn trabajo(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, o, a, t) = (self.d.clone(), Tono::Oscuro, Tono::Azul, Tono::Tarjeta);
        let abiertas: Vec<_> = d.jira.abiertas.iter().enumerate().map(|(i, x)| self.hu(x, o, i == 0, format!("{}, sin cambios desde el {}", x.clave, fechas::corta(&x.mov)), Some(pildora(o, x.estado.clone())), None, cx)).collect();
        let otras: Vec<_> = d.tareas.iter().filter(|t| t.area == "Trabajo" && !t.hecha).enumerate().map(|(i, x)| self.tarea(x, a, i == 0, cx)).collect();
        let hechas: Vec<_> = d.jira.hechas.iter().map(|x| self.hu(x, t, false, x.clave.clone(), None, Some(div().w(px(130.)).flex_none().flex().child(pildora(t, fechas::corta(&x.mov)))), cx)).collect();
        let nada = |v: bool, s: &'static str| v.then(|| div().py(px(10.)).child(s));
        div().child(encabezado("Trabajo")).children(self.fuente(&["jira"])).child(rejilla()
            .child(tarjeta(o, 7).child(fila().child(h2("Tus HUs abiertas")).child(pildora(o, abiertas.len().to_string()))).children(nada(abiertas.is_empty(), "No tienes HUs abiertas.")).child(div().flex().flex_col().children(abiertas)))
            .child(tarjeta(a, 5).child(h2("Otras cosas del trabajo")).children(nada(otras.is_empty(), "Nada anotado.")).child(div().flex().flex_col().children(otras)).child(div().mt_auto().child(self.forma(Caja::Trabajo, None, "agrega-trabajo", a, "Agregar", cx))))
            .child(tarjeta(t, 12).child(h2("Lo último que terminaste")).child(div().grid().grid_cols(2).gap_x(px(28.)).children(hechas)))).into_any_element()
    }

    pub fn universidad(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(u) = &self.d.uni else { return encabezado("Universidad").into_any_element() };
        let hechos: i64 = u.historial.iter().map(|h| h.creditos).sum();
        let def = |n: &Nota| u.historial.iter().find(|h| h.codigo == n.codigo && h.periodo == u.periodo).map(|h| h.nota);
        let p = hechos as f32 / u.requeridos.max(1) as f32;
        let nota = |x: Option<f64>, n| x.map_or(String::new(), |x| numero(x, n));
        let (v, a, o, t) = (Tono::Verde, Tono::Amarillo, Tono::Oscuro, Tono::Tarjeta);
        let arriba = [
            tarjeta(v, 4).child(h2("Promedio acumulado")).child(grande(nota(self.d.promedio(), 2))).child(suave(v, u.carrera.clone()).mt_auto()),
            tarjeta(a, 4).child(h2(format!("Semestre {}", u.periodo))).child(grande(nota(promedio(u.notas.iter().filter_map(|n| Some((def(n)?, n.creditos)))), 2))).child(suave(a, format!("{}, {} créditos", cuantos(u.notas.len(), "materia", "materias"), u.notas.iter().map(|n| n.creditos).sum::<i64>())).mt_auto()),
            tarjeta(o, 4).child(h2("Avance de la carrera")).child(grande(format!("{}%", (p * 100.).round()))).child(barra(o, 16., [(p, AMARILLO)]).mt_auto()).child(suave(o, format!("{hechos} de {} créditos", u.requeridos))),
        ];
        let tonos = [Tono::Azul, Tono::Amarillo, Tono::Rosa, Tono::Lila, Tono::Verde];
        let semana = (1..=6).map(|d| {
            let mut c: Vec<_> = u.clases.iter().enumerate().flat_map(|(j, c)| c.franjas.iter().filter(move |f| f.0 == d).map(move |f| (f.1, f.2, c, j))).collect();
            c.sort_by_key(|x| x.0);
            div().min_w_0().flex().flex_col().gap(px(8.)).child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(mayuscula(fechas::SEMANA[d]))).children(c.into_iter().map(|(x, y, c, j)| {
                let p = tonos[j % 5].piel();
                div().p(px(10.)).rounded(px(14.)).bg(p.fondo).text_color(p.letra).text_size(px(15.)).line_height(px(20.)).font_weight(FontWeight::MEDIUM).child(c.nombre.clone()).child(div().mt(px(4.)).text_size(px(13.)).line_height(px(18.)).font_weight(FontWeight::NORMAL).child(format!("{} a {}", fechas::hora(x * 60), fechas::hora(y * 60))).children(c.aula.clone()))
            }))
        });
        let horario = tarjeta(t, 12).child(fila().child(h2(format!("Tu horario {}", u.siguiente))).child(suave(t, format!("{}, {} créditos", cuantos(u.clases.len(), "materia", "materias"), u.clases.iter().map(|c| c.creditos).sum::<i64>())))).child(div().grid().grid_cols(6).gap(px(10.)).children(semana));
        // las fechas solo se piden si faltan o si el semestre ya terminó
        let fechas_ = (u.inicio.is_none() || u.fin.as_ref().is_none_or(|f| self.d.hoy > *f)).then(|| tarjeta(a, 12).child(h2("¿Cuándo empieza y termina el semestre?")).child(suave(a, "Con esas fechas, tus clases aparecen en Agenda y en Hoy.")).child(div().flex().gap(px(8.)).child(div().w(px(220.)).flex().child(self.caja(Caja::Desde))).child(div().w(px(220.)).flex().child(self.caja(Caja::Hasta))).child(boton("guarda-semestre", a, "Guardar fechas").on_click(cx.listener(|t, _, _, cx| t.enviar(Caja::Desde, cx))))));
        let enlaces = [("notas", "Ver notas"), ("horario", "Ver horario")].into_iter().filter_map(|(k, s)| Some((k, s, u.enlaces.get(k).filter(|e| e.starts_with("https://"))?.clone()))).map(|(k, s, e)| boton(k, t, s).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&e)))).collect::<Vec<_>>();
        // sin notas por corte, esas tres columnas sobran
        let cortes = u.notas.iter().any(|n| n.m1.or(n.m2).or(n.m3).is_some());
        let solo = |v: Vec<AnyElement>| v.into_iter().enumerate().filter(move |(i, _)| cortes || *i == 0 || *i == 4).map(|x| x.1);
        let pesos: &[f32] = if cortes { &[5., 1.3, 1.3, 1.3, 1.5] } else { &[5., 1.5] };
        let cab = celdas(pesos, solo(["Materia", "Corte 1", "Corte 2", "Corte 3", "Definitiva"].map(|s| suave(t, s).into_any_element()).into()));
        let filas = u.notas.iter().map(|n| {
            let c = |x: Option<f64>| div().child(x.map_or(String::new(), |x| numero(x, if (x * 10.).fract().abs() > 1e-3 && (x * 10.).fract().abs() < 0.999 { 2 } else { 1 }))).into_any_element();
            celdas(pesos, solo(vec![dos(div().child(n.materia.clone()), suave(t, format!("{} créditos", n.creditos))).into_any_element(), c(n.m1), c(n.m2), c(n.m3), fuerte(nota(def(n), 1)).text_size(px(18.)).into_any_element()])).py(px(10.)).border_t_1().border_color(rgb(LINEA))
        });
        div().child(encabezado("Universidad").child(div().flex().gap(px(8.)).children(enlaces))).child(rejilla().children(arriba).children(fechas_).child(horario).child(tarjeta(t, 12).child(h2(format!("Notas de {}", u.periodo))).child(div().flex().flex_col().child(cab.pb(px(8.))).children(filas)))).into_any_element()
    }
}
