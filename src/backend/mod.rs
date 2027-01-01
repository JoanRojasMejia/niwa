//! The core: gathers everything the app shows and saves the changes. It knows nothing about windows.
pub mod config;
pub mod disk;
mod finances;
mod photos;
mod hevy;
mod clock;
mod ics;
mod jira;
mod prices;
mod net;
mod watch;
mod health;
mod sync;
pub mod value;

use crate::dates;
use config::Config;
use disk::Disk;
use serde_json::{Map, Value, json};
use std::{collections::{BTreeMap, HashMap, HashSet}, fs, path::{Path, PathBuf}, sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError, mpsc}, time::{Duration, Instant}};
use value::*;

/// A source that refreshes itself: if it fails or its secret is missing, the last read stays and we say how old it is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Source { Jira, Google, Hevy, Watch }
impl Source {
    const ALL: [Self; 4] = [Self::Jira, Self::Google, Self::Hevy, Self::Watch];
    fn id(self) -> &'static str { match self { Self::Jira => "jira", Self::Google => "google", Self::Hevy => "hevy", Self::Watch => "reloj" } }
    fn name(self) -> &'static str { match self { Self::Jira => "Jira", Self::Google => "Google Calendar", Self::Hevy => "Hevy", Self::Watch => "Apple Watch" } }
    fn interval_ms(self) -> i64 { if self == Self::Hevy { 300_000 } else { 120_000 } }
}
#[derive(Clone, Default)]
struct Live { t: i64, busy: bool, status: &'static str, error: Option<String> }

pub struct Backend { pub config: Config, disk: Disk, /// Saving and syncing are queued, so one change does not overwrite another.
    queue: Mutex<()>, cloud: Mutex<()>, live: Mutex<BTreeMap<Source, Live>>, arrived: Condvar, seen: Mutex<HashMap<PathBuf, i64>> }
fn take<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(PoisonError::into_inner) }

