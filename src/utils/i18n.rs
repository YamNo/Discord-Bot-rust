use serde::{Deserialize, Serialize};

/// Supported bot UI languages (`En` is the default).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    En,
    Id,
}

impl Lang {
    pub fn from_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "id" | "ind" | "indonesian" | "indonesia" => Self::Id,
            _ => Self::En,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Id => "id",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::En => "🇺🇸 English",
            Self::Id => "🇮🇩 Bahasa Indonesia",
        }
    }
}

/// Returns the localized `&'static str` for `lang`.
pub const fn tr(lang: Lang, en: &'static str, id: &'static str) -> &'static str {
    match lang {
        Lang::En => en,
        Lang::Id => id,
    }
}

/// Formats seconds into a localized duration string (`"7 minutes"` / `"7 menit"`).
pub fn format_duration_lang(secs: i64, lang: Lang) -> String {
    let secs = secs.max(0);
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    let rem = secs % 60;

    match lang {
        Lang::En => {
            if days > 0 {
                format!("{days}d {hours}h {mins}m")
            } else if hours > 0 {
                format!("{hours} hours {mins} minutes")
            } else if mins > 0 {
                if rem == 0 {
                    format!("{mins} minutes")
                } else {
                    format!("{mins} minutes {rem} seconds")
                }
            } else {
                format!("{rem} seconds")
            }
        }
        Lang::Id => {
            if days > 0 {
                format!("{days} hari {hours} jam {mins} menit")
            } else if hours > 0 {
                format!("{hours} jam {mins} menit")
            } else if mins > 0 {
                if rem == 0 {
                    format!("{mins} menit")
                } else {
                    format!("{mins} menit {rem} detik")
                }
            } else {
                format!("{rem} detik")
            }
        }
    }
}
