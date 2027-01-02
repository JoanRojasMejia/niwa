//! The dashboard: the menu, the data and which section is showing.
use crate::{data::Task, bonsai::{renderer::Moment, view::Bonsai}, text_field::{TextField, Submitted, Dismiss}, data::*, dates::{self, Day}, backend, widgets::*, format::{self, parse_number}};
use gpui::{prelude::*, *};
use std::{collections::{HashMap, VecDeque}, path::PathBuf, rc::Rc, cell::Cell, sync::Arc, time::{Duration, SystemTime, UNIX_EPOCH}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section { Today, Calendar, Work, Education, Health, Goals, Packages, Vision, Money, Investments }
impl Section {
    pub const ALL: [(Self, &'static str, &'static str); 10] = [(Self::Today, "today", "Hoy"), (Self::Calendar, "calendar", "Agenda"), (Self::Work, "work", "Trabajo"), (Self::Education, "university", "Universidad"), (Self::Health, "health", "Salud"),
        (Self::Goals, "goals", "Metas"), (Self::Packages, "packages", "Paquetes"), (Self::Vision, "vision", "Visión"), (Self::Money, "money", "Dinero"), (Self::Investments, "investments", "Inversión")];
    pub fn from_id(s: &str) -> Option<Self> { Self::ALL.iter().find(|x| x.1 == s).map(|x| x.0) }
}
#[derive(Clone, Copy, PartialEq)]
pub enum When { Today, Tomorrow, Later }

pub const AREAS: [&str; 6] = ["Personal", "Trabajo", "Universidad", "Salud", "Dinero", "Moto"];
/// Each text field in the app, with its name, its placeholder and its maximum length.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Field { Task, Work, Event, EventDate, Habit, Goal, GoalDate, Quote, From, To, Amount, Cost, Rate }
impl Field {
    const ALL: [(Self, &'static str, &'static str, usize); 13] = [(Self::Task, "field-task", "Agregar para hoy", 300), (Self::Work, "field-work", "Agregar algo del trabajo", 300), (Self::Event, "field-event", "Por ejemplo, odontología", 300), (Self::EventDate, "field-event-date", "Fecha, como 15/3", 20),
        (Self::Habit, "field-habit", "Escribe un hábito", 60), (Self::Goal, "field-goal", "Una meta nueva", 200), (Self::GoalDate, "field-goal-date", "Fecha, como 15/3", 20), (Self::Quote, "field-quote", "Una frase que quieras ver todos los días", 140), (Self::From, "field-from", "Empieza, como 25/1", 20), (Self::To, "field-to", "Termina, como 22/5", 20),
        (Self::Amount, "field-amount", "0", 24), (Self::Cost, "field-cost", "Opcional", 24), (Self::Rate, "field-rate", "Opcional", 8)];
}

/// What can be requested at launch, for tests and screenshots.
#[derive(Clone, Default)]
pub struct Options { pub time: Option<Moment>, pub year: Option<f32>, pub section: Option<Section>, pub scroll: f32 }

pub struct Dashboard {
    pub source: DataSource,
    options: Options,
    pub d: Data,
    pub ready: bool,
    notice: Option<String>,
    pub section: Section,
    pub when: When,
    pub area: &'static str,
    pub month: String,
    pub cal: String,
    /// The day opened in the calendar.
    pub open_day: Option<Day>,
    /// Where the month starts in the window, to bring the day's detail into view.
    pub month_top: Rc<Cell<Pixels>>,
    fields: Vec<Entity<TextField>>,
    pub goal_area: &'static str,
    /// The investment being edited.
    pub editing: Option<String>,
    pub bonsai: Entity<Bonsai>,
    pub point: Option<usize>,
    pub chart_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub photos: HashMap<String, Arc<Image>>,
    scroll_handle: ScrollHandle,
    queue: VecDeque<Change>,
    saving: bool,
    loading: bool,
    stale: bool,
}

impl Dashboard {
    pub fn new(source: DataSource, options: Options, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let bonsai = cx.new(|cx| Bonsai::new(options.time.unwrap_or_else(|| Moment::at_hour(dates::now())), w, cx));
        let fields = Field::ALL.map(|(c, id, placeholder, n)| {
            let k = cx.new(|cx| TextField::new(id, placeholder, n, cx));
            cx.subscribe(&k, move |t, _, _: &Submitted, cx| t.submit(c, cx)).detach();
            k
        }).into();
        cx.observe_window_activation(w, |t, w, cx| if w.is_window_active() { t.refresh(cx) }).detach();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(60)).await;
            if this.update(cx, |t, cx| { t.update_clock(cx); t.refresh(cx); }).is_err() { break; }
        }).detach();
        let mut t = Self { source, section: options.section.unwrap_or(Section::Today), options, d: Data::default(), ready: false, notice: None, when: When::Today, area: "Personal", month: String::new(), cal: String::new(), open_day: None, month_top: Rc::default(), fields, goal_area: "Personal", editing: None, bonsai, point: None, chart_bounds: Rc::default(), photos: HashMap::new(), scroll_handle: ScrollHandle::new(), queue: VecDeque::new(), saving: false, loading: false, stale: false };
        t.refresh(cx);
        t
    }
    fn update_clock(&mut self, cx: &mut Context<Self>) { if self.options.time.is_none() { let m = Moment::at_hour(dates::now()); self.bonsai.update(cx, |b, _| b.moment = m); cx.notify(); } }

    /// Loads the data on another thread; if that fails, keeps the last data and says so.
    /// The first time, shows what is already stored without waiting for the network.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.loading { return; }
        self.loading = true;
        let (o, fresh) = (self.source.clone(), !self.ready);
        if fresh {
            let o = o.clone();
            cx.spawn(async move |this, cx| if let Ok(d) = cx.background_spawn(async move { o.cached() }).await { let _ = this.update(cx, |t, cx| if !t.ready { t.set(d, cx); cx.notify(); }); }).detach();
        }
        cx.spawn(async move |this, cx| {
            let r = cx.background_spawn(async move { o.read() }).await;
            let _ = this.update(cx, |t, cx| { t.loading = false; if !t.saving && !t.stale { t.receive(r, cx) } t.stale = false; });
        }).detach();
    }
    fn receive(&mut self, r: Result<Data, String>, cx: &mut Context<Self>) {
        match r {
            Ok(d) => { self.notice = (!d.errors.is_empty()).then(|| format!("No pude leer: {}", d.errors.join("; "))); self.set(d, cx); }
            Err(e) => self.notice = Some(format!("{e} {}", if self.ready { "Ves lo último que leí." } else { "" })),
        }
        cx.notify();
    }
    fn set(&mut self, d: Data, cx: &mut Context<Self>) {
        let (year, flowers) = (self.options.year.unwrap_or_else(|| d.year()), d.health.month);
        self.bonsai.update(cx, |b, _| { b.year = year; b.flowers = flowers; });
        if !self.ready { self.scroll_handle.set_offset(point(px(0.), px(-self.options.scroll))); }
        if self.month.is_empty() {
            // at the end of the month, the next paycheck matters more
            let (current, next) = (d.today.get(..7).unwrap_or("2027-01").to_string(), dates::shift_month(&d.today, 1));
            let ready = |k: &str| d.months.iter().any(|m| m.key == k);
            self.month = if dates::parts(d.day()).2 >= 28 && ready(&next) { next } else if ready(&current) { current.clone() } else { d.months.last().map_or(current.clone(), |m| m.key.clone()) };
            self.cal = current;
        }
        for v in d.vision.iter().filter(|v| v.photo && !self.photos.contains_key(&v.id)) {
            let (o, id) = (self.source.clone(), v.id.clone());
            cx.spawn(async move |this, cx| {
                let k = id.clone();
                if let Some(b) = cx.background_spawn(async move { o.photo(&k) }).await { let _ = this.update(cx, |t, cx| { t.photos.insert(id, Arc::new(Image::from_bytes(ImageFormat::Jpeg, b))); cx.notify(); }); }
            }).detach();
        }
        (self.d, self.ready) = (d, true);
    }
    /// Updates the screen at once and saves on another thread, one change after another; if one fails, says so and goes back to what is stored.
    pub fn change(&mut self, c: Change, cx: &mut Context<Self>) {
        self.d.apply(&c);
        cx.notify();
        if self.source.is_sample() { return; }
        self.stale = self.loading; // whatever is on its way was read before this change
        self.queue.push_back(c);
        if std::mem::replace(&mut self.saving, true) { return; }
        let o = self.source.clone();
        cx.spawn(async move |this, cx| {
            let (mut result, mut failed) = (None, None);
            while let Ok(Some(c)) = this.update(cx, |t, _| t.queue.pop_front()) {
                let o = o.clone();
                match cx.background_spawn(async move { o.save(&c) }).await { Ok(d) => result = Some(d), Err(e) => failed = Some(e) }
            }
            if failed.is_some() { let o = o.clone(); result = cx.background_spawn(async move { o.cached() }).await.ok(); }
            let _ = this.update(cx, |t, cx| {
                t.saving = false;
                if let Some(d) = result.filter(|_| t.queue.is_empty()) { t.set(d, cx); }
                t.notice = failed.map(|e| format!("No se guardó. {e}"));
                cx.notify();
            });
        }).detach();
    }
    pub fn warn(&mut self, s: impl Into<String>, cx: &mut Context<Self>) { self.notice = Some(s.into()); cx.notify(); }
    pub fn field(&self, c: Field) -> Entity<TextField> { self.fields[c as usize].clone() }
    pub fn value(&self, c: Field, cx: &App) -> String { self.fields[c as usize].read(cx).value().to_string() }
    pub fn fill_field(&self, c: Field, s: &str, cx: &mut Context<Self>) { self.fields[c as usize].update(cx, |k, cx| { k.set(s); cx.notify(); }); }
    /// The date typed in a field: nothing if it is empty, and a notice if it makes no sense.
    fn date_from(&mut self, c: Field, cx: &mut Context<Self>) -> Result<Option<String>, ()> {
        let s = self.value(c, cx);
        if s.is_empty() { return Ok(None); }
        match dates::typed(&s, self.today_day()) { Some(f) => Ok(Some(dates::iso(f))), None => { self.warn(format!("No entendí la fecha “{s}”. Escríbela como 15/3 o 15/3/2027."), cx); Err(()) } }
    }
    /// What happens on Enter in a field or on the button next to it.
    pub fn submit(&mut self, c: Field, cx: &mut Context<Self>) {
        let id = |l: &str| format!("{l}{}", SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis()));
        let (h, s) = (self.today_day(), self.value(c, cx));
        let task = |text: String, area: &str, date| Change::AddTask(Task { id: id("t"), text, area: area.into(), date, ..Default::default() });
        let (change, to_clear) = match c {
            Field::Task if !s.is_empty() => { let f = match self.when { When::Today => Some(h), When::Tomorrow => Some(h + 1), When::Later => None }; (task(s, self.area, f.map(dates::iso)), vec![c]) }
            Field::Work if !s.is_empty() => (task(s, "Trabajo", Some(dates::iso(h))), vec![c]),
            Field::Event | Field::EventDate => { let t = self.value(Field::Event, cx); let Ok(f) = self.date_from(Field::EventDate, cx) else { return }; if t.is_empty() { return; } (task(t, "Salud", f), vec![Field::Event, Field::EventDate]) }
            Field::Habit if !s.is_empty() => (Change::AddHabit(Habit { id: id("h"), name: s }), vec![c]),
            Field::Goal | Field::GoalDate => { let t = self.value(Field::Goal, cx); let Ok(f) = self.date_from(Field::GoalDate, cx) else { return }; if t.is_empty() { return; } (Change::AddGoal(Goal { id: id("m"), text: t, area: self.goal_area.into(), date: f, ..Default::default() }), vec![Field::Goal, Field::GoalDate]) }
            Field::Quote if !s.is_empty() => (Change::Quote(s), vec![c]),
            Field::From | Field::To => {
                let (Ok(a), Ok(b)) = (self.date_from(Field::From, cx), self.date_from(Field::To, cx)) else { return };
                let (Some(a), Some(b)) = (a, b) else { return };
                if b <= a { return self.warn("La fecha final tiene que ser después de la inicial.", cx); }
                (Change::Term(a, b), vec![Field::From, Field::To])
            }
            Field::Amount | Field::Cost | Field::Rate => {
                let Some(id) = self.editing.clone() else { return };
                let n = |c| { let s = self.value(c, cx); (s.is_empty(), parse_number(&s).filter(|n| *n >= 0.)) };
                let (q, cost, rate) = (n(Field::Amount), n(Field::Cost), n(Field::Rate));
                let Some(amount) = q.1.filter(|_| [cost, rate].iter().all(|x| x.0 || x.1.is_some())) else { return self.warn("Escribe un número, por ejemplo 1.250,50.", cx) };
                self.editing = None;
                (Change::Investment { id, amount, cost: cost.1, rate: rate.1 }, vec![Field::Amount, Field::Cost, Field::Rate])
            }
            _ => return,
        };
        for c in to_clear { self.fill_field(c, "", cx); }
        self.notice = None;
        self.change(change, cx);
    }
    /// Adds photos to the vision board. With the sample they only last while the app is open.
    pub fn upload(&mut self, photos: Vec<PathBuf>, cx: &mut Context<Self>) {
        for f in photos {
            if !self.source.is_sample() { self.change(Change::Photo(f), cx); continue; }
            cx.spawn(async move |this, cx| {
                let r = cx.background_spawn(async move { backend::prepare(&f) }).await;
                let _ = this.update(cx, |t, cx| match r {
                    Ok(b) => { let id = format!("photo{}", t.photos.len()); t.photos.insert(id.clone(), Arc::new(Image::from_bytes(ImageFormat::Jpeg, b))); t.d.vision.push(Photo { id, text: None, photo: true }); cx.notify(); }
                    Err(e) => t.warn(e, cx),
                });
            }).detach();
        }
    }
    pub fn pick_photos(&mut self, cx: &mut Context<Self>) {
        let r = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Agregar".into()) });
        cx.spawn(async move |this, cx| if let Ok(Ok(Some(v))) = r.await { let _ = this.update(cx, |t, cx| t.upload(v, cx)); }).detach();
    }
    /// Opens the dialog to correct an investment, filled with what is stored.
    pub fn edit(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.d.positions.iter().find(|p| p.id == id).cloned() else { return };
        let n = |x: Option<f64>, max| x.map_or(String::new(), |x| format::short(x, max).replace('.', ""));
        self.fill_field(Field::Amount, &match p.kind.as_str() { "fondo" => n(p.native, 0), "efectivo" => n(p.native.or(p.amount), 2), _ => n(p.amount, 10) }, cx);
        self.fill_field(Field::Cost, &n(p.cost.filter(|c| *c > 0.), 2), cx);
        self.fill_field(Field::Rate, &n(p.rate.filter(|t| *t > 0. && p.kind == "efectivo").map(|t| t * 100.), 2), cx);
        self.editing = Some(id.into());
        let f = self.field(Field::Amount).focus_handle(cx);
        w.focus(&f, cx); cx.notify();
    }
    fn close(&mut self, w: &mut Window, cx: &mut Context<Self>) { self.editing = None; self.notice = None; w.blur(cx); cx.notify(); }
    /// If something could not be read, what it was and how old the data shown is.
    pub fn source_notice(&self, ids: &[&str]) -> Option<Div> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0., |t| t.as_secs_f64() * 1e3);
        let v: Vec<String> = ids.iter().filter_map(|i| self.d.sources.get(*i)).filter_map(|f| match f.status.as_str() {
            "falta" => Some(format!("Falta conectar {}.", f.name)),
            "error" => Some(format!("No pude leer {}: {}.{}", f.name, f.error.as_deref().unwrap_or("falló"), f.read_at.map_or(String::new(), |l| { let m = ((now - l) / 6e4).max(0.); format!(" Lo que ves es de hace {}.", if m < 60. { format::count_of(m.round() as usize, "minuto", "minutos") } else if m < 1440. { format::count_of((m / 60.).round() as usize, "hora", "horas") } else { format::count_of((m / 1440.).round() as usize, "día", "días") }) }))),
            _ => None,
        }).collect();
        (!v.is_empty()).then(|| div().px(px(4.)).pb(px(16.)).text_color(rgb(MUTED)).child(v.join(" ")))
    }
    pub fn go(&mut self, s: Section, w: &mut Window, cx: &mut Context<Self>) {
        self.section = s; self.point = None; self.editing = None; self.open_day = None; self.scroll_handle.set_offset(point(px(0.), px(0.)));
        self.bonsai.update(cx, |b, cx| b.set_visible(s == Section::Today, w, cx));
        w.blur(cx); cx.notify();
    }
    /// The detail sits beside the top of the month: in a short window that can be out of sight.
    pub fn reveal_day(&self) {
        let hidden = px(12.) - self.month_top.get();
        if self.open_day.is_some() && hidden > px(0.) { let o = self.scroll_handle.offset(); self.scroll_handle.set_offset(point(o.x, (o.y + hidden).min(px(0.)))); }
    }
    pub fn view_for(&mut self, c: When, cx: &mut Context<Self>) {
        self.when = c;
        self.field(Field::Task).update(cx, |k, cx| { k.placeholder(match c { When::Today => "Agregar para hoy", When::Tomorrow => "Agregar para mañana", When::Later => "Agregar sin fecha" }); cx.notify(); });
        cx.notify();
    }
    pub fn today_day(&self) -> Day { self.d.day() }
    pub fn day_label(&self, f: &str) -> String { let h = self.today_day(); match dates::parse(f) { Some(x) if x == h => "Hoy".into(), Some(x) if x == h - 1 => "Ayer".into(), _ => dates::short(f) } }

    /// A task's round checkbox.
    pub fn checkbox(&self, t: &Task, prefix: &str, tone: Tone, cx: &mut Context<Self>) -> Stateful<Div> {
        let (id, p, on) = (t.id.clone(), tone.skin(), t.done);
        div().id(SharedString::from(format!("{prefix}-{id}"))).debug_selector(|| format!("{prefix}-{id}")).flex_none().size(px(24.)).rounded(px(8.)).border_2().border_color(p.text).cursor_pointer().flex().items_center().justify_center().when(on, |d| d.bg(p.text).child(icon("check", 16., p.background)))
            .on_click(cx.listener(move |t, _, _, cx| { cx.stop_propagation(); t.change(Change::Toggle(id.clone()), cx) }))
    }
    pub fn task(&self, t: &Task, tone: Tone, first: bool, cx: &mut Context<Self>) -> Div {
        let h = self.today_day();
        let far = t.date.as_deref().filter(|f| dates::parse(f).is_some_and(|x| x != h && x != h + 1));
        list_row(tone, first).child(self.checkbox(t, "c", tone, cx))
            .child(div().flex_1().min_w_0().child(div().when(t.done, |d| d.line_through().opacity(0.6)).child(t.text.clone())).children(far.map(|f| soft(tone, format!("{}, {}", dates::short(f), dates::when(f, h)))))).child(pill(tone, t.area.clone()).self_center()).child(self.remove_button(format!("x-{}", t.id), tone, Change::RemoveTask(t.id.clone()), cx))
    }
    pub fn remove_button(&self, id: String, tone: Tone, c: Change, cx: &mut Context<Self>) -> Stateful<Div> { close_button(id, tone).on_click(cx.listener(move |t, _, _, cx| { cx.stop_propagation(); t.change(c.clone(), cx) })) }
    /// A field with its button beside it; it can have a narrower one in between.
    pub fn form(&self, c: Field, other: Option<Field>, id: &'static str, tone: Tone, s: &'static str, cx: &mut Context<Self>) -> Div {
        div().flex().gap(px(8.)).child(div().flex_1().min_w_0().flex().child(self.field(c))).children(other.map(|o| div().w(px(180.)).flex_none().flex().child(self.field(o)))).child(button(id, tone, s).on_click(cx.listener(move |t, _, _, cx| t.submit(c, cx))))
    }

    fn menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div().flex_none().w(px(212.)).h_full().bg(rgb(BLACK)).text_color(rgb(LIGHT)).rounded(px(28.)).px(px(14.)).pt(px(44.)).pb(px(18.)).flex().flex_col().gap(px(4.))
            .child(div().px(px(12.)).pb(px(18.)).text_size(px(30.)).line_height(px(36.)).font_weight(FontWeight::BOLD).child("Niwa"))
            .children(Section::ALL.map(|(s, ic, n)| {
                let on = s == self.section;
                let c = if on { rgb(INK) } else { rgb(0xbdb8ca) };
                div().id(ic).debug_selector(|| ic.into()).h(px(46.)).px(px(14.)).rounded(px(16.)).flex().items_center().gap(px(12.)).text_color(c).font_weight(FontWeight::MEDIUM).cursor_pointer().map(|d| if on { d.bg(rgb(YELLOW)) } else { d.hover(|s| s.bg(rgba(0xffffff14))) })
                    .child(icon(ic, 20., c)).child(n).on_click(cx.listener(move |t, _, w, cx| t.go(s, w, cx)))
            }))
            .child(div().mt_auto().px(px(12.)).text_size(px(13.)).line_height(px(18.)).text_color(rgb(0x9d97ad)).child(if self.source.is_sample() { "Datos de ejemplo" } else { "" }))
    }
    fn content(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if !self.ready { return div().into_any_element(); }
        match self.section {
            Section::Today => self.today(cx), Section::Calendar => self.calendar(cx), Section::Work => self.work(cx), Section::Education => self.education(cx), Section::Health => self.health(cx),
            Section::Goals => self.goals(cx), Section::Packages => self.packages(cx), Section::Vision => self.vision(cx), Section::Money => self.money(cx), Section::Investments => self.investments(cx),
        }
    }
}

