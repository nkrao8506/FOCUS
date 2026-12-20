use crate::settings::Settings;
use std::io::{self, Write};
use thiserror::Error;

pub trait AudioNotifier {
    fn notify_completion(&self) -> io::Result<()>;
}

#[derive(Default)]
pub struct TerminalBell;

impl AudioNotifier for TerminalBell {
    fn notify_completion(&self) -> io::Result<()> {
        let mut stdout = io::stdout().lock();
        stdout.write_all(b"\x07")?;
        stdout.flush()
    }
}

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("audio notification failed: {0}")]
    Output(#[from] io::Error),
}

pub fn notify_session_completion(
    settings: Settings,
    notifier: &impl AudioNotifier,
) -> Result<bool, AudioError> {
    if !settings.sound_enabled() {
        return Ok(false);
    }
    notifier.notify_completion()?;
    Ok(true)
}

#[cfg(test)]
mod tests;
