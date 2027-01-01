# Niwa

*Niwa* (庭) es «jardín» en japonés. Un organizador personal para macOS, hecho en **Rust** con [GPUI](https://gpui.rs), el framework de interfaz del editor Zed. Junta tareas, agenda, trabajo, universidad, salud, metas y dinero, y en la portada tiene un bonsái 3D que crece con el año: brote en enero, en flor en diciembre. Cada día de entrenamiento le suma una flor a la maceta.

![Portada de día](fotos/hoy.png)

| Atardecer, con el árbol joven | Noche, en flor |
| --- | --- |
| ![Atardecer](fotos/tarde.png) | ![Noche](fotos/noche.png) |
| **Salud** | **Inversiones** |
| ![Salud](fotos/salud.png) | ![Inversiones](fotos/inversiones.png) |

Todas las fotos usan datos inventados.

## Probarla

Hace falta un Mac y [Rust](https://rustup.rs).

```bash
cargo run --release -- --ejemplo
```

Arrastra para girar el bonsái; con doble clic o pellizco te acercas. Con `--hora noche`, `--anio 0.3` o `--seccion salud` se abre en otro momento. `--ayuda` muestra el resto.

## Cómo está hecha

- **Interfaz** (`src/tablero.rs`, `src/piezas.rs`, `src/vistas/`): diez secciones en GPUI, sin librería de componentes. Los anillos, las barras y la línea de inversiones se dibujan a mano.
- **Bonsái** (`src/bonsai/`): motor propio en Metal, con sombras, suavizado 4x, agua que deja ver el fondo, tres koi que nadan, nubes y luciérnagas. Dibuja en otro hilo sobre un `CVPixelBuffer` que GPUI muestra sin copiarlo. En reposo va a 30 cuadros por segundo; si la ventana no está activa, se detiene, y respeta la opción de reducir movimiento.
- **Datos** (`src/datos.rs`): los lee de un servicio que corre en el mismo Mac (`127.0.0.1`), con un cliente HTTP pequeño. Los cambios se ven al instante, se guardan en otro hilo y se deshacen si fallan. Sin el servicio, usa el ejemplo.
- **Campo de texto** (`src/campo.rs`): GPUI no trae uno. Parte de su ejemplo oficial; admite tildes, emojis y selección.

El servicio que junta los datos está en Node y no viene aquí. Las formas del bonsái salen de la primera versión, en WebGL: `herramientas/mallas.mjs` las pasa a `recursos/bonsai/`.

## Frente a la versión web

Antes era una página dentro de una ventana WKWebView. Mismo Mac, mismos datos y ventana de 1360 × 880:

| | Web (WKWebView) | Rust (GPUI) |
| --- | --- | --- |
| Hasta ver los datos y el bonsái | 1,0 s | 0,4 s |
| Memoria | 245 MB en 4 procesos | 135 MB en 1 proceso |
| Procesador en reposo, con el bonsái animado | 5,9% | 5,7% |

Los tiempos son la mediana de 4 aperturas alternadas; memoria y procesador, una medición de 12 segundos. No cuentan el servicio de datos. Cambiar de sección toma entre 3 y 15 ms. Se repite con `--medir`.

## Pruebas

```bash
cargo test
```

Cubren fechas, formato de plata, lectura de datos, mallas, el dibujo real en la tarjeta gráfica y la interfaz: recorrer el menú, escribir y marcar una tarea, subir una meta, girar el bonsái.

## Licencia

MIT. `src/campo.rs` parte de un ejemplo de GPUI, con licencia Apache 2.0 (`LICENSE-APACHE`).
