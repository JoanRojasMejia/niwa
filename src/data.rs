//! What the dashboard shows and the changes that can be made to it. The JSON keys are in Spanish because the iPhone app reads and writes the same files.
use crate::{dates::{self, Day}, backend::{Backend, config::Config, prepare}};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, io::{Read, Write}, net::{SocketAddr, TcpStream}, path::PathBuf, sync::Arc, time::Duration};

macro_rules! form { ($($(#[$m:meta])* $n:ident { $($(#[$c:meta])* $f:ident: $t:ty),* $(,)? })*) => { $(#[derive(Clone, Debug, Default, Deserialize)] #[serde(default)] $(#[$m])* pub struct $n { $($(#[$c])* pub $f: $t),* })* } }

form! {
    Data {
        #[serde(rename = "hoy")] today: String,
        #[serde(rename = "nombre")] name: String,
        #[serde(rename = "meses")] months: Vec<Month>,
        #[serde(rename = "compras")] purchases: Vec<Purchase>,
        #[serde(rename = "cuotas")] installments: Vec<Installment>,
        #[serde(rename = "fondos")] funds: Vec<Fund>,
        #[serde(rename = "meDeben")] owed_to_me: Vec<Debt>,
        #[serde(rename = "agenda")] calendar: Vec<CalendarEvent>,
        #[serde(rename = "tareas")] tasks: Vec<Task>,
        jira: Jira,
        #[serde(rename = "uni")] university: Option<University>,
        #[serde(rename = "calendario")] academic: Academic,
        #[serde(rename = "metas")] goals: Vec<Goal>,
        #[serde(rename = "habitos")] habits: Habits,
        #[serde(rename = "fuentes")] sources: BTreeMap<String, Source>,
        vision: Vec<Photo>,
        #[serde(rename = "paquetes")] packages: Vec<Package>,
        #[serde(rename = "salud")] health: Health,
        #[serde(rename = "posiciones")] positions: Vec<Position>,
        total: f64,
        #[serde(rename = "serie")] series: Vec<(String, f64)>,
        trm: Option<f64>,
        #[serde(rename = "errores")] errors: Vec<String>,
    }
    Month {
        key: String,
        #[serde(rename = "ingresos")] income: f64,
        #[serde(rename = "gastos")] expenses: f64,
        #[serde(rename = "secciones")] sections: Map<String, Value>,
    }
    /// f: date, m: month, c: store, k: category, v: amount, b: bank.
    Purchase { f: String, m: String, c: String, k: String, v: f64, b: String }
    Installment {
        n: i64,
        #[serde(rename = "fecha")] date: String,
        #[serde(rename = "valor")] value: f64,
        #[serde(rename = "pagada")] paid: bool,
    }
    Fund {
        #[serde(rename = "nombre")] name: String,
        #[serde(rename = "monto")] amount_due: f64,
        #[serde(rename = "fecha")] date: String,
        #[serde(rename = "saldo")] balance: f64,
    }
    Debt {
        #[serde(rename = "persona")] person: String,
        #[serde(rename = "pendiente")] pending: f64,
    }
    CalendarEvent {
        #[serde(rename = "fecha")] date: String,
        #[serde(rename = "hasta")] until: Option<String>,
        #[serde(rename = "titulo")] title: String,
        #[serde(rename = "tipo")] kind: String,
        #[serde(rename = "sinClase")] no_class: bool,
        #[serde(rename = "ini")] start: Option<i64>,
        #[serde(rename = "fin")] end: Option<i64>,
        #[serde(rename = "lugar")] place: Option<String>,
    }
    Academic {
        #[serde(rename = "eventos")] events: Vec<CalendarEvent>,
    }
    Jira {
        #[serde(rename = "sitio")] site: String,
        #[serde(rename = "abiertas")] open: Vec<Issue>,
        #[serde(rename = "hechas")] done: Vec<Issue>,
    }
    Issue {
        #[serde(rename = "clave")] key: String,
        #[serde(rename = "titulo")] title: String,
        #[serde(rename = "estado")] status: String,
        #[serde(rename = "mov")] moved_at: String,
    }
    University {
        #[serde(rename = "carrera")] degree: String,
        #[serde(rename = "periodo")] term: String,
        #[serde(rename = "requeridos")] required: i64,
        #[serde(rename = "notas")] grades: Vec<Grade>,
        #[serde(rename = "historial")] history: Vec<PastCourse>,
        #[serde(rename = "siguiente")] next_term: String,
        #[serde(rename = "clases")] classes: Vec<Class>,
        #[serde(rename = "inicio")] begin: Option<String>,
        #[serde(rename = "fin")] end: Option<String>,
        #[serde(rename = "enlaces")] links: BTreeMap<String, String>,
    }
    Grade {
        #[serde(rename = "codigo")] code: String,
        #[serde(rename = "materia")] course: String,
        #[serde(rename = "creditos")] credits: i64,
        m1: Option<f64>,
        m2: Option<f64>,
        m3: Option<f64>,
    }
    PastCourse {
        #[serde(rename = "codigo")] code: String,
        #[serde(rename = "creditos")] credits: i64,
        #[serde(rename = "periodo")] term: String,
        #[serde(rename = "nota")] grade: f64,
    }
    Class {
        #[serde(rename = "nombre")] name: String,
        #[serde(rename = "corto")] short_name: Option<String>,
        #[serde(rename = "creditos")] credits: i64,
        #[serde(rename = "aula")] room: Option<String>,
        #[serde(rename = "franjas")] slots: Vec<(usize, i64, i64)>,
    }
    Photo {
        id: String,
        #[serde(rename = "texto")] text: Option<String>,
        #[serde(rename = "foto")] photo: bool,
    }
    Package {
        #[serde(rename = "texto")] text: String,
        #[serde(rename = "tienda")] store: String,
        #[serde(rename = "pedido")] order_id: String,
        #[serde(rename = "estado")] status: usize,
        #[serde(rename = "llega")] arrives: Option<String>,
        #[serde(rename = "mov")] moved_at: Option<String>,
    }
    Health {
        hevy: bool,
        #[serde(rename = "reloj")] watch: bool,
        #[serde(rename = "anio")] year: usize,
        #[serde(rename = "mes")] month: usize,
        #[serde(rename = "semana")] week: usize,
        #[serde(rename = "racha")] streak: usize,
        #[serde(rename = "entrenados")] trained: Vec<String>,
        #[serde(rename = "semanas")] weeks: Vec<Week>,
        #[serde(rename = "lista")] list: Vec<Workout>,
        #[serde(rename = "ejercicios")] exercises: Vec<Exercise>,
        #[serde(rename = "ultimo")] last: Option<LastWorkout>,
        #[serde(rename = "musculos")] muscles: Vec<(String, f64)>,
        #[serde(rename = "peso")] weight: Vec<(String, f64)>,
        #[serde(rename = "dias")] days: BTreeMap<String, BTreeMap<String, Option<f64>>>,
    }
    /// Where something comes from and whether the last read went well.
    Source {
        #[serde(rename = "nombre")] name: String,
        #[serde(rename = "estado")] status: String,
        error: Option<String>,
        #[serde(rename = "leido")] read_at: Option<f64>,
    }
    Week {
        #[serde(rename = "lunes")] monday: String,
        #[serde(rename = "dias")] days: usize,
    }
    Workout {
        #[serde(rename = "fecha")] date: String,
        #[serde(rename = "titulo")] title: String,
        app: String,
        min: Option<f64>,
        #[serde(rename = "series")] sets: Option<f64>,
        kg: Option<f64>,
        #[serde(rename = "ejercicios")] exercises: Option<f64>,
        km: Option<f64>,
        kcal: Option<f64>,
    }
    LiftSet {
        kg: f64,
        reps: f64,
        #[serde(rename = "fecha")] date: String,
    }
    Exercise {
        #[serde(rename = "nombre")] name: String,
        n: usize,
        #[serde(rename = "mejor")] best: LiftSet,
        #[serde(rename = "ultimo")] last: LiftSet,
        #[serde(rename = "cambio")] change: Option<f64>,
    }
    LastWorkout {
        #[serde(rename = "fecha")] date: String,
        #[serde(rename = "titulo")] title: String,
        #[serde(rename = "ejercicios")] exercises: Vec<Lift>,
    }
    Lift {
        #[serde(rename = "nombre")] name: String,
        kg: Option<f64>,
        reps: Option<f64>,
        #[serde(rename = "seg")] secs: Option<f64>,
        m: Option<f64>,
        #[serde(rename = "antes")] before: Option<PastSet>,
        record: bool,
        #[serde(rename = "desde")] since: Option<String>,
    }
    PastSet { kg: Option<f64>, reps: Option<f64> }
    Position {
        id: String,
        #[serde(rename = "nombre")] name: String,
        app: String,
        ticker: Option<String>,
        #[serde(rename = "tipo")] kind: String,
        #[serde(rename = "moneda")] currency: String,
        #[serde(rename = "cantidad")] amount: Option<f64>,
        #[serde(rename = "tasa")] rate: Option<f64>,
        #[serde(rename = "costo")] cost: Option<f64>,
        #[serde(rename = "precio")] price: Option<f64>,
        #[serde(rename = "nativo")] native: Option<f64>,
        cop: Option<f64>,
        #[serde(rename = "dia")] day: Option<f64>,
        #[serde(rename = "diaPct")] day_pct: Option<f64>,
        #[serde(rename = "gana")] gain: Option<f64>,
        #[serde(rename = "costoCop")] cost_cop: Option<f64>,
    }
}

// These are also saved: whatever this app does not know is kept as is.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Task {
    pub id: String,
    #[serde(rename = "texto")] pub text: String,
    #[serde(rename = "hecha")] pub done: bool,
    #[serde(rename = "fecha")] pub date: Option<String>,
    pub area: String,
    #[serde(flatten)] pub rest: Map<String, Value>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Goal {
    pub id: String,
    #[serde(rename = "texto")] pub text: String,
    pub area: String,
    #[serde(rename = "avance")] pub progress: f64,
    #[serde(rename = "fecha")] pub date: Option<String>,
    #[serde(flatten)] pub rest: Map<String, Value>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Habit {
    pub id: String,
    #[serde(rename = "nombre")] pub name: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Mood {
    #[serde(rename = "animo")] pub mood: Option<f64>,
    #[serde(rename = "sueno")] pub sleep: Option<f64>,
}
/// `marks`: which habits were done each day. `days`: mood and hours of sleep.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Habits {
    #[serde(rename = "lista")] pub list: Vec<Habit>,
    #[serde(rename = "marcas")] pub marks: BTreeMap<String, Vec<String>>,
    #[serde(rename = "dias")] pub days: BTreeMap<String, Mood>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone { Yellow, Pink, Blue, Green, Lilac, Dark, Card }

/// Something that happens on a day: an appointment, a class, a payment, a holiday or a deadline.
#[derive(Clone, Debug)]
pub struct Event { pub date: Day, pub until: Option<Day>, pub title: String, pub short_name: Option<String>, pub time: String, pub place: Option<String>, pub value: Option<f64>, pub tone: Tone, pub holiday: bool, pub order: i64 }

#[derive(Clone, Debug)]
pub enum Change {
    Toggle(String), AddTask(Task), RemoveTask(String),
    Progress(String, f64), AddGoal(Goal), RemoveGoal(String),
    AddHabit(Habit), RemoveHabit(String), ToggleHabit { id: String, day: String }, Mood(f64), Sleep(f64),
    Term(String, String),
    /// The rate is a yearly percentage.
    Investment { id: String, amount: f64, cost: Option<f64>, rate: Option<f64> },
    Quote(String), Photo(PathBuf), RemoveVision(String),
}
/// What to save after a change: the path and its body.
type SaveRequest = (&'static str, Value);

pub fn tone_of(area: &str) -> Tone { match area { "Trabajo" => Tone::Blue, "Universidad" => Tone::Green, "Salud" => Tone::Pink, "Dinero" => Tone::Yellow, "Moto" => Tone::Dark, _ => Tone::Lilac } }

impl Package {
    /// The page of the order in its store. Bershka has no address per order, so it opens the list.
    pub fn url(&self) -> Option<String> {
        match self.store.as_str() {
            "AliExpress" if !self.order_id.is_empty() && self.order_id.bytes().all(|b| b.is_ascii_digit()) => Some(format!("https://www.aliexpress.com/p/order/detail.html?orderId={}", self.order_id)),
            "Bershka" => Some("https://www.bershka.com/co/user-orders.html".into()),
            _ => None,
        }
    }
}

impl Data {
    pub fn day(&self) -> Day { dates::parse(&self.today).unwrap_or(0) }
    /// From 0 to 1, how much of 2027 has gone by.
    pub fn year(&self) -> f32 { let (a, b) = (dates::from_parts(2027, 1, 1), dates::from_parts(2028, 1, 1)); ((self.day() - a) as f32 / (b - a) as f32).clamp(0., 1.) }
    pub fn in_transit(&self) -> Vec<&Package> {
        let mut v: Vec<_> = self.packages.iter().filter(|p| p.status < 3).collect();
        v.sort_by(|a, b| a.arrives.as_deref().unwrap_or("9").cmp(b.arrives.as_deref().unwrap_or("9")).then(b.status.cmp(&a.status)));
        v
    }
    /// Everything with a date, in order; classes are separate because they repeat.
    pub fn events(&self) -> Vec<Event> {
        let simple = |date: &str, title: String, value, tone| Some(Event { date: dates::parse(date)?, until: None, title, short_name: None, time: String::new(), place: None, value, tone, holiday: false, order: -1 });
        let event = |e: &CalendarEvent, tone| {
            let until = e.until.as_deref().and_then(dates::parse);
            let time = match (e.start, e.end) { (Some(a), Some(b)) if until.is_none() => format!("{} a {}", dates::time(a), dates::time(b)), _ => String::new() };
            Some(Event { date: dates::parse(&e.date)?, until, title: e.title.clone(), short_name: None, order: if time.is_empty() { -1 } else { e.start.unwrap_or(-1) }, time, place: e.place.clone(), value: None, tone, holiday: e.kind == "festivo" })
        };
        let mut v: Vec<Event> = self.academic.events.iter().filter_map(|e| event(e, match e.kind.as_str() { "festivo" => Tone::Dark, "uni" => Tone::Green, _ => Tone::Lilac }))
            .chain(self.calendar.iter().filter_map(|e| event(e, match e.kind.as_str() { "moto" => Tone::Yellow, "google" => Tone::Lilac, "salud" => Tone::Pink, _ => Tone::Blue })))
            .chain(self.goals.iter().filter(|g| g.progress < 100.).filter_map(|g| simple(g.date.as_deref()?, g.text.clone(), None, tone_of(&g.area))))
            .chain(self.in_transit().into_iter().filter_map(|p| simple(p.arrives.as_deref()?, format!("Llega: {}", p.text), None, Tone::Yellow)))
            .chain(self.installments.iter().filter(|c| !c.paid).filter_map(|c| simple(&c.date, format!("Cuota {} del préstamo", c.n), Some(c.value), Tone::Pink)))
            .chain(self.funds.iter().filter_map(|f| simple(&f.date, f.name.clone(), Some(f.amount_due), Tone::Green)))
            .collect();
        v.sort_by_key(|c| (c.date, c.order));
        v
    }
    /// The classes on a day: none on holidays, during breaks or outside the term.
    pub fn classes(&self, k: Day) -> Vec<Event> {
        let Some(u) = &self.university else { return vec![] };
        let (Some(a), Some(b)) = (u.begin.as_deref().and_then(dates::parse), u.end.as_deref().and_then(dates::parse)) else { return vec![] };
        let day_off = |e: &CalendarEvent| (e.kind == "festivo" || e.no_class) && dates::parse(&e.date).is_some_and(|x| x <= k && k <= e.until.as_deref().and_then(dates::parse).unwrap_or(x));
        if k < a || k > b || self.academic.events.iter().any(day_off) { return vec![]; }
        let mut v: Vec<Event> = u.classes.iter().flat_map(|c| c.slots.iter().filter(|f| f.0 == dates::weekday(k)).map(|f| Event {
            date: k, until: None, title: c.name.clone(), short_name: c.short_name.clone(), time: format!("{} a {}", dates::time(f.1 * 60), dates::time(f.2 * 60)), place: c.room.clone(), value: None, tone: Tone::Green, holiday: false, order: f.1 * 60,
        })).collect();
        v.sort_by_key(|c| c.order);
        v
    }
    pub fn events_on(&self, k: Day) -> Vec<Event> {
        let mut v: Vec<Event> = self.events().into_iter().filter(|c| c.date <= k && k <= c.until.unwrap_or(c.date)).chain(self.classes(k)).collect();
        v.sort_by_key(|c| c.order);
        v
    }
    pub fn measure(&self, k: Day, key: &str) -> Option<f64> { self.health.days.get(&dates::iso(k))?.get(key).copied().flatten() }
    pub fn average(&self) -> Option<f64> { let h = &self.university.as_ref()?.history; average(h.iter().map(|x| (x.grade, x.credits))) }

    /// Whether a habit was met on its own, according to Hevy and the watch. The number in the name is the goal: `Caminar 8.000 pasos`.
    pub fn auto_done(&self, h: &Habit, day: &str) -> bool {
        let n = h.name.to_lowercase();
        let goal = n.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).find(|p| p.starts_with(|c: char| c.is_ascii_digit())).map(|p| {
            let thousands = p.split('.').skip(1).all(|x| x.len() == 3);
            if thousands { p.replace('.', "") } else { p.to_string() }.trim_end_matches(['.', ',']).replace(',', ".")
        }).and_then(|p| p.parse::<f64>().ok());
        let has = |v: &[&str]| v.iter().any(|x| n.contains(x));
        let reaches = |key: &str, missing: f64| self.health.days.get(day).and_then(|d| *d.get(key)?).is_some_and(|x| x >= goal.unwrap_or(missing));
        let workout = || self.health.trained.iter().any(|d| d == day);
        if has(&["entren", "gimnasio", "gym", "pesas"]) { workout() } else if has(&["mover", "ejercicio"]) { workout() || reaches("ejercicio", 30.) } else if has(&["dormir"]) { reaches("sueno", 7.) } else if has(&["pasos"]) { reaches("pasos", 8000.) } else { false }
    }
    /// Applies a change on screen and says what to save. Photos are prepared by whoever saves them.
    pub fn apply(&mut self, c: &Change) -> SaveRequest {
        let list = |n, v: &dyn Fn() -> serde_json::Result<Value>| (n, v().unwrap_or_default());
        let today = self.today.clone();
        let h = &mut self.habits;
        match c {
            Change::Toggle(id) => if let Some(t) = self.tasks.iter_mut().find(|t| t.id == *id) { t.done = !t.done; },
            Change::AddTask(t) => self.tasks.push(t.clone()),
            Change::RemoveTask(id) => self.tasks.retain(|t| t.id != *id),
            Change::Progress(id, n) => if let Some(m) = self.goals.iter_mut().find(|m| m.id == *id) { m.progress = n.clamp(0., 100.); },
            Change::AddGoal(m) => self.goals.push(m.clone()),
            Change::RemoveGoal(id) => self.goals.retain(|m| m.id != *id),
            Change::AddHabit(x) => h.list.push(x.clone()),
            Change::RemoveHabit(id) => h.list.retain(|x| x.id != *id),
            Change::ToggleHabit { id, day } => { let m = h.marks.entry(day.clone()).or_default(); match m.iter().position(|x| x == id) { Some(i) => { m.remove(i); } None => m.push(id.clone()) } }
            Change::Mood(n) => h.days.entry(today).or_default().mood = Some(*n),
            Change::Sleep(n) => h.days.entry(today).or_default().sleep = Some(*n),
            Change::Term(a, b) => { if let Some(u) = &mut self.university { (u.begin, u.end) = (Some(a.clone()), Some(b.clone())); } return ("/api/semestre", json!({ "inicio": a, "fin": b })); }
            Change::Investment { id, amount, cost, rate } => {
                let trm = self.trm.unwrap_or(0.);
                if let Some(p) = self.positions.iter_mut().find(|p| p.id == *id) { p.set(*amount, *cost, *rate, trm); }
                self.total = self.positions.iter().filter_map(|p| p.cop).sum();
                let mut o = json!({ "id": id, "cantidad": amount });
                for (k, v) in [("costo", cost), ("tasa", rate)] { if let Some(v) = v { o[k] = (*v).into(); } }
                return ("/api/inversion", o);
            }
            Change::Quote(t) => { self.vision.push(Photo { id: format!("new{}", self.vision.len()), text: Some(t.clone()), photo: false }); return ("/api/vision", json!({ "texto": t })); }
            Change::Photo(_) => return ("/api/vision", Value::Null),
            Change::RemoveVision(id) => { self.vision.retain(|v| v.id != *id); return ("/api/vision", json!({ "quitar": id })); }
        }
        match c {
            Change::Toggle(_) | Change::AddTask(_) | Change::RemoveTask(_) => list("/api/guardar/tareas", &|| serde_json::to_value(&self.tasks)),
            Change::Progress(..) | Change::AddGoal(_) | Change::RemoveGoal(_) => list("/api/guardar/metas", &|| serde_json::to_value(&self.goals)),
            _ => list("/api/guardar/habitos", &|| serde_json::to_value(&self.habits)),
        }
    }
}
impl Position {
    /// For a fund you type the balance in pesos; for everything else, the amount.
    fn set(&mut self, n: f64, cost: Option<f64>, rate: Option<f64>, trm: f64) {
        let fx = if self.currency == "USD" { trm } else { 1. };
        if let Some(t) = rate { self.rate = Some(t / 100.); }
        self.cost = cost.filter(|c| *c > 0.).or(self.cost);
        let v = if self.kind == "fondo" { self.amount = self.price.filter(|p| *p > 0.).map(|p| n / p); n } else { self.amount = Some(n); n * if self.ticker.is_some() { self.price.unwrap_or(0.) } else { 1. } };
        (self.native, self.cop) = (Some(v), Some(v * fx));
        self.gain = self.cost.filter(|c| *c > 0.).map(|c| v - c);
        self.cost_cop = self.cost.map(|c| c * fx);
    }
}
pub fn average(v: impl Iterator<Item = (f64, i64)>) -> Option<f64> { let (s, c) = v.fold((0., 0.), |(s, c), (n, k)| (s + n * k as f64, c + k as f64)); (c > 0.).then(|| s / c) }

/// Where the data comes from: this app itself or a made-up sample.
#[derive(Clone)]
pub enum DataSource { Own(Arc<Backend>), Sample }

impl DataSource {
    pub fn own(c: Config) -> Self { Self::Own(Backend::new(c)) }
    pub fn is_sample(&self) -> bool { matches!(self, Self::Sample) }
    /// While the other app that uses this data is open, ask it instead: that way only one of them writes.
    fn neighbor(n: &Backend) -> Option<u16> { n.config.port.filter(|p| TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], *p)), Duration::from_millis(250)).is_ok()) }
    fn request(&self, cached: bool) -> Result<Vec<u8>, String> {
        match self {
            Self::Sample => Ok(include_bytes!("../assets/sample.json").into()),
            Self::Own(n) => if let (false, Some(p)) = (cached, Self::neighbor(n)) { request(p, "GET", "/api/datos", None) } else { let v = if cached { n.cached() } else { n.load_all() }?; serde_json::to_vec(&v).map_err(|e| e.to_string()) },
        }
    }
    pub fn json(&self) -> Result<String, String> { String::from_utf8(self.request(false)?).map_err(|e| e.to_string()) }
    pub fn read(&self) -> Result<Data, String> { parse_data(&self.request(false)?) }
    /// What is already stored, without waiting for the network.
    pub fn cached(&self) -> Result<Data, String> { parse_data(&self.request(true)?) }
    /// Reads again before saving, so it does not overwrite changes from another device, and returns the final state.
    pub fn save(&self, c: &Change) -> Result<Data, String> {
        let Self::Own(n) = self else { let mut d = self.read()?; d.apply(c); return Ok(d) };
        let photo = if let Change::Photo(f) = c { Some(prepare(f)?) } else { None };
        if let Some(p) = Self::neighbor(n) {
            let (path, mut b) = self.read()?.apply(c);
            if let Some(f) = photo { b = json!({ "foto": BASE64_STANDARD.encode(f) }); }
            request(p, "POST", path, Some(&serde_json::to_vec(&b).map_err(|e| e.to_string())?))?;
            return self.read();
        }
        n.queued(|| {
            let (path, b) = self.cached()?.apply(c);
            match c { Change::Quote(t) => n.add_vision(t, None), Change::Photo(_) => n.add_vision("", photo.as_deref()), Change::RemoveVision(id) => n.remove_vision(id), _ => n.change(path, &b) }
        })?;
        let this = n.clone();
        std::thread::spawn(move || this.sync_now());
        self.cached()
    }
    pub fn photo(&self, id: &str) -> Option<Vec<u8>> { match self { Self::Own(n) => n.photo(id), Self::Sample => None } }
    /// Even with the window closed, keeps iCloud up to date every minute and records each day's total.
    pub fn keep_fresh(&self) {
        let Self::Own(n) = self else { return };
        let n = n.clone();
        std::thread::spawn(move || for i in 1u64.. {
            std::thread::sleep(Duration::from_secs(60));
            if Self::neighbor(&n).is_some() { continue; }
            if i % 60 == 0 { if let Err(e) = n.load_all() { eprintln!("{e}"); } } else { n.sync_now(); }
        });
    }
}
fn parse_data(b: &[u8]) -> Result<Data, String> { serde_json::from_slice(b).map_err(|e| format!("No entendí los datos: {e}")) }

