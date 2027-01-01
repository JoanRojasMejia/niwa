//! El tablero: el menú, los datos y qué sección se ve.
use crate::{bonsai::{motor::Momento, vista::Bonsai}, campo::{Campo, Enviado, Salir}, datos::*, fechas::{self, Dia}, nucleo, piezas::*, texto::{self, leer_numero}};
use gpui::{prelude::*, *};
use std::{collections::{HashMap, VecDeque}, path::PathBuf, rc::Rc, cell::Cell, sync::Arc, time::{Duration, SystemTime, UNIX_EPOCH}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seccion { Hoy, Agenda, Trabajo, Universidad, Salud, Metas, Paquetes, Vision, Dinero, Inversiones }
impl Seccion {
    pub const TODAS: [(Self, &'static str, &'static str); 10] = [(Self::Hoy, "hoy", "Hoy"), (Self::Agenda, "agenda", "Agenda"), (Self::Trabajo, "trabajo", "Trabajo"), (Self::Universidad, "universidad", "Universidad"), (Self::Salud, "salud", "Salud"),
        (Self::Metas, "metas", "Metas"), (Self::Paquetes, "paquetes", "Paquetes"), (Self::Vision, "vision", "Visión"), (Self::Dinero, "dinero", "Dinero"), (Self::Inversiones, "inversiones", "Inversión")];
    pub fn de(s: &str) -> Option<Self> { Self::TODAS.iter().find(|x| x.1 == s).map(|x| x.0) }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Cuando { Hoy, Manana, Despues }

pub const AREAS: [&str; 6] = ["Personal", "Trabajo", "Universidad", "Salud", "Dinero", "Moto"];
/// Cada campo de texto de la app, con su nombre, su pista y su largo máximo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Caja { Tarea, Trabajo, Cita, CitaFecha, Habito, Meta, MetaFecha, Frase, Desde, Hasta, Cantidad, Costo, Tasa }
impl Caja {
    const TODAS: [(Self, &'static str, &'static str, usize); 13] = [(Self::Tarea, "campo", "Agregar para hoy", 300), (Self::Trabajo, "campo-trabajo", "Agregar algo del trabajo", 300), (Self::Cita, "campo-cita", "Por ejemplo, odontología", 300), (Self::CitaFecha, "campo-cita-fecha", "Fecha, como 15/3", 20),
        (Self::Habito, "campo-habito", "Escribe un hábito", 60), (Self::Meta, "campo-meta", "Una meta nueva", 200), (Self::MetaFecha, "campo-meta-fecha", "Fecha, como 15/3", 20), (Self::Frase, "campo-frase", "Una frase que quieras ver todos los días", 140), (Self::Desde, "campo-desde", "Empieza, como 25/1", 20), (Self::Hasta, "campo-hasta", "Termina, como 22/5", 20),
        (Self::Cantidad, "campo-cantidad", "0", 24), (Self::Costo, "campo-costo", "Opcional", 24), (Self::Tasa, "campo-tasa", "Opcional", 8)];
}

/// Lo que se puede pedir al abrir, para pruebas y capturas.
#[derive(Clone, Default)]
pub struct Opciones { pub hora: Option<Momento>, pub anio: Option<f32>, pub seccion: Option<Seccion>, pub bajar: f32 }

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
    campos: Vec<Entity<Campo>>,
    pub meta_area: &'static str,
    /// La inversión que se está editando.
    pub editando: Option<String>,
    pub bonsai: Entity<Bonsai>,
    pub punto: Option<usize>,
    pub grafica: Rc<Cell<Bounds<Pixels>>>,
    pub fotos: HashMap<String, Arc<Image>>,
    rollo: ScrollHandle,
    cola: VecDeque<Cambio>,
    guardando: bool,
    leyendo: bool,
    guardo: bool,
}

impl Tablero {
    pub fn nuevo(origen: Origen, opciones: Opciones, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let bonsai = cx.new(|cx| Bonsai::nuevo(opciones.hora.unwrap_or_else(|| Momento::a_las(fechas::ahora())), w, cx));
        let campos = Caja::TODAS.map(|(c, id, pista, n)| {
            let k = cx.new(|cx| Campo::nuevo(id, pista, n, cx));
            cx.subscribe(&k, move |t, _, _: &Enviado, cx| t.enviar(c, cx)).detach();
            k
        }).into();
        cx.observe_window_activation(w, |t, w, cx| if w.is_window_active() { t.leer(cx) }).detach();
        cx.spawn(async move |yo, cx| loop {
            cx.background_executor().timer(Duration::from_secs(60)).await;
            if yo.update(cx, |t, cx| { t.reloj(cx); t.leer(cx); }).is_err() { break; }
        }).detach();
        let mut t = Self { origen, seccion: opciones.seccion.unwrap_or(Seccion::Hoy), opciones, d: Datos::default(), hay: false, aviso: None, cuando: Cuando::Hoy, area: "Personal", mes: String::new(), cal: String::new(), campos, meta_area: "Personal", editando: None, bonsai, punto: None, grafica: Rc::default(), fotos: HashMap::new(), rollo: ScrollHandle::new(), cola: VecDeque::new(), guardando: false, leyendo: false, guardo: false };
        t.leer(cx);
        t
    }
    fn reloj(&mut self, cx: &mut Context<Self>) { if self.opciones.hora.is_none() { let m = Momento::a_las(fechas::ahora()); self.bonsai.update(cx, |b, _| b.momento = m); cx.notify(); } }

    /// Trae los datos en otro hilo; si fallan, se queda con los últimos y avisa.
    /// La primera vez muestra lo que ya está guardado, sin esperar a internet.
    pub fn leer(&mut self, cx: &mut Context<Self>) {
        if self.leyendo { return; }
        self.leyendo = true;
        let (o, nuevo) = (self.origen.clone(), !self.hay);
        if nuevo {
            let o = o.clone();
            cx.spawn(async move |yo, cx| if let Ok(d) = cx.background_spawn(async move { o.rapido() }).await { let _ = yo.update(cx, |t, cx| if !t.hay { t.poner(d, cx); cx.notify(); }); }).detach();
        }
        cx.spawn(async move |yo, cx| {
            let r = cx.background_spawn(async move { o.leer() }).await;
            let _ = yo.update(cx, |t, cx| { t.leyendo = false; if !t.guardando && !t.guardo { t.recibir(r, cx) } t.guardo = false; });
        }).detach();
    }
    fn recibir(&mut self, r: Result<Datos, String>, cx: &mut Context<Self>) {
        match r {
            Ok(d) => { self.aviso = (!d.errores.is_empty()).then(|| format!("No pude leer: {}", d.errores.join("; "))); self.poner(d, cx); }
            Err(e) => self.aviso = Some(format!("{e} {}", if self.hay { "Ves lo último que leí." } else { "" })),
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
            let (o, id) = (self.origen.clone(), v.id.clone());
            cx.spawn(async move |yo, cx| {
                let k = id.clone();
                if let Some(b) = cx.background_spawn(async move { o.foto(&k) }).await { let _ = yo.update(cx, |t, cx| { t.fotos.insert(id, Arc::new(Image::from_bytes(ImageFormat::Jpeg, b))); cx.notify(); }); }
            }).detach();
        }
        (self.d, self.hay) = (d, true);
    }
    /// Cambia la pantalla de una vez y guarda en otro hilo, un cambio detrás del otro; si alguno falla, avisa y vuelve a lo que hay guardado.
    pub fn cambiar(&mut self, c: Cambio, cx: &mut Context<Self>) {
        self.d.aplicar(&c);
        cx.notify();
        if self.origen.es_ejemplo() { return; }
        self.guardo = self.leyendo; // lo que venga en camino se leyó antes de este cambio
        self.cola.push_back(c);
        if std::mem::replace(&mut self.guardando, true) { return; }
        let o = self.origen.clone();
        cx.spawn(async move |yo, cx| {
            let (mut quedo, mut mal) = (None, None);
            while let Ok(Some(c)) = yo.update(cx, |t, _| t.cola.pop_front()) {
                let o = o.clone();
                match cx.background_spawn(async move { o.guardar(&c) }).await { Ok(d) => quedo = Some(d), Err(e) => mal = Some(e) }
            }
            if mal.is_some() { let o = o.clone(); quedo = cx.background_spawn(async move { o.rapido() }).await.ok(); }
            let _ = yo.update(cx, |t, cx| {
                t.guardando = false;
                if let Some(d) = quedo.filter(|_| t.cola.is_empty()) { t.poner(d, cx); }
                t.aviso = mal.map(|e| format!("No se guardó. {e}"));
                cx.notify();
            });
        }).detach();
    }
    pub fn avisar(&mut self, s: impl Into<String>, cx: &mut Context<Self>) { self.aviso = Some(s.into()); cx.notify(); }
    pub fn caja(&self, c: Caja) -> Entity<Campo> { self.campos[c as usize].clone() }
    pub fn valor(&self, c: Caja, cx: &App) -> String { self.campos[c as usize].read(cx).valor().to_string() }
    pub fn llenar(&self, c: Caja, s: &str, cx: &mut Context<Self>) { self.campos[c as usize].update(cx, |k, cx| { k.poner(s); cx.notify(); }); }
    /// La fecha escrita en un campo: nada si está vacío, y un aviso si no se entiende.
    fn fecha_de(&mut self, c: Caja, cx: &mut Context<Self>) -> Result<Option<String>, ()> {
        let s = self.valor(c, cx);
        if s.is_empty() { return Ok(None); }
        match fechas::escrita(&s, self.hoy_es()) { Some(f) => Ok(Some(fechas::iso(f))), None => { self.avisar(format!("No entendí la fecha “{s}”. Escríbela como 15/3 o 15/3/2027."), cx); Err(()) } }
    }
    /// Lo que pasa al tocar Enter en un campo o el botón que lo acompaña.
    pub fn enviar(&mut self, c: Caja, cx: &mut Context<Self>) {
        let id = |l: &str| format!("{l}{}", SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis()));
        let (h, s) = (self.hoy_es(), self.valor(c, cx));
        let tarea = |texto: String, area: &str, fecha| Cambio::Nueva(Tarea { id: id("t"), texto, area: area.into(), fecha, ..Default::default() });
        let (cambio, vaciar) = match c {
            Caja::Tarea if !s.is_empty() => { let f = match self.cuando { Cuando::Hoy => Some(h), Cuando::Manana => Some(h + 1), Cuando::Despues => None }; (tarea(s, self.area, f.map(fechas::iso)), vec![c]) }
            Caja::Trabajo if !s.is_empty() => (tarea(s, "Trabajo", Some(fechas::iso(h))), vec![c]),
            Caja::Cita | Caja::CitaFecha => { let t = self.valor(Caja::Cita, cx); let Ok(f) = self.fecha_de(Caja::CitaFecha, cx) else { return }; if t.is_empty() { return; } (tarea(t, "Salud", f), vec![Caja::Cita, Caja::CitaFecha]) }
            Caja::Habito if !s.is_empty() => (Cambio::NuevoHabito(Habito { id: id("h"), nombre: s }), vec![c]),
            Caja::Meta | Caja::MetaFecha => { let t = self.valor(Caja::Meta, cx); let Ok(f) = self.fecha_de(Caja::MetaFecha, cx) else { return }; if t.is_empty() { return; } (Cambio::NuevaMeta(Meta { id: id("m"), texto: t, area: self.meta_area.into(), fecha: f, ..Default::default() }), vec![Caja::Meta, Caja::MetaFecha]) }
            Caja::Frase if !s.is_empty() => (Cambio::Frase(s), vec![c]),
            Caja::Desde | Caja::Hasta => {
                let (Ok(a), Ok(b)) = (self.fecha_de(Caja::Desde, cx), self.fecha_de(Caja::Hasta, cx)) else { return };
                let (Some(a), Some(b)) = (a, b) else { return };
                if b <= a { return self.avisar("La fecha final tiene que ser después de la inicial.", cx); }
                (Cambio::Semestre(a, b), vec![Caja::Desde, Caja::Hasta])
            }
            Caja::Cantidad | Caja::Costo | Caja::Tasa => {
                let Some(id) = self.editando.clone() else { return };
                let n = |c| { let s = self.valor(c, cx); (s.is_empty(), leer_numero(&s).filter(|n| *n >= 0.)) };
                let (q, costo, tasa) = (n(Caja::Cantidad), n(Caja::Costo), n(Caja::Tasa));
                let Some(cantidad) = q.1.filter(|_| [costo, tasa].iter().all(|x| x.0 || x.1.is_some())) else { return self.avisar("Escribe un número, por ejemplo 1.250,50.", cx) };
                self.editando = None;
                (Cambio::Inversion { id, cantidad, costo: costo.1, tasa: tasa.1 }, vec![Caja::Cantidad, Caja::Costo, Caja::Tasa])
            }
            _ => return,
        };
        for c in vaciar { self.llenar(c, "", cx); }
        self.aviso = None;
        self.cambiar(cambio, cx);
    }
    /// Agrega fotos al vision board. En el ejemplo solo se ven mientras la app está abierta.
    pub fn subir(&mut self, fotos: Vec<PathBuf>, cx: &mut Context<Self>) {
        for f in fotos {
            if !self.origen.es_ejemplo() { self.cambiar(Cambio::Foto(f), cx); continue; }
            cx.spawn(async move |yo, cx| {
                let r = cx.background_spawn(async move { nucleo::preparar(&f) }).await;
                let _ = yo.update(cx, |t, cx| match r {
                    Ok(b) => { let id = format!("foto{}", t.fotos.len()); t.fotos.insert(id.clone(), Arc::new(Image::from_bytes(ImageFormat::Jpeg, b))); t.d.vision.push(Foto { id, texto: None, foto: true }); cx.notify(); }
                    Err(e) => t.avisar(e, cx),
                });
            }).detach();
        }
    }
    pub fn elegir_fotos(&mut self, cx: &mut Context<Self>) {
        let r = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Agregar".into()) });
        cx.spawn(async move |yo, cx| if let Ok(Ok(Some(v))) = r.await { let _ = yo.update(cx, |t, cx| t.subir(v, cx)); }).detach();
    }
    /// Abre la ventana para corregir una inversión, con lo que hay guardado.
    pub fn editar(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.d.posiciones.iter().find(|p| p.id == id).cloned() else { return };
        let n = |x: Option<f64>, max| x.map_or(String::new(), |x| texto::corto(x, max).replace('.', ""));
        self.llenar(Caja::Cantidad, &match p.tipo.as_str() { "fondo" => n(p.nativo, 0), "efectivo" => n(p.nativo.or(p.cantidad), 2), _ => n(p.cantidad, 10) }, cx);
        self.llenar(Caja::Costo, &n(p.costo.filter(|c| *c > 0.), 2), cx);
        self.llenar(Caja::Tasa, &n(p.tasa.filter(|t| *t > 0. && p.tipo == "efectivo").map(|t| t * 100.), 2), cx);
        self.editando = Some(id.into());
        let f = self.caja(Caja::Cantidad).focus_handle(cx);
        w.focus(&f, cx); cx.notify();
    }
    fn cerrar(&mut self, w: &mut Window, cx: &mut Context<Self>) { self.editando = None; self.aviso = None; w.blur(cx); cx.notify(); }
    /// Si algo no se pudo leer, qué fue y de cuándo es lo que se ve.
    pub fn fuente(&self, ids: &[&str]) -> Option<Div> {
        let ahora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0., |t| t.as_secs_f64() * 1e3);
        let v: Vec<String> = ids.iter().filter_map(|i| self.d.fuentes.get(*i)).filter_map(|f| match f.estado.as_str() {
            "falta" => Some(format!("Falta conectar {}.", f.nombre)),
            "error" => Some(format!("No pude leer {}: {}.{}", f.nombre, f.error.as_deref().unwrap_or("falló"), f.leido.map_or(String::new(), |l| { let m = ((ahora - l) / 6e4).max(0.); format!(" Lo que ves es de hace {}.", if m < 60. { texto::cuantos(m.round() as usize, "minuto", "minutos") } else if m < 1440. { texto::cuantos((m / 60.).round() as usize, "hora", "horas") } else { texto::cuantos((m / 1440.).round() as usize, "día", "días") }) }))),
            _ => None,
        }).collect();
        (!v.is_empty()).then(|| div().px(px(4.)).pb(px(16.)).text_color(rgb(APAGADO)).child(v.join(" ")))
    }
    pub fn ir(&mut self, s: Seccion, w: &mut Window, cx: &mut Context<Self>) {
        self.seccion = s; self.punto = None; self.editando = None; self.rollo.set_offset(point(px(0.), px(0.)));
        self.bonsai.update(cx, |b, cx| b.ver(s == Seccion::Hoy, w, cx));
        w.blur(cx); cx.notify();
    }
    pub fn ver_para(&mut self, c: Cuando, cx: &mut Context<Self>) {
        self.cuando = c;
        self.caja(Caja::Tarea).update(cx, |k, cx| { k.pista(match c { Cuando::Hoy => "Agregar para hoy", Cuando::Manana => "Agregar para mañana", Cuando::Despues => "Agregar sin fecha" }); cx.notify(); });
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
            .child(div().flex_1().min_w_0().child(div().when(t.hecha, |d| d.line_through().opacity(0.6)).child(t.texto.clone())).children(lejos.map(|f| suave(tono, format!("{}, {}", fechas::corta(f), fechas::cuando(f, h)))))).child(pildora(tono, t.area.clone()).self_center()).child(self.quitar(format!("x-{}", t.id), tono, Cambio::QuitarTarea(t.id.clone()), cx))
    }
    pub fn quitar(&self, id: String, tono: Tono, c: Cambio, cx: &mut Context<Self>) -> Stateful<Div> { equis(id, tono).on_click(cx.listener(move |t, _, _, cx| { cx.stop_propagation(); t.cambiar(c.clone(), cx) })) }
    /// Un campo con su botón al lado; puede llevar otro más angosto en medio.
    pub fn forma(&self, c: Caja, otra: Option<Caja>, id: &'static str, tono: Tono, s: &'static str, cx: &mut Context<Self>) -> Div {
        div().flex().gap(px(8.)).child(div().flex_1().min_w_0().flex().child(self.caja(c))).children(otra.map(|o| div().w(px(180.)).flex_none().flex().child(self.caja(o)))).child(boton(id, tono, s).on_click(cx.listener(move |t, _, _, cx| t.enviar(c, cx))))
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
            .child(div().mt_auto().px(px(12.)).text_size(px(13.)).line_height(px(18.)).text_color(rgb(0x9d97ad)).child(if self.origen.es_ejemplo() { "Datos de ejemplo" } else { "" }))
    }
    fn contenido(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if !self.hay { return div().into_any_element(); }
        match self.seccion {
            Seccion::Hoy => self.hoy(cx), Seccion::Agenda => self.agenda(cx), Seccion::Trabajo => self.trabajo(cx), Seccion::Universidad => self.universidad(cx), Seccion::Salud => self.salud(cx),
            Seccion::Metas => self.metas(cx), Seccion::Paquetes => self.paquetes(cx), Seccion::Vision => self.vision(cx), Seccion::Dinero => self.dinero(cx), Seccion::Inversiones => self.inversiones(cx),
        }
    }
}

