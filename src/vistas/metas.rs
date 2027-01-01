//! Metas, Paquetes y Visión.
use crate::{datos::*, fechas, piezas::*, tablero::*, texto::*};
use gpui::{prelude::*, *};

const PASOS: [&str; 4] = ["Confirmado", "Enviado", "En Colombia", "Entregado"];

impl Tablero {
    pub fn metas(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, y) = (self.d.clone(), Tono::Amarillo);
        let paso = |id: String, s: &'static str, m: &Meta, n: f64, cx: &mut Context<Self>| { let (k, v) = (m.id.clone(), m.avance + n); div().debug_selector(|| id.clone()).id(SharedString::from(id.clone())).size(px(36.)).flex_none().rounded_full().bg(rgba(0x17151c1f)).hover(|s| s.bg(rgba(0x17151c38))).flex().items_center().justify_center().text_size(px(20.)).cursor_pointer().child(s).on_click(cx.listener(move |t, _, _, cx| t.cambiar(Cambio::Avance(k.clone(), v), cx))) };
        let filas: Vec<_> = d.metas.iter().enumerate().map(|(i, m)| renglon(y, i == 0).child(div().w(px(104.)).flex_none().flex().child(pildora(y, m.area.clone()))).child(div().flex_1().min_w_0().child(div().when(m.avance >= 100., |d| d.line_through()).child(m.texto.clone())).children(m.fecha.as_deref().map(|f| suave(y, format!("Para el {}", fechas::corta(f))))))
            .child(paso(format!("-{}", m.id), "−", m, -5., cx)).child(div().w(px(180.)).flex_none().child(barra(y, 16., [((m.avance / 100.) as f32, TINTA)]))).child(paso(format!("+{}", m.id), "+", m, 5., cx)).child(div().w(px(52.)).flex_none().text_right().font_weight(FontWeight::SEMIBOLD).child(format!("{}%", m.avance.round()))).child(self.quitar(format!("x-{}", m.id), y, Cambio::QuitarMeta(m.id.clone()), cx))).collect();
        let areas = div().flex().flex_wrap().gap(px(8.)).children(AREAS.map(|x| opcion(format!("ma-{x}"), self.meta_area == x, x).on_click(cx.listener(move |t, _, _, cx| { t.meta_area = x; cx.notify(); }))));
        let nueva = div().flex().flex_col().gap(px(12.)).child(areas).child(self.forma(Caja::Meta, Some(Caja::MetaFecha), "agrega-meta", y, "Agregar", cx));
        let carrera = d.uni.as_ref().map(|u| { let c: i64 = u.historial.iter().map(|h| h.creditos).sum(); tarjeta(Tono::Azul, 12).child(fila().child(h2(format!("Terminar {}", u.carrera))).child(format!("{c} de {} créditos", u.requeridos))).child(barra(Tono::Azul, 20., [(c as f32 / u.requeridos.max(1) as f32, TINTA)])) });
        let prestamo = (!d.cuotas.is_empty()).then(|| tarjeta(Tono::Rosa, 12).child(fila().child(h2("Préstamo de la matrícula")).child(format!("{} de {} cuotas", d.cuotas.iter().filter(|c| c.pagada).count(), d.cuotas.len()))).child(grande(format!("Te faltan {}", pesos(d.cuotas.iter().filter(|c| !c.pagada).map(|c| c.valor).sum()))))
            .child(div().flex().gap(px(8.)).children(d.cuotas.iter().map(|c| div().flex_1().h(px(38.)).rounded(px(12.)).flex().items_center().justify_center().font_weight(FontWeight::SEMIBOLD).map(|e| if c.pagada { e.bg(rgb(TINTA)).text_color(rgb(0xffffff)) } else { e.bg(rgba(0x17151c24)) }).child(c.n.to_string())))));
        let (_, mes, _) = fechas::partes(self.hoy_es());
        let (ano, ..) = fechas::partes(self.hoy_es());
        let fondos = d.fondos.iter().enumerate().map(|(i, f)| {
            let t = [Tono::Azul, Tono::Amarillo, Tono::Verde, Tono::Rosa][i % 4];
            let falta = (f.monto - f.saldo).max(0.);
            let n = fechas::leer(&f.fecha).map_or(1, |x| { let (a, m, _) = fechas::partes(x); ((a - ano) * 12 + m - mes).max(1) });
            tarjeta(t, 6).child(fila().child(h2(f.nombre.clone())).child(fechas::corta(&f.fecha))).child(grande(pesos(f.saldo))).child(barra(t, 16., [((f.saldo / f.monto.max(1.)) as f32, TINTA)])).child(suave(t, if falta > 0. { format!("Meta: {}. Aparta {} al mes para llegar a tiempo.", pesos(f.monto), pesos(falta / n as f64)) } else { format!("Meta: {}. Ya la completaste.", pesos(f.monto)) }))
        });
        div().child(encabezado("Metas")).child(rejilla().child(tarjeta(y, 12).child(h2("Tus metas de 2027")).child(div().flex().flex_col().when(filas.is_empty(), |d| d.child("¿Qué quieres lograr este año?")).children(filas)).child(nueva)).children(carrera).children(prestamo).children(fondos)).into_any_element()
    }

    pub fn paquetes(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (d, h) = (self.d.clone(), self.hoy_es());
        let q: Vec<_> = d.en_camino().into_iter().cloned().collect();
        let van: Vec<_> = q.iter().enumerate().map(|(i, p)| {
            let t = [Tono::Azul, Tono::Amarillo, Tono::Rosa, Tono::Verde][i % 4];
            let cu = p.llega.as_deref().map_or("La tienda aún no la da".into(), |f| format!("{} {}", if fechas::leer(f).is_some_and(|x| x < h) { "Debía llegar" } else { "Llega a más tardar" }, fechas::cuando(f, h)));
            let pasos = div().flex().gap(px(6.)).children(PASOS.iter().enumerate().map(|(n, s)| div().flex_1().min_w_0().flex().flex_col().gap(px(6.)).child(div().h(px(8.)).rounded_full().bg(if n <= p.estado { rgb(TINTA) } else { rgba(0x17151c2b) })).child(div().text_size(px(13.)).line_height(px(18.)).truncate().when(n == p.estado, |d| d.font_weight(FontWeight::SEMIBOLD)).child(*s))));
            let url = (p.tienda == "AliExpress" && !p.pedido.is_empty() && p.pedido.bytes().all(|b| b.is_ascii_digit())).then(|| format!("https://www.aliexpress.com/p/order/detail.html?orderId={}", p.pedido));
            tarjeta(t, 6).child(h2(p.texto.clone())).child(dos(grande(p.llega.as_deref().map_or("Sin fecha".into(), fechas::corta)), suave(t, cu))).child(pasos).children(url.map(|u| div().mt_auto().flex().child(boton(("ali", i), t, "Ver en AliExpress").on_click(cx.listener(move |_, _, _, cx| cx.open_url(&u))))))
        }).collect();
        let v = Tono::Verde;
        let ya: Vec<_> = d.paquetes.iter().filter(|p| p.estado == 3).enumerate().map(|(i, p)| renglon(v, i == 0).child(div().flex_1().child(p.texto.clone())).children(p.mov.as_deref().map(|f| pildora(v, fechas::corta(f))))).collect();
        div().child(encabezado("Paquetes")).child(rejilla().when(van.is_empty(), |g| g.child(tarjeta(Tono::Azul, 12).child(h2("No esperas ningún paquete")))).children(van).when(!ya.is_empty(), |g| g.child(tarjeta(v, 12).child(h2("Ya llegaron")).child(div().flex().flex_col().children(ya))))).into_any_element()
    }

    pub fn vision(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tonos = [Tono::Amarillo, Tono::Rosa, Tono::Azul, Tono::Verde, Tono::Lila];
        let frase = |i: usize, s: String| tarjeta(tonos[i % 5], 4).relative().min_h(px(250.)).justify_center().child(div().text_size(px(27.)).line_height(px(33.)).font_weight(FontWeight::SEMIBOLD).child(s));
        let v: Vec<Div> = self.d.vision.iter().rev().enumerate().map(|(i, v)| {
            let x = self.quitar(format!("x-{}", v.id), tonos[i % 5], Cambio::QuitarVision(v.id.clone()), cx).absolute().top(px(12.)).right(px(12.));
            match (v.foto, self.fotos.get(&v.id)) {
                (true, Some(f)) => div().col_span(4).min_w_0().h(px(300.)).relative().child(img(f.clone()).size_full().object_fit(ObjectFit::Cover).rounded(px(24.))).children(v.texto.clone().filter(|t| !t.is_empty()).map(|t| div().absolute().left(px(14.)).bottom(px(14.)).px(px(14.)).py(px(8.)).rounded(px(14.)).bg(rgba(0xffffffe6)).text_color(rgb(TINTA)).child(t))).child(x.bg(rgba(0xffffffd9)).text_color(rgb(TINTA))),
                (true, None) => tarjeta(Tono::Tarjeta, 4).relative().h(px(300.)).child(x),
                _ => frase(i, v.texto.clone().unwrap_or_default()).child(x),
            }
        }).collect();
        let vacio = ["Un lugar que quieras conocer", "Algo que quieras lograr", "Las personas con las que quieres estar"];
        let l = Tono::Lila;
        // también se pueden soltar fotos encima
        div().id("vision-board").child(encabezado("Vision board").child(boton("sube-fotos", Tono::Tarjeta, "Subir fotos").on_click(cx.listener(|t, _, _, cx| t.elegir_fotos(cx)))))
            .child(rejilla().child(tarjeta(l, 12).child(self.forma(Caja::Frase, None, "agrega-frase", l, "Agregar frase", cx))).map(|g| if v.is_empty() { g.children(vacio.iter().enumerate().map(|(i, s)| frase(i, s.to_string()))) } else { g.children(v) }))
            .on_drop(cx.listener(|t, f: &ExternalPaths, _, cx| t.subir(f.paths().to_vec(), cx))).into_any_element()
    }
}
