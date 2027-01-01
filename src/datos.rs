//! Lo que muestra el tablero y los cambios que se le pueden hacer.
use crate::{fechas::{self, Dia}, nucleo::{Nucleo, config::Config, preparar}};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, io::{Read, Write}, net::{SocketAddr, TcpStream}, path::PathBuf, sync::Arc, time::Duration};

macro_rules! forma { ($($(#[$m:meta])* $n:ident { $($(#[$c:meta])* $f:ident: $t:ty),* $(,)? })*) => { $(#[derive(Clone, Debug, Default, Deserialize)] #[serde(default)] $(#[$m])* pub struct $n { $($(#[$c])* pub $f: $t),* })* } }

forma! {
    Datos { hoy: String, nombre: String, meses: Vec<Mes>, compras: Vec<Compra>, cuotas: Vec<Cuota>, fondos: Vec<Fondo>, #[serde(rename = "meDeben")] me_deben: Vec<Deuda>,
        agenda: Vec<Evento>, tareas: Vec<Tarea>, jira: Jira, uni: Option<Uni>, calendario: Calendario, metas: Vec<Meta>, habitos: Habitos, fuentes: BTreeMap<String, Fuente>, vision: Vec<Foto>, paquetes: Vec<Paquete>, salud: Salud,
        posiciones: Vec<Posicion>, total: f64, serie: Vec<(String, f64)>, trm: Option<f64>, errores: Vec<String> }
    Mes { key: String, ingresos: f64, gastos: f64, secciones: Map<String, Value> }
    /// f: fecha, m: mes, c: comercio, k: categoría, v: valor, b: banco.
    Compra { f: String, m: String, c: String, k: String, v: f64, b: String }
    Cuota { n: i64, fecha: String, valor: f64, pagada: bool }
    Fondo { nombre: String, monto: f64, fecha: String, saldo: f64 }
    Deuda { persona: String, pendiente: f64 }
    Evento { fecha: String, hasta: Option<String>, titulo: String, tipo: String, #[serde(rename = "sinClase")] sin_clase: bool, ini: Option<i64>, fin: Option<i64>, lugar: Option<String> }
    Calendario { eventos: Vec<Evento> }
    Jira { sitio: String, abiertas: Vec<Hu>, hechas: Vec<Hu> }
    Hu { clave: String, titulo: String, estado: String, mov: String }
    Uni { carrera: String, periodo: String, requeridos: i64, notas: Vec<Nota>, historial: Vec<Historia>, siguiente: String, clases: Vec<Clase>, inicio: Option<String>, fin: Option<String>, enlaces: BTreeMap<String, String> }
    Nota { codigo: String, materia: String, creditos: i64, m1: Option<f64>, m2: Option<f64>, m3: Option<f64> }
    Historia { codigo: String, creditos: i64, periodo: String, nota: f64 }
    Clase { nombre: String, corto: Option<String>, creditos: i64, aula: Option<String>, franjas: Vec<(usize, i64, i64)> }
    Foto { id: String, texto: Option<String>, foto: bool }
    Paquete { texto: String, tienda: String, pedido: String, estado: usize, llega: Option<String>, mov: Option<String> }
    Salud { hevy: bool, reloj: bool, anio: usize, mes: usize, semana: usize, racha: usize, entrenados: Vec<String>, semanas: Vec<Semana>, lista: Vec<Entreno>, ejercicios: Vec<Ejercicio>, ultimo: Option<Ultimo>, musculos: Vec<(String, f64)>, peso: Vec<(String, f64)>, dias: BTreeMap<String, BTreeMap<String, Option<f64>>> }
    /// De dónde llega algo y si la última lectura salió bien.
    Fuente { nombre: String, estado: String, error: Option<String>, leido: Option<f64> }
    Semana { lunes: String, dias: usize }
    Entreno { fecha: String, titulo: String, app: String, min: Option<f64>, series: Option<f64>, kg: Option<f64>, ejercicios: Option<f64>, km: Option<f64>, kcal: Option<f64> }
    Serie { kg: f64, reps: f64, fecha: String }
    Ejercicio { nombre: String, n: usize, mejor: Serie, ultimo: Serie, cambio: Option<f64> }
    Ultimo { fecha: String, titulo: String, ejercicios: Vec<Levantado> }
    Levantado { nombre: String, kg: Option<f64>, reps: Option<f64>, seg: Option<f64>, m: Option<f64>, antes: Option<Serie0>, record: bool, desde: Option<String> }
    Serie0 { kg: Option<f64>, reps: Option<f64> }
    Posicion { id: String, nombre: String, app: String, ticker: Option<String>, tipo: String, moneda: String, cantidad: Option<f64>, tasa: Option<f64>, costo: Option<f64>, precio: Option<f64>, nativo: Option<f64>, cop: Option<f64>, dia: Option<f64>, #[serde(rename = "diaPct")] dia_pct: Option<f64>, gana: Option<f64>, #[serde(rename = "costoCop")] costo_cop: Option<f64> }
}

// Estas también se guardan: lo que esta app no conoce se conserva tal cual.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tarea { pub id: String, pub texto: String, pub hecha: bool, pub fecha: Option<String>, pub area: String, #[serde(flatten)] pub resto: Map<String, Value> }
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Meta { pub id: String, pub texto: String, pub area: String, pub avance: f64, pub fecha: Option<String>, #[serde(flatten)] pub resto: Map<String, Value> }
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Habito { pub id: String, pub nombre: String }
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Animo { pub animo: Option<f64>, pub sueno: Option<f64> }
/// `marcas`: qué hábitos se hicieron cada día. `dias`: cómo se sintió y cuánto durmió.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Habitos { pub lista: Vec<Habito>, pub marcas: BTreeMap<String, Vec<String>>, pub dias: BTreeMap<String, Animo> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tono { Amarillo, Rosa, Azul, Verde, Lila, Oscuro, Tarjeta }

/// Algo que pasa un día: una cita, una clase, un pago, un festivo o una fecha límite.
#[derive(Clone, Debug)]
pub struct Cita { pub fecha: Dia, pub hasta: Option<Dia>, pub titulo: String, pub corto: Option<String>, pub hora: String, pub lugar: Option<String>, pub valor: Option<f64>, pub tono: Tono, pub festivo: bool, pub orden: i64 }

#[derive(Clone, Debug)]
pub enum Cambio {
    Marcar(String), Nueva(Tarea), QuitarTarea(String),
    Avance(String, f64), NuevaMeta(Meta), QuitarMeta(String),
    NuevoHabito(Habito), QuitarHabito(String), MarcarHabito { id: String, dia: String }, Animo(f64), Sueno(f64),
    Semestre(String, String),
    /// La tasa va en porcentaje al año.
    Inversion { id: String, cantidad: f64, costo: Option<f64>, tasa: Option<f64> },
    Frase(String), Foto(PathBuf), QuitarVision(String),
}
/// Lo que hay que guardar después de un cambio: la ruta y su contenido.
type Guardar = (&'static str, Value);

pub fn tono_de(area: &str) -> Tono { match area { "Trabajo" => Tono::Azul, "Universidad" => Tono::Verde, "Salud" => Tono::Rosa, "Dinero" => Tono::Amarillo, "Moto" => Tono::Oscuro, _ => Tono::Lila } }

impl Datos {
    pub fn dia(&self) -> Dia { fechas::leer(&self.hoy).unwrap_or(0) }
    /// De 0 a 1, cuánto va de 2027.
    pub fn anio(&self) -> f32 { let (a, b) = (fechas::de_partes(2027, 1, 1), fechas::de_partes(2028, 1, 1)); ((self.dia() - a) as f32 / (b - a) as f32).clamp(0., 1.) }
    pub fn en_camino(&self) -> Vec<&Paquete> {
        let mut v: Vec<_> = self.paquetes.iter().filter(|p| p.estado < 3).collect();
        v.sort_by(|a, b| a.llega.as_deref().unwrap_or("9").cmp(b.llega.as_deref().unwrap_or("9")).then(b.estado.cmp(&a.estado)));
        v
    }
    /// Todo lo que tiene fecha, en orden; las clases van aparte porque se repiten.
    pub fn citas(&self) -> Vec<Cita> {
        let simple = |fecha: &str, titulo: String, valor, tono| Some(Cita { fecha: fechas::leer(fecha)?, hasta: None, titulo, corto: None, hora: String::new(), lugar: None, valor, tono, festivo: false, orden: -1 });
        let evento = |e: &Evento, tono| {
            let hasta = e.hasta.as_deref().and_then(fechas::leer);
            let hora = match (e.ini, e.fin) { (Some(a), Some(b)) if hasta.is_none() => format!("{} a {}", fechas::hora(a), fechas::hora(b)), _ => String::new() };
            Some(Cita { fecha: fechas::leer(&e.fecha)?, hasta, titulo: e.titulo.clone(), corto: None, orden: if hora.is_empty() { -1 } else { e.ini.unwrap_or(-1) }, hora, lugar: e.lugar.clone(), valor: None, tono, festivo: e.tipo == "festivo" })
        };
        let mut v: Vec<Cita> = self.calendario.eventos.iter().filter_map(|e| evento(e, match e.tipo.as_str() { "festivo" => Tono::Oscuro, "uni" => Tono::Verde, _ => Tono::Lila }))
            .chain(self.agenda.iter().filter_map(|e| evento(e, match e.tipo.as_str() { "moto" => Tono::Amarillo, "google" => Tono::Lila, "salud" => Tono::Rosa, _ => Tono::Azul })))
            .chain(self.metas.iter().filter(|g| g.avance < 100.).filter_map(|g| simple(g.fecha.as_deref()?, g.texto.clone(), None, tono_de(&g.area))))
            .chain(self.en_camino().into_iter().filter_map(|p| simple(p.llega.as_deref()?, format!("Llega: {}", p.texto), None, Tono::Amarillo)))
            .chain(self.cuotas.iter().filter(|c| !c.pagada).filter_map(|c| simple(&c.fecha, format!("Cuota {} del préstamo", c.n), Some(c.valor), Tono::Rosa)))
            .chain(self.fondos.iter().filter_map(|f| simple(&f.fecha, f.nombre.clone(), Some(f.monto), Tono::Verde)))
            .collect();
        v.sort_by_key(|c| (c.fecha, c.orden));
        v
    }
    /// Las clases de un día: no hay en festivos, en receso ni fuera del semestre.
    pub fn clases(&self, k: Dia) -> Vec<Cita> {
        let Some(u) = &self.uni else { return vec![] };
        let (Some(a), Some(b)) = (u.inicio.as_deref().and_then(fechas::leer), u.fin.as_deref().and_then(fechas::leer)) else { return vec![] };
        let libre = |e: &Evento| (e.tipo == "festivo" || e.sin_clase) && fechas::leer(&e.fecha).is_some_and(|x| x <= k && k <= e.hasta.as_deref().and_then(fechas::leer).unwrap_or(x));
        if k < a || k > b || self.calendario.eventos.iter().any(libre) { return vec![]; }
        let mut v: Vec<Cita> = u.clases.iter().flat_map(|c| c.franjas.iter().filter(|f| f.0 == fechas::dia_semana(k)).map(|f| Cita {
            fecha: k, hasta: None, titulo: c.nombre.clone(), corto: c.corto.clone(), hora: format!("{} a {}", fechas::hora(f.1 * 60), fechas::hora(f.2 * 60)), lugar: c.aula.clone(), valor: None, tono: Tono::Verde, festivo: false, orden: f.1 * 60,
        })).collect();
        v.sort_by_key(|c| c.orden);
        v
    }
    pub fn del_dia(&self, k: Dia) -> Vec<Cita> {
        let mut v: Vec<Cita> = self.citas().into_iter().filter(|c| c.fecha <= k && k <= c.hasta.unwrap_or(c.fecha)).chain(self.clases(k)).collect();
        v.sort_by_key(|c| c.orden);
        v
    }
    pub fn medida(&self, k: Dia, campo: &str) -> Option<f64> { self.salud.dias.get(&fechas::iso(k))?.get(campo).copied().flatten() }
    pub fn promedio(&self) -> Option<f64> { let h = &self.uni.as_ref()?.historial; promedio(h.iter().map(|x| (x.nota, x.creditos))) }

    /// Si un hábito se cumplió solo, por lo que dicen Hevy y el reloj. El número del nombre es la meta: `Caminar 8.000 pasos`.
    pub fn solo(&self, h: &Habito, dia: &str) -> bool {
        let n = h.nombre.to_lowercase();
        let meta = n.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).find(|p| p.starts_with(|c: char| c.is_ascii_digit())).map(|p| {
            let miles = p.split('.').skip(1).all(|x| x.len() == 3);
            if miles { p.replace('.', "") } else { p.to_string() }.trim_end_matches(['.', ',']).replace(',', ".")
        }).and_then(|p| p.parse::<f64>().ok());
        let tiene = |v: &[&str]| v.iter().any(|x| n.contains(x));
        let pasa = |campo: &str, falta: f64| self.salud.dias.get(dia).and_then(|d| *d.get(campo)?).is_some_and(|x| x >= meta.unwrap_or(falta));
        let entreno = || self.salud.entrenados.iter().any(|d| d == dia);
        if tiene(&["entren", "gimnasio", "gym", "pesas"]) { entreno() } else if tiene(&["mover", "ejercicio"]) { entreno() || pasa("ejercicio", 30.) } else if tiene(&["dormir"]) { pasa("sueno", 7.) } else if tiene(&["pasos"]) { pasa("pasos", 8000.) } else { false }
    }
    /// Aplica un cambio en pantalla y dice qué hay que guardar. Las fotos las prepara quien guarda.
    pub fn aplicar(&mut self, c: &Cambio) -> Guardar {
        let lista = |n, v: &dyn Fn() -> serde_json::Result<Value>| (n, v().unwrap_or_default());
        let hoy = self.hoy.clone();
        let h = &mut self.habitos;
        match c {
            Cambio::Marcar(id) => if let Some(t) = self.tareas.iter_mut().find(|t| t.id == *id) { t.hecha = !t.hecha; },
            Cambio::Nueva(t) => self.tareas.push(t.clone()),
            Cambio::QuitarTarea(id) => self.tareas.retain(|t| t.id != *id),
            Cambio::Avance(id, n) => if let Some(m) = self.metas.iter_mut().find(|m| m.id == *id) { m.avance = n.clamp(0., 100.); },
            Cambio::NuevaMeta(m) => self.metas.push(m.clone()),
            Cambio::QuitarMeta(id) => self.metas.retain(|m| m.id != *id),
            Cambio::NuevoHabito(x) => h.lista.push(x.clone()),
            Cambio::QuitarHabito(id) => h.lista.retain(|x| x.id != *id),
            Cambio::MarcarHabito { id, dia } => { let m = h.marcas.entry(dia.clone()).or_default(); match m.iter().position(|x| x == id) { Some(i) => { m.remove(i); } None => m.push(id.clone()) } }
            Cambio::Animo(n) => h.dias.entry(hoy).or_default().animo = Some(*n),
            Cambio::Sueno(n) => h.dias.entry(hoy).or_default().sueno = Some(*n),
            Cambio::Semestre(a, b) => { if let Some(u) = &mut self.uni { (u.inicio, u.fin) = (Some(a.clone()), Some(b.clone())); } return ("/api/semestre", json!({ "inicio": a, "fin": b })); }
            Cambio::Inversion { id, cantidad, costo, tasa } => {
                let trm = self.trm.unwrap_or(0.);
                if let Some(p) = self.posiciones.iter_mut().find(|p| p.id == *id) { p.poner(*cantidad, *costo, *tasa, trm); }
                self.total = self.posiciones.iter().filter_map(|p| p.cop).sum();
                let mut o = json!({ "id": id, "cantidad": cantidad });
                for (k, v) in [("costo", costo), ("tasa", tasa)] { if let Some(v) = v { o[k] = (*v).into(); } }
                return ("/api/inversion", o);
            }
            Cambio::Frase(t) => { self.vision.push(Foto { id: format!("nueva{}", self.vision.len()), texto: Some(t.clone()), foto: false }); return ("/api/vision", json!({ "texto": t })); }
            Cambio::Foto(_) => return ("/api/vision", Value::Null),
            Cambio::QuitarVision(id) => { self.vision.retain(|v| v.id != *id); return ("/api/vision", json!({ "quitar": id })); }
        }
        match c {
            Cambio::Marcar(_) | Cambio::Nueva(_) | Cambio::QuitarTarea(_) => lista("/api/guardar/tareas", &|| serde_json::to_value(&self.tareas)),
            Cambio::Avance(..) | Cambio::NuevaMeta(_) | Cambio::QuitarMeta(_) => lista("/api/guardar/metas", &|| serde_json::to_value(&self.metas)),
            _ => lista("/api/guardar/habitos", &|| serde_json::to_value(&self.habitos)),
        }
    }
}
impl Posicion {
    /// Del fondo se escribe el saldo en pesos; de lo demás, la cantidad.
    fn poner(&mut self, n: f64, costo: Option<f64>, tasa: Option<f64>, trm: f64) {
        let fx = if self.moneda == "USD" { trm } else { 1. };
        if let Some(t) = tasa { self.tasa = Some(t / 100.); }
        self.costo = costo.filter(|c| *c > 0.).or(self.costo);
        let v = if self.tipo == "fondo" { self.cantidad = self.precio.filter(|p| *p > 0.).map(|p| n / p); n } else { self.cantidad = Some(n); n * if self.ticker.is_some() { self.precio.unwrap_or(0.) } else { 1. } };
        (self.nativo, self.cop) = (Some(v), Some(v * fx));
        self.gana = self.costo.filter(|c| *c > 0.).map(|c| v - c);
        self.costo_cop = self.costo.map(|c| c * fx);
    }
}
pub fn promedio(v: impl Iterator<Item = (f64, i64)>) -> Option<f64> { let (s, c) = v.fold((0., 0.), |(s, c), (n, k)| (s + n * k as f64, c + k as f64)); (c > 0.).then(|| s / c) }

/// De dónde salen los datos: de esta misma app o de un ejemplo inventado.
#[derive(Clone)]
pub enum Origen { Propio(Arc<Nucleo>), Ejemplo }

impl Origen {
    pub fn propio(c: Config) -> Self { Self::Propio(Nucleo::nuevo(c)) }
    pub fn es_ejemplo(&self) -> bool { matches!(self, Self::Ejemplo) }
    /// Mientras la otra app que usa estos datos esté abierta, se le piden a ella: así solo una los escribe.
    fn vecina(n: &Nucleo) -> Option<u16> { n.config.puerto.filter(|p| TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], *p)), Duration::from_millis(250)).is_ok()) }
    fn pedir(&self, rapido: bool) -> Result<Vec<u8>, String> {
        match self {
            Self::Ejemplo => Ok(include_bytes!("../recursos/ejemplo.json").into()),
            Self::Propio(n) => if let (false, Some(p)) = (rapido, Self::vecina(n)) { pedir(p, "GET", "/api/datos", None) } else { let v = if rapido { n.rapido() } else { n.todo() }?; serde_json::to_vec(&v).map_err(|e| e.to_string()) },
        }
    }
    pub fn json(&self) -> Result<String, String> { String::from_utf8(self.pedir(false)?).map_err(|e| e.to_string()) }
    pub fn leer(&self) -> Result<Datos, String> { entender(&self.pedir(false)?) }
    /// Lo que ya está guardado, sin esperar a internet.
    pub fn rapido(&self) -> Result<Datos, String> { entender(&self.pedir(true)?) }
    /// Lee de nuevo antes de guardar, para no pisar lo que haya cambiado en otro aparato, y devuelve cómo quedó todo.
    pub fn guardar(&self, c: &Cambio) -> Result<Datos, String> {
        let Self::Propio(n) = self else { let mut d = self.leer()?; d.aplicar(c); return Ok(d) };
        let foto = if let Cambio::Foto(f) = c { Some(preparar(f)?) } else { None };
        if let Some(p) = Self::vecina(n) {
            let (ruta, mut b) = self.leer()?.aplicar(c);
            if let Some(f) = foto { b = json!({ "foto": BASE64_STANDARD.encode(f) }); }
            pedir(p, "POST", ruta, Some(&serde_json::to_vec(&b).map_err(|e| e.to_string())?))?;
            return self.leer();
        }
        n.en_fila(|| {
            let (ruta, b) = self.rapido()?.aplicar(c);
            match c { Cambio::Frase(t) => n.agregar_vision(t, None), Cambio::Foto(_) => n.agregar_vision("", foto.as_deref()), Cambio::QuitarVision(id) => n.quitar_vision(id), _ => n.cambiar(ruta, &b) }
        })?;
        let yo = n.clone();
        std::thread::spawn(move || yo.sincronizar());
        self.rapido()
    }
    pub fn foto(&self, id: &str) -> Option<Vec<u8>> { match self { Self::Propio(n) => n.foto(id), Self::Ejemplo => None } }
    /// Aunque la ventana esté cerrada, mantiene al día iCloud cada minuto y anota el total de cada día.
    pub fn mantener(&self) {
        let Self::Propio(n) = self else { return };
        let n = n.clone();
        std::thread::spawn(move || for i in 1u64.. {
            std::thread::sleep(Duration::from_secs(60));
            if Self::vecina(&n).is_some() { continue; }
            if i % 60 == 0 { if let Err(e) = n.todo() { eprintln!("{e}"); } } else { n.sincronizar(); }
        });
    }
}
fn entender(b: &[u8]) -> Result<Datos, String> { serde_json::from_slice(b).map_err(|e| format!("No entendí los datos: {e}")) }

/// Una petición HTTP a este mismo Mac. Nunca sale a internet.
fn pedir(puerto: u16, metodo: &str, ruta: &str, cuerpo: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let sin = |_| "No encontré el servicio de datos en este Mac.".to_string();
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], puerto)), Duration::from_secs(2)).map_err(sin)?;
    s.set_read_timeout(Some(Duration::from_secs(20))).and(s.set_write_timeout(Some(Duration::from_secs(5)))).map_err(|e| e.to_string())?;
    let casa = format!("127.0.0.1:{puerto}");
    let mut p = format!("{metodo} {ruta} HTTP/1.0\r\nHost: {casa}\r\nConnection: close\r\n");
    if let Some(c) = cuerpo { p += &format!("Origin: http://{casa}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n", c.len()); }
    p += "\r\n";
    s.write_all(p.as_bytes()).and_then(|()| s.write_all(cuerpo.unwrap_or_default())).map_err(|e| e.to_string())?;
    let mut r = Vec::new();
    s.read_to_end(&mut r).map_err(|e| e.to_string())?;
    abrir(&r)
}
fn abrir(r: &[u8]) -> Result<Vec<u8>, String> {
    let fin = r.windows(4).position(|w| w == b"\r\n\r\n").ok_or("Respuesta incompleta")?;
    let cabeza = String::from_utf8_lossy(&r[..fin]).to_ascii_lowercase();
    let estado = cabeza.split_whitespace().nth(1).unwrap_or("");
    if estado != "200" { return Err(format!("El servicio de datos respondió {estado}")); }
    let cuerpo = &r[fin + 4..];
    if let Some(n) = cabeza.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|n| n.trim().parse::<usize>().ok()) { if cuerpo.len() < n { return Err("Respuesta incompleta".into()); } }
    if !cabeza.contains("transfer-encoding: chunked") { return Ok(cuerpo.to_vec()); }
    let (mut o, mut c) = (Vec::new(), cuerpo);
    loop {
        let l = c.windows(2).position(|w| w == b"\r\n").ok_or("Respuesta incompleta")?;
        let n = usize::from_str_radix(String::from_utf8_lossy(&c[..l]).trim(), 16).map_err(|_| "Respuesta incompleta")?;
        if n == 0 { return Ok(o); }
        o.extend_from_slice(c.get(l + 2..l + 2 + n).ok_or("Respuesta incompleta")?);
        c = c.get(l + 4 + n..).ok_or("Respuesta incompleta")?;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Los mismos cambios por los dos caminos, cada uno con su copia: `NIWA_COPIA=<config.json> NIWA_VECINA=4328 cargo test -- --ignored`.
    #[test]
    #[ignore = "necesita dos copias de los datos y la otra app encendida con una de ellas"]
    fn guarda_igual_que_la_otra_app() {
        let c = Config::leer(std::env::var("NIWA_COPIA").expect("falta NIWA_COPIA").as_ref()).unwrap().unwrap();
        let p: u16 = std::env::var("NIWA_VECINA").expect("falta NIWA_VECINA").parse().unwrap();
        assert!(p != 4327 && c.nube.is_none(), "esos son los datos de verdad");
        let foto = std::env::temp_dir().join("niwa-prueba.png");
        image::RgbImage::new(20, 10).save(&foto).unwrap();
        let hacer = |o: Origen| {
            let d = o.leer().unwrap();
            let (t, m) = (Tarea { id: "tp".into(), texto: "  Prueba ñ ".into(), area: "Otra".into(), fecha: Some(d.hoy.clone()), ..Default::default() }, Meta { id: "mp".into(), texto: "Meta".into(), area: "Salud".into(), ..Default::default() });
            let uno = |tipo: &str| d.posiciones.iter().find(|p| p.tipo == tipo).map(|p| p.id.clone());
            let mut v = vec![Cambio::Nueva(t), Cambio::Marcar("tp".into()), Cambio::NuevaMeta(m), Cambio::Avance("mp".into(), 35.), Cambio::NuevoHabito(Habito { id: "hp".into(), nombre: "Leer".into() }), Cambio::MarcarHabito { id: "hp".into(), dia: d.hoy.clone() }, Cambio::Animo(4.), Cambio::Sueno(7.5), Cambio::Semestre("2027-02-01".into(), "2027-06-01".into()), Cambio::Frase("Una frase".into()), Cambio::Foto(foto.clone())];
            for (i, tipo) in ["efectivo", "accion", "fondo"].iter().enumerate() { v.extend(uno(tipo).map(|id| Cambio::Inversion { id, cantidad: 1234.5, costo: (i != 1).then_some(1000.), tasa: (i == 0).then_some(5.5) })); }
            for c in &v { o.guardar(c).unwrap(); }
            let d = o.leer().unwrap();
            assert!(d.tareas.iter().any(|t| t.id == "tp" && t.hecha && t.texto == "Prueba ñ" && t.area == "Personal"));
            let f = d.vision.last().unwrap().clone();
            assert!(f.foto && o.foto(&f.id).is_some_and(|b| b.starts_with(&[0xff, 0xd8])) || !matches!(&o, Origen::Propio(n) if n.config.puerto.is_none()));
            o.guardar(&Cambio::QuitarVision(f.id.clone())).unwrap();
            let mut v: Value = serde_json::from_str(&o.json().unwrap()).unwrap();
            for x in v["vision"].as_array_mut().unwrap() { x["id"] = Value::Null; }
            for k in ["preciosDe", "fuentes"] { v[k] = Value::Null; }
            v
        };
        let (a, b) = (hacer(Origen::propio(c.clone())), hacer(Origen::propio(Config { puerto: Some(p), ..c })));
        for k in a.as_object().unwrap().keys() { if k != "posiciones" && k != "jira" { assert!(crate::nucleo::valor::igual(&a[k], &b[k]), "{k}:\n{}\n{}", a[k], b[k]); } }
        for (x, y) in a["posiciones"].as_array().unwrap().iter().zip(b["posiciones"].as_array().unwrap()) { for k in ["nativo", "costo", "tasa", "gana", "cantidad"] { assert!((x[k].as_f64().unwrap_or(0.) - y[k].as_f64().unwrap_or(0.)).abs() < 0.02, "{k}"); } }
    }
    fn ejemplo() -> Datos { Origen::Ejemplo.leer().unwrap() }
    #[test]
    fn el_ejemplo_trae_algo_para_cada_seccion() {
        let d = ejemplo();
        assert!(!d.meses.is_empty() && !d.compras.is_empty() && !d.tareas.is_empty() && !d.metas.is_empty() && !d.paquetes.is_empty() && !d.jira.abiertas.is_empty() && !d.posiciones.is_empty() && d.serie.len() > 20);
        assert!(d.uni.is_some() && d.salud.ultimo.is_some() && d.salud.dias.len() > 10 && d.promedio().unwrap() > 3.);
        let t: f64 = d.posiciones.iter().filter_map(|p| p.cop).sum();
        assert!((t - d.total).abs() < 2., "el total debe ser la suma: {t} y {}", d.total);
    }
    #[test]
    fn no_hay_clases_en_festivos_ni_fuera_del_semestre() {
        let d = ejemplo();
        let u = d.uni.as_ref().unwrap();
        let (a, b) = (fechas::leer(u.inicio.as_deref().unwrap()).unwrap(), fechas::leer(u.fin.as_deref().unwrap()).unwrap());
        assert!((a..a + 7).any(|k| !d.clases(k).is_empty()));
        assert!((a - 7..a).chain(b + 1..b + 8).all(|k| d.clases(k).is_empty()));
        let f = d.calendario.eventos.iter().filter(|e| e.tipo == "festivo").filter_map(|e| fechas::leer(&e.fecha)).collect::<Vec<_>>();
        assert!(!f.is_empty() && f.iter().all(|k| d.clases(*k).is_empty()));
    }
    #[test]
    fn guardar_conserva_lo_que_no_conoce() {
        let t: Tarea = serde_json::from_str(r#"{"id":"a","texto":"x","hecha":false,"fecha":null,"area":"Personal","nuevo":{"b":1}}"#).unwrap();
        assert_eq!(serde_json::to_value(&t).unwrap()["nuevo"]["b"], 1);
        let mut d = Datos { tareas: vec![t], metas: vec![Meta { id: "m".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(d.aplicar(&Cambio::Marcar("a".into())).0, "/api/guardar/tareas");
        assert!(d.tareas[0].hecha && !d.tareas[0].resto.is_empty());
        assert_eq!(d.aplicar(&Cambio::Avance("m".into(), 130.)).0, "/api/guardar/metas");
        assert_eq!(d.metas[0].avance, 100.);
    }
    #[test]
    fn respuestas_http() {
        assert_eq!(abrir(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi").unwrap(), b"hi");
        assert_eq!(abrir(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nho\r\n2\r\nla\r\n0\r\n\r\n").unwrap(), b"hola");
        assert!(abrir(b"HTTP/1.1 403 Forbidden\r\n\r\n{}").is_err() && abrir(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nhi").is_err() && abrir(b"nada").is_err());
    }
}
