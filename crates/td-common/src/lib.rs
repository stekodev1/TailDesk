//! Shared configuration, brand constants, OS paths, error types, and logging for TailDesk.

pub mod audit;
pub mod brand;
pub mod config;
pub mod error;
pub mod logging;
pub mod paths;

pub use audit::{append_audit_entry, export_sanitized_diagnostics, read_audit_entries, AuditEntry};
pub use config::AppConfig;
pub use error::{TdError, TdResult};
pub use paths::AppPaths;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{IncomingPolicy, ListenScope, QualityPreset, ThemeMode};

    #[test]
    fn config_roundtrip_save_and_load() {
        let dir = tempfile::tempdir().expect("tempdir");
        let paths = AppPaths::from_root(dir.path());
        paths.ensure_all().expect("ensure dirs");

        let cfg_path = paths.config_file();
        let default_cfg = AppConfig::load_or_default(&cfg_path).expect("default load");
        assert_eq!(default_cfg.network.port, brand::DEFAULT_PORT);
        assert_eq!(default_cfg.ui.language, "es");
        assert_eq!(default_cfg.ui.theme, ThemeMode::Dark);

        let mut custom = default_cfg;
        custom.device_name = "PC-Test".to_string();
        custom.network.port = 47801;
        custom.network.listen_scope = ListenScope::TailscaleOnly;
        custom.security.incoming_policy = IncomingPolicy::UnattendedOnly;
        custom.video.preset = QualityPreset::Quality;
        custom.video.yuv444 = true;
        custom.ui.ui_scale_percent = 125;

        custom.save(&cfg_path).expect("save");
        let reloaded = AppConfig::load_or_default(&cfg_path).expect("reload");
        assert_eq!(custom, reloaded);
    }

    #[test]
    fn config_validation_rejects_invalid_values() {
        let mut cfg = AppConfig::default();
        cfg.network.port = 0;
        assert!(cfg.validate().is_err());

        let mut cfg2 = AppConfig::default();
        cfg2.ui.ui_scale_percent = 50;
        assert!(cfg2.validate().is_err());
    }

    #[test]
    fn audit_log_and_sanitized_diagnostics_redact_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let audit_path = dir.path().join("audit.jsonl");
        let entry = AuditEntry {
            ts_unix: 1700000000,
            peer_id: "391004221".into(),
            peer_name: "PC-Casa".into(),
            remote_ip: "100.84.12.10".into(),
            event: "session_end".into(),
            duration_secs: Some(120),
            detail: None,
        };
        append_audit_entry(&audit_path, &entry).unwrap();
        let entries = read_audit_entries(&audit_path).unwrap();
        assert_eq!(entries, vec![entry]);

        let mut cfg = AppConfig::default();
        cfg.security.unattended_password_hash = Some("$argon2id$secret".into());
        let diag_path = dir.path().join("diag.txt");
        export_sanitized_diagnostics(&cfg, &diag_path).unwrap();
        let raw = std::fs::read_to_string(&diag_path).unwrap();
        assert!(!raw.contains("$argon2id$secret"));
        assert!(raw.contains("<REDACTED>"));
    }
}
