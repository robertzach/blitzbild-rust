//! Ranking: gewichtete Summe der Perzentile im Ordner, wie `ranks()` in der macOS-Version,
//! erweitert um die Signale der lokalen Bewertung (Stufe 1).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Messwerte eines Bildes. Fehlende Signale (z. B. ohne Modelle) bleiben `None`
/// und werden beim Gewichten ausgelassen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Signals {
    pub golden: f64,
    pub diagonal: f64,
    #[serde(default)]
    pub aesthetic: Option<f64>,
    #[serde(default)]
    pub sharpness: Option<f64>,
    #[serde(default)]
    pub exposure: Option<f64>,
    /// Gesichter und Augen: 0…1 (1 = alle Augen offen), `None` ohne Gesicht.
    #[serde(default)]
    pub eyes: Option<f64>,
    /// Abzug 0…1 (Augen zu, deutliche Unschärfe), wirkt multiplikativ.
    #[serde(default)]
    pub penalty: f64,
}

/// Gewichte in Prozent (Startwerte laut Phasenplan).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Weights {
    pub composition: f64,
    pub aesthetic: f64,
    pub sharpness: f64,
    pub eyes: f64,
    pub exposure: f64,
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            composition: 25.0,
            aesthetic: 30.0,
            sharpness: 20.0,
            eyes: 15.0,
            exposure: 10.0,
        }
    }
}

/// Perzentil (0…1) jedes Werts innerhalb der Liste; gleiche Werte bekommen das gleiche Perzentil.
pub fn percentiles(values: &[f64]) -> impl Fn(f64) -> f64 + '_ {
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = sorted.len();
    move |v: f64| {
        if n <= 1 {
            return 0.5;
        }
        // erster Index mit diesem Wert
        let i = sorted.partition_point(|x| *x < v);
        i.min(n - 1) as f64 / (n - 1) as f64
    }
}

/// Gesamtscore 0…100 je Bild.
pub fn rank(values: &HashMap<String, Signals>, w: &Weights) -> HashMap<String, i32> {
    let col = |f: &dyn Fn(&Signals) -> Option<f64>| -> Vec<f64> {
        values.values().filter_map(f).collect()
    };
    let golden = col(&|s| Some(s.golden));
    let diagonal = col(&|s| Some(s.diagonal));
    let aesthetic = col(&|s| s.aesthetic);
    let sharp = col(&|s| s.sharpness);
    let expo = col(&|s| s.exposure);
    let eyes = col(&|s| s.eyes);
    let (pg, pd, pa, ps, pe, py) = (
        percentiles(&golden),
        percentiles(&diagonal),
        percentiles(&aesthetic),
        percentiles(&sharp),
        percentiles(&expo),
        percentiles(&eyes),
    );
    values
        .iter()
        .map(|(name, s)| {
            let geometry = (pg(s.golden) + pd(s.diagonal)) / 2.0;
            let mut sum = geometry * w.composition;
            let mut total = w.composition;
            let mut add = |v: Option<f64>, p: &dyn Fn(f64) -> f64, weight: f64| {
                if let Some(v) = v {
                    sum += p(v) * weight;
                    total += weight;
                }
            };
            add(s.aesthetic, &pa, w.aesthetic);
            add(s.sharpness, &ps, w.sharpness);
            add(s.exposure, &pe, w.exposure);
            add(s.eyes, &py, w.eyes);
            let mut overall = if total > 0.0 { sum / total } else { geometry };
            overall *= 1.0 - 0.6 * s.penalty.clamp(0.0, 1.0);
            (name.clone(), (overall * 100.0).round() as i32)
        })
        .collect()
}

/// Kombiniert lokalen Score (0…100) mit LLM-Score (0…100) für Stufe 2.
pub fn combine(local: Option<i32>, llm: Option<i32>, llm_share: f64) -> Option<i32> {
    match (local, llm) {
        (Some(a), Some(b)) => {
            Some((a as f64 * (1.0 - llm_share) + b as f64 * llm_share).round() as i32)
        }
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_only_matches_mac_ranks() {
        let mut m = HashMap::new();
        m.insert(
            "a".into(),
            Signals {
                golden: 1.0,
                diagonal: 1.0,
                ..Default::default()
            },
        );
        m.insert(
            "b".into(),
            Signals {
                golden: 2.0,
                diagonal: 2.0,
                ..Default::default()
            },
        );
        m.insert(
            "c".into(),
            Signals {
                golden: 3.0,
                diagonal: 1.0,
                ..Default::default()
            },
        );
        let r = rank(&m, &Weights::default());
        assert_eq!(r["a"], 0); // golden 0, diagonal 0
        assert_eq!(r["b"], 75); // golden 0.5, diagonal 1.0
        assert_eq!(r["c"], 50); // golden 1.0, diagonal 0
    }

    #[test]
    fn single_image_is_middle() {
        let mut m = HashMap::new();
        m.insert("a".into(), Signals::default());
        assert_eq!(rank(&m, &Weights::default())["a"], 50);
    }

    #[test]
    fn penalty_pushes_down() {
        let mut m = HashMap::new();
        m.insert(
            "a".into(),
            Signals {
                golden: 1.0,
                diagonal: 1.0,
                sharpness: Some(9.0),
                ..Default::default()
            },
        );
        m.insert(
            "b".into(),
            Signals {
                golden: 1.0,
                diagonal: 1.0,
                sharpness: Some(9.0),
                penalty: 1.0,
                ..Default::default()
            },
        );
        m.insert(
            "c".into(),
            Signals {
                golden: 0.0,
                diagonal: 0.0,
                sharpness: Some(1.0),
                ..Default::default()
            },
        );
        let r = rank(&m, &Weights::default());
        assert!(r["b"] < r["a"]);
    }

    #[test]
    fn combine_shares() {
        assert_eq!(combine(Some(40), Some(80), 0.5), Some(60));
        assert_eq!(combine(None, Some(80), 0.5), Some(80));
    }
}
