//! Natürliche Sortierung von Dateinamen ("IMG_2" vor "IMG_10"), ohne Groß-/Kleinschreibung,
//! wie `localizedStandardCompare` in der macOS-Version.

use std::cmp::Ordering;

enum Chunk<'a> {
    Text(&'a str),
    Number(&'a str),
}

fn chunks(s: &str) -> Vec<Chunk<'_>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut digit: Option<bool> = None;
    for (i, c) in s.char_indices() {
        let d = c.is_ascii_digit();
        match digit {
            Some(prev) if prev != d => {
                out.push(if prev {
                    Chunk::Number(&s[start..i])
                } else {
                    Chunk::Text(&s[start..i])
                });
                start = i;
            }
            _ => {}
        }
        digit = Some(d);
    }
    if let Some(d) = digit {
        out.push(if d {
            Chunk::Number(&s[start..])
        } else {
            Chunk::Text(&s[start..])
        });
    }
    out
}

/// Vergleicht zwei Namen natürlich.
pub fn compare(a: &str, b: &str) -> Ordering {
    let (ca, cb) = (chunks(a), chunks(b));
    for (x, y) in ca.iter().zip(cb.iter()) {
        let ord = match (x, y) {
            (Chunk::Number(p), Chunk::Number(q)) => {
                let p2 = p.trim_start_matches('0');
                let q2 = q.trim_start_matches('0');
                p2.len()
                    .cmp(&q2.len())
                    .then_with(|| p2.cmp(q2))
                    .then_with(|| p.len().cmp(&q.len()))
            }
            (Chunk::Text(p), Chunk::Text(q)) => {
                let pl = p.to_lowercase();
                let ql = q.to_lowercase();
                pl.cmp(&ql)
            }
            (Chunk::Number(_), Chunk::Text(_)) => Ordering::Less,
            (Chunk::Text(_), Chunk::Number(_)) => Ordering::Greater,
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    ca.len().cmp(&cb.len()).then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::compare;
    #[test]
    fn numbers_sort_naturally() {
        let mut v = vec![
            "IMG_10.jpg",
            "img_2.jpg",
            "IMG_1.jpg",
            "a.jpg",
            "IMG_02.jpg",
        ];
        v.sort_by(|a, b| compare(a, b));
        assert_eq!(
            v,
            vec![
                "a.jpg",
                "IMG_1.jpg",
                "img_2.jpg",
                "IMG_02.jpg",
                "IMG_10.jpg"
            ]
        );
    }
}
