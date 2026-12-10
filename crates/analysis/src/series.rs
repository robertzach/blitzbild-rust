//! Serien und Beinahe-Duplikate: aufeinanderfolgende Bilder (in Dateireihenfolge) mit
//! ähnlichem pHash bilden eine Serie.

use crate::classic::hamming;

/// Abstand, bis zu dem zwei Nachbarbilder zur selben Serie gehören.
pub const SERIES: u32 = 12;
/// Abstand, bis zu dem zwei Bilder praktisch gleich sind.
pub const DUPLICATE: u32 = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// Indizes in die übergebene Liste
    pub members: Vec<usize>,
}

/// Bildet Serien aus einer Liste von pHashes in Dateireihenfolge (`None` = nicht gemessen).
/// Liefert nur Gruppen mit mindestens zwei Bildern.
pub fn groups(hashes: &[Option<u64>]) -> Vec<Group> {
    let mut out = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    for (i, h) in hashes.iter().enumerate() {
        let joins = match (h, current.last().and_then(|&j| hashes[j])) {
            (Some(a), Some(b)) => {
                // mit dem letzten oder dem ersten Bild der Serie vergleichen (Schwenks)
                let first = hashes[current[0]].unwrap_or(b);
                hamming(*a, b) <= SERIES || hamming(*a, first) <= SERIES
            }
            _ => false,
        };
        if !joins {
            if current.len() >= 2 {
                out.push(Group {
                    members: std::mem::take(&mut current),
                });
            }
            current.clear();
        }
        if h.is_some() {
            current.push(i);
        }
    }
    if current.len() >= 2 {
        out.push(Group { members: current });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consecutive_similar_images_form_series() {
        let a = 0xFFFF_0000_FFFF_0000u64;
        let a2 = a ^ 0b111; // 3 Bit Unterschied
        let b = !a;
        let hs = [
            Some(a),
            Some(a2),
            Some(b),
            None,
            Some(b),
            Some(b ^ 1),
            Some(a),
        ];
        let g = groups(&hs);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].members, vec![0, 1]);
        assert_eq!(g[1].members, vec![4, 5]);
    }
}
