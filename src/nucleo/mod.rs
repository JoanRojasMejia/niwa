//! El núcleo: junta todo lo que muestra la app y guarda los cambios. No sabe nada de ventanas.
pub mod config;
pub mod disco;
mod finanzas;
mod fotos;
mod hevy;
mod hora;
mod ics;
mod jira;
mod precios;
mod red;
mod reloj;
mod salud;
mod sincro;
pub mod valor;

use crate::fechas;
use config::Config;
use disco::Disco;
use serde_json::{Map, Value, json};
use std::{collections::{BTreeMap, HashMap, HashSet}, fs, path::{Path, PathBuf}, sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError, mpsc}, time::{Duration, Instant}};
use valor::*;

/// Una fuente que se relee sola: si falla o falta su llave, queda la última lectura y se dice de cuándo es.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Fuente { Jira, Google, Hevy, Reloj }
impl Fuente {
    const TODAS: [Self; 4] = [Self::Jira, Self::Google, Self::Hevy, Self::Reloj];
    fn id(self) -> &'static str { match self { Self::Jira => "jira", Self::Google => "google", Self::Hevy => "hevy", Self::Reloj => "reloj" } }
    fn nombre(self) -> &'static str { match self { Self::Jira => "Jira", Self::Google => "Google Calendar", Self::Hevy => "Hevy", Self::Reloj => "Apple Watch" } }
    fn cada(self) -> i64 { if self == Self::Hevy { 300_000 } else { 120_000 } }
}
#[derive(Clone, Default)]
struct Viva { t: i64, va: bool, estado: &'static str, error: Option<String> }

pub struct Nucleo { pub config: Config, disco: Disco, /// Guardar y sincronizar van en fila, para que un cambio no pise al otro.
    fila: Mutex<()>, nube: Mutex<()>, vivas: Mutex<BTreeMap<Fuente, Viva>>, llego: Condvar, vistos: Mutex<HashMap<PathBuf, i64>> }
fn tomar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(PoisonError::into_inner) }

