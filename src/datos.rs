//! Lo que muestra el tablero. Llega de un servicio que corre solo en este Mac o, si no está, de un ejemplo inventado.
use crate::fechas::{self, Dia};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{collections::BTreeMap, io::{Read, Write}, net::{SocketAddr, TcpStream}, time::Duration};

macro_rules! forma { ($($(#[$m:meta])* $n:ident { $($(#[$c:meta])* $f:ident: $t:ty),* $(,)? })*) => { $(#[derive(Clone, Debug, Default, Deserialize)] #[serde(default)] $(#[$m])* pub struct $n { $($(#[$c])* pub $f: $t),* })* } }

forma! {
    Datos { hoy: String, nombre: String, meses: Vec<Mes>, compras: Vec<Compra>, cuotas: Vec<Cuota>, fondos: Vec<Fondo>, #[serde(rename = "meDeben")] me_deben: Vec<Deuda>,
        agenda: Vec<Evento>, tareas: Vec<Tarea>, jira: Jira, uni: Option<Uni>, calendario: Calendario, metas: Vec<Meta>, vision: Vec<Foto>, paquetes: Vec<Paquete>, salud: Salud,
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
    Uni { carrera: String, periodo: String, requeridos: i64, notas: Vec<Nota>, historial: Vec<Historia>, siguiente: String, clases: Vec<Clase>, inicio: Option<String>, fin: Option<String> }
    Nota { codigo: String, materia: String, creditos: i64, m1: Option<f64>, m2: Option<f64>, m3: Option<f64> }
    Historia { codigo: String, creditos: i64, periodo: String, nota: f64 }
    Clase { nombre: String, corto: Option<String>, creditos: i64, aula: Option<String>, franjas: Vec<(usize, i64, i64)> }
    Foto { id: String, texto: Option<String>, foto: bool }
    Paquete { texto: String, tienda: String, pedido: String, estado: usize, llega: Option<String>, mov: Option<String> }
    Salud { hevy: bool, reloj: bool, anio: usize, mes: usize, semana: usize, racha: usize, entrenados: Vec<String>, semanas: Vec<Semana>, lista: Vec<Entreno>, ejercicios: Vec<Ejercicio>, ultimo: Option<Ultimo>, musculos: Vec<(String, f64)>, dias: BTreeMap<String, BTreeMap<String, Option<f64>>> }
    Semana { lunes: String, dias: usize }
    Entreno { fecha: String, titulo: String, app: String, min: Option<f64>, series: Option<f64>, kg: Option<f64>, ejercicios: Option<f64>, km: Option<f64>, kcal: Option<f64> }
    Serie { kg: f64, reps: f64, fecha: String }
    Ejercicio { nombre: String, n: usize, mejor: Serie, ultimo: Serie, cambio: Option<f64> }
    Ultimo { fecha: String, titulo: String, ejercicios: Vec<Levantado> }
    Levantado { nombre: String, kg: Option<f64>, reps: Option<f64>, seg: Option<f64>, m: Option<f64>, antes: Option<Serie0>, record: bool, desde: Option<String> }
    Serie0 { kg: Option<f64>, reps: Option<f64> }
    Posicion { nombre: String, app: String, ticker: Option<String>, tipo: String, moneda: String, cantidad: Option<f64>, tasa: Option<f64>, costo: Option<f64>, precio: Option<f64>, nativo: Option<f64>, cop: Option<f64>, dia: Option<f64>, #[serde(rename = "diaPct")] dia_pct: Option<f64>, gana: Option<f64>, #[serde(rename = "costoCop")] costo_cop: Option<f64> }
}

// Estas dos también se guardan: lo que esta app no conoce se conserva tal cual.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tarea { pub id: String, pub texto: String, pub hecha: bool, pub fecha: Option<String>, pub area: String, #[serde(flatten)] pub resto: Map<String, Value> }
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Meta { pub id: String, pub texto: String, pub area: String, pub avance: f64, pub fecha: Option<String>, #[serde(flatten)] pub resto: Map<String, Value> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tono { Amarillo, Rosa, Azul, Verde, Lila, Oscuro, Tarjeta }

/// Algo que pasa un día: una cita, una clase, un pago, un festivo o una fecha límite.
#[derive(Clone, Debug)]
pub struct Cita { pub fecha: Dia, pub hasta: Option<Dia>, pub titulo: String, pub corto: Option<String>, pub hora: String, pub lugar: Option<String>, pub valor: Option<f64>, pub tono: Tono, pub festivo: bool, pub orden: i64 }

#[derive(Clone, Debug)]
pub enum Cambio { Marcar(String), Nueva { id: String, texto: String, area: String, fecha: Option<String> }, Avance(String, f64) }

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

    /// Aplica un cambio y dice qué lista hay que guardar.
    pub fn aplicar(&mut self, c: &Cambio) -> &'static str {
        match c {
            Cambio::Marcar(id) => { if let Some(t) = self.tareas.iter_mut().find(|t| t.id == *id) { t.hecha = !t.hecha; } "tareas" }
            Cambio::Nueva { id, texto, area, fecha } => { self.tareas.push(Tarea { id: id.clone(), texto: texto.clone(), area: area.clone(), fecha: fecha.clone(), ..Default::default() }); "tareas" }
            Cambio::Avance(id, n) => { if let Some(m) = self.metas.iter_mut().find(|m| m.id == *id) { m.avance = n.clamp(0., 100.); } "metas" }
        }
    }
}
pub fn promedio(v: impl Iterator<Item = (f64, i64)>) -> Option<f64> { let (s, c) = v.fold((0., 0.), |(s, c), (n, k)| (s + n * k as f64, c + k as f64)); (c > 0.).then(|| s / c) }

/// De dónde salen los datos.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Origen { Servicio(u16), Ejemplo }

impl Origen {
    pub fn leer(self) -> Result<Datos, String> {
        match self {
            Self::Ejemplo => serde_json::from_str(include_str!("../recursos/ejemplo.json")).map_err(|e| format!("ejemplo: {e}")),
            Self::Servicio(p) => serde_json::from_slice(&pedir(p, "GET", "/api/datos", None)?).map_err(|e| format!("No entendí los datos: {e}")),
        }
    }
    /// Si se está viendo el ejemplo y el servicio ya responde en ese puerto, pasa a sus datos.
    pub fn buscar(self, puerto: Option<u16>) -> Self {
        match (self, puerto) { (Self::Ejemplo, Some(p)) if TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], p)), Duration::from_millis(250)).is_ok() => Self::Servicio(p), _ => self }
    }
    /// Lee de nuevo antes de guardar, para no pisar lo que haya cambiado en otro aparato.
    pub fn guardar(self, c: &Cambio) -> Result<Datos, String> {
        let mut d = self.leer()?;
        let lista = d.aplicar(c);
        if let Self::Servicio(p) = self {
            let b = if lista == "tareas" { serde_json::to_vec(&d.tareas) } else { serde_json::to_vec(&d.metas) }.map_err(|e| e.to_string())?;
            pedir(p, "POST", &format!("/api/guardar/{lista}"), Some(&b))?;
        }
        Ok(d)
    }
    pub fn foto(self, id: &str) -> Option<Vec<u8>> {
        match self { Self::Servicio(p) if id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') => pedir(p, "GET", &format!("/vision/{id}.jpg"), None).ok(), _ => None }
    }
}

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

    #[test]
    fn el_ejemplo_cede_cuando_la_app_aparece() {
        let t = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = t.local_addr().unwrap().port();
        assert_eq!(Origen::Ejemplo.buscar(Some(p)), Origen::Servicio(p));
        assert_eq!(Origen::Ejemplo.buscar(None), Origen::Ejemplo);
        drop(t);
        assert_eq!(Origen::Ejemplo.buscar(Some(p)), Origen::Ejemplo);
    }

    /// Contra una copia del servicio: `NIWA_COPIA=4328 cargo test -- --ignored`. Nunca contra los datos de verdad.
    #[test]
    #[ignore = "necesita una copia de la app encendida"]
    fn guarda_en_la_app_y_se_lee_de_vuelta() {
        let p: u16 = std::env::var("NIWA_COPIA").expect("falta NIWA_COPIA").parse().unwrap();
        assert_ne!(p, 4327, "ese es el puerto de los datos de verdad");
        let o = Origen::Servicio(p);
        let a = o.leer().unwrap();
        let id = format!("prueba{}", a.tareas.len());
        o.guardar(&Cambio::Nueva { id: id.clone(), texto: "Prueba ñ".into(), area: "Personal".into(), fecha: Some(a.hoy.clone()) }).unwrap();
        o.guardar(&Cambio::Marcar(id.clone())).unwrap();
        let b = o.leer().unwrap();
        assert_eq!(b.tareas.len(), a.tareas.len() + 1);
        assert!(b.tareas.iter().any(|t| t.id == id && t.texto == "Prueba ñ" && t.hecha));
        let m = a.metas[0].clone();
        o.guardar(&Cambio::Avance(m.id.clone(), m.avance + 5.)).unwrap();
        assert_eq!(o.leer().unwrap().metas.iter().find(|x| x.id == m.id).unwrap().avance, (m.avance + 5.).min(100.));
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
        assert_eq!(d.aplicar(&Cambio::Marcar("a".into())), "tareas");
        assert!(d.tareas[0].hecha && !d.tareas[0].resto.is_empty());
        assert_eq!(d.aplicar(&Cambio::Avance("m".into(), 130.)), "metas");
        assert_eq!(d.metas[0].avance, 100.);
    }
    #[test]
    fn respuestas_http() {
        assert_eq!(abrir(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi").unwrap(), b"hi");
        assert_eq!(abrir(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nho\r\n2\r\nla\r\n0\r\n\r\n").unwrap(), b"hola");
        assert!(abrir(b"HTTP/1.1 403 Forbidden\r\n\r\n{}").is_err() && abrir(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nhi").is_err() && abrir(b"nada").is_err());
    }
}
