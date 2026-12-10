//! Anbieter-Profile (in den Einstellungen gespeichert, Schlüssel separat im Anmeldeinformationsspeicher).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// `/chat/completions` mit Bild als Data-URL
    OpenAiCompatible,
    /// Anthropic Messages API
    Anthropic,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::OpenAiCompatible => "OpenAI-kompatibler Endpunkt",
            Kind::Anthropic => "Anthropic (nativ)",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Stabile ID, zugleich Kontoname im Anmeldeinformationsspeicher.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub base_url: String,
    pub model: String,
    /// Wird ein Schlüssel benötigt? (Bei lokalen Servern meist nicht.)
    #[serde(default)]
    pub key_required: bool,
}

impl Profile {
    fn new(
        id: &str,
        name: &str,
        kind: Kind,
        base_url: &str,
        model: &str,
        key_required: bool,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            base_url: base_url.into(),
            model: model.into(),
            key_required,
        }
    }

    /// Vorgaben laut Phasenplan.
    pub fn defaults() -> Vec<Profile> {
        vec![
            Profile::new(
                "lmstudio",
                "LM Studio",
                Kind::OpenAiCompatible,
                "http://127.0.0.1:1234/v1",
                "qwen/qwen3-vl-4b",
                false,
            ),
            Profile::new(
                "ollama",
                "Ollama",
                Kind::OpenAiCompatible,
                "http://127.0.0.1:11434/v1",
                "qwen2.5vl:7b",
                false,
            ),
            Profile::new(
                "litellm",
                "LiteLLM-Proxy",
                Kind::OpenAiCompatible,
                "http://127.0.0.1:4000/v1",
                "",
                false,
            ),
            Profile::new(
                "openrouter",
                "OpenRouter",
                Kind::OpenAiCompatible,
                "https://openrouter.ai/api/v1",
                "",
                true,
            ),
            Profile::new(
                "openai",
                "OpenAI",
                Kind::OpenAiCompatible,
                "https://api.openai.com/v1",
                "gpt-5.4",
                true,
            ),
            Profile::new(
                "anthropic",
                "Anthropic",
                Kind::Anthropic,
                "https://api.anthropic.com/v1",
                "claude-opus-5-5",
                true,
            ),
        ]
    }

    /// Läuft der Endpunkt auf diesem Rechner? Dann verlassen keine Bilder das Gerät.
    pub fn is_local(&self) -> bool {
        let rest = self.base_url.split("://").nth(1).unwrap_or(&self.base_url);
        let host = rest.split(['/', '?']).next().unwrap_or("");
        let host = if host.starts_with('[') {
            host.split(']').next().unwrap_or("").trim_start_matches('[')
        } else {
            host.rsplit_once(':').map(|(h, _)| h).unwrap_or(host)
        };
        matches!(
            host.to_ascii_lowercase().as_str(),
            "127.0.0.1" | "localhost" | "::1"
        )
    }

    pub fn is_openai(&self) -> bool {
        self.base_url.contains("api.openai.com")
    }

    pub fn endpoint(&self, path: &str) -> String {
        format!(
            "{}/{}",
            self.base_url.trim_end_matches('/'),
            path.trim_start_matches('/')
        )
    }

    /// Kennung für Cache-Schlüssel.
    pub fn signature(&self) -> String {
        format!(
            "{}|{}|{}",
            self.id,
            self.base_url.trim_end_matches('/'),
            self.model.trim()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locality() {
        let mut p = Profile::defaults()[0].clone();
        assert!(p.is_local());
        p.base_url = "http://localhost:11434/v1".into();
        assert!(p.is_local());
        p.base_url = "http://[::1]:4000/v1".into();
        assert!(p.is_local());
        p.base_url = "https://openrouter.ai/api/v1".into();
        assert!(!p.is_local());
        p.base_url = "http://127.0.0.1.evil.com/v1".into();
        assert!(!p.is_local());
        assert_eq!(p.endpoint("/models"), "http://127.0.0.1.evil.com/v1/models");
    }
}