const AREAS: [&str; 6] = ["Personal", "Trabajo", "Universidad", "Salud", "Dinero", "Moto"];
fn fecha(v: &Value) -> Value { v.as_str().filter(|s| s.len() == 10).and_then(fechas::leer).map_or(Value::Null, |_| v.clone()) }
/// Cada lista se limpia antes de escribirla: solo quedan los campos que se conocen, con su largo máximo.
fn limpiar(que: &str, v: &Value) -> Result<Value, String> {
    let filas = |v: &Value| v.as_array().map(|a| a.iter().take(1000).cloned().collect::<Vec<_>>()).ok_or("llegó una lista dañada".to_string());
    let area = |t: &Value| *AREAS.iter().find(|a| t["area"] == **a).unwrap_or(&"Personal");
    let entero = |v: &Value, max: f64| num(redondo(v.as_f64().unwrap_or(0.), 0).clamp(0., max));
    Ok(match que {
        "tareas" => filas(v)?.iter().map(|t| json!({ "id": texto(&t["id"], 40), "texto": texto(&t["texto"], 300), "hecha": verdad(&t["hecha"]), "fecha": fecha(&t["fecha"]), "area": area(t) })).collect(),
        "metas" => filas(v)?.iter().map(|t| json!({ "id": texto(&t["id"], 40), "texto": texto(&t["texto"], 200), "area": area(t), "avance": entero(&t["avance"], 100.), "fecha": fecha(&t["fecha"]) })).collect(),
        "habitos" => {
            let por = |v: &Value, f: &dyn Fn(&Value) -> Result<Value, String>| v.as_object().into_iter().flatten().filter(|(k, _)| fechas::leer(k).is_some()).map(|(k, v)| Ok((k.clone(), f(v)?))).collect::<Result<Map<_, _>, String>>();
            json!({ "lista": filas(&v["lista"])?.iter().map(|h| json!({ "id": texto(&h["id"], 40), "nombre": texto(&h["nombre"], 60) })).collect::<Vec<_>>(), "marcas": por(&v["marcas"], &|a| Ok(filas(a)?.iter().map(|x| Value::from(texto(x, 40))).collect()))?,
                "dias": por(&v["dias"], &|d| Ok(json!({ "animo": opcion(d["animo"].as_f64().filter(|a| (1. ..=5.).contains(a)).map(|a| redondo(a, 0))), "sueno": opcion(d["sueno"].as_f64().filter(|s| (0. ..=24.).contains(s))) })))? })
        }
        _ => return Err("no conozco esa lista".into()),
    })
}
/// Cuánto vale ahora una inversión, en su moneda y en pesos.
fn posicion(i: &Value, activos: &Value, trm: Option<f64>, ahora: i64) -> Value {
    let n = |k: &str| i[k].as_f64().filter(|x| *x != 0.);
    let (ticker, tasa) = (i["ticker"].as_str(), n("tasa"));
    let a = ticker.map(|t| &activos[t]).filter(|a| a.is_object());
    let (fx, conv) = (if i["moneda"] == "USD" { trm } else { Some(1.) }, if i["precioEn"] == "USD" { trm } else { Some(1.) });
    let (ahora_, antes) = (a.and_then(|a| a["precio"].as_f64()), a.and_then(|a| a["antes"].as_f64()).filter(|x| *x != 0.));
    let precio = if ticker.is_none() { Some(1.) } else { ahora_.zip(conv).map(|(p, c)| p * c) };
    // los dólares con tasa crecen cada día desde la última vez que se leyó el saldo
    let dias = i["leido"].as_str().and_then(hora::leer).map_or(0., |l| (ahora - l).max(0) as f64 / 864e5);
    let nativo = i["cantidad"].as_f64().zip(precio).map(|(c, p)| match tasa { Some(t) => redondo(c * (1. + t).powf(dias / 365.), 2), None => c * p });
    let dia = match (tasa, nativo, fx) {
        (Some(t), Some(v), Some(f)) => Some(v * (1. - (1. + t).powf(-1. / 365.)) * f),
        (_, Some(_), Some(f)) => antes.zip(ahora_).zip(conv).map(|((z, p), c)| i["cantidad"].as_f64().unwrap_or(0.) * (p - z) * c * f),
        _ => None,
    };
    let (costo, mut o) = (n("costo").filter(|_| nativo.is_some()), i.clone());
    for (k, v) in [("precio", precio.filter(|_| ticker.is_some())), ("nativo", nativo), ("cop", nativo.zip(fx).map(|(v, f)| v * f)), ("dia", dia), ("diaPct", antes.zip(ahora_).map(|(z, p)| (p / z - 1.) * 100.)), ("gana", nativo.zip(costo).map(|(v, c)| v - c)), ("costoCop", costo.zip(fx).map(|(c, f)| c * f))] { o[k] = opcion(v); }
    if let Some(a) = a { o["fechaPrecio"] = a["fecha"].clone(); }
    o
}
/// Ajusta los precios de las inversiones que toman la forma de otra (`historia`) y de los fondos cuyo cierre aún no sale publicado (`visto`).
/// Devuelve los fondos que ya se pueden afinar: id, unidades y el saldo con que se calcularon.
fn ajustar(inv: &mut Value, activos: &mut Value) -> Vec<(String, f64, Value)> {
    let puntos = |a: &Value| lista(&a["serie"]).iter().filter_map(|x| Some((x[0].as_str()?.to_string(), x[1].as_f64()?))).collect::<Vec<_>>();
    let mut afinados = vec![];
    for i in inv.as_array_mut().into_iter().flatten() {
        let Some(t) = i["ticker"].as_str().map(String::from).filter(|t| activos[t].is_object()) else { continue };
        if let Some(h) = i["historia"].as_str() {
            let (fin, precio) = (de(&activos[&t], "fecha").to_string(), activos[&t]["precio"].as_f64().unwrap_or(0.));
            let h: Vec<_> = puntos(&activos[h]).into_iter().filter(|x| x.0 <= fin).collect();
            let u = h.last().map_or(1., |x| x.1);
            activos[&t]["serie"] = h.iter().map(|(d, v)| json!([d, v * precio / u])).collect();
        }
        let (Some(saldo), Some(c)) = (i["visto"]["saldo"].as_f64(), i["cantidad"].as_f64().filter(|c| *c != 0.)) else { continue };
        let (corte, s) = (de(&i["visto"], "corte").to_string(), puntos(&activos[&t]));
        if s.is_empty() { continue; }
        if let Some(v) = s.iter().find(|x| x.0 == corte) {
            afinados.push((de(i, "id").into(), saldo / v.1, i["visto"].clone()));
            i["cantidad"] = (saldo / v.1).into();
            if let Some(o) = i.as_object_mut() { o.shift_remove("visto"); }
        } else if de(&activos[&t], "fecha") < corte.as_str() {
            let (a, p) = (&mut activos[&t], saldo / c);
            a["antes"] = a["precio"].clone(); a["precio"] = p.into(); a["fecha"] = corte.clone().into();
            if let Some(s) = a["serie"].as_array_mut() { s.push(json!([corte, p])); }
        }
    }
    afinados
}
/// El valor de cada día de lo que sube y baja: cantidad conocida por el cierre, desde la compra más reciente.
fn serie(inv: &Value, activos: &Value, trm: Option<f64>) -> Vec<Value> {
    let acc: Vec<(&Value, BTreeMap<&str, f64>, f64)> = lista(inv).iter().filter(|i| verdad(&i["desde"]) && verdad(&i["cantidad"])).filter_map(|i| {
        let a = &activos[i["ticker"].as_str()?];
        let por = if i["moneda"] == "USD" || i["precioEn"] == "USD" { trm.unwrap_or(0.) } else { 1. } * i["cantidad"].as_f64()?;
        a.is_object().then(|| (i, lista(&a["serie"]).iter().filter_map(|x| Some((x[0].as_str()?, x[1].as_f64()?))).collect(), por))
    }).collect();
    let Some(desde) = acc.iter().map(|x| de(x.0, "desde")).max() else { return vec![] };
    let dias: std::collections::BTreeSet<&str> = acc.iter().flat_map(|x| x.1.keys().copied()).collect();
    // en los días sin cierre vale el último que hubo
    dias.into_iter().filter(|d| *d >= desde).filter_map(|d| {
        let v: Option<f64> = acc.iter().map(|x| x.1.range(..=d).next_back().map(|y| y.1 * x.2).filter(|v| *v != 0.)).sum();
        Some(json!([d, num(redondo(v?, 0))]))
    }).collect()
}

