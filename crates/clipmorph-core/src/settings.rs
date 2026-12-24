use crate::{Error, Result};
use serde::{Deserialize, Serialize};

/// Every preference in the app. Anything that could surprise someone starts switched off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// 0 in vaults saved before this field existed; see `upgrade`.
    #[serde(default)]
    pub revision: u32,
    pub onboarded: bool,
    // Appearance
    pub theme: String,
    pub accent: String,
    pub density: String,
    pub reduce_motion: bool,
    // Capture
    pub monitoring: bool,
    pub private_mode: bool,
    pub capture_rich_text: bool,
    pub capture_images: bool,
    pub track_source: bool,
    pub max_text_kb: u32,
    pub max_image_megapixels: u32,
    // Background
    pub continue_in_tray: bool,
    pub launch_at_login: bool,
    pub global_shortcut: String,
    // Privacy
    pub protect_sensitive: bool,
    pub sensitive_overrides: Vec<(String, bool)>,
    pub auto_lock_minutes: u32,
    pub diagnostics: bool,
    // Retention: 0 means no limit
    pub retention_days: u32,
    pub retention_clips: u32,
    pub retention_mb: u32,
    // OCR
    pub ocr_automatic: bool,
    pub ocr_language: String,
    // Translation
    pub local_only: bool,
    pub translation_provider: String,
    pub translation_url: String,
    pub translation_target: String,
    pub keep_translations: bool,
    // Notifications
    pub notify_captured: bool,
    pub notify_sensitive: bool,
    pub notify_system: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            revision: REVISION,
            onboarded: false,
            theme: "system".into(),
            accent: "teal".into(),
            density: "comfortable".into(),
            reduce_motion: false,
            monitoring: false,
            private_mode: false,
            capture_rich_text: true,
            capture_images: true,
            track_source: false,
            max_text_kb: 1024,
            max_image_megapixels: 40,
            continue_in_tray: false,
            launch_at_login: false,
            global_shortcut: String::new(),
            protect_sensitive: true,
            sensitive_overrides: vec![],
            auto_lock_minutes: 0,
            diagnostics: false,
            retention_days: 90,
            retention_clips: 0,
            retention_mb: 1024,
            ocr_automatic: true,
            ocr_language: "eng".into(),
            local_only: true,
            translation_provider: "builtin".into(),
            translation_url: "http://localhost:5000".into(),
            translation_target: "en".into(),
            keep_translations: true,
            notify_captured: false,
            notify_sensitive: true,
            notify_system: false,
        }
    }
}

const REVISION: u32 = 1;

impl Settings {
    /// 0.1.0 had no translator of its own. People who never set one up, or who only picked the
    /// LibreTranslate default, get the built-in one; a server someone configured is left alone.
    pub(crate) fn upgrade(mut self, has_api_key: bool) -> Self {
        if self.revision == 0 {
            let untouched = self.translation_provider == "libretranslate"
                && self.translation_url == Settings::default().translation_url
                && !has_api_key;
            if self.translation_provider == "none" || untouched {
                self.translation_provider = "builtin".into();
            }
            self.revision = REVISION;
        }
        self
    }

    /// IPC input is not trusted, even from our own window.
    pub fn validate(&self) -> Result<()> {
        let one_of = |v: &str, all: &[&str], what: &str| {
            if all.contains(&v) {
                Ok(())
            } else {
                Err(Error::Invalid(format!("Unknown {what}.")))
            }
        };
        one_of(&self.theme, &["light", "dark", "system"], "theme")?;
        one_of(
            &self.accent,
            &["teal", "coral", "sage", "forest"],
            "accent colour",
        )?;
        one_of(&self.density, &["comfortable", "compact"], "density")?;
        one_of(
            &self.translation_provider,
            &["none", "builtin", "libretranslate", "deepl"],
            "translation provider",
        )?;
        let range = |v: u32, lo: u32, hi: u32, what: &str| {
            if (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(Error::Invalid(format!(
                    "{what} must be between {lo} and {hi}."
                )))
            }
        };
        range(self.max_text_kb, 16, 16_384, "The text limit (KB)")?;
        range(
            self.max_image_megapixels,
            1,
            100,
            "The image limit (megapixels)",
        )?;
        range(self.auto_lock_minutes, 0, 1440, "Auto-lock (minutes)")?;
        range(self.retention_days, 0, 3650, "Days to keep")?;
        range(self.retention_clips, 0, 1_000_000, "Clips to keep")?;
        range(self.retention_mb, 0, 1_000_000, "Storage limit (MB)")?;
        if self.sensitive_overrides.len() > 64
            || [
                &self.global_shortcut,
                &self.ocr_language,
                &self.translation_target,
            ]
            .iter()
            .any(|s| s.len() > 64)
            || self.translation_url.len() > 512
        {
            return Err(Error::Invalid("That value is too long.".into()));
        }
        if self.translation_provider == "libretranslate" {
            crate::translate::check_endpoint(&self.translation_url, self.local_only)?;
        }
        if self.local_only && self.translation_provider == "deepl" {
            return Err(Error::Invalid(
                "DeepL is an online service. Turn off “Never send text online” to use it.".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risky_things_are_off_by_default() {
        let s = Settings::default();
        assert!(!s.monitoring && !s.continue_in_tray && !s.launch_at_login);
        assert!(!s.track_source && !s.diagnostics && !s.notify_system);
        assert!(s.local_only && s.protect_sensitive);
        assert_eq!(
            s.translation_provider, "builtin",
            "the offline translator sends nothing"
        );
        s.validate().unwrap();
    }

    #[test]
    fn old_vaults_get_the_built_in_translator_once() {
        let load = |s: &str| serde_json::from_str::<Settings>(s).unwrap();
        let provider = |s: &str, key| load(s).upgrade(key).translation_provider;
        assert_eq!(
            provider(r#"{"translationProvider":"none"}"#, false),
            "builtin"
        );
        let default =
            r#"{"translationProvider":"libretranslate","translationUrl":"http://localhost:5000"}"#;
        assert_eq!(provider(default, false), "builtin");
        assert_eq!(provider(default, true), "libretranslate");
        let own =
            r#"{"translationProvider":"libretranslate","translationUrl":"http://localhost:7000"}"#;
        assert_eq!(provider(own, false), "libretranslate");
        assert_eq!(
            provider(r#"{"revision":1,"translationProvider":"none"}"#, false),
            "none"
        );
    }

    #[test]
    fn unknown_or_missing_fields_fall_back() {
        let s: Settings = serde_json::from_str(r#"{"theme":"dark","future":1}"#).unwrap();
        assert_eq!(s.theme, "dark");
        assert_eq!(s.max_text_kb, 1024);
        for bad in [
            r#"{"theme":"neon"}"#,
            r#"{"maxTextKb":0}"#,
            r#"{"translationProvider":"deepl"}"#,
        ] {
            assert!(
                serde_json::from_str::<Settings>(bad)
                    .unwrap()
                    .validate()
                    .is_err(),
                "{bad}"
            );
        }
    }
}
