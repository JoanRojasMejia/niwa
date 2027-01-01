//! Niwa, a personal organizer built in Rust with GPUI.
mod bonsai;
mod text_field;
mod data;
mod dates;
mod backend;
mod widgets;
mod dashboard;
mod format;
mod views;

use bonsai::renderer::Moment;
use data::DataSource;
use backend::config::{self, Config};
use gpui::{prelude::*, *};
use std::{path::PathBuf, rc::Rc, time::Instant};
use dashboard::{Options, Section, Dashboard};

pub const FONT: &str = ".AppleSystemUIFontRounded";
actions!(niwa, [Quit, CloseWindow, Minimize]);

const HELP: &str = "Niwa
  --sample              use made-up data
  --config <file>       use another config file (default: ~/Library/Application Support/Niwa/config.json)
  --data                print the data as JSON and quit
  --time <moment>       dawn, day, dusk or night
  --year <0 to 1>       how much the bonsai has grown
  --section <name>      today, calendar, work, university, health, goals, packages, vision, money or investments
  --scroll <points>     open the section scrolled down
  --benchmark           print how long it takes to open and draw, then quit";

struct Args { sample: bool, config: Option<PathBuf>, data: bool, options: Options, benchmark: bool }
fn parse_args(a: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut a = a.peekable();
    let mut p = Args { sample: false, config: None, data: false, options: Options::default(), benchmark: false };
    let o = &mut p.options;
    while let Some(x) = a.next() {
        let mut value = || a.next().ok_or(format!("{x} needs a value"));
        match x.as_str() {
            "--sample" => p.sample = true,
            "--benchmark" => p.benchmark = true,
            "--data" => p.data = true,
            "--config" => p.config = Some(value()?.into()),
            "--year" => o.year = Some(value()?.parse::<f32>().ok().filter(|n| (0. ..=1.).contains(n)).ok_or("The year goes from 0 to 1")?),
            "--time" => o.time = Some(match value()?.as_str() { "dawn" => Moment::Dawn, "day" => Moment::Day, "dusk" => Moment::Dusk, "night" => Moment::Night, _ => return Err("The time is dawn, day, dusk or night".into()) }),
            "--section" => o.section = Some(Section::from_id(&value()?).ok_or("Unknown section")?),
            "--scroll" => o.scroll = value()?.parse::<f32>().ok().filter(|n| *n >= 0.).ok_or("The scroll distance is a number")?,
            "--help" | "-h" => return Err(HELP.into()),
            x if x.starts_with("-psn") => {} // added by Finder when it opens the app
            x => return Err(format!("Unknown option {x}\n\n{HELP}")),
        }
    }
    Ok(p)
}

/// The shortcuts and what they do anywhere in the app, whether or not the window has something focused.
pub fn actions(cx: &mut App) {
    cx.bind_keys(text_field::keys());
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None), KeyBinding::new("cmd-w", CloseWindow, None), KeyBinding::new("cmd-m", Minimize, None)]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    // the window is busy while it handles the key: close it right after
    let later = |cx: &mut App, f: fn(&mut Window)| cx.defer(move |cx| if let Some(v) = cx.active_window() { let _ = v.update(cx, |_, w, _| f(w)); });
    cx.on_action(move |_: &CloseWindow, cx| later(cx, Window::remove_window));
    cx.on_action(move |_: &Minimize, cx| later(cx, |w| w.minimize_window()));
}

