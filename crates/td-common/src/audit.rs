//! Local audit log (JSONL) and sanitized diagnostic bundle exporter (Task 9.4).

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::TdResult;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEntry {
    pub ts_unix: u64,
    pub peer_id: String,
    pub peer_name: String,
    pub remote_ip: String,
    pub event: String,
    pub duration_secs: Option<u64>,
    pub detail: Option<String>,
}

pub fn append_audit_entry(audit_path: &Path, entry: &AuditEntry) -> TdResult<()> {
    if let Some(parent) = audit_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(audit_path)?;
    let line = serde_json::to_string(entry).unwrap_or_default();
    writeln!(f, "{line}")?;
    Ok(())
}

pub fn read_audit_entries(audit_path: &Path) -> TdResult<Vec<AuditEntry>> {
    if !audit_path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(audit_path)?;
    let mut out = Vec::new();
    for line in raw.lines().filter(|l| !l.trim().is_empty()) {
        if let Ok(entry) = serde_json::from_str::<AuditEntry>(line) {
            out.push(entry);
        }
    }
    Ok(out)
}

/// Export a sanitized diagnostic report (redacting password hashes and secrets).
pub fn export_sanitized_diagnostics(cfg: &crate::AppConfig, out_path: &Path) -> TdResult<()> {
    let mut redacted = cfg.clone();
    if redacted.security.unattended_password_hash.is_some() {
        redacted.security.unattended_password_hash = Some("<REDACTED>".into());
    }
    let body = format!(
        "# TailDesk Diagnostic Report\nversion = \"{}\"\n\n{}",
        crate::brand::APP_VERSION,
        toml::to_string_pretty(&redacted)?
    );
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(out_path, body)?;
    Ok(())
}
