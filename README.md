# Niwa

*Niwa* (庭) es «jardín» en japonés. Un organizador personal para macOS, hecho en **Rust** con [GPUI](https://gpui.rs), el framework de interfaz del editor Zed. Junta tareas, agenda, trabajo, universidad, salud, metas y dinero, y en la portada tiene un bonsái 3D que crece con el año: brote en enero, en flor en diciembre. Cada día de entrenamiento le suma una flor a la maceta.

![Portada de día](screenshots/today.png)

| Atardecer, con el árbol joven | Noche, en flor |
| --- | --- |
| ![Atardecer](screenshots/dusk.png) | ![Noche](screenshots/night.png) |
| **Salud** | **Inversiones** |
| ![Salud](screenshots/health.png) | ![Inversiones](screenshots/investments.png) |

Todas las fotos usan datos inventados.

## Probarla

Hace falta un Mac y [Rust](https://rustup.rs).

```bash
cargo run --release -- --sample
```

Arrastra para girar el bonsái; con doble clic o pellizco te acercas. Con `--time night`, `--year 0.3` o `--section health` se abre en otro momento. `--help` muestra el resto.

## Cómo está hecha

- **Interfaz** (`src/dashboard.rs`, `src/widgets.rs`, `src/views/`): diez secciones en GPUI, sin librería de componentes. Los anillos, las barras y la línea de inversiones se dibujan a mano.
- **Bonsái** (`src/bonsai/`): motor propio en Metal, con sombras, suavizado 4x, agua que deja ver el fondo, tres koi que nadan, nubes y luciérnagas. Dibuja en otro hilo sobre un `CVPixelBuffer` que GPUI muestra sin copiarlo. En reposo va a 30 cuadros por segundo; si la ventana no está activa, se detiene, y respeta la opción de reducir movimiento.
- **Datos** (`src/backend/`, `src/data.rs`): guarda todo en archivos JSON del Mac. Lee Jira, Google Calendar, Hevy, los archivos de salud del reloj, precios públicos y notas de finanzas en Markdown, cada uno en su hilo; si uno falla, muestra lo último que leyó y de cuándo es. Los cambios se ven al instante, se guardan en orden y se deshacen si fallan.
- **Sincronización** (`src/backend/sync.rs`): se une con el iPhone por iCloud Drive, sin servidor. Cada aparato escribe solo su archivo y cada dato lleva la hora de su último cambio: gana el más reciente.
- **Campo de texto** (`src/text_field.rs`): GPUI no trae uno. Parte de su ejemplo oficial; admite tildes, emojis y selección.

Las formas del bonsái salen de la primera versión, en WebGL: `tools/meshes.mjs` las pasa a `assets/bonsai/`.

El código está en inglés; los textos de la app y las claves de sus archivos JSON, en español, porque la app del iPhone usa los mismos archivos.

## Con tus datos

Sin configuración, Niwa muestra el ejemplo. Para usar los tuyos, crea `~/Library/Application Support/Niwa/config.json`. Nada es obligatorio: lo que no pongas queda apagado, y sin `data` se guarda ahí mismo.

```json
{
  "name": "Alex",
  "data": "~/Documents/Niwa",
  "jira": { "site": "https://ejemplo.atlassian.net", "secret": "niwa-jira" },
  "calendar": { "secret": "niwa-calendar" },
  "hevy": { "secret": "niwa-hevy" }
}
```

`secret` es el nombre de una contraseña del Llavero de macOS: las llaves nunca van en el archivo. También acepta `cloud` (carpeta de iCloud), `finances`, `purchases` y `watch`. Está explicado en `src/backend/config.rs`.

## Frente a la versión web

Antes era una página dentro de una ventana WKWebView, con un servicio en Node al lado. Mismo Mac, mismos datos y ventana de 1360 × 880:

| | Web (WKWebView) | Rust (GPUI) |
| --- | --- | --- |
| Hasta ver los datos y el bonsái | 1,0 s | 0,4 s |
| Memoria | 245 MB en 4 procesos, sin contar el servicio | 178 MB en 1 proceso, con todo |

Cambiar de sección toma entre 4 y 31 ms. Se repite con `--benchmark`.

## Pruebas

```bash
cargo test
```

Cubren fechas, formato de plata, lectura de cada fuente, sincronización, guardado, mallas, el dibujo real en la tarjeta gráfica y la interfaz: recorrer el menú, agregar y quitar tareas, metas, hábitos y frases, corregir una inversión, girar el bonsái.

## Licencia

MIT. `src/text_field.rs` parte de un ejemplo de GPUI, con licencia Apache 2.0 (`LICENSE-APACHE`).
