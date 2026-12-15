//! Application configuration persisted as TOML.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::brand::DEFAULT_PORT;
use crate::error::{TdError, TdResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ListenScope {
    #[default]
    Both,
    TailscaleOnly,
    LanOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IncomingPolicy {
    #[default]
    Accepting,
    UnattendedOnly,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum QualityPreset {
    Speed,
    #[default]
    Balanced,
    Quality,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PreferredCodec {
    #[default]
    Auto,
    H264,
    Hevc,
    Av1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    pub port: u16,
    pub listen_scope: ListenScope,
    pub prefer_lan: bool,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            listen_scope: ListenScope::Both,
            prefer_lan: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SecurityConfig {
    pub incoming_policy: IncomingPolicy,
    pub unattended_enabled: bool,
    pub unattended_password_hash: Option<String>,
    pub allow_privacy_mode: bool,
    pub show_active_border: bool,
    pub whitelist_enabled: bool,
    pub whitelist_device_ids: Vec<String>,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            incoming_policy: IncomingPolicy::Accepting,
            unattended_enabled: false,
            unattended_password_hash: None,
            allow_privacy_mode: false,
            show_active_border: true,
            whitelist_enabled: false,
            whitelist_device_ids: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoConfig {
    pub preset: QualityPreset,
    pub preferred_codec: PreferredCodec,
    pub target_fps: u32,
    pub max_bitrate_kbps: u32,
    pub yuv444: bool,
    pub vsync: bool,
    pub show_remote_cursor: bool,
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            preset: QualityPreset::Balanced,
            preferred_codec: PreferredCodec::Auto,
            target_fps: 60,
            max_bitrate_kbps: 40_000,
            yuv444: false,
            vsync: false,
            show_remote_cursor: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AudioConfig {
    pub enabled_by_default: bool,
    pub output_device: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub language: String,
    pub theme: ThemeMode,
    pub minimize_to_tray: bool,
    pub start_with_system: bool,
    pub ui_scale_percent: u16,
    pub onboarding_completed: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            language: "es".to_string(),
            theme: ThemeMode::Dark,
            minimize_to_tray: true,
            start_with_system: false,
            ui_scale_percent: 100,
            onboarding_completed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ServerMode {
    #[default]
    Auto,
    DirectOnly,
    ServerOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub mode: ServerMode,
    pub host: String,
    pub pubkey: String,
    pub port: u16,
    pub insecure_dev: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            mode: ServerMode::Auto,
            host: option_env!("TAILDESK_SERVER_HOST")
                .unwrap_or("")
                .to_string(),
            pubkey: option_env!("TAILDESK_SERVER_PUBKEY")
                .unwrap_or("")
                .to_string(),
            port: 443,
            insecure_dev: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardMode {
    #[default]
    Translated,
    Physical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardConfig {
    pub mode: KeyboardMode,
    pub map_cmd_ctrl: bool,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            mode: KeyboardMode::Translated,
            map_cmd_ctrl: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub device_name: String,
    pub log_level: String,
    pub server: ServerConfig,
    pub network: NetworkConfig,
    pub security: SecurityConfig,
    pub video: VideoConfig,
    pub audio: AudioConfig,
    pub keyboard: KeyboardConfig,
    pub ui: UiConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        let hostname = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "TailDesk-PC".to_string());
        Self {
            device_name: hostname,
            log_level: "info".to_string(),
            server: ServerConfig::default(),
            network: NetworkConfig::default(),
            security: SecurityConfig::default(),
            video: VideoConfig::default(),
            audio: AudioConfig::default(),
            keyboard: KeyboardConfig::default(),
            ui: UiConfig::default(),
        }
    }
}

impl AppConfig {
    /// Load configuration from a TOML file, returning defaults if it does not exist.
    pub fn load_or_default(path: &Path) -> TdResult<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path).map_err(|source| TdError::IoPath {
            path: path.to_path_buf(),
            source,
        })?;
        let cfg: Self = toml::from_str(&raw)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Persist configuration atomically (write temp file then rename).
    pub fn save(&self, path: &Path) -> TdResult<()> {
        self.validate()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| TdError::IoPath {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let encoded = toml::to_string_pretty(self)?;
        let tmp_path = path.with_extension("toml.tmp");
        std::fs::write(&tmp_path, encoded).map_err(|source| TdError::IoPath {
            path: tmp_path.clone(),
            source,
        })?;
        std::fs::rename(&tmp_path, path).map_err(|source| TdError::IoPath {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(())
    }

    pub fn validate(&self) -> TdResult<()> {
        if self.network.port == 0 {
            return Err(TdError::InvalidConfig("network.port cannot be 0".into()));
        }
        if !(90..=150).contains(&self.ui.ui_scale_percent) {
            return Err(TdError::InvalidConfig(
                "ui.ui_scale_percent must be between 90 and 150".into(),
            ));
        }
        if self.video.target_fps == 0 || self.video.target_fps > 240 {
            return Err(TdError::InvalidConfig(
                "video.target_fps must be between 1 and 240".into(),
            ));
        }
        Ok(())
    }
}
