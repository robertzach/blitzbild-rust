//! HTTP-Aufrufe der Anbieter (ohne Weiterleitungen, damit Schlüssel nicht umgeleitet werden).

use crate::prompts;
use crate::provider::{Kind, Profile};
use crate::verdict::{BookVerdict, Verdict, extract_json};
use base64::Engine;
use serde_json::{Value, json};
use std::time::Duration;

pub const ANTHROPIC_VERSION: &str = "2026-10-21";

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("Hinterlege einen API-Schlüssel für {0} in den Einstellungen.")]
    MissingKey(String),
    #[error("Kein Modell eingetragen. Wähle in den Einstellungen ein Bildmodell.")]
    MissingModel,
    #[error("{0} antwortet nicht. Prüfe Adresse, Server und Netzwerk. ({1})")]
    Unreachable(String, String),
    #[error("{0}")]
    Http(String),
    #[error(
        "Die KI-Antwort enthält keine vollständige Bewertung. Du kannst die Analyse fortsetzen."
    )]
    Incomplete,
    #[error("Das Modell hat die Anfrage abgelehnt.")]
    Refused,
}

pub type Result<T> = std::result::Result<T, AiError>;

pub struct Client {
    agent: ureq::Agent,
    quick: ureq::Agent,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

fn agent(timeout: Duration) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent("Blitzbild")
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::Rustls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn status_message(profile: &Profile, status: u16, body: &str) -> String {
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.pointer("/message"))
                .or_else(|| v.pointer("/error"))
                .and_then(|m| m.as_str().map(str::to_string))
        })
        .unwrap_or_default();
    let quota = body.contains("insufficient_quota") || body.contains("credit balance");
    let base = match status {
        401 | 403 => {
            "Der API-Schlüssel ist ungültig, abgelaufen oder hat keinen Zugriff.".to_string()
        }
        402 => {
            "Kein verfügbares Guthaben beim Anbieter. Bereits bewertete Bilder sind gespeichert."
                .to_string()
        }
        429 if quota => {
            "Kein verfügbares API-Guthaben. Bereits bewertete Bilder sind gespeichert.".to_string()
        }
        429 => "Zu viele Anfragen. Warte kurz und setze die Analyse dann fort.".to_string(),
        404 => "Endpunkt oder Modell nicht gefunden. Prüfe Basis-URL und Modell.".to_string(),
        300..=399 => "Der Endpunkt leitet weiter. Trage die endgültige Basis-URL ein.".to_string(),
        _ => format!(
            "{} meldet HTTP {status}. Prüfe Modell, Zugang und Kontingent.",
            profile.name
        ),
    };
    if detail.is_empty() {
        base
    } else {
        format!("{base} ({detail})")
    }
}

fn data_url(jpeg: &[u8]) -> String {
    format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(jpeg)
    )
}

impl Client {
    pub fn new() -> Self {
        Self {
            agent: agent(Duration::from_secs(240)),
            quick: agent(Duration::from_secs(15)),
        }
    }

    fn get(&self, profile: &Profile, key: Option<&str>, path: &str) -> Result<(u16, String)> {
        let mut req = self.quick.get(profile.endpoint(path));
        req = match profile.kind {
            Kind::Anthropic => req
                .header("x-api-key", key.unwrap_or(""))
                .header("anthropic-version", ANTHROPIC_VERSION),
            Kind::OpenAiCompatible => match key {
                Some(k) if !k.is_empty() => req.header("Authorization", &format!("Bearer {k}")),
                _ => req,
            },
        };
        let mut resp = req
            .call()
            .map_err(|e| AiError::Unreachable(profile.name.clone(), e.to_string()))?;
        let status = resp.status().as_u16();
        let body = resp.body_mut().read_to_string().unwrap_or_default();
        Ok((status, body))
    }

