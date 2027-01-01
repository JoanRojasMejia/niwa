//! Niwa, un organizador personal hecho en Rust con GPUI.
mod bonsai;
mod campo;
mod datos;
mod fechas;
mod nucleo;
mod piezas;
mod tablero;
mod texto;
mod vistas;

use bonsai::motor::Momento;
use datos::Origen;
use nucleo::config::{self, Config};
use gpui::{prelude::*, *};
use std::{path::PathBuf, rc::Rc, time::Instant};
use tablero::{Opciones, Seccion, Tablero};

pub const LETRA: &str = ".AppleSystemUIFontRounded";
actions!(niwa, [Cerrar, CerrarVentana, Minimizar]);

const AYUDA: &str = "Niwa
  --ejemplo             usa datos inventados
  --config <archivo>    otra configuración (la de siempre está en ~/Library/Application Support/Niwa/config.json)
  --datos               escribe los datos en JSON y se cierra
  --hora <momento>      alba, dia, tarde o noche
  --anio <0 a 1>        cuánto ha crecido el bonsái
  --seccion <nombre>    hoy, agenda, trabajo, universidad, salud, metas, paquetes, vision, dinero o inversiones
  --bajar <puntos>      abre la sección desplazada hacia abajo
  --medir               escribe cuánto tarda en abrir y en dibujar, y se cierra";

struct Pedido { ejemplo: bool, config: Option<PathBuf>, datos: bool, opciones: Opciones, medir: bool }
fn leer_pedido(a: impl Iterator<Item = String>) -> Result<Pedido, String> {
    let mut a = a.peekable();
    let mut p = Pedido { ejemplo: false, config: None, datos: false, opciones: Opciones::default(), medir: false };
    let o = &mut p.opciones;
    while let Some(x) = a.next() {
        let mut valor = || a.next().ok_or(format!("A {x} le falta un valor"));
        match x.as_str() {
            "--ejemplo" => p.ejemplo = true,
            "--medir" => p.medir = true,
            "--datos" => p.datos = true,
            "--config" => p.config = Some(valor()?.into()),
            "--anio" => o.anio = Some(valor()?.parse::<f32>().ok().filter(|n| (0. ..=1.).contains(n)).ok_or("El año va de 0 a 1")?),
            "--hora" => o.hora = Some(match valor()?.as_str() { "alba" => Momento::Alba, "dia" => Momento::Dia, "tarde" => Momento::Tarde, "noche" => Momento::Noche, _ => return Err("La hora es alba, dia, tarde o noche".into()) }),
            "--seccion" => o.seccion = Some(Seccion::de(&valor()?).ok_or("No conozco esa sección")?),
            "--bajar" => o.bajar = valor()?.parse::<f32>().ok().filter(|n| *n >= 0.).ok_or("Lo que se baja es un número")?,
            "--ayuda" | "--help" | "-h" => return Err(AYUDA.into()),
            x if x.starts_with("-psn") => {} // lo agrega el Finder al abrir la app
            x => return Err(format!("No conozco {x}\n\n{AYUDA}")),
        }
    }
    Ok(p)
}

/// Las teclas y lo que hacen en toda la app, tenga o no algo elegido la ventana.
pub fn acciones(cx: &mut App) {
    cx.bind_keys(campo::teclas());
    cx.bind_keys([KeyBinding::new("cmd-q", Cerrar, None), KeyBinding::new("cmd-w", CerrarVentana, None), KeyBinding::new("cmd-m", Minimizar, None)]);
    cx.on_action(|_: &Cerrar, cx| cx.quit());
    // la ventana está ocupada mientras atiende la tecla: se cierra justo después
    let luego = |cx: &mut App, f: fn(&mut Window)| cx.defer(move |cx| if let Some(v) = cx.active_window() { let _ = v.update(cx, |_, w, _| f(w)); });
    cx.on_action(move |_: &CerrarVentana, cx| luego(cx, Window::remove_window));
    cx.on_action(move |_: &Minimizar, cx| luego(cx, |w| w.minimize_window()));
}

