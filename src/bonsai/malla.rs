//! Lee las mallas que vienen dentro del programa.
use miniz_oxide::inflate::decompress_to_vec;

macro_rules! mallas { ($($n:literal),* $(,)?) => { &[$(($n, include_bytes!(concat!("../../recursos/bonsai/", $n, ".bin")) as &[u8])),*] } }

static ARCHIVOS: &[(&str, &[u8])] = mallas![
    "isla", "agua", "flores", "pez1", "pez2", "pez3", "nube1", "nube2", "arbol0", "arbol1", "arbol2", "arbol3", "arbol4", "arbol5", "arbol6", "arbol7", "arbol8",
    "arbol9", "arbol10", "arbol11", "arbol12", "arbol13", "arbol14", "arbol15", "arbol16", "arbol17", "arbol18", "arbol19", "arbol20",
];

/// Bytes que ocupa cada vértice: posición (4 × i16), normal (4 × i8) y color (4 × u8).
pub const PASO: usize = 16;

pub struct Malla {
    datos: Vec<u8>,
    vertices: usize,
    pub indices: usize,
}

impl Malla {
    pub fn leer(nombre: &str) -> Option<Self> {
        let bruto = ARCHIVOS.iter().find(|a| a.0 == nombre)?.1;
        let datos = decompress_to_vec(bruto).ok()?;
        let n = |o: usize| Some(u32::from_le_bytes(datos.get(o..o + 4)?.try_into().ok()?) as usize);
        let (vertices, indices) = (n(0)?, n(4)?);
        (datos.len() >= 8 + vertices * PASO + indices * 4).then_some(Self { vertices, indices, datos })
    }
    pub fn vertices(&self) -> &[u8] { &self.datos[8..8 + self.vertices * PASO] }
    pub fn caras(&self) -> &[u8] { let o = 8 + self.vertices * PASO; &self.datos[o..o + self.indices * 4] }
    /// En `flores`: cuántos índices hay que dibujar para ver `n` flores.
    pub fn hasta(&self, n: usize) -> usize {
        let o = 8 + self.vertices * PASO + self.indices * 4 + n * 4;
        self.datos.get(o..o + 4).and_then(|b| b.try_into().ok()).map_or(0, |b| u32::from_le_bytes(b) as usize)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn todas_las_mallas_se_leen_y_sus_caras_apuntan_a_vertices_que_existen() {
        for (n, _) in ARCHIVOS {
            let m = Malla::leer(n).unwrap_or_else(|| panic!("no se pudo leer {n}"));
            assert!(m.indices > 0 && m.indices % 3 == 0, "{n}");
            assert!(m.caras().chunks_exact(4).all(|b| (u32::from_le_bytes(b.try_into().unwrap()) as usize) < m.vertices), "{n}");
        }
    }
    #[test]
    fn hay_una_flor_mas_por_cada_entreno() {
        let m = Malla::leer("flores").unwrap();
        assert_eq!(m.hasta(0), 0);
        assert!((1..=30).all(|n| m.hasta(n) > m.hasta(n - 1)));
        assert_eq!(m.hasta(30), m.indices);
    }
}