    fn post(
        &self,
        profile: &Profile,
        key: Option<&str>,
        path: &str,
        body: &Value,
    ) -> Result<(u16, String)> {
        let mut req = self
            .agent
            .post(profile.endpoint(path))
            .header("Content-Type", "application/json");
        req = match profile.kind {
            Kind::Anthropic => req
                .header("x-api-key", key.unwrap_or(""))
                .header("anthropic-version", ANTHROPIC_VERSION),
            Kind::OpenAiCompatible => match key {
                Some(k) if !k.is_empty() => req.header("Authorization", &format!("Bearer {k}")),
                _ => req,
            },
        };
        let mut resp = req
            .send_json(body)
            .map_err(|e| AiError::Unreachable(profile.name.clone(), e.to_string()))?;
        let status = resp.status().as_u16();
        let text = resp
            .body_mut()
            .with_config()
            .limit(32 * 1024 * 1024)
            .read_to_string()
            .unwrap_or_default();
        Ok((status, text))
    }

    fn check_key(profile: &Profile, key: Option<&str>) -> Result<()> {
        if profile.key_required && key.map(str::is_empty).unwrap_or(true) {
            return Err(AiError::MissingKey(profile.name.clone()));
        }
        Ok(())
    }

    /// Modelle des Endpunkts (`/models`).
    pub fn list_models(&self, profile: &Profile, key: Option<&str>) -> Result<Vec<String>> {
        Self::check_key(profile, key)?;
        let path = if profile.kind == Kind::Anthropic {
            "models?limit=1000"
        } else {
            "models"
        };
        let (status, body) = self.get(profile, key, path)?;
        if status != 200 {
            return Err(AiError::Http(status_message(profile, status, &body)));
        }
        let v: Value = serde_json::from_str(&body)
            .map_err(|_| AiError::Http("Modellliste nicht lesbar.".into()))?;
        let list = v
            .get("data")
            .or_else(|| v.get("models"))
            .and_then(|d| d.as_array())
            .cloned()
            .unwrap_or_default();
        let mut ids: Vec<String> = list
            .iter()
            .filter_map(|m| {
                m.get("id")
                    .or_else(|| m.get("name"))
                    .and_then(|i| i.as_str())
                    .map(str::to_string)
            })
            .collect();
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    /// Verbindung testen: Modellliste, Modell vorhanden, Bild wird angenommen.
    pub fn test(&self, profile: &Profile, key: Option<&str>) -> Result<String> {
        if profile.model.trim().is_empty() {
            return Err(AiError::MissingModel);
        }
        let models = self.list_models(profile, key)?;
        let listed = models.iter().any(|m| m == profile.model.trim());
        // Kleines Testbild: 16×16 grau
        let probe = tiny_jpeg();
        let answer = self.ask_json(
            profile,
            key,
            "Beschreibe das Bild. Antworte als JSON mit dem Feld reason.",
            "Welche Farbe hat dieses Bild?",
            &probe,
            "probe",
            json!({"type":"object","properties":{"reason":{"type":"string"}},"required":["reason"],"additionalProperties":false}),
            400,
        )?;
        let reason = answer
            .get("reason")
            .and_then(|r| r.as_str())
            .unwrap_or("")
            .to_string();
        let mut msg = format!("Verbindung steht. {} Modelle verfügbar.", models.len());
        if !listed {
            msg.push_str(" Hinweis: Das eingetragene Modell steht nicht in der Modellliste, hat aber geantwortet.");
        }
        msg.push_str(" Bildeingabe funktioniert");
        if !reason.is_empty() {
            msg.push_str(&format!(
                " (Antwort: „{}“)",
                reason.chars().take(60).collect::<String>()
            ));
        }
        msg.push('.');
        Ok(msg)
    }

    /// Einzelbild bewerten.
    pub fn review(&self, profile: &Profile, key: Option<&str>, jpeg: &[u8]) -> Result<Verdict> {
        let v = self.ask_json(
            profile,
            key,
            prompts::RUBRIC,
            "Bewerte dieses Bild.",
            jpeg,
            "photo_review",
            Verdict::schema(),
            2200,
        )?;
        let verdict: Verdict = serde_json::from_value(v).map_err(|_| AiError::Incomplete)?;
        if verdict.valid() {
            Ok(verdict)
        } else {
            Err(AiError::Incomplete)
        }
    }

    /// Varianten auf einem nummerierten Kontaktbogen vergleichen.
    pub fn compare(
        &self,
        profile: &Profile,
        key: Option<&str>,
        sheet: &[u8],
        goal: &str,
        n: usize,
    ) -> Result<BookVerdict> {
        let v = self.ask_json(
            profile,
            key,
            &prompts::comparison(goal),
            "Vergleiche diese Varianten.",
            sheet,
            "book_comparison",
            BookVerdict::schema(),
            2200,
        )?;
        let b: BookVerdict = serde_json::from_value(v).map_err(|_| {
            AiError::Http(
                "Das Modell hat keine vollständige Rangfolge geliefert. Bitte erneut vergleichen."
                    .into(),
            )
        })?;
        if b.valid(n) {
            Ok(b)
        } else {
            Err(AiError::Http(
                "Das Modell hat keine vollständige Rangfolge geliefert. Bitte erneut vergleichen."
                    .into(),
            ))
        }
    }

    /// Ein Bild mit Anweisung schicken und ein JSON-Objekt zurückbekommen.
    #[allow(clippy::too_many_arguments)]
    fn ask_json(
        &self,
        profile: &Profile,
        key: Option<&str>,
        system: &str,
        user: &str,
        jpeg: &[u8],
        schema_name: &str,
        schema: Value,
        max_tokens: u32,
    ) -> Result<Value> {
        Self::check_key(profile, key)?;
        if profile.model.trim().is_empty() {
            return Err(AiError::MissingModel);
        }
        let model = profile.model.trim();
        match profile.kind {
            Kind::Anthropic => {
                let b64 = base64::engine::general_purpose::STANDARD.encode(jpeg);
                let body = json!({
                    "model": model,
                    "max_tokens": max_tokens.max(4000),
                    "system": system,
                    "output_config": {"effort": "low", "format": {"type": "json_schema", "schema": schema}},
                    "messages": [{"role": "user", "content": [
                        {"type": "image", "source": {"type": "base64", "media_type": "image/jpeg", "data": b64}},
                        {"type": "text", "text": user}
                    ]}]
                });
                let (status, text) = self.post(profile, key, "messages", &body)?;
                if status != 200 {
                    return Err(AiError::Http(status_message(profile, status, &text)));
                }
                let v: Value = serde_json::from_str(&text).map_err(|_| AiError::Incomplete)?;
                if v.get("stop_reason").and_then(|s| s.as_str()) == Some("refusal") {
                    return Err(AiError::Refused);
                }
                let out: String = v
                    .get("content")
                    .and_then(|c| c.as_array())
                    .map(|blocks| {
                        blocks
                            .iter()
                            .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("text"))
                            .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                            .collect::<Vec<_>>()
                            .join("")
                    })
                    .unwrap_or_default();
                extract_json(&out).ok_or(AiError::Incomplete)
            }
            Kind::OpenAiCompatible => {
                let openai = profile.is_openai();
                let messages = json!([
                    {"role": "system", "content": format!("{system}{}", prompts::JSON_ONLY)},
                    {"role": "user", "content": [
                        {"type": "image_url", "image_url": {"url": data_url(jpeg)}},
                        {"type": "text", "text": user}
                    ]}
                ]);
                let mut body = json!({"model": model, "messages": messages});
                if openai {
                    body["max_completion_tokens"] = json!(max_tokens.max(4000));
                } else {
                    body["max_tokens"] = json!(max_tokens);
                    body["temperature"] = json!(0.2);
                }
                body["response_format"] = json!({"type": "json_schema", "json_schema": {"name": schema_name, "strict": true, "schema": schema}});
                let (mut status, mut text) = self.post(profile, key, "chat/completions", &body)?;
                if status == 400 || status == 422 {
                    // Manche Server kennen response_format/json_schema oder temperature nicht: ohne erneut versuchen.
                    let obj = body.as_object_mut().unwrap();
                    obj.remove("response_format");
                    obj.remove("temperature");
                    (status, text) = self.post(profile, key, "chat/completions", &body)?;
                }
                if status != 200 {
                    return Err(AiError::Http(status_message(profile, status, &text)));
                }
                let v: Value = serde_json::from_str(&text).map_err(|_| AiError::Incomplete)?;
                let msg = v.pointer("/choices/0/message");
                if msg
                    .and_then(|m| m.get("refusal"))
                    .and_then(|r| r.as_str())
                    .is_some_and(|r| !r.is_empty())
                {
                    return Err(AiError::Refused);
                }
                let content = msg
                    .and_then(|m| m.get("content"))
                    .and_then(|c| c.as_str())
                    .unwrap_or("");
                extract_json(content).ok_or(AiError::Incomplete)
            }
        }
    }
}

