use anyhow::{Context, Result};
use std::{env, path::PathBuf};
use wotool::config::{Config, TEMPLATE};

#[cfg(target_os = "linux")]
use super::linux::storage as platform;
#[cfg(windows)]
use super::windows as platform;
pub use platform::set_autostart;

pub struct Store {
    user: PathBuf,
    local: PathBuf,
    pub path: PathBuf,
    pub autostart: bool,
}

impl Store {
    pub fn load() -> Result<(Self, Config)> {
        let user = platform::user_path()?;
        let local = env::current_exe()?
            .with_file_name("Config")
            .join("Setting.json");
        let path = platform::saved_path()?.unwrap_or_else(|| user.clone());
        let config = if path.try_exists()? {
            Config::load(&path)?
        } else {
            let config = if local.try_exists()? {
                Config::load(&local)?
            } else {
                Config::parse(TEMPLATE)?
            };
            config.save(&path)?;
            config
        };
        platform::remember_path(&path)?;
        let autostart = platform::autostart_enabled()?;
        if autostart && let Err(e) = set_autostart(true) {
            super::message(&e.to_string());
        }
        Ok((
            Self {
                user,
                local,
                path,
                autostart,
            },
            config,
        ))
    }

    pub fn in_user_dir(&self) -> bool {
        self.path == self.user
    }

    pub fn relocate(&mut self, user: bool, config: &Config) -> Result<()> {
        let destination = if user { &self.user } else { &self.local };
        config
            .save(destination)
            .with_context(|| destination.display().to_string())?;
        platform::remember_path(destination)?;
        self.path.clone_from(destination);
        Ok(())
    }

    pub fn reveal(&self) -> Result<()> {
        platform::reveal(&self.path)
    }
}
