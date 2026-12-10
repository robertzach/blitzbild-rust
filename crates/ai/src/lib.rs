//! KI-Anbindung von Blitzbild.
//!
//! Zwei Anbietertypen:
//! * **OpenAI-kompatibler Endpunkt** (Basis-URL, optionaler Schlüssel, Modell): LM Studio,
//!   Ollama, LiteLLM-Proxy, OpenRouter, OpenAI und alles andere mit `/chat/completions`.
//! * **Anthropic** nativ über die Messages API.
//!
//! Alle Aufrufe sind blockierend und laufen in Hintergrund-Threads der Oberfläche.

pub mod cache;
pub mod client;
pub mod prompts;
pub mod provider;
pub mod verdict;

pub use client::{AiError, Client};
pub use provider::{Kind, Profile};
pub use verdict::{BookVerdict, Verdict};
