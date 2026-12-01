/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Product profiles: Avomeri access, user whitelist edits, and whitelist tag selection.

use crate::document::WhitelistProfile;
use crate::profile::{self, Profile};

/// Kotisatama product profile (who is using the browser).
///
/// Distinct from [`WhitelistProfile`], which filters curated `domains[]` by tag.
/// Resolved from persisted [`Profile`] / `KOTISATAMA_PRODUCT_PROFILE`; defaults to [`Normaali`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductProfile {
    /// Adult / free — Avomeri on, user may extend whitelist locally. (Normi)
    Normaali,
    /// Hopeakettu subscription — tagged curated list, otherwise like Normaali.
    Hopeakettu,
    /// Junior — Satama only, no Avomeri, no self-service whitelist edits.
    Lapsi,
    /// Senior — Satama by default; Avomeri off until enabled by carer (future setting).
    Seniori,
    /// Työnantaja — workplace browser: Satama only, local user edits off,
    /// allowed sites come from employer admin file (`employer-whitelist.json`).
    /// — 雇主模式：仅Satama，用户自助关闭，站点来自雇主管理文件。
    Tyonantaja,
}

impl ProductProfile {
    pub fn from_profile(profile: Profile) -> Self {
        match profile {
            Profile::Normi => Self::Normaali,
            Profile::Hopeakettu => Self::Hopeakettu,
            Profile::Lapsi => Self::Lapsi,
        }
    }

    pub fn to_profile(self) -> Option<Profile> {
        match self {
            Self::Normaali => Some(Profile::Normi),
            Self::Hopeakettu => Some(Profile::Hopeakettu),
            Self::Lapsi => Some(Profile::Lapsi),
            Self::Seniori => None,
            Self::Tyonantaja => None,
        }
    }

    /// Resolve from env override, else persisted profile.json (default: Normi/normaali).
    pub fn current() -> Self {
        if let Ok(value) = std::env::var("KOTISATAMA_PRODUCT_PROFILE") {
            let value = value.trim().to_ascii_lowercase();
            if !value.is_empty() {
                return match value.as_str() {
                    "lapsi" | "junior" => Self::Lapsi,
                    "seniori" | "senior" => Self::Seniori,
                    "hopeakettu" => Self::Hopeakettu,
                    "tyonantaja" | "työnantaja" | "tyopaikka" | "työpaikka" | "employer" | "work" => {
                        Self::Tyonantaja
                    },
                    "normaali" | "normi" | "free" | "adult" => Self::Normaali,
                    other => {
                        log::warn!(
                            "Kotisatama: tuntematon KOTISATAMA_PRODUCT_PROFILE={other:?}, käytetään normaali"
                        );
                        Self::Normaali
                    },
                };
            }
        }
        Self::from_profile(profile::current_state().profile)
    }

    /// Whether the user may open Avomeri (open web via explicit confirmation).
    pub fn can_enter_avomeri(self) -> bool {
        match self {
            Self::Normaali => true,
            Self::Hopeakettu => profile::avomeri_effectively_enabled(),
            Self::Seniori => seniori_avomeri_enabled(),
            Self::Lapsi => false,
            Self::Tyonantaja => false,
        }
    }

    /// Whether the user may add domains to the local overlay (`servo:whitelist/add`).
    pub fn can_add_user_domain(self) -> bool {
        matches!(self, Self::Normaali | Self::Hopeakettu)
    }

    /// Whether the local admin file may be edited via `servo:tyonantaja/*`.
    /// MVP: tiedosto-oikeudet ovat auth; myöhemmin Ed25519 + `employer_id`.
    pub fn can_edit_employer_list(self) -> bool {
        matches!(self, Self::Normaali | Self::Tyonantaja)
    }

    /// Curated whitelist tag filter for this product profile.
    pub fn whitelist_profile(self) -> WhitelistProfile {
        match self {
            Self::Normaali => WhitelistProfile::Free,
            Self::Hopeakettu => WhitelistProfile::Tagged("hopeakettu".into()),
            Self::Lapsi => WhitelistProfile::Tagged("lapsi".into()),
            Self::Seniori => WhitelistProfile::Tagged("seniori".into()),
            Self::Tyonantaja => WhitelistProfile::Tagged("tyonantaja".into()),
        }
    }
}

/// Active curated whitelist filter (product profile overrides bare `KOTISATAMA_WHITELIST_PROFILE`).
pub fn effective_whitelist_profile() -> WhitelistProfile {
    if let Ok(tag) = std::env::var("KOTISATAMA_WHITELIST_PROFILE") {
        let tag = tag.trim().to_ascii_lowercase();
        if !tag.is_empty() && tag != "free" {
            return WhitelistProfile::Tagged(tag);
        }
        if tag == "free" {
            return WhitelistProfile::Free;
        }
    }
    ProductProfile::current().whitelist_profile()
}

fn seniori_avomeri_enabled() -> bool {
    std::env::var("KOTISATAMA_SENIORI_AVOMERI")
        .ok()
        .is_some_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaali_allows_avomeri_and_user_domains() {
        let profile = ProductProfile::Normaali;
        assert!(profile.can_enter_avomeri());
        assert!(profile.can_add_user_domain());
        assert_eq!(profile.whitelist_profile(), WhitelistProfile::Free);
    }

    #[test]
    fn lapsi_blocks_avomeri_and_user_domains() {
        let profile = ProductProfile::Lapsi;
        assert!(!profile.can_enter_avomeri());
        assert!(!profile.can_add_user_domain());
        assert_eq!(
            profile.whitelist_profile(),
            WhitelistProfile::Tagged("lapsi".into())
        );
    }

    #[test]
    fn seniori_blocks_avomeri_by_default() {
        unsafe {
            std::env::remove_var("KOTISATAMA_SENIORI_AVOMERI");
        }
        let profile = ProductProfile::Seniori;
        assert!(!profile.can_enter_avomeri());
        assert!(!profile.can_add_user_domain());
    }

    #[test]
    fn seniori_allows_avomeri_when_carer_enables() {
        // SAFETY: test-only env mutation; single-threaded test runner.
        unsafe {
            std::env::set_var("KOTISATAMA_SENIORI_AVOMERI", "1");
        }
        assert!(ProductProfile::Seniori.can_enter_avomeri());
        unsafe {
            std::env::remove_var("KOTISATAMA_SENIORI_AVOMERI");
        }
    }

    #[test]
    fn tyonantaja_blocks_avomeri_and_user_edits_but_allows_employer_edits() {
        let profile = ProductProfile::Tyonantaja;
        assert!(!profile.can_enter_avomeri());
        assert!(!profile.can_add_user_domain());
        assert!(profile.can_edit_employer_list());
        assert_eq!(
            profile.whitelist_profile(),
            WhitelistProfile::Tagged("tyonantaja".into())
        );
    }
}
