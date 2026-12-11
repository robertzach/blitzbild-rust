//! Serien und Beinahe-Duplikate: aufeinanderfolgende Bilder (in Dateireihenfolge) mit
//! ähnlichem pHash bilden eine Serie. Je Serie wird ein bestes Bild bestimmt; Bilder,
//! die dem besten praktisch gleichen, gelten als Beinahe-Duplikate.

use crate::classic::hamming;
use serde::{Deserialize, Serialize};

/// Einstellungen der Serienerkennung (in den App-Einstellungen änderbar).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Höchster pHash-Abstand (von 64 Bit), bis zu dem Nachbarbilder zur selben Serie gehören.
    pub series_distance: u32,
    /// Höchster Abstand zum besten Bild, bis zu dem ein Bild als Beinahe-Duplikat gilt.
    pub duplicate_distance: u32,
    /// Auch mit dem ersten Bild der Serie vergleichen (fängt Schwenks ab).
    pub compare_first: bool,
    /// Höchstens so viele Dateien Abstand zwischen zwei Bildern derselben Serie
    /// (1 = nur direkt aufeinanderfolgend).
    pub max_gap: usize,
    /// Wonach das beste Bild einer Serie gewählt wird.
    pub best_by: BestBy,
    /// Bestes Bild je Serie an der Kachel hervorheben.
    pub highlight_best: bool,
    /// Abzug für Beinahe-Duplikate in Punkten (0…100) im lokalen Ranking.
    pub duplicate_penalty: i32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            series_distance: 12,
            duplicate_distance: 5,
            compare_first: true,
            max_gap: 1,
            best_by: BestBy::Score,
            highlight_best: true,
            duplicate_penalty: 15,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BestBy {
    /// Gesamtscore der lokalen Bewertung
    Score,
    Sharpness,
    Aesthetic,
}

impl BestBy {
    pub const ALL: [BestBy; 3] = [BestBy::Score, BestBy::Sharpness, BestBy::Aesthetic];

    pub fn label(self) -> &'static str {
        match self {
            BestBy::Score => "Gesamtscore",
            BestBy::Sharpness => "Schärfe",
            BestBy::Aesthetic => "Ästhetik",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// Indizes in die übergebene Liste
    pub members: Vec<usize>,
}

/// Bildet Serien aus einer Liste von pHashes in Dateireihenfolge (`None` = nicht gemessen).
/// Jedes Bild wird mit den `max_gap` vorherigen gemessenen Bildern verglichen (und mit dem
/// ersten Bild von deren Serie); ähnliche Bilder werden zusammengefasst.
/// Liefert nur Gruppen mit mindestens zwei Bildern, sortiert nach dem ersten Bild.
pub fn groups(hashes: &[Option<u64>], cfg: &Config) -> Vec<Group> {
    let n = hashes.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    // kleinstes Mitglied je Wurzel = erstes Bild der Serie
    let mut first: Vec<usize> = (0..n).collect();
    let max_gap = cfg.max_gap.max(1);
    let mut measured: Vec<usize> = Vec::new();
    for (i, h) in hashes.iter().enumerate() {
        let Some(a) = h else { continue };
        let near = |j: usize| hashes[j].is_some_and(|b| hamming(*a, b) <= cfg.series_distance);
        let window: Vec<usize> = measured.iter().rev().take(max_gap).copied().collect();
        for j in window {
            let rj = root(&mut parent, j);
            let ri = root(&mut parent, i);
            if ri == rj {
                continue;
            }
            if near(j) || (cfg.compare_first && near(first[rj])) {
                parent[ri] = rj;
                first[rj] = first[rj].min(first[ri]);
            }
        }
        measured.push(i);
    }
    let mut by_root: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for &i in &measured {
        let r = root(&mut parent, i);
        by_root.entry(r).or_default().push(i);
    }
    let mut out: Vec<Group> = by_root
        .into_values()
        .filter(|m| m.len() >= 2)
        .map(|members| Group { members })
        .collect();
    out.sort_by_key(|g| g.members[0]);
    out
}

/// Ergebnis je Bild.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Membership {
    /// Nummer der Serie (ab 1)
    pub series: usize,
    /// Anzahl Bilder der Serie
    pub size: usize,
    /// bestes Bild der Serie
    pub best: bool,
    /// Beinahe-Duplikat des besten Bilds
    pub duplicate: bool,
}

/// Serien bilden und je Serie das beste Bild bestimmen. `rating(i)` liefert den Wert,
/// nach dem gewählt wird (höher ist besser); bei Gleichstand gewinnt das frühere Bild.
pub fn analyze(
    hashes: &[Option<u64>],
    cfg: &Config,
    rating: impl Fn(usize) -> Option<f64>,
) -> Vec<Option<Membership>> {
    let mut out = vec![None; hashes.len()];
    for (k, g) in groups(hashes, cfg).into_iter().enumerate() {
        let Some(&best) = g.members.iter().max_by(|&&a, &&b| {
            let (ra, rb) = (rating(a).unwrap_or(f64::MIN), rating(b).unwrap_or(f64::MIN));
            ra.partial_cmp(&rb)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.cmp(&a))
        }) else {
            continue;
        };
        let best_hash = hashes[best].unwrap_or_default();
        for &i in &g.members {
            let duplicate = i != best
                && hashes[i].is_some_and(|h| hamming(h, best_hash) <= cfg.duplicate_distance);
            out[i] = Some(Membership {
                series: k + 1,
                size: g.members.len(),
                best: i == best,
                duplicate,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u64 = 0xFFFF_0000_FFFF_0000;

    #[test]
    fn consecutive_similar_images_form_series() {
        let a2 = A ^ 0b111; // 3 Bit Unterschied
        let b = !A;
        let hs = [
            Some(A),
            Some(a2),
            Some(b),
            None,
            Some(b),
            Some(b ^ 1),
            Some(A),
        ];
        let g = groups(&hs, &Config::default());
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].members, vec![0, 1]);
        // eine fehlende Messung unterbricht die Serie nicht
        assert_eq!(g[1].members, vec![2, 4, 5]);
    }

    #[test]
    fn gap_allows_interrupted_series() {
        let b = !A;
        let hs = [Some(A), Some(b), Some(A ^ 1)];
        assert!(groups(&hs, &Config::default()).is_empty());
        let cfg = Config {
            max_gap: 2,
            ..Default::default()
        };
        assert_eq!(groups(&hs, &cfg)[0].members, vec![0, 2]);
    }

    #[test]
    fn stricter_distance_splits() {
        let hs = [Some(A), Some(A ^ 0xFF)]; // 8 Bit
        assert_eq!(groups(&hs, &Config::default()).len(), 1);
        let cfg = Config {
            series_distance: 6,
            ..Default::default()
        };
        assert!(groups(&hs, &cfg).is_empty());
    }

    #[test]
    fn best_and_duplicates() {
        // 0 und 1 fast gleich, 2 in derselben Serie, aber deutlich anders
        let hs = [Some(A), Some(A ^ 0b11), Some(A ^ 0xFF)];
        let scores = [50.0, 70.0, 40.0];
        let m: Vec<Membership> = analyze(&hs, &Config::default(), |i| Some(scores[i]))
            .into_iter()
            .map(Option::unwrap)
            .collect();
        assert!(m[1].best && !m[0].best && !m[2].best);
        assert!(m[0].duplicate, "2 Bit vom besten");
        assert!(!m[2].duplicate, "8 Bit vom besten");
        assert!(m.iter().all(|x| x.series == 1 && x.size == 3));
    }
}