impl Render for Tablero {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let aviso = self.aviso.clone().map(|a| div().absolute().top(px(12.)).left_0().right_0().px(px(24.)).flex().justify_center().child(div().id("aviso").debug_selector(|| "aviso".into()).occlude().max_w(px(720.)).px(px(18.)).py(px(12.)).rounded(px(16.)).bg(rgb(CORAL)).text_color(rgb(TINTA)).font_weight(FontWeight::MEDIUM).shadow_lg().cursor_pointer().child(a).on_click(cx.listener(|t, _, _, cx| { t.aviso = None; cx.notify(); }))));
        let c = self.contenido(cx);
        let ventana = self.edicion(cx);
        div().size_full().relative().bg(rgb(FONDO)).text_color(rgb(CLARO)).font_family(crate::LETRA).text_size(px(16.)).line_height(px(23.)).flex().gap(px(20.)).p(px(12.))
            .on_action(cx.listener(|t, _: &Salir, w, cx| t.cerrar(w, cx)))
            .child(self.menu(cx))
            .child(div().flex_1().min_w_0().h_full().relative().child(div().id("rollo").size_full().rounded(px(28.)).overflow_y_scroll().track_scroll(&self.rollo).child(div().w_full().max_w(px(1240.)).mx_auto().pb(px(28.)).child(c))))
            .children(ventana).children(aviso)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use core::prelude::v1::test;

