//! Salud: entrenamientos de Hevy y medidas del reloj.
use crate::{datos::*, fechas, piezas::*, tablero::*, texto::*};
use gpui::{prelude::*, *};

fn serie(e: &Levantado) -> (String, String) {
    let n = |x: Option<f64>| x.filter(|x| *x > 0.);
    match (n(e.kg), n(e.reps), n(e.seg), n(e.m)) {
        (Some(k), r, ..) => (format!("{} kg", corto(k, 1)), r.map_or(String::new(), |r| format!("× {r}"))),
        (_, Some(r), ..) => (format!("{r}"), "repeticiones".into()),
        (_, _, Some(s), _) => (format!("{}", (s / 60.).round().max(1.)), "min".into()),
        (.., Some(m)) => (corto(m / 1000., 1), "km".into()),
        _ => ("Hecho".into(), String::new()),
    }
}
/// `fecha` es la del entrenamiento: el año de `desde` solo se dice si es otro.
fn frente(e: &Levantado, fecha: &str) -> String {
    let Some(a) = &e.antes else { return "Primera vez".into() };
    let (k, r) = (e.kg.unwrap_or(0.) - a.kg.unwrap_or(0.), e.reps.unwrap_or(0.) - a.reps.unwrap_or(0.));
    let n = if k != 0. { k } else { r };
    if n == 0. {
        return match &e.desde {
            Some(d) if e.kg.is_some_and(|k| k > 0.) => format!("Mismo peso desde el {}{}", fechas::corta(d), if d.get(..4) == fecha.get(..4) { String::new() } else { format!(" de {}", d.get(..4).unwrap_or("")) }),
            _ => "Igual que la vez anterior".into(),
        };
    }
    format!("{} {} {}", if n > 0. { "▲" } else { "▼" }, corto(n.abs(), 1), if k != 0. { "kg" } else if n.abs() == 1. { "repetición" } else { "repeticiones" })
}

/// Cómo se muestra una medida del reloj.
struct Medida { nombre: &'static str, campo: &'static str, tono: Tono, ancho: u16, escribe: fn(f64) -> String, meta: Option<f64>, nota: &'static str }

impl Tablero {
    fn medida(&self, m: &Medida) -> Option<Div> {
        let h = self.hoy_es();
        let v: Vec<Option<f64>> = (0..14).map(|i| self.d.medida(h - 13 + i, m.campo)).collect();
        let i = v.iter().rposition(Option::is_some)?;
        let u: Vec<f64> = v.iter().flatten().copied().collect();
        let (mx, mn) = (u.iter().copied().fold(f64::MIN, f64::max), if m.meta.is_some() { 0. } else { u.iter().copied().fold(f64::MAX, f64::min) * 0.9 });
        let nota = format!("{}Promedio: {}", m.nota, (m.escribe)(u.iter().sum::<f64>() / u.len() as f64));
        Some(tarjeta(m.tono, m.ancho).child(fila().child(h2(m.nombre)).child(suave(m.tono, self.nombre_de(&fechas::iso(h - 13 + i as i64))))).child(grande((m.escribe)(v[i]?))).child(suave(m.tono, nota))
            .child(columnas(m.tono, v.iter().map(|x| x.map_or((0., false), |x| ((((x - mn) / (mx - mn).max(1e-9)) as f32).max(0.08), m.meta.is_none_or(|g| x >= g)))))))
    }

