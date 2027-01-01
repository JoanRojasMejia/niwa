//! Niwa, un organizador personal hecho en Rust con GPUI.
mod bonsai;
mod campo;
mod datos;
mod fechas;
mod piezas;
mod tablero;
mod texto;
mod vistas;

use bonsai::motor::Momento;
use datos::Origen;
use gpui::{prelude::*, *};
use std::time::Instant;
use tablero::{Opciones, Seccion, Tablero};

pub const LETRA: &str = ".AppleSystemUIFontRounded";
actions!(niwa, [Cerrar, CerrarVentana, Minimizar]);

const AYUDA: &str = "Niwa
  --ejemplo             usa datos inventados, sin buscar la app
  --puerto <n>          puerto del servicio de datos en este Mac (4327)
  --hora <momento>      alba, dia, tarde o noche
  --anio <0 a 1>        cuánto ha crecido el bonsái
  --seccion <nombre>    hoy, agenda, trabajo, universidad, salud, metas, paquetes, vision, dinero o inversiones
  --bajar <puntos>      abre la sección desplazada hacia abajo
  --medir               escribe cuánto tarda en abrir y en dibujar, y se cierra";

struct Pedido { origen: Origen, opciones: Opciones, medir: bool }
fn leer_pedido(a: impl Iterator<Item = String>) -> Result<Pedido, String> {
    let mut a = a.peekable();
    let (mut puerto, mut ejemplo, mut o, mut medir) = (None, false, Opciones::default(), false);
    while let Some(x) = a.next() {
        let mut valor = || a.next().ok_or(format!("A {x} le falta un valor"));
        match x.as_str() {
            "--ejemplo" => ejemplo = true,
            "--medir" => medir = true,
            "--puerto" => puerto = Some(valor()?.parse::<u16>().map_err(|_| "El puerto no es un número".to_string())?),
            "--anio" => o.anio = Some(valor()?.parse::<f32>().ok().filter(|n| (0. ..=1.).contains(n)).ok_or("El año va de 0 a 1")?),
            "--hora" => o.hora = Some(match valor()?.as_str() { "alba" => Momento::Alba, "dia" => Momento::Dia, "tarde" => Momento::Tarde, "noche" => Momento::Noche, _ => return Err("La hora es alba, dia, tarde o noche".into()) }),
            "--seccion" => o.seccion = Some(Seccion::de(&valor()?).ok_or("No conozco esa sección")?),
            "--bajar" => o.bajar = valor()?.parse::<f32>().ok().filter(|n| *n >= 0.).ok_or("Lo que se baja es un número")?,
            "--ayuda" | "--help" | "-h" => return Err(AYUDA.into()),
            x if x.starts_with("-psn") => {} // lo agrega el Finder al abrir la app
            x => return Err(format!("No conozco {x}\n\n{AYUDA}")),
        }
    }
    // sin el servicio se ve el ejemplo; si se pidió un puerto, se respeta y avisa
    let origen = match puerto { Some(p) if !ejemplo => Origen::Servicio(p), _ => Origen::Ejemplo };
    if !ejemplo && puerto.is_none() { o.buscar = Some(4327); }
    Ok(Pedido { origen, opciones: o, medir })
}

fn main() {
    let t0 = Instant::now();
    let p = match leer_pedido(std::env::args().skip(1)) { Ok(p) => p, Err(e) => { eprintln!("{e}"); std::process::exit(2) } };
    gpui_platform::application().with_assets(piezas::Recursos).with_quit_mode(QuitMode::LastWindowClosed).run(move |cx: &mut App| {
        cx.bind_keys(campo::teclas());
        cx.bind_keys([KeyBinding::new("cmd-q", Cerrar, None), KeyBinding::new("cmd-w", CerrarVentana, None), KeyBinding::new("cmd-m", Minimizar, None)]);
        cx.on_action(|_: &Cerrar, cx| cx.quit());
        cx.set_menus(vec![Menu::new("Niwa").items([MenuItem::action("Cerrar Niwa", Cerrar)]), Menu::new("Ventana").items([MenuItem::action("Minimizar", Minimizar), MenuItem::action("Cerrar ventana", CerrarVentana)])]);
        let op = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1360.), px(880.)), cx))),
            window_min_size: Some(size(px(980.), px(600.))),
            titlebar: Some(TitlebarOptions { title: Some("Niwa".into()), appears_transparent: true, traffic_light_position: Some(point(px(28.), px(28.))) }),
            ..Default::default()
        };
        cx.open_window(op, move |w, cx| {
            let t = cx.new(|cx| Tablero::nuevo(p.origen, p.opciones, w, cx));
            if p.medir { medir(t0, &t, w, cx); }
            t
        }).detach_and_log_err(cx);
        cx.activate(true);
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
        assert_eq!((p.origen, p.opciones.hora, p.opciones.anio, p.opciones.seccion, p.medir), (Origen::Ejemplo, Some(Momento::Noche), Some(0.5), Some(Seccion::Salud), false));
        assert_eq!((p.opciones.buscar, de("").unwrap().opciones.buscar), (None, Some(4327)));
        assert_eq!(de("--puerto 4999").unwrap().origen, Origen::Servicio(4999));
        for malo in ["--anio 2", "--hora ayer", "--puerto x", "--seccion nada", "--puerto", "--otra"] { assert!(de(malo).is_err(), "{malo}"); }
    }
}
