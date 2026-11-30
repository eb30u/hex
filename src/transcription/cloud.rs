//! Opt-in API dictation. Provider profiles are independent of local model IDs.
//! Only completed dictations enter this module; meetings and /transcriptions do not.

mod protocol;
mod rotation;
#[cfg(test)]
mod tests;

use std::sync::{LazyLock, RwLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use transcribe_cpp::CancelToken;

pub const MAX_KEYS: usize = 100;
pub const MAX_PROFILES: usize = 100;
const BUDGET: Duration = Duration::from_secs(120);
const ATTEMPT: Duration = Duration::from_secs(40);
const MAX_ATTEMPTS: usize = 3;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    Gemini,
    OpenAi,
}

impl Provider {
    pub fn endpoint(self) -> &'static str {
        match self {
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Self::OpenAi => "https://api.openai.com/v1",
        }
    }
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub provider: Provider,
    /// API base URL, including its version, without a resource suffix.
    pub endpoint: String,
    pub model: String,
    /// Optional ISO language code; empty means automatic detection.
    #[serde(default)]
    pub language: String,
    pub api_keys: Vec<String>,
}

impl std::fmt::Debug for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Profile")
            .field("provider", &self.provider)
            .field("keys", &self.api_keys.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct Settings {
    pub selected: Option<String>,
    pub profiles: Vec<Profile>,
}

impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Saved {
            selected: Option<String>,
            profiles: Vec<Profile>,
        }
        // Preserve normal settings recovery without ever printing a malformed
        // credential as part of serde's error message.
        let saved = Saved::deserialize(deserializer)
            .map_err(|_| serde::de::Error::custom("Invalid API speech model settings"))?;
        let settings = Self {
            selected: saved.selected,
            profiles: saved.profiles,
        };
        settings.validate().map_err(serde::de::Error::custom)?;
        Ok(settings)
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.profiles.len() > MAX_PROFILES {
            return Err("At most 100 API models are allowed");
        }
        let mut ids = std::collections::HashSet::new();
        for profile in &self.profiles {
            profile.validate()?;
            if !ids.insert(&profile.id) {
                return Err("API model IDs must be unique");
            }
        }
        if self.selected.as_ref().is_some_and(|id| !ids.contains(id)) {
            return Err("Choose a saved API model");
        }
        Ok(())
    }
}

impl Profile {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !identifier(&self.id) || self.name.trim().is_empty() || self.name.len() > 160 {
            return Err("Enter a model name and a valid ID");
        }
        let valid_model = match self.provider {
            Provider::Gemini => identifier(&self.model),
            Provider::OpenAi => {
                !self.model.is_empty()
                    && self.model.len() <= 160
                    && self
                        .model
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b))
            }
        };
        if !valid_model {
            return Err("Enter the provider's model ID");
        }
        let url =
            url::Url::parse(&self.endpoint).map_err(|_| "Enter a valid HTTPS API base URL")?;
        if url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("Use an HTTPS API base URL without credentials or query parameters");
        }
        if self.endpoint.len() > 2048 {
            return Err("API base URL is too long");
        }
        if self.language.len() > 24
            || !self
                .language
                .bytes()
                .all(|b| b.is_ascii_alphabetic() || b == b'-')
        {
            return Err("Use a language code such as fa or leave it empty");
        }
        if self.api_keys.is_empty() || self.api_keys.len() > MAX_KEYS {
            return Err("Add between 1 and 100 API keys");
        }
        let mut unique = std::collections::HashSet::new();
        for key in &self.api_keys {
            if key.is_empty() || key.len() > 1024 || !key.bytes().all(|b| (33..=126).contains(&b)) {
                return Err("API keys must contain only visible ASCII characters");
            }
            if !unique.insert(key) {
                return Err("Remove duplicate API keys");
            }
        }
        Ok(())
    }
}