fn main() {
    let t0 = Instant::now();
    let salir = |e: String| -> ! { eprintln!("{e}"); std::process::exit(2) };
    let p = leer_pedido(std::env::args().skip(1)).unwrap_or_else(|e| salir(e));
    // sin configuración se ve el ejemplo
    let config = if p.ejemplo { None } else { Config::leer(&p.config.clone().unwrap_or_else(config::lugar)).unwrap_or_else(|e| salir(e)) };
    if p.config.is_some() && config.is_none() { salir("No encontré esa configuración".into()); }
    let origen = config.map_or(Origen::Ejemplo, Origen::propio);
    if p.datos { match origen.json() { Ok(v) => return println!("{v}"), Err(e) => salir(e) } }
    origen.mantener();
    let app = gpui_platform::application().with_assets(piezas::Recursos).with_quit_mode(QuitMode::LastWindowClosed);
    // con datos propios, cerrar la ventana deja la app en el Dock y los datos al día; tocar el ícono la vuelve a abrir
    let app = if origen.es_ejemplo() { app } else { app.with_quit_mode(QuitMode::Explicit) };
    let (medir_, opciones) = (p.medir, p.opciones);
    let ventana = Rc::new(move |cx: &mut App| {
        let op = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1360.), px(880.)), cx))),
            window_min_size: Some(size(px(980.), px(600.))),
            titlebar: Some(TitlebarOptions { title: Some("Niwa".into()), appears_transparent: true, traffic_light_position: Some(point(px(28.), px(28.))) }),
            ..Default::default()
        };
        let (origen, opciones) = (origen.clone(), opciones.clone());
        cx.open_window(op, move |w, cx| {
            let t = cx.new(|cx| Tablero::nuevo(origen, opciones, w, cx));
            if medir_ { medir(t0, &t, w, cx); }
            t
        }).detach_and_log_err(cx);
        cx.activate(true);
    });
    let otra = ventana.clone();
    app.on_reopen(move |cx| if cx.windows().is_empty() { otra(cx) });
    app.run(move |cx: &mut App| {
        acciones(cx);
        cx.set_menus(vec![Menu::new("Niwa").items([MenuItem::action("Cerrar Niwa", Cerrar)]), Menu::new("Ventana").items([MenuItem::action("Minimizar", Minimizar), MenuItem::action("Cerrar ventana", CerrarVentana)])]);
        ventana(cx);
    });
}

/// Mide la apertura, los cuadros del bonsái en 5 segundos y cada cambio de sección; luego cierra.
fn medir(t0: Instant, t: &Entity<Tablero>, w: &mut Window, cx: &mut App) {
    w.on_next_frame(move |_, _| println!("ventana: {} ms", t0.elapsed().as_millis()));
    let t = t.clone();
    w.spawn(cx, async move |cx| {
        let reloj = cx.background_executor().clone();
        let espera = |ms| reloj.timer(std::time::Duration::from_millis(ms));
        for (que, listo) in [("bonsái", (|t, cx| t.bonsai.read(cx).listo()) as fn(&Tablero, &App) -> bool), ("datos", |t, _| t.hay)] {
            while !t.read_with(cx, listo) && t0.elapsed().as_secs() < 10 { espera(4).await; }
            println!("{que} en pantalla: {} ms", t0.elapsed().as_millis());
        }
        let foto = |cx: &mut AsyncWindowContext| t.read_with(cx, |t, cx| { let b = t.bonsai.read(cx); (b.cuadros, b.tardo) });
        let (a, i) = (foto(cx), Instant::now());
        espera(5000).await;
        let b = foto(cx);
        let n = b.0 - a.0;
        println!("bonsái: {:.1} cuadros por segundo, {:.2} ms cada uno", n as f64 / i.elapsed().as_secs_f64(), (b.1 - a.1).as_secs_f64() * 1e3 / n.max(1) as f64);
        for (s, n, _) in Seccion::TODAS {
            let i = Instant::now();
            let _ = t.update_in(cx, |t, w, cx| t.ir(s, w, cx));
            let _ = cx.update(|w, cx| { let _ = w.draw(cx); });
            println!("{n}: {:.2} ms", i.elapsed().as_secs_f64() * 1e3);
            espera(60).await;
        }
        let _ = cx.update(|_, cx| cx.quit());
    }).detach();
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use core::prelude::v1::test; // `gpui::*` trae otro `test`
    fn de(s: &str) -> Result<Pedido, String> { leer_pedido(s.split_whitespace().map(String::from)) }
    #[test]
    fn las_opciones_se_entienden_o_explican_que_falta() {
        let p = de("--ejemplo --hora noche --anio 0.5 --seccion salud").unwrap();
        assert_eq!((p.ejemplo, p.opciones.hora, p.opciones.anio, p.opciones.seccion, p.medir), (true, Some(Momento::Noche), Some(0.5), Some(Seccion::Salud), false));
        assert_eq!((de("").unwrap().ejemplo, de("--config /a/b.json --datos").unwrap().config), (false, Some("/a/b.json".into())));
        for malo in ["--anio 2", "--hora ayer", "--seccion nada", "--config", "--otra"] { assert!(de(malo).is_err(), "{malo}"); }
    }
}
