use crate::database::DatabaseError;
use crate::repository::SettingsRepository;
use crate::settings::Settings;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SettingsServiceError {
    #[error(transparent)]
    Persistence(#[from] DatabaseError),
}

#[derive(Default)]
pub struct SettingsService;

impl SettingsService {
    pub fn new() -> Self {
        Self
    }

    pub fn get_settings(
        &self,
        repository: &impl SettingsRepository,
    ) -> Result<Settings, SettingsServiceError> {
        Ok(repository.load_settings()?.unwrap_or_default())
    }

    pub fn save_settings(
        &self,
        repository: &mut impl SettingsRepository,
        settings: &Settings,
    ) -> Result<(), SettingsServiceError> {
        repository.save_settings(settings)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
