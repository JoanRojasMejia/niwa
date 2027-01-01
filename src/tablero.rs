//! El tablero: el menú, los datos y qué sección se ve.
use crate::{bonsai::{motor::Momento, vista::Bonsai}, campo::{Campo, Enviado}, datos::*, fechas::{self, Dia}, piezas::*};
use gpui::{prelude::*, *};
use std::{collections::HashMap, rc::Rc, cell::Cell, sync::Arc, time::{Duration, SystemTime, UNIX_EPOCH}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seccion { Hoy, Agenda, Trabajo, Universidad, Salud, Metas, Paquetes, Vision, Dinero, Inversiones }
impl Seccion {
    pub const TODAS: [(Self, &'static str, &'static str); 10] = [(Self::Hoy, "hoy", "Hoy"), (Self::Agenda, "agenda", "Agenda"), (Self::Trabajo, "trabajo", "Trabajo"), (Self::Universidad, "universidad", "Universidad"), (Self::Salud, "salud", "Salud"),
        (Self::Metas, "metas", "Metas"), (Self::Paquetes, "paquetes", "Paquetes"), (Self::Vision, "vision", "Visión"), (Self::Dinero, "dinero", "Dinero"), (Self::Inversiones, "inversiones", "Inversión")];
    pub fn de(s: &str) -> Option<Self> { Self::TODAS.iter().find(|x| x.1 == s).map(|x| x.0) }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Cuando { Hoy, Manana, Despues }

/// Lo que se puede pedir al abrir, para pruebas y capturas.
#[derive(Clone, Default)]
pub struct Opciones { /// Puerto donde buscar el servicio de datos mientras se ve el ejemplo.
    pub buscar: Option<u16>, pub hora: Option<Momento>, pub anio: Option<f32>, pub seccion: Option<Seccion>, pub bajar: f32 }

pub struct Tablero {
    pub origen: Origen,
    opciones: Opciones,
    pub d: Datos,
    pub hay: bool,
    aviso: Option<String>,
    pub seccion: Seccion,
    pub cuando: Cuando,
    pub area: &'static str,
    pub mes: String,
    pub cal: String,
    pub campo: Entity<Campo>,
    pub bonsai: Entity<Bonsai>,
    pub punto: Option<usize>,
    pub grafica: Rc<Cell<Bounds<Pixels>>>,
    pub fotos: HashMap<String, Arc<Image>>,
    rollo: ScrollHandle,
    guardando: usize,
}

impl Tablero {
    pub fn nuevo(origen: Origen, opciones: Opciones, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let bonsai = cx.new(|cx| Bonsai::nuevo(opciones.hora.unwrap_or_else(|| Momento::a_las(fechas::ahora())), w, cx));
        let campo = cx.new(|cx| Campo::nuevo("Agregar para hoy", cx));
        cx.subscribe(&campo, |t, _, e: &Enviado, cx| t.agregar(&e.0, cx)).detach();
        cx.observe_window_activation(w, |t, w, cx| if w.is_window_active() { t.leer(cx) }).detach();
        cx.spawn(async move |yo, cx| loop {
            cx.background_executor().timer(Duration::from_secs(60)).await;
            if yo.update(cx, |t, cx| { t.reloj(cx); t.leer(cx); }).is_err() { break; }
        }).detach();
        let mut t = Self { origen, seccion: opciones.seccion.unwrap_or(Seccion::Hoy), opciones, d: Datos::default(), hay: false, aviso: None, cuando: Cuando::Hoy, area: "Personal", mes: String::new(), cal: String::new(), campo, bonsai, punto: None, grafica: Rc::default(), fotos: HashMap::new(), rollo: ScrollHandle::new(), guardando: 0 };
        t.leer(cx);
        t
    }
    fn reloj(&mut self, cx: &mut Context<Self>) { if self.opciones.hora.is_none() { let m = Momento::a_las(fechas::ahora()); self.bonsai.update(cx, |b, _| b.momento = m); cx.notify(); } }

    /// Trae los datos en otro hilo; si fallan, se queda con los últimos y avisa.
    pub fn leer(&mut self, cx: &mut Context<Self>) {
        let (o, b) = (self.origen, self.opciones.buscar);
        cx.spawn(async move |yo, cx| {
            let (o, r) = cx.background_spawn(async move { let o = o.buscar(b); (o, o.leer()) }).await;
            let _ = yo.update(cx, |t, cx| if t.guardando == 0 {
                if t.origen != o { (t.origen, t.hay) = (o, false); t.mes.clear(); }
                t.recibir(r, cx)
            });
        }).detach();
    }
    fn recibir(&mut self, r: Result<Datos, String>, cx: &mut Context<Self>) {
        match r {
            Ok(d) => { self.aviso = (!d.errores.is_empty()).then(|| format!("No pude leer: {}", d.errores.join("; "))); self.poner(d, cx); }
            Err(e) => self.aviso = Some(format!("{e} {}", if self.hay { "Ves lo último que leí." } else { "Ábrela y vuelve aquí." })),
        }
        cx.notify();
    }
    fn poner(&mut self, d: Datos, cx: &mut Context<Self>) {
        let (anio, flores) = (self.opciones.anio.unwrap_or_else(|| d.anio()), d.salud.mes);
        self.bonsai.update(cx, |b, _| { b.anio = anio; b.flores = flores; });
        if !self.hay { self.rollo.set_offset(point(px(0.), px(-self.opciones.bajar))); }
        if self.mes.is_empty() {
            // a fin de mes interesa más la nómina del siguiente
            let (este, sig) = (d.hoy.get(..7).unwrap_or("2027-01").to_string(), fechas::mover_mes(&d.hoy, 1));
            let hay = |k: &str| d.meses.iter().any(|m| m.key == k);
            self.mes = if fechas::partes(d.dia()).2 >= 28 && hay(&sig) { sig } else if hay(&este) { este.clone() } else { d.meses.last().map_or(este.clone(), |m| m.key.clone()) };
            self.cal = este;
        }
        for v in d.vision.iter().filter(|v| v.foto && !self.fotos.contains_key(&v.id)) {
            let (o, id) = (self.origen, v.id.clone());
            cx.spawn(async move |yo, cx| {
                let k = id.clone();
                if let Some(b) = cx.background_spawn(async move { o.foto(&k) }).await { let _ = yo.update(cx, |t, cx| { t.fotos.insert(id, Arc::new(Image::from_bytes(ImageFormat::Jpeg, b))); cx.notify(); }); }
            }).detach();
        }
        (self.d, self.hay) = (d, true);
    }
    /// Cambia la pantalla de una vez y guarda en otro hilo; si no se pudo, vuelve a lo que había.
    pub fn cambiar(&mut self, c: Cambio, cx: &mut Context<Self>) {
        let antes = self.d.clone();
        self.d.aplicar(&c);
        cx.notify();
        if self.origen == Origen::Ejemplo { return; }
        self.guardando += 1;
        let o = self.origen;
        cx.spawn(async move |yo, cx| {
            let r = cx.background_spawn(async move { o.guardar(&c) }).await;
            let _ = yo.update(cx, |t, cx| {
                t.guardando -= 1;
                match r { Ok(d) => if t.guardando == 0 { t.poner(d, cx); t.aviso = None; }, Err(e) => { t.d = antes; t.aviso = Some(format!("No se guardó. {e}")); } }
                cx.notify();
            });
        }).detach();
    }
    fn agregar(&mut self, texto: &str, cx: &mut Context<Self>) {
        let (n, h) = (SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis()), self.d.dia());
        let fecha = match self.cuando { Cuando::Hoy => Some(h), Cuando::Manana => Some(h + 1), Cuando::Despues => None }.map(fechas::iso);
        self.cambiar(Cambio::Nueva { id: format!("t{n}"), texto: texto.into(), area: self.area.into(), fecha }, cx);
    }
    pub fn ir(&mut self, s: Seccion, w: &mut Window, cx: &mut Context<Self>) {
        self.seccion = s; self.punto = None; self.rollo.set_offset(point(px(0.), px(0.)));
        self.bonsai.update(cx, |b, cx| b.ver(s == Seccion::Hoy, w, cx));
        w.blur(cx); cx.notify();
    }
    pub fn ver_para(&mut self, c: Cuando, cx: &mut Context<Self>) {
        self.cuando = c;
        self.campo.update(cx, |k, cx| { k.pista(match c { Cuando::Hoy => "Agregar para hoy", Cuando::Manana => "Agregar para mañana", Cuando::Despues => "Agregar sin fecha" }); cx.notify(); });
        cx.notify();
    }
    pub fn hoy_es(&self) -> Dia { self.d.dia() }
    pub fn nombre_de(&self, f: &str) -> String { let h = self.hoy_es(); match fechas::leer(f) { Some(x) if x == h => "Hoy".into(), Some(x) if x == h - 1 => "Ayer".into(), _ => fechas::corta(f) } }

    /// La casilla redonda de una tarea.
    pub fn casilla(&self, t: &Tarea, tono: Tono, cx: &mut Context<Self>) -> Stateful<Div> {
        let (id, p, si) = (t.id.clone(), tono.piel(), t.hecha);
        div().id(SharedString::from(format!("c-{id}"))).debug_selector(|| format!("c-{id}")).flex_none().size(px(24.)).rounded(px(8.)).border_2().border_color(p.letra).cursor_pointer().flex().items_center().justify_center().when(si, |d| d.bg(p.letra).child(icono("listo", 16., p.fondo)))
            .on_click(cx.listener(move |t, _, _, cx| { cx.stop_propagation(); t.cambiar(Cambio::Marcar(id.clone()), cx) }))
    }
    pub fn tarea(&self, t: &Tarea, tono: Tono, primero: bool, cx: &mut Context<Self>) -> Div {
        let h = self.hoy_es();
        let lejos = t.fecha.as_deref().filter(|f| fechas::leer(f).is_some_and(|x| x != h && x != h + 1));
        renglon(tono, primero).child(self.casilla(t, tono, cx))
            .child(div().flex_1().min_w_0().child(div().when(t.hecha, |d| d.line_through().opacity(0.6)).child(t.texto.clone())).children(lejos.map(|f| suave(tono, format!("{}, {}", fechas::corta(f), fechas::cuando(f, h)))))).child(pildora(tono, t.area.clone()))
    }

    fn menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div().flex_none().w(px(212.)).h_full().bg(rgb(NEGRO)).text_color(rgb(CLARO)).rounded(px(28.)).px(px(14.)).pt(px(44.)).pb(px(18.)).flex().flex_col().gap(px(4.))
            .child(div().px(px(12.)).pb(px(18.)).text_size(px(30.)).line_height(px(36.)).font_weight(FontWeight::BOLD).child("Niwa"))
            .children(Seccion::TODAS.map(|(s, ic, n)| {
                let si = s == self.seccion;
                let c = if si { rgb(TINTA) } else { rgb(0xbdb8ca) };
                div().id(ic).debug_selector(|| ic.into()).h(px(46.)).px(px(14.)).rounded(px(16.)).flex().items_center().gap(px(12.)).text_color(c).font_weight(FontWeight::MEDIUM).cursor_pointer().map(|d| if si { d.bg(rgb(AMARILLO)) } else { d.hover(|s| s.bg(rgba(0xffffff14))) })
                    .child(icono(ic, 20., c)).child(n).on_click(cx.listener(move |t, _, w, cx| t.ir(s, w, cx)))
            }))
            .child(div().mt_auto().px(px(12.)).text_size(px(13.)).line_height(px(18.)).text_color(rgb(0x9d97ad)).child(match (self.hay && self.origen == Origen::Ejemplo, self.opciones.buscar) { (true, Some(_)) => "Datos de ejemplo. Falta el servicio de datos.", (true, None) => "Datos de ejemplo", _ => "" }))
    }
    fn contenido(&mut self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !self.hay { return div().into_any_element(); }
        match self.seccion {
            Seccion::Hoy => self.hoy(cx), Seccion::Agenda => self.agenda(cx), Seccion::Trabajo => self.trabajo(cx), Seccion::Universidad => self.universidad(), Seccion::Salud => self.salud(w),
            Seccion::Metas => self.metas(cx), Seccion::Paquetes => self.paquetes(cx), Seccion::Vision => self.vision(), Seccion::Dinero => self.dinero(cx), Seccion::Inversiones => self.inversiones(cx),
        }
    }
}

