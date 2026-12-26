//! Keeping where the player stands with a game in a file, and going back there.

use std::path::Path;
use std::time::UNIX_EPOCH;

use samrr_backup::{Backup, BackupError};
use samrr_core::Editor;

use super::change::store_when_sure;
use super::{connect, print};
use crate::failure::Failure;

/// Save where the player stands with a game. A file that is there already stays, as it may be all
/// that is left of an earlier day.
pub(crate) fn back_up(app_id: u32, file: &Path) -> Result<(), Failure> {
    if file.exists() {
        return Err(Failure::new(format!(
            "there is a file at {} already",
            file.display(),
        )));
    }

    let mut agent = connect(Some(app_id))?;
    let game = agent.load()?;
    let name = agent.describe_app(app_id)?.name;
    let now = UNIX_EPOCH.elapsed().unwrap_or_default().as_secs();

    Backup::new(app_id, &name, &game, now.cast_signed()).save(file)?;

    print(&format!("Saved as {}.\n", file.display()))
}

/// Go back to where the player stood when a backup was saved.
pub(crate) fn restore(app_id: u32, file: &Path, sure: bool) -> Result<(), Failure> {
    // What is wrong with the file is said without Steam.
    let backup = Backup::open(file, app_id)?;
    let mut agent = connect(Some(app_id))?;
    let mut editor = Editor::new(agent.load()?);
    let left_out = backup.restore(&mut editor).left_out;

    if left_out > 0 {
        eprintln!("Left out {left_out} that the game does not have or does not let go back.");
    }

    store_when_sure(&mut agent, &editor, sure)
}

impl From<BackupError> for Failure {
    fn from(error: BackupError) -> Self {
        Self::new(error.to_string())
    }
}
