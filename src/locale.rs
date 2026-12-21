use std::{borrow::Cow, fmt, io};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Language {
    #[default]
    Vi,
    En,
}

impl Language {
    pub(crate) const ALL: [Self; 2] = [Self::Vi, Self::En];

    pub(crate) fn choose<T>(self, vietnamese: T, english: T) -> T {
        match self {
            Self::Vi => vietnamese,
            Self::En => english,
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.choose("Tiếng Việt", "English"))
    }
}

/// Keeps both translations of a message so it can be displayed after a language change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocalizedText {
    vi: Cow<'static, str>,
    en: Cow<'static, str>,
}

impl LocalizedText {
    pub(crate) fn new(vi: impl Into<Cow<'static, str>>, en: impl Into<Cow<'static, str>>) -> Self {
        Self {
            vi: vi.into(),
            en: en.into(),
        }
    }

    pub(crate) fn get(&self, language: Language) -> &str {
        language.choose(&self.vi, &self.en)
    }

    pub(crate) fn from_fn(render: impl Fn(Language) -> String) -> Self {
        Self::new(render(Language::Vi), render(Language::En))
    }

    pub(crate) fn with_io_error(vi: &str, en: &str, error: &io::Error) -> Self {
        if let Some(detail) = error
            .get_ref()
            .and_then(|cause| cause.downcast_ref::<Self>())
        {
            Self::new(
                format!("{vi} · {}", detail.vi),
                format!("{en} · {}", detail.en),
            )
        } else {
            Self::new(format!("{vi} · {error}"), format!("{en} · {error}"))
        }
    }
}

impl fmt::Display for LocalizedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.vi)
    }
}

impl std::error::Error for LocalizedText {}
