use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SupportLevel {
    Supported,
    Limited,
    ManualOnly,
    Unavailable,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Support {
    pub level: SupportLevel,
    pub detail: String,
}

impl Support {
    pub fn new(level: SupportLevel, detail: impl Into<String>) -> Self {
        Self {
            level,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub os: &'static str,
    /// `native`, `x11`, `wayland` or `none`.
    pub session: &'static str,
    pub monitoring: Support,
    pub source_app: Support,
    pub concealed_hint: Support,
}

/// Probes the running system; nothing here is inferred from the compile target alone on Linux.
pub fn capabilities() -> Capabilities {
    crate::native::capabilities()
}
