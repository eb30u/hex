use super::*;
use serde_json::json;

fn profile(provider: Provider) -> Profile {
    Profile {
        id: "test-model".into(),
        name: "Speech".into(),
        provider,
        endpoint: provider.endpoint().into(),
        model: "audio-model".into(),
        language: "fa".into(),
        api_keys: vec!["key-a".into(), "key-b".into(), "key-c".into()],
    }
}

#[test]
fn upload_needs_the_current_opt_in_and_unchanged_profile() {
    let p = profile(Provider::Gemini);
    let mut runtime = Runtime {
        enabled: false,
        settings: Settings {
            selected: Some(p.id.clone()),
            profiles: vec![p.clone()],
        },
    };
    assert!(!runtime.permits(&p));
    runtime.enabled = true;
    assert!(runtime.permits(&p));
    runtime.settings.profiles[0].endpoint = "https://example.com/v1".into();
    assert!(!runtime.permits(&p));
    runtime.settings.profiles = vec![p.clone()];
    runtime.settings.selected = None;
    assert!(!runtime.permits(&p));
}

#[test]
fn one_hundred_keys_rotate_across_requests_and_wrap() {
    let keys = (0..100).map(|i| format!("key-{i}")).collect::<Vec<_>>();
    let mut pool = rotation::Pool::default();
    for i in 0..350 {
        assert_eq!(pool.take(&keys, &[], Instant::now()), Some(i % 100));
    }
}

#[test]
fn rotation_cursor_survives_fresh_settings_snapshots() {
    let mut p = profile(Provider::Gemini);
    p.id = "rotation-snapshots-only".into();
    assert_eq!(rotation::take(&p, &[]), Some(0));
    let reread = p.clone();
    assert_eq!(rotation::take(&reread, &[]), Some(1));
    assert_eq!(rotation::take(&p.clone(), &[]), Some(2));
    assert_eq!(rotation::take(&p, &[]), Some(0));
}

#[test]
fn cooling_keys_are_skipped_until_their_deadline() {
    let keys = profile(Provider::Gemini).api_keys;
    let now = Instant::now();
    let mut pool = rotation::Pool::default();
    assert_eq!(pool.take(&keys, &[], now), Some(0));
    pool.cool(&keys[0], Duration::from_secs(60), now);
    assert_eq!(pool.take(&keys, &[], now), Some(1));
    assert_eq!(pool.take(&keys, &[], now), Some(2));
    assert_eq!(pool.take(&keys, &[1, 2], now), None);
    assert_eq!(
        pool.take(&keys, &[], now + Duration::from_secs(60)),
        Some(0)
    );
}

#[test]
fn key_edits_never_reuse_the_wrong_cooldown_or_panic() {
    let mut keys = profile(Provider::Gemini).api_keys;
    let now = Instant::now();
    let mut pool = rotation::Pool::default();
    pool.cool(&keys[0], Duration::from_secs(60), now);
    keys.swap(0, 2);
    assert_eq!(pool.take(&keys, &[], now), Some(0));
    keys.truncate(1);
    assert_eq!(pool.take(&keys, &[], now), Some(0));
    assert_eq!(pool.take(&[], &[], now), None);
}

#[test]
fn profiles_refuse_duplicate_keys_excess_keys_and_unsafe_endpoints() {
    let mut p = profile(Provider::Gemini);
    assert!(p.validate().is_ok());
    p.api_keys.push("key-a".into());
    assert!(p.validate().is_err());
    p.api_keys = (0..100).map(|i| format!("key-{i}")).collect();
    assert!(p.validate().is_ok());
    p.api_keys.push("key-100".into());
    assert!(p.validate().is_err());
    p.api_keys = vec!["key".into()];
    for url in [
        "http://example.com",
        "https://user:pass@example.com",
        "https://example.com?key=secret",
        "https://example.com/#fragment",
    ] {
        p.endpoint = url.into();
        assert!(p.validate().is_err(), "{url}");
    }
    p.endpoint = Provider::Gemini.endpoint().into();
    for model in ["../secret", "model?key=secret", "models/model", ""] {
        p.model = model.into();
        assert!(p.validate().is_err());
    }
}

#[test]
fn settings_refuse_missing_selections_and_duplicate_profiles() {
    let p = profile(Provider::Gemini);
    let mut s = Settings {
        selected: Some(p.id.clone()),
        profiles: vec![p.clone()],
    };
    assert!(s.validate().is_ok());
    s.profiles.push(p);
    assert!(s.validate().is_err());
    s.profiles.clear();
    assert!(s.validate().is_err());
}