fn main() {
    let t0 = Instant::now();
    let fail = |e: String| -> ! { eprintln!("{e}"); std::process::exit(2) };
    let p = parse_args(std::env::args().skip(1)).unwrap_or_else(|e| fail(e));
    // without a config file, show the sample
    let config = if p.sample { None } else { Config::read(&p.config.clone().unwrap_or_else(config::default_path)).unwrap_or_else(|e| fail(e)) };
    if p.config.is_some() && config.is_none() { fail("Config file not found".into()); }
    let source = config.map_or(DataSource::Sample, DataSource::own);
    if p.data { match source.json() { Ok(v) => return println!("{v}"), Err(e) => fail(e) } }
    source.keep_fresh();
    let app = gpui_platform::application().with_assets(widgets::Assets).with_quit_mode(QuitMode::LastWindowClosed);
    // with your own data, closing the window leaves the app in the Dock and the data up to date; clicking the icon opens it again
    let app = if source.is_sample() { app } else { app.with_quit_mode(QuitMode::Explicit) };
    let (measuring, options) = (p.benchmark, p.options);
    let window = Rc::new(move |cx: &mut App| {
        let op = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1360.), px(880.)), cx))),
            window_min_size: Some(size(px(980.), px(600.))),
            titlebar: Some(TitlebarOptions { title: Some("Niwa".into()), appears_transparent: true, traffic_light_position: Some(point(px(28.), px(28.))) }),
            ..Default::default()
        };
        let (source, options) = (source.clone(), options.clone());
        cx.open_window(op, move |w, cx| {
            let t = cx.new(|cx| Dashboard::new(source, options, w, cx));
            if measuring { benchmark(t0, &t, w, cx); }
            t
        }).detach_and_log_err(cx);
        cx.activate(true);
    });
    let other = window.clone();
    app.on_reopen(move |cx| if cx.windows().is_empty() { other(cx) });
    app.run(move |cx: &mut App| {
        actions(cx);
        cx.set_menus(vec![Menu::new("Niwa").items([MenuItem::action("Cerrar Niwa", Quit)]), Menu::new("Ventana").items([MenuItem::action("Minimizar", Minimize), MenuItem::action("Cerrar ventana", CloseWindow)])]);
        window(cx);
    });
}

/// Measures startup, the bonsai's frames over 5 seconds and each section change; then quits.
fn benchmark(t0: Instant, t: &Entity<Dashboard>, w: &mut Window, cx: &mut App) {
    w.on_next_frame(move |_, _| println!("window: {} ms", t0.elapsed().as_millis()));
    let t = t.clone();
    w.spawn(cx, async move |cx| {
        let executor = cx.background_executor().clone();
        let wait = |ms| executor.timer(std::time::Duration::from_millis(ms));
        for (what, ready) in [("bonsai", (|t, cx| t.bonsai.read(cx).ready()) as fn(&Dashboard, &App) -> bool), ("data", |t, _| t.ready)] {
            while !t.read_with(cx, ready) && t0.elapsed().as_secs() < 10 { wait(4).await; }
            println!("{what} on screen: {} ms", t0.elapsed().as_millis());
        }
        let sample = |cx: &mut AsyncWindowContext| t.read_with(cx, |t, cx| { let b = t.bonsai.read(cx); (b.frames, b.took) });
        let (a, i) = (sample(cx), Instant::now());
        wait(5000).await;
        let b = sample(cx);
        let n = b.0 - a.0;
        println!("bonsai: {:.1} frames per second, {:.2} ms each", n as f64 / i.elapsed().as_secs_f64(), (b.1 - a.1).as_secs_f64() * 1e3 / n.max(1) as f64);
        for (s, n, _) in Section::ALL {
            let i = Instant::now();
            let _ = t.update_in(cx, |t, w, cx| t.go(s, w, cx));
            let _ = cx.update(|w, cx| { let _ = w.draw(cx); });
            println!("{n}: {:.2} ms", i.elapsed().as_secs_f64() * 1e3);
            wait(60).await;
        }
        let _ = cx.update(|_, cx| cx.quit());
    }).detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test; // `gpui::*` brings in another `test`
    fn parse(s: &str) -> Result<Args, String> { parse_args(s.split_whitespace().map(String::from)) }
    #[test]
    fn options_parse_or_explain_what_is_missing() {
        let p = parse("--sample --time night --year 0.5 --section health").unwrap();
        assert_eq!((p.sample, p.options.time, p.options.year, p.options.section, p.benchmark), (true, Some(Moment::Night), Some(0.5), Some(Section::Health), false));
        assert_eq!((parse("").unwrap().sample, parse("--config /a/b.json --data").unwrap().config), (false, Some("/a/b.json".into())));
        for bad in ["--year 2", "--time yesterday", "--section nope", "--config", "--other"] { assert!(parse(bad).is_err(), "{bad}"); }
    }
}
