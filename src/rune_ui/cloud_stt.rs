//! Native API model settings. Draft credentials are secure fields and become
//! saved only when the person explicitly saves the complete, validated model.

use rune::{El, TextEdit, col, row, text};
use rune_kit::{TextArea, TextInput};

use super::Ui;
use super::controls::{self, ButtonKind, METRICS, Paint, button, note, section, setting_row};
use crate::desktop::i18n::{tr, tr_fill};
use crate::transcription::cloud::{MAX_KEYS, MAX_PROFILES, Profile, Provider};

#[derive(Default)]
pub(super) struct Editor {
    editing: bool,
    id: Option<String>,
    name: TextEdit,
    model: TextEdit,
    endpoint: TextEdit,
    language: TextEdit,
    keys: TextEdit,
    saved_keys: Vec<String>,
    provider: Provider,
    show_keys: bool,
    remove: Option<String>,
    problem: Option<&'static str>,
}

impl Editor {
    fn open(profile: Option<&Profile>) -> Self {
        let mut editor = Self {
            editing: true,
            endpoint: TextEdit::new(Provider::Gemini.endpoint()),
            ..Self::default()
        };
        editor.keys.set_secure(true);
        if let Some(profile) = profile {
            editor.id = Some(profile.id.clone());
            editor.name = TextEdit::new(profile.name.clone());
            editor.model = TextEdit::new(profile.model.clone());
            editor.endpoint = TextEdit::new(profile.endpoint.clone());
            editor.language = TextEdit::new(profile.language.clone());
            editor.saved_keys = profile.api_keys.clone();
            editor.provider = profile.provider;
        }
        editor
    }

    fn profile(&self) -> Result<Profile, &'static str> {
        let mut keys = self.saved_keys.clone();
        keys.extend(
            self.keys
                .text
                .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
        );
        let profile = Profile {
            id: self.id.clone().unwrap_or_else(|| "new-api-model".into()),
            name: self.name.text.trim().into(),
            provider: self.provider,
            endpoint: self.endpoint.text.trim().trim_end_matches('/').into(),
            model: match self.provider {
                Provider::Gemini => self.model.text.trim().trim_start_matches("models/").into(),
                Provider::OpenAi => self.model.text.trim().into(),
            },
            language: self.language.text.trim().into(),
            api_keys: keys,
        };
        profile.validate()?;
        Ok(profile)
    }
}

pub(super) fn section_view(ui: &Ui, p: Paint) -> Option<El> {
    if !crate::labs::Feature::CloudStt.enabled_under(&ui.settings, crate::policy::Policy::current())
    {
        return None;
    }
    let settings = &ui.settings.cloud_stt;
    let mut rows = vec![setting_row(
        p,
        "api-local",
        tr("Local speech model"),
        Some(tr("Use the downloaded speech model for dictation")),
        button(
            p,
            "api-use-local",
            if settings.selected.is_none() {
                tr("In use")
            } else {
                tr("Use")
            },
            ButtonKind::Secondary,
            |ui: &mut Ui, _| {
                ui.update(|s| s.cloud_stt.selected = None);
            },
        ),
    )];
    for profile in &settings.profiles {
        let id = profile.id.clone();
        let select_id = id.clone();
        let edit_id = id.clone();
        let remove_id = id.clone();
        let selected = settings.selected.as_ref() == Some(&id);
        let key_count = tr_fill(
            "{} API keys · round robin",
            &profile.api_keys.len().to_string(),
        );
        let description = format!("{} · {key_count}", profile.model);
        let control = row()
            .key("actions")
            .gap(8.0)
            .center_y()
            .child(button(
                p,
                "use",
                if selected { tr("In use") } else { tr("Use") },
                ButtonKind::Secondary,
                move |ui: &mut Ui, _| {
                    ui.update(|s| s.cloud_stt.selected = Some(select_id.clone()));
                },
            ))
            .child(button(
                p,
                "edit",
                tr("Edit"),
                ButtonKind::Secondary,
                move |ui: &mut Ui, _| {
                    let profile = ui
                        .settings
                        .cloud_stt
                        .profiles
                        .iter()
                        .find(|p| p.id == edit_id);
                    ui.lab_store.cloud = Editor::open(profile);
                },
            ))
            .child(button(
                p,
                "remove",
                tr("Remove…"),
                ButtonKind::Secondary,
                move |ui: &mut Ui, _| {
                    ui.lab_store.cloud.remove = Some(remove_id.clone());
                },
            ));
        rows.push(setting_row(
            p,
            &format!("api-model-{id}"),
            &profile.name,
            Some(&description),
            control,
        ));
    }
    let editor = &ui.lab_store.cloud;
    if let Some(id) = &editor.remove {
        let id = id.clone();
        rows.push(setting_row(
            p,
            "api-remove-confirm",
            tr("Remove API model?"),
            None,
            row()
                .key("confirm-actions")
                .gap(8.0)
                .child(button(
                    p,
                    "cancel",
                    tr("Cancel"),
                    ButtonKind::Secondary,
                    |ui: &mut Ui, _| ui.lab_store.cloud.remove = None,
                ))
                .child(button(
                    p,
                    "confirm",
                    tr("Remove"),
                    ButtonKind::Danger,
                    move |ui: &mut Ui, _| {
                        if ui.update(|s| {
                            s.cloud_stt.profiles.retain(|p| p.id != id);
                            if s.cloud_stt.selected.as_ref() == Some(&id) {
                                s.cloud_stt.selected = None;
                            }
                        }) {
                            ui.lab_store.cloud = Editor::default();
                        }
                    },
                )),
        ));
    }
    if editor.editing {
        rows.push(form(ui, p));
    } else if settings.profiles.len() < MAX_PROFILES {
        rows.push(setting_row(
            p,
            "api-add-row",
            tr("Add API model"),
            None,
            button(
                p,
                "api-add",
                tr("Add API model…"),
                ButtonKind::Secondary,
                |ui: &mut Ui, _| ui.lab_store.cloud = Editor::open(None),
            ),
        ));
    }
    rows.push(col().key("api-privacy").px(METRICS.row_px).pb(16.0).gap(8.0)
        .child(note("upload", tr("Selected API models send dictation audio to that provider. Meetings and the local API stay on device."), p.muted()))
        .child(note("quota", tr("Rotation does not increase provider quotas. Gemini keys in one project share a quota."), p.muted()))
        .child(note("storage", tr("API keys are saved in Hex settings on this computer, without encryption."), p.muted())));
    Some(section(
        p,
        "api-speech-models",
        tr("API speech models"),
        rows,
    ))
}

