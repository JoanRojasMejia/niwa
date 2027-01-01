//! Dinero e Inversiones. Desde aquí no se mueve plata: solo se corrige lo que la app tiene anotado.
use crate::{datos::*, fechas, piezas::*, tablero::*, texto::*};
use gpui::{prelude::*, *};
use std::collections::{BTreeMap, BTreeSet};

fn barras(t: Tono, mut v: Vec<(String, f64)>, total: f64) -> Div {
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    div().flex().flex_col().gap(px(13.)).children(v.into_iter().enumerate().map(|(i, (k, n))| div().flex().items_center().gap(px(14.)).child(div().w(relative(0.3)).flex_none().child(k)).child(div().flex_1().child(barra(t, 12., [((n / total.max(1.)).max(0.02) as f32, SERIE[i % 6])]))).child(fuerte(pesos(n)).w(px(104.)).flex_none().text_right())))
}

impl Tablero {
    pub fn dinero(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, y, t, r) = (self.d.clone(), Tono::Amarillo, Tono::Tarjeta, Tono::Rosa);
        let mut por: BTreeMap<&str, f64> = BTreeMap::new();
        for c in &d.compras { *por.entry(&c.m).or_default() += c.v; }
        let todos: BTreeSet<&str> = d.meses.iter().map(|m| m.key.as_str()).chain(por.keys().copied()).collect();
        if todos.is_empty() { return div().child(encabezado("Dinero")).child(rejilla().child(tarjeta(y, 12).child(h2("No pude leer tus finanzas")))).into_any_element(); }
        let elegir = |k: String, d: Stateful<Div>, cx: &mut Context<Self>| d.cursor_pointer().on_click(cx.listener(move |t, _, _, cx| { t.mes = k.clone(); cx.notify(); }));
        let pest: Vec<_> = d.meses.iter().rev().take(6).rev().map(|m| { let si = m.key == self.mes; let b = div().id(SharedString::from(format!("m{}", m.key))).h(px(40.)).px(px(15.)).rounded_full().flex().items_center().font_weight(FontWeight::MEDIUM).map(|d| if si { d.bg(rgb(AMARILLO)).text_color(rgb(TINTA)) } else { d.bg(rgb(0x2c2940)) }).child(mayuscula(fechas::mes(&m.key))); elegir(m.key.clone(), b, cx) }).collect();
        let me = d.meses.iter().find(|m| m.key == self.mes).map(|m| [
            tarjeta(y, 4).child(h2("Te sobra")).child(grande(pesos(m.ingresos - m.gastos))).child(suave(y, format!("Entran {} y salen {}, según tu nota.", pesos(m.ingresos), pesos(m.gastos))).mt_auto()),
            tarjeta(t, 8).child(h2(format!("A dónde va tu nómina de {}", fechas::mes(&m.key)))).child(barras(t, m.secciones.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect(), m.ingresos)),
        ]);
        let cm = if por.contains_key(self.mes.as_str()) { self.mes.as_str() } else { por.keys().last().copied().unwrap_or("") }.to_string();
        let mx = por.values().copied().fold(1., f64::max);
        let cols: Vec<_> = por.iter().rev().take(12).rev().map(|(k, v)| {
            let si = *k == cm;
            let b = div().id(SharedString::from(format!("c{k}"))).flex_1().flex().flex_col().items_center().gap(px(5.)).hover(|s| s.opacity(0.8)).child(div().text_size(px(14.)).child(corto(v / 1e6, 1))).child(div().w_full().h(px((v / mx * 140.).max(3.) as f32)).rounded(px(10.)).bg(rgb(if si { CORAL } else { AZUL }))).child(div().text_size(px(13.5)).when(si, |d| d.font_weight(FontWeight::BOLD)).child(fechas::mes(k).chars().take(3).collect::<String>()));
            elegir(k.to_string(), b, cx)
        }).collect();
        let mut de: Vec<&Compra> = d.compras.iter().filter(|c| c.m == cm).collect();
        let mut cat: BTreeMap<&str, f64> = BTreeMap::new();
        for c in &de { *cat.entry(&c.k).or_default() += c.v; }
        let mut cat: Vec<_> = cat.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        cat.sort_by(|a, b| b.1.total_cmp(&a.1)); cat.truncate(6);
        let hasta = de.iter().map(|c| c.f.as_str()).max().filter(|f| f.get(8..10).and_then(|x| x.parse::<u32>().ok()).is_some_and(|x| x < 24)).map(fechas::corta);
        de.sort_by(|a, b| b.v.total_cmp(&a.v));
        let anos: BTreeSet<&str> = por.keys().filter_map(|k| k.get(..4)).collect();
        let ano = if anos.len() == 1 { anos.iter().map(|a| format!(" en {a}")).collect() } else { String::new() };
        let gastos = (!por.is_empty()).then(|| [
            tarjeta(t, 7).child(h2(format!("Compras con tarjeta{ano}"))).child(div().mt_auto().h(px(196.)).flex().items_end().gap(px(10.)).children(cols)).child(suave(t, "En millones. Sale de tus extractos y no incluye débito.")),
            tarjeta(t, 5).child(h2(format!("En qué gastaste en {}", fechas::mes(&cm)))).child(barras(t, cat, *por.get(cm.as_str()).unwrap_or(&1.))).children(hasta.map(|f| suave(t, format!("Mes incompleto: hay compras hasta el {f}.")).mt_auto())),
        ]);
        let deben = (!d.me_deben.is_empty()).then(|| tarjeta(r, 12).child(fila().child(h2("Te deben")).child(fuerte(pesos(d.me_deben.iter().map(|x| x.pendiente).sum())))).child(div().flex().flex_col().children(d.me_deben.iter().enumerate().map(|(i, x)| renglon(r, i == 0).justify_between().child(x.persona.clone()).child(fuerte(pesos(x.pendiente)))))));
        let altas = (!de.is_empty()).then(|| tarjeta(t, 12).child(h2(format!("Las compras más grandes de {}", fechas::mes(&cm)))).child(div().flex().flex_col().children(de.iter().take(8).enumerate().map(|(i, c)| renglon(t, i == 0).child(pildora(t, c.f.get(8..10).unwrap_or("").to_string()).self_center().w(px(40.)).text_center()).child(div().flex_1().min_w_0().child(c.c.clone()).child(suave(t, format!("{}, {}", c.k, c.b)))).child(fuerte(pesos(c.v)))))));
        div().child(encabezado("Dinero").child(div().flex().gap(px(8.)).children(pest))).child(rejilla().children(me.into_iter().flatten()).children(gastos.into_iter().flatten()).children(deben).children(altas)).into_any_element()
    }

    /// Por app: nombre, valor, ganancia sobre lo puesto y color.
    pub fn por_app(&self) -> Vec<(String, f64, Option<(f64, f64)>, u32)> {
        let mut v: Vec<(String, f64, f64, f64)> = vec![];
        for p in &self.d.posiciones {
            let i = v.iter().position(|x| x.0 == p.app).unwrap_or_else(|| { v.push((p.app.clone(), 0., 0., 0.)); v.len() - 1 });
            let x = p.cop.unwrap_or(0.);
            v[i].1 += x;
            if let Some(c) = p.costo_cop.filter(|c| *c > 0.) { v[i].2 += c; v[i].3 += x - c; }
        }
        v.into_iter().enumerate().map(|(i, (n, x, c, g))| { (n, x, (c > 0.).then(|| (g, g / c)), SERIE[i % SERIE.len()]) }).collect()
    }

    fn linea(&self, cx: &mut Context<Self>) -> Div {
        let s = self.d.serie.clone();
        if s.len() < 2 { return div().child("Todavía no hay historia para dibujar."); }
        let (mn, mx) = s.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x.1), b.max(x.1)));
        let (n, i) = (s.len(), self.punto.unwrap_or(s.len() - 1).min(s.len() - 1));
        let (caja, v) = (self.grafica.clone(), s.iter().map(|x| ((x.1 - mn) / (mx - mn).max(1.)) as f32).collect::<Vec<_>>());
        let dibujo = canvas(move |b, _, _| caja.set(b), move |b, _, w, _| {
            let q = |i: usize| point(b.left() + px(8.) + (b.size.width - px(16.)) * (i as f32 / (n - 1) as f32), b.bottom() - px(8.) - (b.size.height - px(16.)) * v[i]);
            let mut t = PathBuilder::stroke(px(3.5));
            for i in 0..n { if i == 0 { t.move_to(q(i)) } else { t.line_to(q(i)) } }
            if let Ok(t) = t.build() { w.paint_path(t, rgb(0x6f97e6)); }
            let p = q(i);
            w.paint_quad(fill(Bounds::new(point(p.x - px(0.5), b.top()), size(px(1.), b.size.height)), rgba(0xf0edf766)));
            w.paint_quad(fill(Bounds::centered_at(p, size(px(18.), px(18.))), rgb(0x211f2d)).corner_radii(px(9.)));
            w.paint_quad(fill(Bounds::centered_at(p, size(px(12.), px(12.))), rgb(CORAL)).corner_radii(px(6.)));
        }).size_full();
        div().flex().flex_col().gap(px(8.)).child(div().text_right().font_weight(FontWeight::SEMIBOLD).child(format!("{}, {}", pesos(s[i].1), fechas::corta(&s[i].0))))
            .child(div().id("linea").w_full().h(px(200.)).child(dibujo)
                .on_mouse_move(cx.listener(move |t, e: &MouseMoveEvent, _, cx| { let b = t.grafica.get(); let x = f32::from(e.position.x - b.left() - px(8.)) / f32::from(b.size.width - px(16.)).max(1.); let i = Some((x.clamp(0., 1.) * (n - 1) as f32).round() as usize); if t.punto != i { t.punto = i; cx.notify(); } }))
                .on_hover(cx.listener(|t, dentro: &bool, _, cx| if !dentro { t.punto = None; cx.notify(); })))
            .child(fila().child(suave(Tono::Tarjeta, fechas::corta(&s[0].0))).child(suave(Tono::Tarjeta, fechas::corta(&s[n - 1].0))))
    }

    /// La ventana para corregir una inversión.
    pub fn edicion(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (p, t) = (self.editando.as_ref().and_then(|id| self.d.posiciones.iter().find(|p| p.id == *id))?, Tono::Lila);
        let efectivo = p.tipo == "efectivo";
        let que = match p.tipo.as_str() { "accion" => "Escribe cuántas acciones tienes.".into(), "cripto" => "Escribe cuánto tienes, por ejemplo 0,0025.".into(), "fondo" => format!("Escribe el saldo en pesos que ves en {}. Desde ahí se actualiza solo con el valor diario del fondo.", p.app), _ => format!("Escribe el saldo en {}.", if p.moneda == "USD" { "dólares" } else { "pesos" }) };
        let pregunta = |s: &'static str, c: Caja| div().flex().flex_col().gap(px(6.)).child(div().font_weight(FontWeight::MEDIUM).child(s)).child(div().flex().child(self.caja(c)));
        Some(div().absolute().inset_0().bg(rgba(0x0c0b12b3)).occlude().flex().items_center().justify_center().child(tarjeta(t, 1).w(px(460.)).gap(px(16.)).child(h2(format!("{}, {}", p.nombre, p.app))).child(suave(t, que))
            .child(pregunta("¿Cuánto tienes hoy?", Caja::Cantidad)).child(pregunta(if efectivo { "¿Cuánto has puesto, sin contar intereses?" } else { "¿Cuánto pagaste en total?" }, Caja::Costo)).when(efectivo, |d| d.child(pregunta("¿Cuánto crece al año, en %?", Caja::Tasa)))
            .child(div().flex().justify_end().gap(px(8.)).child(opcion("cancela", false, "Cancelar").h(px(44.)).on_click(cx.listener(|t, _, _, cx| { t.editando = None; cx.notify(); }))).child(boton("guarda", t, "Guardar").on_click(cx.listener(|t, _, _, cx| t.enviar(Caja::Cantidad, cx)))))))
    }

    pub fn inversiones(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, o, t, v) = (self.d.clone(), Tono::Oscuro, Tono::Tarjeta, Tono::Verde);
        let trm = d.trm.filter(|x| *x > 0.);
        let (costo, gana) = d.posiciones.iter().filter_map(|p| Some((p.costo_cop.filter(|c| *c > 0.)?, p.cop?))).fold((0., 0.), |(c, g), (k, x)| (c + k, g + x - k));
        let dia: f64 = d.posiciones.iter().filter_map(|p| p.dia).sum();
        let apps = self.por_app();
        let total = tarjeta(o, 5).child(h2("Total entre tus apps")).child(grande(pesos(d.total))).children(trm.map(|x| suave(o, format!("{} con la TRM de {}", dolares(d.total / x), pesos(x)))))
            .when(costo > 0., |e| e.child(div().flex().gap(px(6.)).child(sube_o_baja(o, gana, format!("{} ({})", pesos(gana.abs()), por_ciento(gana / costo)))).child(if gana < 0. { "menos de lo que pusiste" } else { "más de lo que pusiste" })))
            .when(dia != 0., |e| e.child(sube_o_baja(o, dia, format!("{} en el último día", pesos(dia.abs()))))).child(div().mt_auto().child(barra(o, 22., apps.iter().map(|a| ((a.1 / d.total.max(1.)) as f32, a.3)))))
            .child(div().flex().flex_col().gap(px(5.)).children(apps.into_iter().map(|(n, x, g, c)| fila().child(div().flex().items_center().gap(px(9.)).child(div().size(px(12.)).rounded(px(4.)).bg(rgb(c))).child(n)).child(div().flex().gap(px(8.)).child(pesos(x)).children(g.map(|g| sube_o_baja(o, g.0, por_ciento(g.1))))))));
        // el efectivo no sube ni baja, así que no entra en la línea
        let van: Vec<&str> = d.posiciones.iter().filter(|p| p.ticker.is_some()).map(|p| p.nombre.as_str()).collect();
        let linea = tarjeta(t, 7).child(h2("Lo que sube y baja, día a día")).child(self.linea(cx)).child(suave(t, format!("{}. Pasa el cursor para ver cada día.", if van.is_empty() { "En pesos con la TRM de hoy".into() } else { format!("{}, en pesos con la TRM de hoy", van.join(", ")) })).mt_auto());
        let crecen: Vec<_> = d.posiciones.iter().filter_map(|p| Some((p.app.clone(), p.nativo.filter(|n| *n > 0.)?, p.tasa.filter(|t| *t > 0.)?))).collect();
        let solos = trm.filter(|_| !crecen.is_empty()).map(|trm| {
            let f = |n: f64| crecen.iter().map(|c| c.1 * ((1. + c.2).powf(1. / n) - 1.)).sum::<f64>();
            tarjeta(v, 12).child(fila().child(h2("Tus dólares que crecen solos")).child(dolares(crecen.iter().map(|c| c.1).sum()))).child(div().grid().grid_cols(3).gap(px(16.)).children([(f(365.), "Al día"), (f(12.), "Al mes"), (f(1.), "Al año")].map(|(n, s)| dos(grande(dolares(n)), suave(v, format!("{s}, {}", pesos(n * trm)))))))
                .child(suave(v, format!("{}. Es un cálculo con la tasa de hoy, si no retiras nada.", crecen.iter().map(|c| format!("{} al {} anual", c.0, por_ciento(c.2))).collect::<Vec<_>>().join(" y "))))
        });
        let w = [4.2, 1.6, 2., 2., 2., 1.1];
        let filas = d.posiciones.iter().map(|p| {
            let cant = if p.tipo == "efectivo" { String::new() } else { p.cantidad.map_or(String::new(), |c| corto(c, 6)) };
            let precio = match (p.tasa, p.precio) { (Some(x), _) if x > 0. => div().child(format!("{} anual", por_ciento(x))), (_, Some(x)) => div().child(moneda(x, &p.moneda)), _ => div() };
            let pct = p.dia_pct.map(|x| sube_o_baja(t, x, format!("{}%", corto(x.abs(), 1))).text_size(px(14.)));
            let valor = div().flex().flex_col().items_end().child(p.cop.map_or("Falta".into(), pesos)).when(p.moneda == "USD", |e| e.children(p.nativo.map(|n| suave(t, dolares(n)))));
            let g = p.gana.map_or(div(), |g| div().flex().flex_col().items_end().child(sube_o_baja(t, g, moneda(g.abs(), &p.moneda))).children(p.costo.filter(|c| *c > 0.).map(|c| suave(t, por_ciento(g / c)))));
            celdas(&w, [dos(div().child(p.nombre.clone()), suave(t, p.app.clone())).into_any_element(), div().child(cant).into_any_element(), div().flex().flex_col().items_end().child(precio).children(pct).into_any_element(), valor.into_any_element(), g.into_any_element(), div().child({ let id = p.id.clone(); ligero(format!("editar-{}", p.id), "Editar").on_click(cx.listener(move |t, _, w, cx| t.editar(&id, w, cx))) }).into_any_element()]).py(px(10.)).border_t_1().border_color(rgb(LINEA))
        });
        let tabla = tarjeta(t, 12).child(h2("Cada inversión")).child(div().flex().flex_col().child(celdas(&w, ["Inversión", "Cantidad", "Precio", "Valor", "Ganancia", ""].map(|x| suave(t, x).into_any_element())).pb(px(8.))).children(filas)).child(suave(t, "La ganancia compara con lo que pusiste, al dólar de hoy: no cuenta si el dólar subió o bajó."));
        div().child(encabezado("Inversiones")).child(rejilla().child(total).child(linea).children(solos).child(tabla)).into_any_element()
    }
}