impl Nucleo {
    pub fn nuevo(config: Config) -> Arc<Self> { Arc::new(Self { disco: Disco { carpeta: config.datos.clone() }, config, fila: Mutex::default(), nube: Mutex::default(), vivas: Mutex::default(), llego: Condvar::new(), vistos: Mutex::default() }) }

    fn leer_fuente(&self, f: Fuente) -> Result<Option<Value>, String> {
        let (c, d) = (&self.config, &self.disco);
        let llave = |n: &Option<String>| n.as_deref().and_then(red::llave);
        let hoy = hora::hoy();
        let (a, m, _) = fechas::partes(hoy);
        Ok(match f {
            Fuente::Jira => match &c.jira { Some((sitio, k)) => red::llave(k).map(|k| jira::leer(sitio, &k)).transpose()?, None => None },
            Fuente::Google => llave(&c.calendario).map(|k| ics::leer(&k, fechas::de_partes(a, m, 1), fechas::de_partes(a + 1, 12, 31))).transpose()?,
            Fuente::Hevy => match llave(&c.hevy) { Some(k) => Some(hevy::leer(&k, d.leer("hevy.json")?)?), None => None },
            Fuente::Reloj => reloj::leer(&c.reloj, d.leer("reloj.json")?, &mut tomar(&self.vistos))?,
        })
    }
    /// Pide en otro hilo lo que ya tenga unos minutos y espera un rato; si tarda más, llega en el siguiente refresco.
    fn al_dia(self: &Arc<Self>, espera: Duration) {
        let hasta = Instant::now() + espera;
        let mut v = tomar(&self.vivas);
        for f in Fuente::TODAS {
            let x = v.entry(f).or_default();
            if x.va || hora::ahora() - x.t < f.cada() { continue; }
            x.va = true;
            let yo = self.clone();
            std::thread::spawn(move || {
                let r = yo.leer_fuente(f).and_then(|n| {
                    let Some(Value::Object(n)) = n else { return Ok(false) };
                    let mut o = Map::from_iter([("leido".to_string(), Value::from(hora::ahora()))]);
                    o.extend(n);
                    yo.disco.guardar(&format!("{}.json", f.id()), &Value::Object(o)).map(|()| true)
                });
                let (estado, error) = match r { Ok(true) => ("ok", None), Ok(false) => ("falta", None), Err(e) => ("error", Some(e)) };
                tomar(&yo.vivas).insert(f, Viva { t: hora::ahora(), va: false, estado, error });
                yo.llego.notify_all();
            });
        }
        while v.values().any(|x| x.va) {
            let Some(falta) = hasta.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) else { break };
            v = self.llego.wait_timeout(v, falta).unwrap_or_else(PoisonError::into_inner).0;
        }
    }
    /// Lo que ya está en el disco, sin esperar a internet: sirve para abrir al instante.
    pub fn rapido(self: &Arc<Self>) -> Result<Value, String> { self.armar(true) }
    pub fn todo(self: &Arc<Self>) -> Result<Value, String> {
        let (avisa, llega) = mpsc::channel();
        let yo = self.clone();
        std::thread::spawn(move || { yo.sincronizar(); let _ = avisa.send(()); });
        let _ = llega.recv_timeout(Duration::from_millis(1500));
        self.al_dia(Duration::from_secs(4));
        self.armar(false)
    }
    fn armar(&self, guardado: bool) -> Result<Value, String> {
        let (d, hoy) = (&self.disco, hora::hoy());
        let hoy_ = fechas::iso(hoy);
        let mut inv = d.leer_o("inversiones.json", json!([]))?;
        let simbolos: HashSet<String> = lista(&inv).iter().flat_map(|i| [&i["ticker"], &i["historia"]]).filter_map(|t| t.as_str().filter(|t| !t.is_empty()).map(String::from)).collect();
        let simbolos: Vec<String> = simbolos.into_iter().collect();
        let (plata, pr) = std::thread::scope(|s| { let p = s.spawn(|| self.finanzas()); let q = precios::precios(d, &simbolos, guardado); (p.join().unwrap_or_default(), q) });
        let mut pr = pr?;
        let trm = pr["trm"].as_f64().filter(|t| *t > 0.);
        let afinados = ajustar(&mut inv, &mut pr["activos"]);
        if !guardado && !afinados.is_empty() {
            // se relee antes de escribir, por si algo se editó mientras llegaban los precios
            let _f = tomar(&self.fila);
            let mut ya = d.leer_o("inversiones.json", json!([]))?;
            for x in ya.as_array_mut().into_iter().flatten() {
                if let Some(f) = afinados.iter().find(|f| x["id"] == *f.0 && igual(&x["visto"], &f.2)) { x["cantidad"] = f.1.into(); if let Some(o) = x.as_object_mut() { o.shift_remove("visto"); } }
            }
            d.guardar("inversiones.json", &ya)?;
        }
        let posiciones: Vec<Value> = lista(&inv).iter().map(|i| posicion(i, &pr["activos"], trm, hora::ahora())).collect();
        let total: f64 = posiciones.iter().filter_map(|p| p["cop"].as_f64()).sum();
        let mut hist = d.leer_o("historial.json", json!({}))?;
        if !guardado && trm.is_some() && hist[&hoy_].as_f64() != Some(redondo(total, 0)) { hist[&hoy_] = num(redondo(total, 0)); d.guardar("historial.json", &hist)?; }

        let (uni, jira, google, hevy, reloj) = (d.leer_o("universidad.json", Value::Null)?, d.leer_o("jira.json", json!({ "abiertas": [], "hechas": [] }))?, d.leer_o("google.json", json!({ "eventos": [] }))?, d.leer("hevy.json")?, d.leer("reloj.json")?);
        // las clases ya salen de universidad.json: no se repiten
        let clases: HashSet<&str> = lista(&uni["clases"]).iter().map(|c| de(c, "nombre")).collect();
        let mut agenda = lista(&d.leer_o("agenda.json", json!([]))?).to_vec();
        agenda.extend(lista(&google["eventos"]).iter().filter(|e| !clases.contains(de(e, "titulo"))).map(|e| { let mut e = e.clone(); e["tipo"] = "google".into(); e }));
        let vivas = tomar(&self.vivas).clone();
        let leido = |f| match f { Fuente::Jira => &jira["leido"], Fuente::Google => &google["leido"], Fuente::Hevy => hevy.as_ref().map_or(&Value::Null, |h| &h["leido"]), Fuente::Reloj => reloj.as_ref().map_or(&Value::Null, |h| &h["leido"]) };
        let fuentes = objeto(Fuente::TODAS.map(|f| { let v = vivas.get(&f); (f.id().into(), json!({ "nombre": f.nombre(), "estado": v.map(|v| v.estado).filter(|e| !e.is_empty()).unwrap_or("leyendo"), "error": v.and_then(|v| v.error.clone()), "leido": leido(f) })) }));
        let mut o = json!({ "hoy": hoy_, "nombre": self.config.nombre, "agenda": agenda, "fuentes": fuentes, "salud": salud::resumen(hevy.as_ref(), reloj.as_ref(), hoy), "posiciones": posiciones, "total": num(total), "serie": serie(&inv, &pr["activos"], trm), "historial": hist, "trm": opcion(trm), "preciosDe": pr["t"],
            "tareas": d.leer_o("tareas.json", json!([]))?, "calendario": d.leer_o("calendario.json", json!({ "eventos": [] }))?, "habitos": d.leer_o("habitos.json", json!({ "lista": [], "marcas": {}, "dias": {} }))?, "metas": d.leer_o("metas.json", json!([]))?, "vision": d.leer_o("vision.json", json!([]))?, "paquetes": d.leer_o("paquetes.json", json!([]))? });
        o["uni"] = uni; o["jira"] = jira;
        if let (Value::Object(o), Value::Object(p)) = (&mut o, plata) { o.extend(p); }
        Ok(o)
    }
    fn finanzas(&self) -> Value { finanzas::leer(self.config.finanzas.as_deref(), self.config.compras.as_deref()) }

    /// Hace algo sin que se cruce con una sincronización ni con otro cambio.
    pub fn en_fila<T>(&self, f: impl FnOnce() -> T) -> T { let _f = tomar(&self.fila); f() }
    /// Guarda un cambio. Va siempre dentro de `en_fila`.
    pub fn cambiar(&self, ruta: &str, b: &Value) -> Result<(), String> {
        let d = &self.disco;
        if let Some(n) = ruta.strip_prefix("/api/guardar/") { return d.guardar(&format!("{n}.json"), &limpiar(n, b)?); }
        match ruta {
            "/api/semestre" => {
                let mut u = d.leer("universidad.json")?.ok_or("todavía no hay datos de la universidad")?;
                let (i, f) = (fecha(&b["inicio"]), fecha(&b["fin"]));
                if i.is_null() || f.is_null() || f.as_str() <= i.as_str() { return Err("la fecha final tiene que ser después de la inicial".into()); }
                u["inicio"] = i; u["fin"] = f;
                d.guardar("universidad.json", &u)
            }
            "/api/inversion" => {
                let mut inv = d.leer_o("inversiones.json", json!([]))?;
                let x = inv.as_array_mut().into_iter().flatten().find(|i| i["id"] == b["id"]).ok_or("no encontré esa inversión")?;
                let c = b["cantidad"].as_f64().filter(|c| *c >= 0.).ok_or("la cantidad tiene que ser un número")?;
                // del fondo se escribe el saldo y se guardan las unidades; el cierre que se ve es el de ayer
                if x["tipo"] == "fondo" {
                    let p = d.leer("precios.json")?.and_then(|p| p["activos"][x["ticker"].as_str()?]["precio"].as_f64()).filter(|p| *p > 0.).ok_or("todavía no llega el valor de ese fondo")?;
                    x["cantidad"] = num(c / p);
                    x["visto"] = json!({ "saldo": num(c), "corte": fechas::iso((hora::ahora() - 29 * 3_600_000).div_euclid(86_400_000)) });
                } else { x["cantidad"] = num(c); }
                if x["tipo"] == "efectivo" { x["leido"] = hora::utc(hora::ahora()).into(); if let Some(t) = b["tasa"].as_f64().filter(|t| (0. ..=50.).contains(t)) { x["tasa"] = num(t / 100.); } }
                x["estado"] = "ok".into(); x["fuente"] = format!("Actualizado por ti, {}", hora::dia(hora::ahora())).into();
                if let Some(c) = b["costo"].as_f64().filter(|c| *c > 0.) { x["costo"] = num(c); }
                d.guardar("inversiones.json", &inv)
            }
            _ => Err("no conozco ese cambio".into()),
        }
    }
    fn foto_en(&self, id: &str) -> Option<PathBuf> { es_foto(id).then(|| self.config.datos.join(format!("vision/{id}.jpg"))) }
    pub fn foto(&self, id: &str) -> Option<Vec<u8>> { fs::read(self.foto_en(id)?).ok() }
    /// Una frase o una foto (JPEG) para el vision board. Va dentro de `en_fila`.
    pub fn agregar_vision(&self, frase: &str, foto: Option<&[u8]>) -> Result<(), String> {
        static TURNO: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
        let mut v = self.disco.leer_o("vision.json", json!([]))?;
        let (id, frase) = (format!("v{}{:03}", hora::ahora(), TURNO.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 1000), texto(&frase.into(), 140));
        match (foto, self.foto_en(&id)) { (Some(f), Some(a)) if f.starts_with(&[0xff, 0xd8, 0xff]) => disco::escribir(&a, f)?, (Some(_), _) => return Err("esa foto no se puede usar".into()), _ if frase.is_empty() => return Err("la frase está vacía".into()), _ => {} }
        v.as_array_mut().ok_or("vision.json está dañado")?.push(json!({ "id": id, "texto": frase, "foto": foto.is_some() }));
        self.disco.guardar("vision.json", &v)
    }
    /// No se borra: la foto queda en `vision/quitadas`.
    pub fn quitar_vision(&self, id: &str) -> Result<(), String> {
        let mut v = self.disco.leer_o("vision.json", json!([]))?;
        let a = v.as_array_mut().ok_or("vision.json está dañado")?;
        let i = a.iter().position(|x| x["id"] == id).ok_or("esa ya no estaba")?;
        if let Some(f) = self.foto_en(id).filter(|f| verdad(&a[i]["foto"]) && f.exists()) {
            let q = self.config.datos.join("vision/quitadas");
            fs::create_dir_all(&q).and_then(|()| fs::rename(&f, q.join(format!("{id}.jpg")))).map_err(|e| disco::problema(&f, &e))?;
        }
        a.remove(i);
        self.disco.guardar("vision.json", &v)
    }

    /// Deja iCloud al día: publica lo de aquí y recibe lo del iPhone. Si la carpeta no existe, no hace nada.
    pub fn sincronizar(&self) {
        let _n = match self.nube.try_lock() { Ok(g) => g, Err(TryLockError::Poisoned(g)) => g.into_inner(), Err(TryLockError::WouldBlock) => return };
        if let Some(n) = self.config.nube.as_deref().filter(|n| n.is_dir()) { if let Err(e) = self.con_nube(n) { eprintln!("iCloud: {e}"); } }
    }
    fn con_nube(&self, n: &Path) -> Result<(), String> {
        let poner = |a: &str, v: &Value| { let (f, t) = (n.join(a), compacto(v)); if fs::read(&f).is_ok_and(|x| x == t.as_bytes()) { Ok(()) } else { disco::escribir(&f, t.as_bytes()) } };
        // se lee antes de entrar a la fila: si iCloud tarda en bajarlo, no frena lo que se esté guardando
        let otro = disco::leer(&n.join("iphone.json"))?.unwrap_or_else(|| json!({}));
        let reg = self.en_fila(|| sincro::sincronizar(&self.disco, otro, hora::ahora()))?;
        poner("mac.json", &Value::Object(reg))?;
        let p = self.finanzas();
        if (self.config.finanzas.is_some() || self.config.compras.is_some()) && lista(&p["errores"]).is_empty() { poner("finanzas.json", &p)?; }
        // cada lado copia las fotos que le falten; las quitadas no vuelven
        for x in lista(&self.disco.leer_o("vision.json", json!([]))?).iter().filter(|x| verdad(&x["foto"])) {
            let Some(aqui) = self.foto_en(de(x, "id")) else { continue };
            let alla = n.join(format!("vision/{}.jpg", de(x, "id")));
            let (de, a) = match (aqui.exists(), alla.exists()) { (true, false) => (&aqui, &alla), (false, true) => (&alla, &aqui), _ => continue };
            if let Ok(b) = fs::read(de) { let _ = disco::escribir(a, &b); }
        }
        Ok(())
    }
}
fn es_foto(id: &str) -> bool { id.len() > 1 && id.starts_with('v') && id[1..].bytes().all(|b| b.is_ascii_digit()) }
pub use fotos::preparar;
