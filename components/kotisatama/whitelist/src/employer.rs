/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Työnantajan paikallinen admin-whitelist (ei CDN:ää, ei allekirjoitusta MVP:ssä).
//! — Työnantajan hallitsema paikallinen sallittujen sivustojen lista.
//!
//! - Tiedosto: `KOTISATAMA_EMPLOYER_WHITELIST_PATH` tai `employer-whitelist.json`
//!   data-hakemistossa / `config/`-hakemistossa.
//! - Formaatti: sama kuin kuratoitu lista (`WhitelistDocument`: `{"domains": [...]}`).
//! - Käyttäjä ei voi poistaa työnantajan domaineja `servo:whitelist/remove`:lla.
//! - Myöhemmin: Ed25519-allekirjoitus + `employer_id` (ks. `docs/TURVALLISUUS-PROFIILIT.md`).

use std::fs;
use std::path::{Path, PathBuf};

use crate::WhitelistError;
use crate::document::WhitelistDocument;
use crate::domain::{host_matches_domain, normalize_domain};

/// Työnantajan overlay (`employer-whitelist.json`, admin-tiedosto).
#[derive(Debug, Clone)]
pub struct EmployerWhitelist {
    document: WhitelistDocument,
    hosts: Vec<String>,
    source: Option<PathBuf>,
}

impl Default for EmployerWhitelist {
    fn default() -> Self {
        Self::empty()
    }
}

impl EmployerWhitelist {
    pub fn empty() -> Self {        Self {
            document: WhitelistDocument {
                version: None,
                updated: None,
                description: None,
                categories: Vec::new(),
                types: Vec::new(),
                domains: Vec::new(),
            },
            hosts: Vec::new(),
            source: None,
        }
    }

    pub fn load_from_path(path: &Path) -> Result<Self, WhitelistError> {
        if !path.exists() {
            return Ok(Self::empty());
        }
        let document = WhitelistDocument::load_from_path(path)?;
        // KOTISATAMA-PATCH: työnantajan hosts normalisoidaan kuten kuratoitu lista — 雇主域名同样规范化。
        let hosts = document.domain_hosts_for_profile(&crate::document::WhitelistProfile::Free);
        Ok(Self {
            document,
            hosts,
            source: Some(path.to_path_buf()),
        })
    }

    pub fn load_from_candidates(candidates: &[PathBuf]) -> Self {
        for path in candidates {
            if !path.is_file() {
                continue;
            }
            match Self::load_from_path(path) {
                Ok(list) if !list.hosts.is_empty() => {
                    log::info!(
                        "Kotisatama: employer whitelist ladattu {} ({} domains)",
                        path.display(),
                        list.hosts.len()
                    );
                    return list;
                },
                Ok(_) => continue,
                Err(error) => {
                    log::warn!(
                        "Kotisatama: employer whitelist {path} ei kelpaa: {error}",
                        path = path.display()
                    );
                    continue;
                },
            }
        }
        Self::empty()
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), WhitelistError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(WhitelistError::Io)?;
        }
        let json = serde_json::to_string_pretty(&self.document).map_err(WhitelistError::Json)?;
        fs::write(path, json).map_err(WhitelistError::Io)
    }

    pub fn domain_hosts(&self) -> &[String] {
        &self.hosts
    }

    pub fn is_empty(&self) -> bool {
        self.hosts.is_empty()
    }

    pub fn len(&self) -> usize {
        self.hosts.len()
    }

    pub fn source(&self) -> Option<&Path> {
        self.source.as_deref()
    }

    pub fn document(&self) -> &WhitelistDocument {
        &self.document
    }

    pub fn contains_host(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        self.hosts
            .iter()
            .any(|domain| host_matches_domain(&host, domain))
    }

    pub fn add_domain(
        &mut self,
        domain: &str,
        label: Option<String>,
    ) -> Result<bool, WhitelistError> {
        let domain = normalize_domain(domain)?;
        if self
            .hosts
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&domain))
        {
            return Ok(false);
        }
        self.document.domains.push(crate::document::WhitelistEntry {
            domain: domain.clone(),
            label,
            category: None,
            tags: Vec::new(),
            entry_type: Some("white".into()),
            entry_url: None,
        });
        self.hosts.push(domain);
        Ok(true)
    }

    pub fn remove_domain(&mut self, domain: &str) -> Result<bool, WhitelistError> {
        let domain = normalize_domain(domain)?;
        let before = self.hosts.len();
        self.hosts
            .retain(|existing| !existing.eq_ignore_ascii_case(&domain));
        self.document
            .domains
            .retain(|entry| !entry.domain.eq_ignore_ascii_case(&domain));
        Ok(self.hosts.len() < before)
    }
}

/// Työnantajalistan polkuehdokkaat (korkein prioriteetti ensin).
/// — 雇主名单路径候选项（优先级从高到低）。
pub fn employer_whitelist_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let mut seen = Vec::new();
    let mut push = |path: PathBuf| {
        if path.as_os_str().is_empty() || seen.contains(&path) {
            return;
        }
        seen.push(path.clone());
        candidates.push(path);
    };

    // 1) Eksplisiittinen env (työnantajan hallintatyökalu / MDM).
    if let Ok(path) = std::env::var("KOTISATAMA_EMPLOYER_WHITELIST_PATH") {
        push(PathBuf::from(path));
    }
    // 2) Data-hakemisto (jaettu `user-whitelist.json`:n kanssa).
    let data_dir = std::env::var("KOTISATAMA_DATA_DIR").unwrap_or_else(|_| "index-data".into());
    push(PathBuf::from(&data_dir).join("employer-whitelist.json"));
    push(PathBuf::from("index-data/cache/employer-whitelist.json"));
    // 3) Repo-config (kehitys) + exe-viereinen (paketoitu desktop).
    push(PathBuf::from("config/employer-whitelist.json"));
    if let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        let path = exe_dir.join("config/employer-whitelist.json");
        if path.is_file() {
            push(path);
        }
        let path = exe_dir.join("employer-whitelist.json");
        if path.is_file() {
            push(path);
        }
    }
    candidates
}

/// Oletus tallennuspolku admin-lisäyksille (ensimmäinen kirjoitettava ehdokas).
pub fn employer_whitelist_path() -> PathBuf {
    if let Ok(path) = std::env::var("KOTISATAMA_EMPLOYER_WHITELIST_PATH") {
        if !path.trim().is_empty() {
            return PathBuf::from(path);
        }
    }
    let data_dir = std::env::var("KOTISATAMA_DATA_DIR").unwrap_or_else(|_| "index-data".into());
    PathBuf::from(data_dir).join("employer-whitelist.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_when_missing_file() {
        let list = EmployerWhitelist::load_from_path(
            std::path::Path::new("/ei-ole/employer-whitelist.json"),
        )
        .unwrap();
        assert!(list.is_empty());
    }

    #[test]
    fn add_and_match_subdomain() {
        let mut list = EmployerWhitelist::empty();
        assert!(list.add_domain("https://www.firma.fi/intra", None).unwrap());
        assert!(list.contains_host("intra.firma.fi"));
        assert!(!list.contains_host("firma.fi.example.com"));
        assert!(!list.add_domain("firma.fi", None).unwrap());
    }

    #[test]
    fn remove_domain() {
        let mut list = EmployerWhitelist::empty();
        list.add_domain("firma.fi", None).unwrap();
        assert!(list.remove_domain("FIRMA.fi").unwrap());
        assert!(list.is_empty());
    }
}