fn form(ui: &Ui, p: Paint) -> El {
    let editor = &ui.lab_store.cloud;
    let mut form = col()
        .key("api-editor")
        .px(METRICS.row_px)
        .py(METRICS.row_px)
        .gap(12.0)
        .child(
            text(tr("API model settings"))
                .key("heading")
                .font(p.strong())
                .color(p.text()),
        )
        .child(
            controls::segmented(
                p,
                "api-provider",
                &["Gemini", tr("OpenAI compatible")],
                usize::from(editor.provider == Provider::OpenAi),
                |ui: &mut Ui, index| {
                    let editor = &mut ui.lab_store.cloud;
                    editor.provider = if index == 0 {
                        Provider::Gemini
                    } else {
                        Provider::OpenAi
                    };
                    editor.endpoint = TextEdit::new(editor.provider.endpoint());
                },
            )
            .label(tr("API provider")),
        );
    macro_rules! field {
        ($key:literal, $label:literal, $field:ident, $placeholder:expr) => {
            form = form.child(
                col()
                    .key(concat!($key, "-row"))
                    .gap(4.0)
                    .child(
                        text(tr($label))
                            .key("label")
                            .font(p.description())
                            .color(p.muted()),
                    )
                    .child(
                        TextInput::new(&editor.$field)
                            .label(tr($label))
                            .placeholder($placeholder)
                            .width(None)
                            .on_edit(|ui: &mut Ui| &mut ui.lab_store.cloud.$field)
                            .build(p.k)
                            .key($key),
                    ),
            );
        };
    }
    field!("api-name", "Model name", name, tr("Model name"));
    field!("api-model-id", "Model ID", model, "provider-model-id");
    field!(
        "api-endpoint",
        "API base URL",
        endpoint,
        editor.provider.endpoint()
    );
    field!(
        "api-language",
        "Language code",
        language,
        tr("Automatic, or a code such as fa")
    );
    form = form.child(note("model-hint", tr("Use an audio-input model ID supported by your provider. Retired models may no longer work."), p.muted()));
    let saved_count = editor.saved_keys.len();
    form = form.child(
        row()
            .key("api-keys-header")
            .gap(8.0)
            .center_y()
            .child(
                text(tr_fill("{} saved API keys", &saved_count.to_string()))
                    .key("count")
                    .font(p.description())
                    .color(p.muted()),
            )
            .child(button(
                p,
                "manage-keys",
                tr("Manage keys"),
                ButtonKind::Secondary,
                |ui: &mut Ui, _| {
                    ui.lab_store.cloud.show_keys = !ui.lab_store.cloud.show_keys;
                },
            )),
    );
    if editor.show_keys {
        let mut keys = row().key("api-key-list").gap(8.0).flex_wrap();
        for index in 0..saved_count {
            keys = keys.child(button(
                p,
                &format!("remove-key-{index}"),
                &tr_fill("Remove key {}", &(index + 1).to_string()),
                ButtonKind::Secondary,
                move |ui: &mut Ui, _| {
                    if index < ui.lab_store.cloud.saved_keys.len() {
                        ui.lab_store.cloud.saved_keys.remove(index);
                    }
                },
            ));
        }
        form = form.child(keys);
    }
    form = form
        .child(
            TextArea::new(&editor.keys)
                .secure()
                .rows(3)
                .label(tr("Add API keys"))
                .placeholder(tr("Paste keys separated by spaces, commas, or newlines"))
                .width(None)
                .on_edit(|ui: &mut Ui| &mut ui.lab_store.cloud.keys)
                .build(p.k)
                .key("api-key-input"),
        )
        .child(note(
            "api-key-limit",
            &tr_fill("Up to {} unique keys per model", &MAX_KEYS.to_string()),
            p.muted(),
        ));
    if let Some(problem) = editor.problem {
        form = form.child(
            text(tr(problem))
                .key("api-error")
                .font(p.description())
                .color(p.danger())
                .wrap(),
        );
    }
    form.child(
        row()
            .key("api-editor-actions")
            .gap(8.0)
            .child(button(
                p,
                "api-save",
                tr("Save model"),
                ButtonKind::Secondary,
                |ui: &mut Ui, _| save(ui),
            ))
            .child(button(
                p,
                "api-cancel",
                tr("Cancel"),
                ButtonKind::Secondary,
                |ui: &mut Ui, _| ui.lab_store.cloud = Editor::default(),
            )),
    )
}