    fn abrir(cx: &mut TestAppContext) -> (Entity<Tablero>, &mut VisualTestContext) {
        cx.update(crate::acciones);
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
    fn escribir(cx: &mut VisualTestContext, donde: &'static str, que: &str) { tocar(cx, donde); cx.simulate_keystrokes("cmd-a"); cx.simulate_input(que); }
    #[gpui::test]
    fn metas_tareas_y_frases_se_agregan_y_se_quitan(cx: &mut TestAppContext) {
        let (t, cx) = abrir(cx);
        tocar(cx, "metas"); tocar(cx, "ma-Salud");
        escribir(cx, "campo-meta-fecha", "no sé"); escribir(cx, "campo-meta", "Nadar"); cx.simulate_keystrokes("enter");
        let n = t.read_with(cx, |t, _| { assert!(t.aviso.as_ref().is_some_and(|a| a.contains("no sé"))); t.d.metas.len() });
        escribir(cx, "campo-meta-fecha", "1/12/2027"); tocar(cx, "agrega-meta");
        let m = t.read_with(cx, |t, _| { assert!(t.aviso.is_none() && t.d.metas.len() == n + 1); t.d.metas.last().unwrap().clone() });
        assert_eq!((m.texto.as_str(), m.area.as_str(), m.fecha.as_deref()), ("Nadar", "Salud", Some("2027-12-01")));
        tocar(cx, Box::leak(format!("x-{}", m.id).into_boxed_str()));
        assert!(t.read_with(cx, |t, _| t.d.metas.len() == n));
    }
    #[gpui::test]
    fn los_habitos_y_el_animo_se_marcan(cx: &mut TestAppContext) {
        let (t, cx) = abrir(cx);
        tocar(cx, "salud");
        escribir(cx, "campo-habito", "Meditar"); cx.simulate_keystrokes("enter"); cx.run_until_parked();
        let (id, hoy, dia) = t.read_with(cx, |t, _| { let h = t.hoy_es(); (t.d.habitos.lista.last().unwrap().id.clone(), t.d.hoy.clone(), h - fechas::lunes_de(h)) });
        let b: &'static str = Box::leak(format!("hab-{id}-{dia}").into_boxed_str());
        let marcado = |t: &Entity<Tablero>, cx: &mut VisualTestContext| t.read_with(cx, |t, _| t.d.habitos.marcas.get(&hoy).is_some_and(|m| m.contains(&id)));
        tocar(cx, b); assert!(marcado(&t, cx));
        tocar(cx, b); assert!(!marcado(&t, cx));
        tocar(cx, "animo-4");
        assert_eq!(t.read_with(cx, |t, _| t.d.habitos.dias[&hoy].animo), Some(4.));
        escribir(cx, "campo-cita-fecha", "20/9"); escribir(cx, "campo-cita", "Dentista"); cx.simulate_keystrokes("enter"); cx.run_until_parked();
        let c = t.read_with(cx, |t, _| t.d.tareas.last().cloned().unwrap());
        assert_eq!((c.texto.as_str(), c.area.as_str(), c.fecha.as_deref()), ("Dentista", "Salud", Some("2027-09-20")));
        tocar(cx, Box::leak(format!("x-{}", c.id).into_boxed_str()));
        assert!(t.read_with(cx, |t, _| t.d.tareas.iter().all(|x| x.id != c.id)));
    }
    #[gpui::test]
    fn una_inversion_se_corrige_o_se_cancela(cx: &mut TestAppContext) {
        let (t, cx) = abrir(cx);
        tocar(cx, "inversiones");
        let id = t.read_with(cx, |t, _| t.d.posiciones.iter().find(|p| p.tipo == "efectivo").unwrap().id.clone());
        let b: &'static str = Box::leak(format!("editar-{id}").into_boxed_str());
        let p = |t: &Entity<Tablero>, cx: &mut VisualTestContext| t.read_with(cx, |t, _| t.d.posiciones.iter().find(|p| p.id == id).unwrap().clone());
        tocar(cx, b);
        escribir(cx, "campo-cantidad", "hola"); tocar(cx, "guarda");
        assert!(t.read_with(cx, |t, _| t.editando.is_some() && t.aviso.is_some()));
        cx.simulate_keystrokes("escape"); cx.run_until_parked();
        assert!(t.read_with(cx, |t, _| t.editando.is_none() && t.aviso.is_none()));
        tocar(cx, b);
        escribir(cx, "campo-cantidad", "2.000,50"); cx.simulate_keystrokes("tab cmd-a"); cx.simulate_input("1.900"); cx.simulate_keystrokes("tab cmd-a"); cx.simulate_input("6,5"); cx.simulate_keystrokes("enter"); cx.run_until_parked();
        let x = p(&t, cx);
        assert_eq!((x.nativo, x.costo, x.tasa.map(|t| (t * 1e4).round())), (Some(2000.5), Some(1900.), Some(650.)));
        assert!(t.read_with(cx, |t, _| t.editando.is_none()));
    }
    #[gpui::test]
    fn una_frase_entra_al_vision_board_y_se_quita(cx: &mut TestAppContext) {
        let (t, cx) = abrir(cx);
        tocar(cx, "vision");
        let n = t.read_with(cx, |t, _| t.d.vision.len());
        escribir(cx, "campo-frase", "Calma"); tocar(cx, "agrega-frase");
        let v = t.read_with(cx, |t, _| { assert_eq!(t.d.vision.len(), n + 1); t.d.vision.last().unwrap().clone() });
        assert_eq!(v.texto.as_deref(), Some("Calma"));
        tocar(cx, Box::leak(format!("x-{}", v.id).into_boxed_str()));
        assert_eq!(t.read_with(cx, |t, _| t.d.vision.len()), n);
    }
    #[gpui::test]
    fn la_ventana_se_cierra_con_el_teclado(cx: &mut TestAppContext) {
        let (_, cx) = abrir(cx);
        cx.update(|w, _| w.activate_window()); cx.run_until_parked();
        assert_eq!(cx.cx.windows().len(), 1);
        cx.simulate_keystrokes("cmd-w"); cx.run_until_parked();
        assert!(cx.cx.windows().is_empty());
    }
}