const AREAS: [&str; 6] = ["Personal", "Trabajo", "Universidad", "Salud", "Dinero", "Moto"];
fn date(v: &Value) -> Value { v.as_str().filter(|s| s.len() == 10).and_then(dates::parse).map_or(Value::Null, |_| v.clone()) }
/// Each list is cleaned before it is written: only known fields stay, with their maximum length.
fn clean(what: &str, v: &Value) -> Result<Value, String> {
    let rows = |v: &Value| v.as_array().map(|a| a.iter().take(1000).cloned().collect::<Vec<_>>()).ok_or("llegó una lista dañada".to_string());
    let area = |t: &Value| *AREAS.iter().find(|a| t["area"] == **a).unwrap_or(&"Personal");
    let integer = |v: &Value, max: f64| num(rounded(v.as_f64().unwrap_or(0.), 0).clamp(0., max));
    Ok(match what {
        "tareas" => rows(v)?.iter().map(|t| json!({ "id": text(&t["id"], 40), "texto": text(&t["texto"], 300), "hecha": truthy(&t["hecha"]), "fecha": date(&t["fecha"]), "area": area(t) })).collect(),
        "metas" => rows(v)?.iter().map(|t| json!({ "id": text(&t["id"], 40), "texto": text(&t["texto"], 200), "area": area(t), "avance": integer(&t["avance"], 100.), "fecha": date(&t["fecha"]) })).collect(),
        "habitos" => {
            let per = |v: &Value, f: &dyn Fn(&Value) -> Result<Value, String>| v.as_object().into_iter().flatten().filter(|(k, _)| dates::parse(k).is_some()).map(|(k, v)| Ok((k.clone(), f(v)?))).collect::<Result<Map<_, _>, String>>();
            json!({ "lista": rows(&v["lista"])?.iter().map(|h| json!({ "id": text(&h["id"], 40), "nombre": text(&h["nombre"], 60) })).collect::<Vec<_>>(), "marcas": per(&v["marcas"], &|a| Ok(rows(a)?.iter().map(|x| Value::from(text(x, 40))).collect()))?,
                "dias": per(&v["dias"], &|d| Ok(json!({ "animo": choice(d["animo"].as_f64().filter(|a| (1. ..=5.).contains(a)).map(|a| rounded(a, 0))), "sueno": choice(d["sueno"].as_f64().filter(|s| (0. ..=24.).contains(s))) })))? })
        }
        _ => return Err("no conozco esa lista".into()),
    })
}
/// What an investment is worth now, in its currency and in pesos.
fn position(i: &Value, assets: &Value, trm: Option<f64>, now: i64) -> Value {
    let n = |k: &str| i[k].as_f64().filter(|x| *x != 0.);
    let (ticker, rate) = (i["ticker"].as_str(), n("tasa"));
    let a = ticker.map(|t| &assets[t]).filter(|a| a.is_object());
    let (fx, converted) = (if i["moneda"] == "USD" { trm } else { Some(1.) }, if i["precioEn"] == "USD" { trm } else { Some(1.) });
    let (current, before) = (a.and_then(|a| a["precio"].as_f64()), a.and_then(|a| a["antes"].as_f64()).filter(|x| *x != 0.));
    let price = if ticker.is_none() { Some(1.) } else { current.zip(converted).map(|(p, c)| p * c) };
    // dollars with a rate grow every day since the balance was last read
    let days = i["leido"].as_str().and_then(clock::parse).map_or(0., |l| (now - l).max(0) as f64 / 864e5);
    let native = i["cantidad"].as_f64().zip(price).map(|(c, p)| match rate { Some(t) => rounded(c * (1. + t).powf(days / 365.), 2), None => c * p });
    let day = match (rate, native, fx) {
        (Some(t), Some(v), Some(f)) => Some(v * (1. - (1. + t).powf(-1. / 365.)) * f),
        (_, Some(_), Some(f)) => before.zip(current).zip(converted).map(|((z, p), c)| i["cantidad"].as_f64().unwrap_or(0.) * (p - z) * c * f),
        _ => None,
    };
    let (cost, mut o) = (n("costo").filter(|_| native.is_some()), i.clone());
    for (k, v) in [("precio", price.filter(|_| ticker.is_some())), ("nativo", native), ("cop", native.zip(fx).map(|(v, f)| v * f)), ("dia", day), ("diaPct", before.zip(current).map(|(z, p)| (p / z - 1.) * 100.)), ("gana", native.zip(cost).map(|(v, c)| v - c)), ("costoCop", cost.zip(fx).map(|(c, f)| c * f))] { o[k] = choice(v); }
    if let Some(a) = a { o["fechaPrecio"] = a["fecha"].clone(); }
    o
}
/// Adjusts prices for investments that borrow another's history (`historia`) and for funds whose close is not published yet (`visto`).
/// Returns the funds that can now be refined: id, units and the balance they were computed from.
fn adjust(inv: &mut Value, assets: &mut Value) -> Vec<(String, f64, Value)> {
    let points = |a: &Value| list(&a["serie"]).iter().filter_map(|x| Some((x[0].as_str()?.to_string(), x[1].as_f64()?))).collect::<Vec<_>>();
    let mut refined = vec![];
    for i in inv.as_array_mut().into_iter().flatten() {
        let Some(t) = i["ticker"].as_str().map(String::from).filter(|t| assets[t].is_object()) else { continue };
        if let Some(h) = i["historia"].as_str() {
            let (end, price) = (field(&assets[&t], "fecha").to_string(), assets[&t]["precio"].as_f64().unwrap_or(0.));
            let h: Vec<_> = points(&assets[h]).into_iter().filter(|x| x.0 <= end).collect();
            let u = h.last().map_or(1., |x| x.1);
            assets[&t]["serie"] = h.iter().map(|(d, v)| json!([d, v * price / u])).collect();
        }
        let (Some(balance), Some(c)) = (i["visto"]["saldo"].as_f64(), i["cantidad"].as_f64().filter(|c| *c != 0.)) else { continue };
        let (cutoff, s) = (field(&i["visto"], "corte").to_string(), points(&assets[&t]));
        if s.is_empty() { continue; }
        if let Some(v) = s.iter().find(|x| x.0 == cutoff) {
            refined.push((field(i, "id").into(), balance / v.1, i["visto"].clone()));
            i["cantidad"] = (balance / v.1).into();
            if let Some(o) = i.as_object_mut() { o.shift_remove("visto"); }
        } else if field(&assets[&t], "fecha") < cutoff.as_str() {
            let (a, p) = (&mut assets[&t], balance / c);
            a["antes"] = a["precio"].clone(); a["precio"] = p.into(); a["fecha"] = cutoff.clone().into();
            if let Some(s) = a["serie"].as_array_mut() { s.push(json!([cutoff, p])); }
        }
    }
    refined
}
/// The daily value of what goes up and down: known amount times close, since the most recent purchase.
fn series(inv: &Value, assets: &Value, trm: Option<f64>) -> Vec<Value> {
    let tracked: Vec<(&Value, BTreeMap<&str, f64>, f64)> = list(inv).iter().filter(|i| truthy(&i["desde"]) && truthy(&i["cantidad"])).filter_map(|i| {
        let a = &assets[i["ticker"].as_str()?];
        let per = if i["moneda"] == "USD" || i["precioEn"] == "USD" { trm.unwrap_or(0.) } else { 1. } * i["cantidad"].as_f64()?;
        a.is_object().then(|| (i, list(&a["serie"]).iter().filter_map(|x| Some((x[0].as_str()?, x[1].as_f64()?))).collect(), per))
    }).collect();
    let Some(since) = tracked.iter().map(|x| field(x.0, "desde")).max() else { return vec![] };
    let days: std::collections::BTreeSet<&str> = tracked.iter().flat_map(|x| x.1.keys().copied()).collect();
    // days without a close use the last one
    days.into_iter().filter(|d| *d >= since).filter_map(|d| {
        let v: Option<f64> = tracked.iter().map(|x| x.1.range(..=d).next_back().map(|y| y.1 * x.2).filter(|v| *v != 0.)).sum();
        Some(json!([d, num(rounded(v?, 0))]))
    }).collect()
}