    pub fn salud(&mut self, _: &mut Window) -> AnyElement {
        let (s, h) = (&self.d.salud, self.hoy_es());
        let (o, t, a) = (Tono::Oscuro, Tono::Tarjeta, Tono::Azul);
        let lu = fechas::lunes_de(h);
        let siete = div().flex().gap(px(8.)).children((0..7).map(|i| {
            let si = s.entrenados.contains(&fechas::iso(lu + i));
            div().flex_1().flex().flex_col().items_center().gap(px(5.)).child(div().w_full().h(px(38.)).rounded(px(12.)).bg(if si { rgb(AMARILLO) } else { rgba(0xffffff1f) }).when(lu + i == h, |d| d.border_2().border_color(rgb(CLARO))).flex().items_center().justify_center().when(si, |d| d.child(icono("listo", 19., rgb(TINTA))))).child(suave(o, fechas::LUNES_PRIMERO[i as usize]).text_size(px(13.)))
        }));
        let semana = tarjeta(o, 5).child(fila().child(h2("Esta semana")).when(s.racha > 1, |d| d.child(pildora(o, format!("{} semanas seguidas", s.racha)).bg(rgb(AMARILLO)).text_color(rgb(TINTA))))).child(grande(cuantos(s.semana, "día entrenado", "días entrenados"))).child(siete)
            .child(suave(o, format!("{} en los últimos 30 días, {} en tu bonsái. {} en {}.", s.mes, if s.mes == 1 { "una flor".into() } else { format!("{} flores", s.mes) }, s.anio, self.d.hoy.get(..4).unwrap_or(""))).mt_auto());
        let mx = s.semanas.iter().map(|x| x.dias).max().unwrap_or(0).max(4) as f32;
        let semanas = tarjeta(t, 7).child(h2("Días entrenados por semana")).child(div().mt_auto().h(px(186.)).flex().items_end().gap(px(10.)).children(s.semanas.iter().map(|x| {
            let n = fechas::leer(&x.lunes).map_or(String::new(), |k| { let (_, m, d) = fechas::partes(k); format!("{d} {}", fechas::MESES[m as usize - 1].chars().take(3).collect::<String>()) });
            div().flex_1().flex().flex_col().items_center().gap(px(5.)).child(div().text_size(px(14.)).child(if x.dias > 0 { x.dias.to_string() } else { String::new() })).child(div().w_full().h(px((x.dias as f32 / mx * 126.).max(3.))).rounded(px(9.)).bg(if x.dias > 0 { rgb(VERDE) } else { rgb(LINEA) })).child(suave(t, n).text_size(px(12.)).whitespace_nowrap())
        })));
        let ultimo = s.ultimo.as_ref().map(|u| tarjeta(a, 12).child(h2("Tu último entrenamiento")).child(suave(a, format!("{}, {}. El peso más alto de cada ejercicio, frente a la vez anterior.", u.titulo, self.nombre_de(&u.fecha).to_lowercase())))
            .child(div().grid().grid_cols(3).gap(px(10.)).children(u.ejercicios.iter().take(9).map(|e| { let (n, r) = serie(e); div().min_w_0().p(px(14.)).rounded(px(16.)).bg(rgba(0x17151c12)).flex().flex_col().gap(px(2.)).child(div().truncate().child(e.nombre.clone()))
                .child(div().flex().items_baseline().gap(px(6.)).child(div().text_size(px(25.)).line_height(px(32.)).font_weight(FontWeight::SEMIBOLD).child(n)).child(fuerte(r))).child(div().flex().items_center().gap(px(7.)).when(e.record, |d| d.child(pildora(a, "Récord").bg(rgb(TINTA)).text_color(rgb(0xffffff)))).child(suave(a, frente(e, &u.fecha)))) }))));
        let ent = |x: f64| numero(x, 0);
        let medidas = [
            Medida { nombre: "Sueño", campo: "sueno", tono: Tono::Lila, ancho: 3, escribe: horas, meta: Some(7.), nota: "Oscuro: 7 horas o más. " },
            Medida { nombre: "Pasos", campo: "pasos", tono: Tono::Azul, ancho: 3, escribe: ent, meta: Some(8000.), nota: "Oscuro: 8.000 o más. " },
            Medida { nombre: "Ejercicio", campo: "ejercicio", tono: Tono::Verde, ancho: 3, escribe: minutos, meta: Some(30.), nota: "Oscuro: 30 minutos o más. " },
            Medida { nombre: "Pulso en reposo", campo: "reposo", tono: Tono::Rosa, ancho: 3, escribe: |x| format!("{} lpm", x.round()), meta: None, nota: "" },
            Medida { nombre: "Calorías activas", campo: "kcal", tono: Tono::Amarillo, ancho: 4, escribe: ent, meta: None, nota: "" },
            Medida { nombre: "Variabilidad del pulso", campo: "vfc", tono: Tono::Azul, ancho: 4, escribe: |x| format!("{} ms", x.round()), meta: None, nota: "" },
            Medida { nombre: "Capacidad cardio", campo: "vo2", tono: Tono::Verde, ancho: 4, escribe: |x| numero(x, 1), meta: None, nota: "" },
        ];
        let w = [4., 2.2, 2.2, 1.8];
        let kg = |x: &Serie| dos(div().whitespace_nowrap().child(format!("{} kg × {}", corto(x.kg, 1), x.reps)), suave(t, fechas::corta(&x.fecha))).into_any_element();
        let fuerza = (!s.ejercicios.is_empty()).then(|| tarjeta(t, 8).child(h2("Cómo vas en cada ejercicio")).child(div().flex().flex_col().child(celdas(&w, ["Ejercicio", "Última vez", "Tu mejor serie", "Fuerza"].map(|x| suave(t, x).into_any_element())).pb(px(8.))).children(s.ejercicios.iter().map(|x| {
            let c = match x.cambio { None => suave(t, "Una sola vez"), Some(0.) => div().child("Igual"), Some(n) => sube_o_baja(t, n, format!("{}%", n.abs())) };
            celdas(&w, [dos(div().child(x.nombre.clone()), suave(t, format!("{} en 3 meses", cuantos(x.n, "vez", "veces")))).into_any_element(), kg(&x.ultimo), kg(&x.mejor), c.into_any_element()]).py(px(10.)).border_t_1().border_color(rgb(LINEA))
        }))).child(suave(t, "La fuerza se estima con el peso y las repeticiones de tu mejor serie de cada día.")));
        let m0 = s.musculos.first().map_or(1., |m| m.1.max(1.));
        let musculos = (!s.musculos.is_empty()).then(|| tarjeta(t, 4).child(h2("Lo que más trabajas")).child(div().flex().flex_col().gap(px(14.)).children(s.musculos.iter().take(8).enumerate().map(|(i, (n, v))| div().flex().flex_col().gap(px(6.)).child(fila().child(n.clone()).child(suave(t, format!("{v} series")))).child(barra(t, 10., [((v / m0) as f32, SERIE[i % 6])]))))).child(suave(t, format!("{} series en las últimas 4 semanas.", s.musculos.iter().map(|m| m.1).sum::<f64>())).mt_auto()));
        let lista = (!s.lista.is_empty()).then(|| tarjeta(t, 12).child(h2("Tus últimos entrenamientos")).child(div().grid().grid_cols(2).gap_x(px(28.)).children(s.lista.iter().take(8).map(|x| {
            let n = |v: Option<f64>| v.filter(|v| *v > 0.);
            let de = [n(x.min).map(minutos), n(x.ejercicios).map(|e| format!("{e} ejercicios, {} series", x.series.unwrap_or(0.))), n(x.kg).map(|k| format!("{} kg en total", numero(k, 0))), n(x.km).map(|k| format!("{} km", corto(k, 2))), n(x.kcal).map(|k| format!("{} calorías", numero(k, 0)))].into_iter().flatten().collect::<Vec<_>>().join(", ");
            renglon(t, false).child(div().w(px(130.)).flex_none().flex().child(pildora(t, fechas::corta(&x.fecha)))).child(div().flex_1().min_w_0().child(x.titulo.clone()).child(suave(t, de))).child(suave(t, x.app.clone()).flex_none())
        }))));
        div().child(encabezado("Salud")).child(rejilla().child(semana).child(semanas).children(ultimo).children(medidas.iter().filter_map(|m| self.medida(m))).children(fuerza).children(musculos).children(lista)).into_any_element()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use core::prelude::v1::test; // `gpui::*` trae otro `test`
    #[test]
    fn compara_con_la_vez_anterior() {
        let e = |kg, reps, a: Option<(f64, f64)>| Levantado { kg: Some(kg), reps: Some(reps), antes: a.map(|(k, r)| Serie0 { kg: Some(k), reps: Some(r) }), ..Default::default() };
        let frente = |e: &Levantado| super::frente(e, "2027-03-01");
        let desde = |f: &str| Levantado { desde: Some(f.into()), ..e(50., 8., Some((50., 8.))) };
        assert_eq!([frente(&desde("2027-02-03")), frente(&desde("2026-02-03"))], ["Mismo peso desde el 3 de febrero", "Mismo peso desde el 3 de febrero de 2026"]);
        assert_eq!(frente(&e(50., 8., None)), "Primera vez");
        assert_eq!(frente(&e(52.5, 8., Some((50., 8.)))), "▲ 2,5 kg");
        assert_eq!(frente(&e(50., 7., Some((50., 8.)))), "▼ 1 repetición");
        assert_eq!(frente(&e(50., 8., Some((50., 8.)))), "Igual que la vez anterior");
        assert_eq!(serie(&e(50., 8., None)), ("50 kg".into(), "× 8".into()));
        assert_eq!(serie(&Levantado { seg: Some(90.), ..Default::default() }), ("2".into(), "min".into()));
    }
}
