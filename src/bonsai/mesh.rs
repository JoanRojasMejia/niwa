//! Reads the meshes embedded in the binary.
use miniz_oxide::inflate::decompress_to_vec;

macro_rules! meshes { ($($n:literal),* $(,)?) => { &[$(($n, include_bytes!(concat!("../../assets/bonsai/", $n, ".bin")) as &[u8])),*] } }

static FILES: &[(&str, &[u8])] = meshes![
    "island", "water", "flowers", "fish1", "fish2", "fish3", "cloud1", "cloud2", "tree0", "tree1", "tree2", "tree3", "tree4", "tree5", "tree6", "tree7", "tree8",
    "tree9", "tree10", "tree11", "tree12", "tree13", "tree14", "tree15", "tree16", "tree17", "tree18", "tree19", "tree20",
];

/// Bytes per vertex: position (4 × i16), normal (4 × i8) and color (4 × u8).
pub const STRIDE: usize = 16;

pub struct Mesh {
    data: Vec<u8>,
    vertices: usize,
    pub indices: usize,
}

impl Mesh {
    pub fn read(name: &str) -> Option<Self> {
        let raw = FILES.iter().find(|a| a.0 == name)?.1;
        let data = decompress_to_vec(raw).ok()?;
        let n = |o: usize| Some(u32::from_le_bytes(data.get(o..o + 4)?.try_into().ok()?) as usize);
        let (vertices, indices) = (n(0)?, n(4)?);
        (data.len() >= 8 + vertices * STRIDE + indices * 4).then_some(Self { vertices, indices, data })
    }
    pub fn vertices(&self) -> &[u8] { &self.data[8..8 + self.vertices * STRIDE] }
    pub fn faces(&self) -> &[u8] { let o = 8 + self.vertices * STRIDE; &self.data[o..o + self.indices * 4] }
    /// For `flowers`: how many indices to draw to show `n` flowers.
    pub fn index_count(&self, n: usize) -> usize {
        let o = 8 + self.vertices * STRIDE + self.indices * 4 + n * 4;
        self.data.get(o..o + 4).and_then(|b| b.try_into().ok()).map_or(0, |b| u32::from_le_bytes(b) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_mesh_loads_and_its_indices_are_valid() {
        for (n, _) in FILES {
            let m = Mesh::read(n).unwrap_or_else(|| panic!("could not read {n}"));
            assert!(m.indices > 0 && m.indices % 3 == 0, "{n}");
            assert!(m.faces().chunks_exact(4).all(|b| (u32::from_le_bytes(b.try_into().unwrap()) as usize) < m.vertices), "{n}");
        }
    }
    #[test]
    fn one_more_flower_per_workout() {
        let m = Mesh::read("flowers").unwrap();
        assert_eq!(m.index_count(0), 0);
        assert!((1..=30).all(|n| m.index_count(n) > m.index_count(n - 1)));
        assert_eq!(m.index_count(30), m.indices);
    }
}