#[test]
fn credentials_never_appear_in_debug_or_cli_json() {
    let s = Settings {
        selected: None,
        profiles: vec![profile(Provider::Gemini)],
    };
    assert!(!format!("{s:?}").contains("key-a"));
    let mut json = serde_json::to_value(s).unwrap();
    redact(&mut json);
    assert!(!json.to_string().contains("key-a"));
    assert_eq!(json["profiles"][0]["api_keys"][0], "[redacted]");
}

#[test]
fn malformed_saved_settings_fail_safely_without_echoing_credentials() {
    let json = json!({"profiles":[{
        "id":"test", "name":"Speech", "provider":"gemini",
        "endpoint":Provider::Gemini.endpoint(), "model":"audio-model",
        "api_keys":"private-secret-value"
    }]});
    let error = serde_json::from_value::<Settings>(json)
        .unwrap_err()
        .to_string();
    assert!(!error.contains("private-secret-value"));
    let mut p = profile(Provider::Gemini);
    p.api_keys.push(p.api_keys[0].clone());
    let invalid = json!({"selected":p.id,"profiles":[p]});
    assert!(serde_json::from_value::<Settings>(invalid).is_err());
}

#[test]
fn gemini_payload_has_wav_and_a_transcription_only_prompt() {
    let p = profile(Provider::Gemini);
    let payload = protocol::payload(&p, &[0.5, -0.5]).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&payload.body).unwrap();
    assert_eq!(
        json["contents"][0]["parts"][1]["inlineData"]["mimeType"],
        "audio/wav"
    );
    let audio = json["contents"][0]["parts"][1]["inlineData"]["data"]
        .as_str()
        .unwrap();
    assert!(audio.starts_with("UklGR"));
    assert!(
        json["contents"][0]["parts"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Expected language: fa")
    );
    assert!(!String::from_utf8(payload.body).unwrap().contains("key-a"));
}

#[test]
fn openai_multipart_contains_real_pcm_wav_and_language_hints() {
    let mut p = profile(Provider::OpenAi);
    p.model = "gpt-transcribe".into();
    let payload = protocol::payload(&p, &[0.5, f32::NAN, -0.5]).unwrap();
    let body = String::from_utf8_lossy(&payload.body);
    assert!(body.contains("name=\"languages[]\"\r\n\r\nfa"));
    assert!(body.contains("name=\"model\"\r\n\r\ngpt-transcribe"));
    let wav = payload.body.windows(4).position(|w| w == b"RIFF").unwrap();
    let mut reader = hound::WavReader::new(std::io::Cursor::new(&payload.body[wav..])).unwrap();
    assert_eq!(reader.spec().sample_rate, 16_000);
    assert_eq!(reader.spec().channels, 1);
    assert_eq!(
        reader
            .samples::<i16>()
            .map(Result::unwrap)
            .collect::<Vec<_>>(),
        [16384, 0, -16384]
    );
}

#[test]
fn gemini_ignores_thoughts_and_refuses_incomplete_or_blocked_text() {
    let mut json = json!({"candidates":[{"finishReason":"STOP", "content":{"parts":[
        {"text":"private reasoning", "thought":true}, {"text":"سلام"}, {"text":" دنیا"}
    ]}}]});
    assert_eq!(
        protocol::parse(Provider::Gemini, &serde_json::to_vec(&json).unwrap()).unwrap(),
        "سلام دنیا"
    );
    json["candidates"][0]["finishReason"] = "MAX_TOKENS".into();
    assert!(protocol::parse(Provider::Gemini, &serde_json::to_vec(&json).unwrap()).is_err());
    assert!(
        protocol::parse(
            Provider::Gemini,
            br#"{"promptFeedback":{"blockReason":"SAFETY"}}"#
        )
        .is_err()
    );
    assert!(protocol::parse(Provider::Gemini, br#"{"candidates":[]}"#).is_err());
}

#[test]
fn openai_empty_speech_is_valid_but_missing_text_is_an_error() {
    assert_eq!(
        protocol::parse(Provider::OpenAi, br#"{"text":""}"#).unwrap(),
        ""
    );
    assert!(protocol::parse(Provider::OpenAi, br#"{"error":"bad"}"#).is_err());
    assert!(protocol::parse(Provider::OpenAi, b"<html>failure</html>").is_err());
}

#[test]
fn retry_policy_honors_quota_waits_without_retrying_invalid_models() {
    let failure = protocol::failure(429, Some(180));
    assert!(failure.retry);
    assert_eq!(failure.cooldown, Duration::from_secs(180));
    assert_eq!(
        protocol::failure(429, Some(u64::MAX)).cooldown,
        Duration::from_secs(86400)
    );
    assert!(!protocol::failure(404, None).retry);
    assert!(!protocol::failure(400, None).retry);
    assert!(!protocol::failure(307, None).retry);
    assert!(protocol::failure(503, None).retry);
}
