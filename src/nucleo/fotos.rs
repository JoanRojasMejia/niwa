//! Deja una foto lista para el vision board: derecha, de hasta 1600 puntos, en JPEG y sin los datos que trae la cámara (dónde y cuándo se tomó).
use super::disco;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage, codecs::jpeg::JpegEncoder, imageops::FilterType};
use std::{fs, io::Cursor, path::Path, process::Command, sync::atomic::{AtomicUsize, Ordering}};

const LADO: u32 = 1600;
fn abrir(b: &[u8]) -> Option<DynamicImage> {
    let r = ImageReader::new(Cursor::new(b)).with_guessed_format().ok()?;
    if !matches!(r.format()?, ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP) { return None; }
    let mut d = r.into_decoder().ok()?;
    let o = d.orientation().ok()?;
    let mut i = DynamicImage::from_decoder(d).ok()?;
    i.apply_orientation(o);
    Some(i)
}
/// Las fotos del iPhone (HEIC) y otros formatos los convierte macOS.
fn convertir(f: &Path) -> Option<Vec<u8>> {
    static TURNO: AtomicUsize = AtomicUsize::new(0);
    let t = std::env::temp_dir().join(format!("niwa-{}-{}.jpg", std::process::id(), TURNO.fetch_add(1, Ordering::Relaxed)));
    let bien = Command::new("/usr/bin/sips").args(["-s", "format", "jpeg", "-s", "formatOptions", "best"]).arg(f).arg("--out").arg(&t).output().is_ok_and(|o| o.status.success());
    let b = fs::read(&t).ok().filter(|_| bien);
    let _ = fs::remove_file(&t);
    b
}
pub fn preparar(f: &Path) -> Result<Vec<u8>, String> {
    let b = fs::read(f).map_err(|e| disco::problema(f, &e))?;
    let mut i = abrir(&b).or_else(|| abrir(&convertir(f)?)).ok_or_else(|| format!("No pude usar {}. Prueba con una foto JPG, PNG o HEIC.", f.file_name().unwrap_or_default().to_string_lossy()))?;
    if i.width().max(i.height()) > LADO { i = i.resize(LADO, LADO, FilterType::CatmullRom); }
    let i = i.to_rgba8();
    // lo transparente queda blanco
    let i = RgbImage::from_fn(i.width(), i.height(), |x, y| { let p = i.get_pixel(x, y).0; let a = u32::from(p[3]); image::Rgb([0, 1, 2].map(|c| ((u32::from(p[c]) * a + 255 * (255 - a)) / 255) as u8)) });
    let mut o = Vec::new();
    JpegEncoder::new_with_quality(&mut o, 86).encode_image(&i).map_err(|_| "No pude guardar esa foto.")?;
    Ok(o)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::nucleo::disco::pruebas::Temporal;
    #[test]
    fn achica_y_pinta_de_blanco_lo_transparente() {
        let t = Temporal::nueva("fotos");
        let f = t.0.join("a.png");
        image::RgbaImage::from_fn(2000, 500, |x, _| image::Rgba([200, 0, 0, if x < 1000 { 0 } else { 255 }])).save(&f).unwrap();
        let b = preparar(&f).unwrap();
        let i = image::load_from_memory(&b).unwrap().to_rgb8();
        assert_eq!((i.dimensions(), &b[..3]), ((1600, 400), &[0xff, 0xd8, 0xff][..]));
        assert!(i.get_pixel(100, 200).0.iter().all(|c| *c > 245) && i.get_pixel(1500, 200).0[0] > 180);
        // un formato que solo abre macOS
        let g = t.0.join("b.tiff");
        assert!(Command::new("/usr/bin/sips").args(["-s", "format", "tiff"]).arg(&f).arg("--out").arg(&g).output().unwrap().status.success());
        assert!(preparar(&g).unwrap().starts_with(&[0xff, 0xd8]));
        fs::write(t.0.join("c.jpg"), "no es una foto").unwrap();
        assert!(preparar(&t.0.join("c.jpg")).unwrap_err().contains("c.jpg"));
    }
}