fn save(ui: &mut Ui) {
    let mut profile = match ui.lab_store.cloud.profile() {
        Ok(profile) => profile,
        Err(problem) => {
            ui.lab_store.cloud.problem = Some(problem);
            return;
        }
    };
    if ui.lab_store.cloud.id.is_none() {
        let mut random = [0u8; 16];
        if getrandom::fill(&mut random).is_err() {
            ui.error = Some(tr("Could not create API model ID").into());
            return;
        }
        profile.id = format!("api-{:032x}", u128::from_le_bytes(random));
    }
    let mut candidate = ui.settings.cloud_stt.clone();
    if let Some(existing) = candidate.profiles.iter_mut().find(|p| p.id == profile.id) {
        *existing = profile;
    } else {
        candidate.profiles.push(profile);
    }
    if let Err(problem) = candidate.validate() {
        ui.lab_store.cloud.problem = Some(problem);
        return;
    }
    if ui.update(|s| s.cloud_stt = candidate) {
        ui.lab_store.cloud = Editor::default();
    }
}

pub(super) fn fixture(ui: &mut Ui) {
    ui.settings.labs.cloud_stt = true;
    ui.settings.cloud_stt.profiles = vec![Profile {
        id: "api-fixture".into(),
        name: "My speech API".into(),
        provider: Provider::Gemini,
        endpoint: Provider::Gemini.endpoint().into(),
        model: "audio-model".into(),
        language: "fa".into(),
        api_keys: vec!["fixture-key-one".into(), "fixture-key-two".into()],
    }];
    ui.settings.cloud_stt.selected = Some("api-fixture".into());
    ui.lab_store.cloud = Editor::open(ui.settings.cloud_stt.profiles.first());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compatible_provider_model_names_keep_their_namespace() {
        let mut editor = Editor::open(None);
        editor.name = TextEdit::new("Speech API");
        editor.model = TextEdit::new("models/vendor/speech");
        editor.keys = TextEdit::new("fixture-key");
        editor.provider = Provider::OpenAi;
        editor.endpoint = TextEdit::new(Provider::OpenAi.endpoint());
        assert_eq!(editor.profile().unwrap().model, "models/vendor/speech");
        editor.provider = Provider::Gemini;
        editor.model = TextEdit::new("models/audio-model");
        assert_eq!(editor.profile().unwrap().model, "audio-model");
    }

    #[test]
    fn editing_preserves_keys_and_appends_a_bulk_paste_without_exposing_saved_keys() {
        let mut ui = Ui::with(
            Default::default(),
            super::super::Service::Fixture(Vec::new()),
        );
        fixture(&mut ui);
        assert!(ui.lab_store.cloud.keys.text.is_empty());
        ui.lab_store.cloud.keys = TextEdit::new("key-three\nkey-four, key-five;key-six");
        let profile = ui.lab_store.cloud.profile().unwrap();
        assert_eq!(profile.api_keys.len(), 6);
        assert_eq!(profile.api_keys[0], "fixture-key-one");
        assert_eq!(profile.api_keys[5], "key-six");
        save(&mut ui);
        assert_eq!(ui.settings.cloud_stt.profiles[0].api_keys.len(), 6);
        assert!(!ui.lab_store.cloud.editing);
        assert!(ui.lab_store.cloud.saved_keys.is_empty());
    }

    #[test]
    fn an_invalid_api_editor_never_overwrites_the_saved_model() {
        let mut ui = Ui::with(
            Default::default(),
            super::super::Service::Fixture(Vec::new()),
        );
        fixture(&mut ui);
        let before = ui.settings.cloud_stt.clone();
        ui.lab_store.cloud.keys = TextEdit::new("fixture-key-one");
        save(&mut ui);
        assert_eq!(ui.settings.cloud_stt, before);
        assert_eq!(
            ui.lab_store.cloud.problem,
            Some("Remove duplicate API keys")
        );
    }
}
