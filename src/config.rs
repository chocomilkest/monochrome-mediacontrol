use cosmic::cosmic_config::{
    self, CosmicConfigEntry, cosmic_config_derive::CosmicConfigEntry,
    Config as CosmicConfig, Error as ConfigError
};
use super::Applet;

#[derive(Debug, Clone, CosmicConfigEntry, Eq, PartialEq)]
#[version = 1]
pub struct Config {
    pub title_hide: bool,
    pub title_left: bool,
    pub title_max_limit: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            title_hide: false,
            title_left: false,
            title_max_limit: 32,
        }
    }
}

impl Applet {
    pub fn update_config<C>(&mut self, callback: C)
    where
        C: FnOnce(&mut Config, &CosmicConfig) -> Result<bool, ConfigError>,
    {
        let mut config = self.config.clone();
        let result = cosmic_config::Config::new(super::APP_ID, Config::VERSION)
            .and_then(|store| callback(&mut config, &store));

        match result {
            Ok(_) => self.config = config,
            Err(error) => eprintln!("Could not save title position: {error}"),
        }
    }
}