/// An HTTP request to this same Mac. It never reaches the internet.
fn request(port: u16, method: &str, path: &str, body: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let offline = |_| "No encontré el servicio de datos en este Mac.".to_string();
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_secs(2)).map_err(offline)?;
    s.set_read_timeout(Some(Duration::from_secs(20))).and(s.set_write_timeout(Some(Duration::from_secs(5)))).map_err(|e| e.to_string())?;
    let host = format!("127.0.0.1:{port}");
    let mut p = format!("{method} {path} HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\n");
    if let Some(c) = body { p += &format!("Origin: http://{host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n", c.len()); }
    p += "\r\n";
    s.write_all(p.as_bytes()).and_then(|()| s.write_all(body.unwrap_or_default())).map_err(|e| e.to_string())?;
    let mut r = Vec::new();
    s.read_to_end(&mut r).map_err(|e| e.to_string())?;
    parse_response(&r)
}
fn parse_response(r: &[u8]) -> Result<Vec<u8>, String> {
    let end = r.windows(4).position(|w| w == b"\r\n\r\n").ok_or("Respuesta incompleta")?;
    let head = String::from_utf8_lossy(&r[..end]).to_ascii_lowercase();
    let status = head.split_whitespace().nth(1).unwrap_or("");
    if status != "200" { return Err(format!("El servicio de datos respondió {status}")); }
    let body = &r[end + 4..];
    if let Some(n) = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|n| n.trim().parse::<usize>().ok()) { if body.len() < n { return Err("Respuesta incompleta".into()); } }
    if !head.contains("transfer-encoding: chunked") { return Ok(body.to_vec()); }
    let (mut o, mut c) = (Vec::new(), body);
    loop {
        let l = c.windows(2).position(|w| w == b"\r\n").ok_or("Respuesta incompleta")?;
        let n = usize::from_str_radix(String::from_utf8_lossy(&c[..l]).trim(), 16).map_err(|_| "Respuesta incompleta")?;
        if n == 0 { return Ok(o); }
        o.extend_from_slice(c.get(l + 2..l + 2 + n).ok_or("Respuesta incompleta")?);
        c = c.get(l + 4 + n..).ok_or("Respuesta incompleta")?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_link_to_their_store_and_show_in_the_calendar() {
        let p = |store: &str, order: &str, status| Package { text: "Camiseta".into(), store: store.into(), order_id: order.into(), status, arrives: Some("2027-01-20".into()), ..Default::default() };
        assert_eq!(p("AliExpress", "82", 0).url().unwrap(), "https://www.aliexpress.com/p/order/detail.html?orderId=82");
        assert_eq!(p("AliExpress", "8&x=1", 0).url(), None);
        assert!(p("Bershka", "40", 0).url().unwrap().starts_with("https://www.bershka.com/co/"));
        assert_eq!(p("Otra", "1", 0).url(), None);
        let d = Data { packages: vec![p("Bershka", "40", 0), p("Bershka", "41", 3)], ..Default::default() };
        let v: Vec<_> = d.events().into_iter().filter(|e| e.title == "Llega: Camiseta").collect();
        assert_eq!((v.len(), v[0].date), (1, dates::parse("2027-01-20").unwrap()));
    }

    /// The same changes through both paths, each with its own copy: `NIWA_COPY=<config.json> NIWA_NEIGHBOR=4328 cargo test -- --ignored`.
    #[test]
    #[ignore = "needs two copies of the data and the other app running on one of them"]
    fn saves_like_the_other_app() {
        let c = Config::read(std::env::var("NIWA_COPY").expect("NIWA_COPY is missing").as_ref()).unwrap().unwrap();
        let p: u16 = std::env::var("NIWA_NEIGHBOR").expect("NIWA_NEIGHBOR is missing").parse().unwrap();
        assert!(p != 4327 && c.cloud.is_none(), "that is the real data");
        let photo = std::env::temp_dir().join("niwa-test.png");
        image::RgbImage::new(20, 10).save(&photo).unwrap();
        let run = |o: DataSource| {
            let d = o.read().unwrap();
            let (t, m) = (Task { id: "tp".into(), text: "  Prueba ñ ".into(), area: "Otra".into(), date: Some(d.today.clone()), ..Default::default() }, Goal { id: "mp".into(), text: "Meta".into(), area: "Salud".into(), ..Default::default() });
            let one = |kind: &str| d.positions.iter().find(|p| p.kind == kind).map(|p| p.id.clone());
            let mut v = vec![Change::AddTask(t), Change::Toggle("tp".into()), Change::AddGoal(m), Change::Progress("mp".into(), 35.), Change::AddHabit(Habit { id: "hp".into(), name: "Leer".into() }), Change::ToggleHabit { id: "hp".into(), day: d.today.clone() }, Change::Mood(4.), Change::Sleep(7.5), Change::Term("2027-02-01".into(), "2027-06-01".into()), Change::Quote("Una frase".into()), Change::Photo(photo.clone())];
            for (i, kind) in ["efectivo", "accion", "fondo"].iter().enumerate() { v.extend(one(kind).map(|id| Change::Investment { id, amount: 1234.5, cost: (i != 1).then_some(1000.), rate: (i == 0).then_some(5.5) })); }
            for c in &v { o.save(c).unwrap(); }
            let d = o.read().unwrap();
            assert!(d.tasks.iter().any(|t| t.id == "tp" && t.done && t.text == "Prueba ñ" && t.area == "Personal"));
            let f = d.vision.last().unwrap().clone();
            assert!(f.photo && o.photo(&f.id).is_some_and(|b| b.starts_with(&[0xff, 0xd8])) || !matches!(&o, DataSource::Own(n) if n.config.port.is_none()));
            o.save(&Change::RemoveVision(f.id.clone())).unwrap();
            let mut v: Value = serde_json::from_str(&o.json().unwrap()).unwrap();
            for x in v["vision"].as_array_mut().unwrap() { x["id"] = Value::Null; }
            for k in ["preciosDe", "fuentes"] { v[k] = Value::Null; }
            v
        };
        let (a, b) = (run(DataSource::own(c.clone())), run(DataSource::own(Config { port: Some(p), ..c })));
        for k in a.as_object().unwrap().keys() { if k != "posiciones" && k != "jira" { assert!(crate::backend::value::equals(&a[k], &b[k]), "{k}:\n{}\n{}", a[k], b[k]); } }
        for (x, y) in a["posiciones"].as_array().unwrap().iter().zip(b["posiciones"].as_array().unwrap()) { for k in ["nativo", "costo", "tasa", "gana", "cantidad"] { assert!((x[k].as_f64().unwrap_or(0.) - y[k].as_f64().unwrap_or(0.)).abs() < 0.02, "{k}"); } }
    }
    fn sample() -> Data { DataSource::Sample.read().unwrap() }
    #[test]
    fn sample_has_something_for_every_section() {
        let d = sample();
        assert!(!d.months.is_empty() && !d.purchases.is_empty() && !d.tasks.is_empty() && !d.goals.is_empty() && !d.packages.is_empty() && !d.jira.open.is_empty() && !d.positions.is_empty() && d.series.len() > 20);
        assert!(d.university.is_some() && d.health.last.is_some() && d.health.days.len() > 10 && d.average().unwrap() > 3.);
        let t: f64 = d.positions.iter().filter_map(|p| p.cop).sum();
        assert!((t - d.total).abs() < 2., "the total must be the sum: {t} and {}", d.total);
    }
    #[test]
    fn no_classes_on_holidays_or_outside_the_term() {
        let d = sample();
        let u = d.university.as_ref().unwrap();
        let (a, b) = (dates::parse(u.begin.as_deref().unwrap()).unwrap(), dates::parse(u.end.as_deref().unwrap()).unwrap());
        assert!((a..a + 7).any(|k| !d.classes(k).is_empty()));
        assert!((a - 7..a).chain(b + 1..b + 8).all(|k| d.classes(k).is_empty()));
        let f = d.academic.events.iter().filter(|e| e.kind == "festivo").filter_map(|e| dates::parse(&e.date)).collect::<Vec<_>>();
        assert!(!f.is_empty() && f.iter().all(|k| d.classes(*k).is_empty()));
    }
    #[test]
    fn saving_keeps_unknown_fields() {
        let t: Task = serde_json::from_str(r#"{"id":"a","texto":"x","hecha":false,"fecha":null,"area":"Personal","nuevo":{"b":1}}"#).unwrap();
        assert_eq!(serde_json::to_value(&t).unwrap()["nuevo"]["b"], 1);
        let mut d = Data { tasks: vec![t], goals: vec![Goal { id: "m".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(d.apply(&Change::Toggle("a".into())).0, "/api/guardar/tareas");
        assert!(d.tasks[0].done && !d.tasks[0].rest.is_empty());
        assert_eq!(d.apply(&Change::Progress("m".into(), 130.)).0, "/api/guardar/metas");
        assert_eq!(d.goals[0].progress, 100.);
    }
    #[test]
    fn http_responses() {
        assert_eq!(parse_response(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi").unwrap(), b"hi");
        assert_eq!(parse_response(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nho\r\n2\r\nla\r\n0\r\n\r\n").unwrap(), b"hola");
        assert!(parse_response(b"HTTP/1.1 403 Forbidden\r\n\r\n{}").is_err() && parse_response(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nhi").is_err() && parse_response(b"nada").is_err());
    }
}