impl Backend {
    pub fn new(config: Config) -> Arc<Self> { Arc::new(Self { disk: Disk { folder: config.data.clone() }, config, queue: Mutex::default(), cloud: Mutex::default(), live: Mutex::default(), arrived: Condvar::new(), seen: Mutex::default() }) }

    fn read_source(&self, f: Source) -> Result<Option<Value>, String> {
        let (c, d) = (&self.config, &self.disk);
        let secret = |n: &Option<String>| n.as_deref().and_then(net::secret);
        let today = clock::today();
        let (a, m, _) = dates::parts(today);
        Ok(match f {
            Source::Jira => match &c.jira { Some((site, k)) => net::secret(k).map(|k| jira::read(site, &k)).transpose()?, None => None },
            Source::Google => secret(&c.calendar).map(|k| ics::read(&k, dates::from_parts(a, m, 1), dates::from_parts(a + 1, 12, 31))).transpose()?,
            Source::Hevy => match secret(&c.hevy) { Some(k) => Some(hevy::read(&k, d.read("hevy.json")?)?), None => None },
            Source::Watch => watch::read(&c.watch, d.read("reloj.json")?, &mut take(&self.seen))?,
        })
    }
    /// Requests on another thread whatever is a few minutes old and waits a while; if it takes longer, it arrives with the next refresh.
    fn refresh(self: &Arc<Self>, wait: Duration) {
        let until = Instant::now() + wait;
        let mut v = take(&self.live);
        for f in Source::ALL {
            let x = v.entry(f).or_default();
            if x.busy || clock::now() - x.t < f.interval_ms() { continue; }
            x.busy = true;
            let this = self.clone();
            std::thread::spawn(move || {
                let r = this.read_source(f).and_then(|n| {
                    let Some(Value::Object(n)) = n else { return Ok(false) };
                    let mut o = Map::from_iter([("leido".to_string(), Value::from(clock::now()))]);
                    o.extend(n);
                    this.disk.save(&format!("{}.json", f.id()), &Value::Object(o)).map(|()| true)
                });
                let (status, error) = match r { Ok(true) => ("ok", None), Ok(false) => ("falta", None), Err(e) => ("error", Some(e)) };
                take(&this.live).insert(f, Live { t: clock::now(), busy: false, status, error });
                this.arrived.notify_all();
            });
        }
        while v.values().any(|x| x.busy) {
            let Some(left) = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) else { break };
            v = self.arrived.wait_timeout(v, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }
    /// What is already on disk, without waiting for the network: lets the app open instantly.
    pub fn cached(self: &Arc<Self>) -> Result<Value, String> { self.build(true) }
    pub fn load_all(self: &Arc<Self>) -> Result<Value, String> {
        let (warn, arrives) = mpsc::channel();
        let this = self.clone();
        std::thread::spawn(move || { this.sync_now(); let _ = warn.send(()); });
        let _ = arrives.recv_timeout(Duration::from_millis(1500));
        self.refresh(Duration::from_secs(4));
        self.build(false)
    }
    fn build(&self, cached_only: bool) -> Result<Value, String> {
        let (d, today) = (&self.disk, clock::today());
        let today_iso = dates::iso(today);
        let mut inv = d.read_or("inversiones.json", json!([]))?;
        let symbols: HashSet<String> = list(&inv).iter().flat_map(|i| [&i["ticker"], &i["historia"]]).filter_map(|t| t.as_str().filter(|t| !t.is_empty()).map(String::from)).collect();
        let symbols: Vec<String> = symbols.into_iter().collect();
        let (money, pr) = std::thread::scope(|s| { let p = s.spawn(|| self.finances()); let q = prices::prices(d, &symbols, cached_only); (p.join().unwrap_or_default(), q) });
        let mut pr = pr?;
        let trm = pr["trm"].as_f64().filter(|t| *t > 0.);
        let refined = adjust(&mut inv, &mut pr["activos"]);
        if !cached_only && !refined.is_empty() {
            // read again before writing, in case something was edited while the prices were arriving
            let _f = take(&self.queue);
            let mut latest = d.read_or("inversiones.json", json!([]))?;
            for x in latest.as_array_mut().into_iter().flatten() {
                if let Some(f) = refined.iter().find(|f| x["id"] == *f.0 && equals(&x["visto"], &f.2)) { x["cantidad"] = f.1.into(); if let Some(o) = x.as_object_mut() { o.shift_remove("visto"); } }
            }
            d.save("inversiones.json", &latest)?;
        }
        let positions: Vec<Value> = list(&inv).iter().map(|i| position(i, &pr["activos"], trm, clock::now())).collect();
        let total: f64 = positions.iter().filter_map(|p| p["cop"].as_f64()).sum();
        let mut hist = d.read_or("historial.json", json!({}))?;
        if !cached_only && trm.is_some() && hist[&today_iso].as_f64() != Some(rounded(total, 0)) { hist[&today_iso] = num(rounded(total, 0)); d.save("historial.json", &hist)?; }

        let (university, jira, google, hevy, watch) = (d.read_or("universidad.json", Value::Null)?, d.read_or("jira.json", json!({ "abiertas": [], "hechas": [] }))?, d.read_or("google.json", json!({ "eventos": [] }))?, d.read("hevy.json")?, d.read("reloj.json")?);
        // classes already come from universidad.json: do not repeat them
        let classes: HashSet<&str> = list(&university["clases"]).iter().map(|c| field(c, "nombre")).collect();
        let mut calendar = list(&d.read_or("agenda.json", json!([]))?).to_vec();
        calendar.extend(list(&google["eventos"]).iter().filter(|e| !classes.contains(field(e, "titulo"))).map(|e| { let mut e = e.clone(); e["tipo"] = "google".into(); e }));
        let live = take(&self.live).clone();
        let read_at = |f| match f { Source::Jira => &jira["leido"], Source::Google => &google["leido"], Source::Hevy => hevy.as_ref().map_or(&Value::Null, |h| &h["leido"]), Source::Watch => watch.as_ref().map_or(&Value::Null, |h| &h["leido"]) };
        let sources = object(Source::ALL.map(|f| { let v = live.get(&f); (f.id().into(), json!({ "nombre": f.name(), "estado": v.map(|v| v.status).filter(|e| !e.is_empty()).unwrap_or("leyendo"), "error": v.and_then(|v| v.error.clone()), "leido": read_at(f) })) }));
        let mut o = json!({ "hoy": today_iso, "nombre": self.config.name, "agenda": calendar, "fuentes": sources, "salud": health::summary(hevy.as_ref(), watch.as_ref(), today), "posiciones": positions, "total": num(total), "serie": series(&inv, &pr["activos"], trm), "historial": hist, "trm": choice(trm), "preciosDe": pr["t"],
            "tareas": d.read_or("tareas.json", json!([]))?, "calendario": d.read_or("calendario.json", json!({ "eventos": [] }))?, "habitos": d.read_or("habitos.json", json!({ "lista": [], "marcas": {}, "dias": {} }))?, "metas": d.read_or("metas.json", json!([]))?, "vision": d.read_or("vision.json", json!([]))?, "paquetes": d.read_or("paquetes.json", json!([]))? });
        o["uni"] = university; o["jira"] = jira;
        if let (Value::Object(o), Value::Object(p)) = (&mut o, money) { o.extend(p); }
        Ok(o)
    }
    fn finances(&self) -> Value { finances::read(self.config.finances.as_deref(), self.config.purchases.as_deref()) }

    /// Runs something without overlapping a sync or another change.
    pub fn queued<T>(&self, f: impl FnOnce() -> T) -> T { let _f = take(&self.queue); f() }
    /// Saves a change. Always called inside `queued`.
    pub fn change(&self, path: &str, b: &Value) -> Result<(), String> {
        let d = &self.disk;
        if let Some(n) = path.strip_prefix("/api/guardar/") { return d.save(&format!("{n}.json"), &clean(n, b)?); }
        match path {
            "/api/semestre" => {
                let mut u = d.read("universidad.json")?.ok_or("todavía no hay datos de la universidad")?;
                let (i, f) = (date(&b["inicio"]), date(&b["fin"]));
                if i.is_null() || f.is_null() || f.as_str() <= i.as_str() { return Err("la fecha final tiene que ser después de la inicial".into()); }
                u["inicio"] = i; u["fin"] = f;
                d.save("universidad.json", &u)
            }
            "/api/inversion" => {
                let mut inv = d.read_or("inversiones.json", json!([]))?;
                let x = inv.as_array_mut().into_iter().flatten().find(|i| i["id"] == b["id"]).ok_or("no encontré esa inversión")?;
                let c = b["cantidad"].as_f64().filter(|c| *c >= 0.).ok_or("la cantidad tiene que ser un número")?;
                // for a fund you type the balance and we store the units; the close you see is yesterday's
                if x["tipo"] == "fondo" {
                    let p = d.read("precios.json")?.and_then(|p| p["activos"][x["ticker"].as_str()?]["precio"].as_f64()).filter(|p| *p > 0.).ok_or("todavía no llega el valor de ese fondo")?;
                    x["cantidad"] = num(c / p);
                    x["visto"] = json!({ "saldo": num(c), "corte": dates::iso((clock::now() - 29 * 3_600_000).div_euclid(86_400_000)) });
                } else { x["cantidad"] = num(c); }
                if x["tipo"] == "efectivo" { x["leido"] = clock::utc(clock::now()).into(); if let Some(t) = b["tasa"].as_f64().filter(|t| (0. ..=50.).contains(t)) { x["tasa"] = num(t / 100.); } }
                x["estado"] = "ok".into(); x["fuente"] = format!("Actualizado por ti, {}", clock::day(clock::now())).into();
                if let Some(c) = b["costo"].as_f64().filter(|c| *c > 0.) { x["costo"] = num(c); }
                d.save("inversiones.json", &inv)
            }
            _ => Err("no conozco ese cambio".into()),
        }
    }
    fn photo_at(&self, id: &str) -> Option<PathBuf> { is_photo(id).then(|| self.config.data.join(format!("vision/{id}.jpg"))) }
    pub fn photo(&self, id: &str) -> Option<Vec<u8>> { fs::read(self.photo_at(id)?).ok() }
    /// A quote or a photo (JPEG) for the vision board. Called inside `queued`.
    pub fn add_vision(&self, quote: &str, photo: Option<&[u8]>) -> Result<(), String> {
        static COUNTER: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
        let mut v = self.disk.read_or("vision.json", json!([]))?;
        let (id, quote) = (format!("v{}{:03}", clock::now(), COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 1000), text(&quote.into(), 140));
        match (photo, self.photo_at(&id)) { (Some(f), Some(a)) if f.starts_with(&[0xff, 0xd8, 0xff]) => disk::write(&a, f)?, (Some(_), _) => return Err("esa foto no se puede usar".into()), _ if quote.is_empty() => return Err("la frase está vacía".into()), _ => {} }
        v.as_array_mut().ok_or("vision.json está dañado")?.push(json!({ "id": id, "texto": quote, "foto": photo.is_some() }));
        self.disk.save("vision.json", &v)
    }
    /// Not deleted: the photo stays in `vision/quitadas`.
    pub fn remove_vision(&self, id: &str) -> Result<(), String> {
        let mut v = self.disk.read_or("vision.json", json!([]))?;
        let a = v.as_array_mut().ok_or("vision.json está dañado")?;
        let i = a.iter().position(|x| x["id"] == id).ok_or("esa ya no estaba")?;
        if let Some(f) = self.photo_at(id).filter(|f| truthy(&a[i]["foto"]) && f.exists()) {
            let q = self.config.data.join("vision/quitadas");
            fs::create_dir_all(&q).and_then(|()| fs::rename(&f, q.join(format!("{id}.jpg")))).map_err(|e| disk::problem(&f, &e))?;
        }
        a.remove(i);
        self.disk.save("vision.json", &v)
    }

    /// Brings iCloud up to date: publishes what is here and receives what the iPhone has. If the folder does not exist, it does nothing.
    pub fn sync_now(&self) {
        let _n = match self.cloud.try_lock() { Ok(g) => g, Err(TryLockError::Poisoned(g)) => g.into_inner(), Err(TryLockError::WouldBlock) => return };
        if let Some(n) = self.config.cloud.as_deref().filter(|n| n.is_dir()) { if let Err(e) = self.sync_with(n) { eprintln!("iCloud: {e}"); } }
    }
    fn sync_with(&self, n: &Path) -> Result<(), String> {
        let set = |a: &str, v: &Value| { let (f, t) = (n.join(a), compact(v)); if fs::read(&f).is_ok_and(|x| x == t.as_bytes()) { Ok(()) } else { disk::write(&f, t.as_bytes()) } };
        // read before joining the queue: if iCloud is slow to download it, it does not hold up what is being saved
        let other = disk::read(&n.join("iphone.json"))?.unwrap_or_else(|| json!({}));
        let reg = self.queued(|| sync::merge_remote(&self.disk, other, clock::now()))?;
        set("mac.json", &Value::Object(reg))?;
        let p = self.finances();
        if (self.config.finances.is_some() || self.config.purchases.is_some()) && list(&p["errores"]).is_empty() { set("finanzas.json", &p)?; }
        // each side copies the photos it is missing; removed ones do not come back
        for x in list(&self.disk.read_or("vision.json", json!([]))?).iter().filter(|x| truthy(&x["foto"])) {
            let Some(here) = self.photo_at(field(x, "id")) else { continue };
            let there = n.join(format!("vision/{}.jpg", field(x, "id")));
            let (from, to) = match (here.exists(), there.exists()) { (true, false) => (&here, &there), (false, true) => (&there, &here), _ => continue };
            if let Ok(b) = fs::read(from) { let _ = disk::write(to, &b); }
        }
        Ok(())
    }
}
fn is_photo(id: &str) -> bool { id.len() > 1 && id.starts_with('v') && id[1..].bytes().all(|b| b.is_ascii_digit()) }
pub use photos::prepare;
