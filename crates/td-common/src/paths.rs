//! OS-specific standard directories for TailDesk.

use std::path::{Path, PathBuf};

use crate::brand::{APP_NAME, APP_ORG, APP_QUALIFIER};
use crate::error::{TdError, TdResult};
use directories::ProjectDirs;

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub log_dir: PathBuf,
    pub recordings_dir: PathBuf,
}

impl AppPaths {
    /// Resolve OS-standard directories for TailDesk.
    pub fn resolve() -> TdResult<Self> {
        let proj = ProjectDirs::from(APP_QUALIFIER, APP_ORG, APP_NAME).ok_or(TdError::NoAppDirs)?;
        let config_dir = proj.config_dir().to_path_buf();
        let data_dir = proj.data_local_dir().to_path_buf();
        let cache_dir = proj.cache_dir().to_path_buf();
        let log_dir = data_dir.join("logs");
        let recordings_dir = data_dir.join("recordings");
        Ok(Self {
            config_dir,
            data_dir,
            cache_dir,
            log_dir,
            recordings_dir,
        })
    }

    /// Build paths rooted at a custom base directory (useful for portable mode and tests).
    pub fn from_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        Self {
            config_dir: root.join("config"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
            log_dir: root.join("logs"),
            recordings_dir: root.join("recordings"),
        }
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn ensure_all(&self) -> TdResult<()> {
        for dir in [
            &self.config_dir,
            &self.data_dir,
            &self.cache_dir,
            &self.log_dir,
            &self.recordings_dir,
        ] {
            std::fs::create_dir_all(dir).map_err(|source| TdError::IoPath {
                path: dir.clone(),
                source,
            })?;
        }
        Ok(())
    }
}