/// 16×16 graues JPEG für den Verbindungstest.
fn tiny_jpeg() -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode("/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/wAALCAAQABABAREA/8QAFQABAQAAAAAAAAAAAAAAAAAAAAf/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/9oACAEBAAA/AKp//9k=")
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_image_decodes() {
        assert_eq!(&tiny_jpeg()[..2], &[0xFF, 0xD8]);
    }
    #[test]
    fn local_server_unreachable_is_reported() {
        let mut p = Profile::defaults()[0].clone();
        p.base_url = "http://127.0.0.1:9/v1".into();
        let c = Client::new();
        match c.list_models(&p, None) {
            Err(AiError::Unreachable(name, _)) => assert_eq!(name, "LM Studio"),
            other => panic!("{other:?}"),
        }
    }
}

#[cfg(test)]
mod mock {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    /// Minimaler HTTP-Server: beantwortet `n` Anfragen mit `reply(Pfad, Body)` und gibt die Bodies zurück.
    fn serve(
        n: usize,
        reply: fn(&str, &str) -> (u16, String),
    ) -> (String, std::thread::JoinHandle<Vec<(String, String)>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let mut seen = vec![];
            for _ in 0..n {
                let (mut s, _) = l.accept().unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
                let mut len = 0;
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; len];
                r.read_exact(&mut body).unwrap();
                let body = String::from_utf8(body).unwrap();
                let (status, out) = reply(&path, &body);
                write!(s, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).unwrap();
                seen.push((path, body));
            }
            seen
        });
        (url, h)
    }

    #[test]
    fn openai_compatible_review_with_fallback() {
        let (url, h) = serve(2, |_, body| {
            if body.contains("response_format") {
                (
                    400,
                    r#"{"error":{"message":"response_format not supported"}}"#.into(),
                )
            } else {
                let content = r#"Klar: {\"composition\":70,\"light\":60,\"moment\":80,\"craft\":50,\"reason\":\"Starker Blick.\"}"#;
                (
                    200,
                    format!(r#"{{"choices":[{{"message":{{"content":"{content}"}}}}]}}"#),
                )
            }
        });
        let mut p = Profile::defaults()[0].clone();
        p.base_url = url;
        let v = Client::new().review(&p, None, &tiny_jpeg()).unwrap();
        assert_eq!(v.moment, 80);
        let seen = h.join().unwrap();
        assert_eq!(seen[0].0, "/v1/chat/completions");
        assert!(seen[0].1.contains("data:image/jpeg;base64,"));
        assert!(!seen[1].1.contains("response_format"));
    }

    #[test]
    fn anthropic_compare() {
        let (url, h) = serve(1, |_, _| {
            (200, r#"{"stop_reason":"end_turn","content":[{"type":"thinking","thinking":""},{"type":"text","text":"{\"ranking\":[2,1,3],\"reason\":\"Zwei hat den Moment.\"}"}]}"#.into())
        });
        let mut p = Profile::defaults()[5].clone();
        p.base_url = url;
        let b = Client::new()
            .compare(&p, Some("k"), &tiny_jpeg(), "Ruhe", 3)
            .unwrap();
        assert_eq!(b.ranking, vec![2, 1, 3]);
        let seen = h.join().unwrap();
        assert_eq!(seen[0].0, "/v1/messages");
        let body: Value = serde_json::from_str(&seen[0].1).unwrap();
        assert_eq!(body["output_config"]["format"]["type"], "json_schema");
        assert_eq!(body["messages"][0]["content"][0]["type"], "image");
    }

    #[test]
    fn missing_key_and_http_errors() {
        let p = Profile::defaults()[5].clone();
        assert!(matches!(
            Client::new().review(&p, None, &tiny_jpeg()),
            Err(AiError::MissingKey(_))
        ));
        let (url, h) = serve(1, |_, _| {
            (401, r#"{"error":{"message":"invalid x-api-key"}}"#.into())
        });
        let mut p = p;
        p.base_url = url;
        let err = Client::new()
            .list_models(&p, Some("bad"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("ungültig"), "{err}");
        h.join().unwrap();
    }
}
