//! Antworten der Modelle.

use serde::{Deserialize, Serialize};

/// Einzelbewertung (Schema der macOS-Version).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub composition: i32,
    pub light: i32,
    pub moment: i32,
    pub craft: i32,
    pub reason: String,
}

impl Verdict {
    /// Moment 35 %, Komposition 30 %, Licht 20 %, Ausführung 15 %.
    pub fn score(&self) -> i32 {
        ((self.composition * 30 + self.light * 20 + self.moment * 35 + self.craft * 15) as f64
            / 100.0)
            .round() as i32
    }

    pub fn valid(&self) -> bool {
        !self.reason.trim().is_empty()
            && [self.composition, self.light, self.moment, self.craft]
                .iter()
                .all(|v| (0..=100).contains(v))
    }

    pub fn schema() -> serde_json::Value {
        let n = serde_json::json!({"type": "integer", "minimum": 0, "maximum": 100});
        serde_json::json!({
            "type": "object",
            "properties": {"composition": n, "light": n, "moment": n, "craft": n, "reason": {"type": "string"}},
            "required": ["composition", "light", "moment", "craft", "reason"],
            "additionalProperties": false
        })
    }
}

/// Rangfolge im Variantenvergleich (Bildnummern 1…n, bester zuerst).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BookVerdict {
    pub ranking: Vec<usize>,
    pub reason: String,
}

impl BookVerdict {
    pub fn valid(&self, n: usize) -> bool {
        let mut r = self.ranking.clone();
        r.sort_unstable();
        r == (1..=n).collect::<Vec<_>>() && !self.reason.trim().is_empty()
    }

    pub fn schema() -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {"ranking": {"type": "array", "items": {"type": "integer"}}, "reason": {"type": "string"}},
            "required": ["ranking", "reason"],
            "additionalProperties": false
        })
    }
}

/// Liest das erste JSON-Objekt aus einem Text (auch wenn das Modell Text drumherum schreibt).
pub fn extract_json(text: &str) -> Option<serde_json::Value> {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text.trim())
        && v.is_object()
    {
        return Some(v);
    }
    let a = text.find('{')?;
    let b = text.rfind('}')?;
    if a > b {
        return None;
    }
    serde_json::from_str(&text[a..=b]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn score_weights() {
        let v = Verdict {
            composition: 80,
            light: 60,
            moment: 70,
            craft: 50,
            reason: "x".into(),
        };
        assert_eq!(v.score(), 68); // 24 + 12 + 24.5 + 7.5
    }
    #[test]
    fn json_from_chatter() {
        let v = extract_json("Hier: ```json\n{\"ranking\":[2,1],\"reason\":\"a\"}\n```").unwrap();
        let b: BookVerdict = serde_json::from_value(v).unwrap();
        assert!(b.valid(2));
        assert!(!b.valid(3));
    }
}