fn identifier(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 160
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

#[derive(Default)]
struct Runtime {
    enabled: bool,
    settings: Settings,
}

impl Runtime {
    fn permits(&self, profile: &Profile) -> bool {
        self.enabled
            && self.settings.selected.as_ref() == Some(&profile.id)
            && self.settings.profiles.iter().any(|saved| saved == profile)
    }
}

static RUNTIME: LazyLock<RwLock<Runtime>> = LazyLock::new(Default::default);

pub fn apply(settings: &crate::app_settings::AppSettings) {
    let enabled =
        crate::labs::Feature::CloudStt.enabled_under(settings, crate::policy::Policy::current());
    let mut runtime = RUNTIME.write().unwrap_or_else(|e| e.into_inner());
    runtime.enabled = enabled;
    runtime.settings = settings.cloud_stt.clone();
}

/// True even for a broken selection: it must fail explicitly, never silently
/// switch to a different provider or send audio the user did not opt into.
pub fn selected() -> bool {
    if !crate::labs::cloud_stt() {
        return false;
    }
    let runtime = RUNTIME.read().unwrap_or_else(|e| e.into_inner());
    runtime.enabled && runtime.settings.selected.is_some()
}

pub fn profile() -> Result<Option<Profile>, String> {
    if !crate::labs::cloud_stt() {
        return Ok(None);
    }
    let runtime = RUNTIME.read().unwrap_or_else(|e| e.into_inner());
    if !runtime.enabled {
        return Ok(None);
    }
    let Some(id) = &runtime.settings.selected else {
        return Ok(None);
    };
    let profile = runtime
        .settings
        .profiles
        .iter()
        .find(|p| &p.id == id)
        .ok_or("Choose a saved API model")?;
    profile.validate()?;
    Ok(Some(profile.clone()))
}

/// Output processing must use the API profile's language, including auto,
/// rather than a previously selected local model's language.
pub fn language_or(local: String) -> String {
    match profile() {
        Ok(Some(profile)) if !profile.language.is_empty() => profile.language,
        Ok(Some(_)) => "auto".into(),
        _ => local,
    }
}

fn authorized(profile: &Profile) -> bool {
    if !crate::labs::cloud_stt() {
        return false;
    }
    let runtime = RUNTIME.read().unwrap_or_else(|e| e.into_inner());
    runtime.permits(profile)
}

pub fn transcribe(
    profile: &Profile,
    samples: &[f32],
    cancel: &CancelToken,
) -> Result<String, String> {
    // Recheck the opt-in at the point of upload, including queued jobs.
    if !authorized(profile) {
        return Err("API speech models was turned off before this dictation ran".into());
    }
    profile.validate()?;
    if samples.is_empty() {
        return Ok(String::new());
    }
    let payload = protocol::payload(profile, samples)?;
    let deadline = Instant::now() + BUDGET;
    let mut tried = Vec::new();
    let mut last = "All API keys are cooling down; try again later".to_string();
    for _ in 0..MAX_ATTEMPTS.min(profile.api_keys.len()) {
        if !authorized(profile) {
            return Err("API speech model settings changed before this upload".into());
        }
        if cancel.is_cancelled() {
            return Err("transcription was abandoned".into());
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let Some(key) = rotation::take(profile, &tried) else {
            break;
        };
        tried.push(key);
        match protocol::exchange(profile, key, &payload, remaining.min(ATTEMPT)) {
            Ok(text) => {
                return if cancel.is_cancelled() {
                    Err("transcription was abandoned".into())
                } else {
                    Ok(text)
                };
            }
            Err(failure) => {
                last = failure.message;
                if !failure.retry {
                    return Err(last);
                }
                rotation::cool(profile, key, failure.cooldown);
            }
        }
    }
    Err(last)
}

/// CLI output never returns credentials, including nested profile JSON.
pub fn redact(value: &mut serde_json::Value) {
    if let Some(profiles) = value.get_mut("profiles").and_then(|v| v.as_array_mut()) {
        for profile in profiles {
            if let Some(keys) = profile.get_mut("api_keys").and_then(|v| v.as_array_mut()) {
                for key in keys {
                    *key = serde_json::Value::String("[redacted]".into());
                }
            }
        }
    }
}