impl Render for Dashboard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let notice = self.notice.clone().map(|a| div().absolute().top(px(12.)).left_0().right_0().px(px(24.)).flex().justify_center().child(div().id("notice").debug_selector(|| "notice".into()).occlude().max_w(px(720.)).px(px(18.)).py(px(12.)).rounded(px(16.)).bg(rgb(CORAL)).text_color(rgb(INK)).font_weight(FontWeight::MEDIUM).shadow_lg().cursor_pointer().child(a).on_click(cx.listener(|t, _, _, cx| { t.notice = None; cx.notify(); }))));
        let c = self.content(cx);
        let dialog = self.edit_dialog(cx);
        div().size_full().relative().bg(rgb(BACKGROUND)).text_color(rgb(LIGHT)).font_family(crate::FONT).text_size(px(16.)).line_height(px(23.)).flex().gap(px(20.)).p(px(12.))
            .on_action(cx.listener(|t, _: &Dismiss, w, cx| t.close(w, cx)))
            .child(self.menu(cx))
            .child(div().flex_1().min_w_0().h_full().relative().child(div().id("scroll").size_full().rounded(px(28.)).overflow_y_scroll().track_scroll(&self.scroll_handle).child(div().w_full().max_w(px(1240.)).mx_auto().pb(px(28.)).child(c))))
            .children(dialog).children(notice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    fn open_app(cx: &mut TestAppContext) -> (Entity<Dashboard>, &mut VisualTestContext) {
        cx.update(crate::actions);
        let (t, cx) = cx.add_window_view(|w, cx| Dashboard::new(DataSource::Sample, Options::default(), w, cx));
        cx.simulate_resize(size(px(1360.), px(2400.)));
        cx.run_until_parked();
        (t, cx)
    }
    fn tap(cx: &mut VisualTestContext, what: &'static str) {
        let b = cx.debug_bounds(what).unwrap_or_else(|| panic!("{what} is not on screen"));
        cx.simulate_click(b.center(), Modifiers::default());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn every_section_draws_and_the_menu_opens_it(cx: &mut TestAppContext) {
        let (t, cx) = open_app(cx);
        for (s, id, _) in Section::ALL { tap(cx, id); assert_eq!(t.read_with(cx, |t, _| t.section), s); }
    }
    #[gpui::test]
    fn types_a_task_with_accents_and_toggles_it(cx: &mut TestAppContext) {
        let (t, cx) = open_app(cx);
        tap(cx, "calendar"); tap(cx, "field-task");
        let before = t.read_with(cx, |t, _| t.d.tasks.len());
        cx.simulate_input("Comprar piñas");
        cx.simulate_keystrokes("backspace backspace enter");
        cx.run_until_parked();
        let (n, new) = t.read_with(cx, |t, _| (t.d.tasks.len(), t.d.tasks.last().cloned().unwrap()));
        assert_eq!((n, new.text.as_str(), new.date, new.done), (before + 1, "Comprar piñ", Some(t.read_with(cx, |t, _| t.d.today.clone())), false));
        tap(cx, "field-task"); cx.simulate_keystrokes("enter"); // empty: adds nothing
        assert_eq!(t.read_with(cx, |t, _| t.d.tasks.len()), n);
        tap(cx, Box::leak(format!("c-{}", new.id).into_boxed_str()));
        assert!(t.read_with(cx, |t, _| t.d.tasks.iter().any(|x| x.id == new.id && x.done)));
    }
    #[gpui::test]
    fn a_day_opens_its_detail_and_closes(cx: &mut TestAppContext) {
        let (t, cx) = open_app(cx);
        tap(cx, "calendar");
        let task = t.update(cx, |t, cx| {
            let day = dates::parse("2027-01-20").unwrap();
            t.cal = "2027-01".into();
            t.d.tasks.push(Task { id: "detail".into(), text: "Recoger la ropa".into(), area: "Personal".into(), date: Some(dates::iso(day)), ..Default::default() });
            cx.notify();
            day
        });
        cx.run_until_parked();
        let open = |t: &Entity<Dashboard>, cx: &mut VisualTestContext| t.read_with(cx, |t, _| t.open_day);
        assert!(cx.debug_bounds("day-detail").is_none());
        tap(cx, "day-20"); assert_eq!(open(&t, cx), Some(task)); assert!(cx.debug_bounds("day-detail").is_some());
        tap(cx, "detail-detail"); assert!(t.read_with(cx, |t, _| t.d.tasks.iter().any(|x| x.id == "detail" && x.done)));
        tap(cx, "day-21"); assert_eq!(open(&t, cx), Some(task + 1));
        tap(cx, "day-21"); assert_eq!(open(&t, cx), None);
        tap(cx, "day-20"); tap(cx, "close-day"); assert_eq!(open(&t, cx), None);
        tap(cx, "day-20"); tap(cx, "next"); assert_eq!(open(&t, cx), None);
        cx.simulate_resize(size(px(1000.), px(600.))); cx.run_until_parked();
        t.update(cx, |t, cx| { t.scroll_handle.set_offset(point(px(0.), px(-700.))); cx.notify(); }); cx.run_until_parked();
        assert!(t.read_with(cx, |t, _| t.month_top.get() < px(0.)));
        tap(cx, "day-28"); assert!(cx.debug_bounds("day-detail").unwrap().top() >= px(11.)); tap(cx, "close-day");
        cx.simulate_resize(size(px(1360.), px(2400.))); cx.run_until_parked();
        for n in ["1", "28"] { tap(cx, Box::leak(format!("day-{n}").into_boxed_str())); assert!(open(&t, cx).is_some()); }
    }
    #[gpui::test]
    fn goal_progress_stops_at_one_hundred(cx: &mut TestAppContext) {
        let (t, cx) = open_app(cx);
        tap(cx, "goals");
        let m = t.read_with(cx, |t, _| t.d.goals[0].clone());
        let plus: &'static str = Box::leak(format!("+{}", m.id).into_boxed_str());
        tap(cx, plus);
        assert_eq!(t.read_with(cx, |t, _| t.d.goals[0].progress), (m.progress + 5.).min(100.));
        for _ in 0..25 { tap(cx, plus); }
        assert_eq!(t.read_with(cx, |t, _| t.d.goals[0].progress), 100.);
    }
    fn write(cx: &mut VisualTestContext, target: &'static str, what: &str) { tap(cx, target); cx.simulate_keystrokes("cmd-a"); cx.simulate_input(what); }
    #[gpui::test]
    fn goals_are_added_and_removed(cx: &mut TestAppContext) {
        let (t, cx) = open_app(cx);
        tap(cx, "goals"); tap(cx, "goal-area-Salud");
        write(cx, "field-goal-date", "no sé"); write(cx, "field-goal", "Nadar"); cx.simulate_keystrokes("enter");
        let n = t.read_with(cx, |t, _| { assert!(t.notice.as_ref().is_some_and(|a| a.contains("no sé"))); t.d.goals.len() });
        write(cx, "field-goal-date", "1/12/2027"); tap(cx, "add-goal");
        let m = t.read_with(cx, |t, _| { assert!(t.notice.is_none() && t.d.goals.len() == n + 1); t.d.goals.last().unwrap().clone() });
        assert_eq!((m.text.as_str(), m.area.as_str(), m.date.as_deref()), ("Nadar", "Salud", Some("2027-12-01")));
        tap(cx, Box::leak(format!("x-{}", m.id).into_boxed_str()));
        assert!(t.read_with(cx, |t, _| t.d.goals.len() == n));
    }
    #[gpui::test]
    fn habits_and_mood_are_marked(cx: &mut TestAppContext) {
        let (t, cx) = open_app(cx);
        tap(cx, "health");
        write(cx, "field-habit", "Meditar"); cx.simulate_keystrokes("enter"); cx.run_until_parked();
        let (id, today, day) = t.read_with(cx, |t, _| { let h = t.today_day(); (t.d.habits.list.last().unwrap().id.clone(), t.d.today.clone(), h - dates::monday_of(h)) });
        let b: &'static str = Box::leak(format!("habit-{id}-{day}").into_boxed_str());
        let marked = |t: &Entity<Dashboard>, cx: &mut VisualTestContext| t.read_with(cx, |t, _| t.d.habits.marks.get(&today).is_some_and(|m| m.contains(&id)));
        tap(cx, b); assert!(marked(&t, cx));
        tap(cx, b); assert!(!marked(&t, cx));
        tap(cx, "mood-4");
        assert_eq!(t.read_with(cx, |t, _| t.d.habits.days[&today].mood), Some(4.));
        write(cx, "field-event-date", "20/9"); write(cx, "field-event", "Dentista"); cx.simulate_keystrokes("enter"); cx.run_until_parked();
        let c = t.read_with(cx, |t, _| t.d.tasks.last().cloned().unwrap());
        assert_eq!((c.text.as_str(), c.area.as_str(), c.date.as_deref()), ("Dentista", "Salud", Some("2027-09-20")));
        tap(cx, Box::leak(format!("x-{}", c.id).into_boxed_str()));
        assert!(t.read_with(cx, |t, _| t.d.tasks.iter().all(|x| x.id != c.id)));
    }
    #[gpui::test]
    fn an_investment_is_edited_or_cancelled(cx: &mut TestAppContext) {
        let (t, cx) = open_app(cx);
        tap(cx, "investments");
        let id = t.read_with(cx, |t, _| t.d.positions.iter().find(|p| p.kind == "efectivo").unwrap().id.clone());
        let b: &'static str = Box::leak(format!("edit-{id}").into_boxed_str());
        let p = |t: &Entity<Dashboard>, cx: &mut VisualTestContext| t.read_with(cx, |t, _| t.d.positions.iter().find(|p| p.id == id).unwrap().clone());
        tap(cx, b);
        write(cx, "field-amount", "hola"); tap(cx, "save");
        assert!(t.read_with(cx, |t, _| t.editing.is_some() && t.notice.is_some()));
        cx.simulate_keystrokes("escape"); cx.run_until_parked();
        assert!(t.read_with(cx, |t, _| t.editing.is_none() && t.notice.is_none()));
        tap(cx, b);
        write(cx, "field-amount", "2.000,50"); cx.simulate_keystrokes("tab cmd-a"); cx.simulate_input("1.900"); cx.simulate_keystrokes("tab cmd-a"); cx.simulate_input("6,5"); cx.simulate_keystrokes("enter"); cx.run_until_parked();
        let x = p(&t, cx);
        assert_eq!((x.native, x.cost, x.rate.map(|t| (t * 1e4).round())), (Some(2000.5), Some(1900.), Some(650.)));
        assert!(t.read_with(cx, |t, _| t.editing.is_none()));
    }
    #[gpui::test]
    fn a_quote_is_added_to_the_vision_board_and_removed(cx: &mut TestAppContext) {
        let (t, cx) = open_app(cx);
        tap(cx, "vision");
        let n = t.read_with(cx, |t, _| t.d.vision.len());
        write(cx, "field-quote", "Calma"); tap(cx, "add-quote");
        let v = t.read_with(cx, |t, _| { assert_eq!(t.d.vision.len(), n + 1); t.d.vision.last().unwrap().clone() });
        assert_eq!(v.text.as_deref(), Some("Calma"));
        tap(cx, Box::leak(format!("x-{}", v.id).into_boxed_str()));
        assert_eq!(t.read_with(cx, |t, _| t.d.vision.len()), n);
    }
    #[gpui::test]
    fn window_closes_from_the_keyboard(cx: &mut TestAppContext) {
        let (_, cx) = open_app(cx);
        cx.update(|w, _| w.activate_window()); cx.run_until_parked();
        assert_eq!(cx.cx.windows().len(), 1);
        cx.simulate_keystrokes("cmd-w"); cx.run_until_parked();
        assert!(cx.cx.windows().is_empty());
    }
}
