use serde::{Deserialize, Serialize};

use crate::arabic::shape_for_egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppLanguage {
    En,
    Ar,
}

impl Default for AppLanguage {
    fn default() -> Self {
        Self::En
    }
}

impl AppLanguage {
    pub fn is_ar(self) -> bool {
        matches!(self, Self::Ar)
    }
}

/// Returns the localized UI string for `lang`, automatically applying Arabic contextual
/// shaping + BiDi visual reordering when `AppLanguage::Ar` is active.
#[inline]
pub fn tr(lang: AppLanguage, en: &str, ar: &str) -> String {
    match lang {
        AppLanguage::En => en.to_string(),
        AppLanguage::Ar => shape_for_egui(ar),
    }
}