impl Render for Tablero {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let aviso = self.aviso.clone().map(|a| div().mb(px(14.)).px(px(18.)).py(px(12.)).rounded(px(16.)).bg(rgb(CORAL)).text_color(rgb(TINTA)).font_weight(FontWeight::MEDIUM).child(a));
        let c = self.contenido(w, cx);
        div().size_full().bg(rgb(FONDO)).text_color(rgb(CLARO)).font_family(crate::LETRA).text_size(px(16.)).line_height(px(23.)).flex().gap(px(20.)).p(px(12.))
            .child(self.menu(cx))
            .child(div().id("rollo").flex_1().min_w_0().h_full().rounded(px(28.)).overflow_y_scroll().track_scroll(&self.rollo).child(div().w_full().max_w(px(1240.)).mx_auto().pb(px(28.)).children(aviso).child(c)))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use core::prelude::v1::test;

    fn abrir(cx: &mut TestAppContext) -> (Entity<Tablero>, &mut VisualTestContext) {
        cx.update(|cx| cx.bind_keys(crate::campo::teclas()));
        let (t, cx) = cx.add_window_view(|w, cx| Tablero::nuevo(Origen::Ejemplo, Opciones::default(), w, cx));
        cx.simulate_resize(size(px(1360.), px(2400.)));
        cx.run_until_parked();
        (t, cx)
    }
    fn tocar(cx: &mut VisualTestContext, que: &'static str) {
        let b = cx.debug_bounds(que).unwrap_or_else(|| panic!("no se ve {que}"));
        cx.simulate_click(b.center(), Modifiers::default());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn todas_las_secciones_se_dibujan_y_el_menu_lleva_a_cada_una(cx: &mut TestAppContext) {
        let (t, cx) = abrir(cx);
        for (s, id, _) in Seccion::TODAS { tocar(cx, id); assert_eq!(t.read_with(cx, |t, _| t.seccion), s); }
    }
    #[gpui::test]
    fn se_escribe_una_tarea_con_tildes_y_se_marca(cx: &mut TestAppContext) {
        let (t, cx) = abrir(cx);
        tocar(cx, "agenda"); tocar(cx, "campo");
        let antes = t.read_with(cx, |t, _| t.d.tareas.len());
        cx.simulate_input("Comprar piñas");
        cx.simulate_keystrokes("backspace backspace enter");
        cx.run_until_parked();
        let (n, nueva) = t.read_with(cx, |t, _| (t.d.tareas.len(), t.d.tareas.last().cloned().unwrap()));
        assert_eq!((n, nueva.texto.as_str(), nueva.fecha, nueva.hecha), (antes + 1, "Comprar piñ", Some(t.read_with(cx, |t, _| t.d.hoy.clone())), false));
        tocar(cx, "campo"); cx.simulate_keystrokes("enter"); // vacío: no agrega nada
        assert_eq!(t.read_with(cx, |t, _| t.d.tareas.len()), n);
        tocar(cx, Box::leak(format!("c-{}", nueva.id).into_boxed_str()));
        assert!(t.read_with(cx, |t, _| t.d.tareas.iter().any(|x| x.id == nueva.id && x.hecha)));
    }
    #[gpui::test]
    fn el_avance_de_una_meta_sube_y_no_pasa_de_cien(cx: &mut TestAppContext) {
        let (t, cx) = abrir(cx);
        tocar(cx, "metas");
        let m = t.read_with(cx, |t, _| t.d.metas[0].clone());
        let mas: &'static str = Box::leak(format!("+{}", m.id).into_boxed_str());
        tocar(cx, mas);
        assert_eq!(t.read_with(cx, |t, _| t.d.metas[0].avance), (m.avance + 5.).min(100.));
        for _ in 0..25 { tocar(cx, mas); }
        assert_eq!(t.read_with(cx, |t, _| t.d.metas[0].avance), 100.);
    }
}
