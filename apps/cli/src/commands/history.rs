//! What was changed in Steam, by the window or here.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use samrr_agent::Agent;
use samrr_history::{Change, Deed, Entry, History};
use samrr_storage::{Homes, Storage};

use super::print;
use crate::failure::Failure;

/// The history that the window beside this program shows as well.
fn shared() -> History {
    History::new(Storage::open(Homes::of_this_program()).history())
}

/// Write down what was changed. It was done in Steam, so that this fails is no failure of it.
pub(super) fn write_down(agent: &mut Agent, app_id: u32, deed: Deed, changes: Vec<Change>) {
    let name = agent
        .describe_app(app_id)
        .map_or_else(|_| format!("App {app_id}"), |app| app.name);
    let entry = Entry {
        at: Timestamp::now().as_second(),
        app_id,
        name,
        deed,
        changes,
    };

    if let Err(error) = shared().add(&entry) {
        eprintln!("The history could not be written: {error}");
    }
}

/// Print what was changed, in one game or in all of them.
pub(crate) fn history(app_id: Option<u32>, json: bool) -> Result<(), Failure> {
    let mut entries = shared().entries();
    entries.retain(|entry| app_id.is_none_or(|app_id| entry.app_id == app_id));

    print(&if json {
        super::json(&entries)?
    } else if entries.is_empty() {
        "Nothing was changed yet.\n".to_owned()
    } else {
        let texts: Vec<_> = entries.iter().map(entry_text).collect();

        texts.join("\n")
    })
}

/// An entry, with each change on a line of its own.
fn entry_text(entry: &Entry) -> String {
    let deed = match entry.deed {
        Deed::Stored => "stored",
        Deed::Undone => "undone",
        Deed::Reset => "reset",
    };
    let head = format!(
        "{}  {} ({}), {deed}",
        time_text(entry.at, "%Y-%m-%d %H:%M"),
        entry.name,
        entry.app_id,
    );
    let changes = entry
        .changes
        .iter()
        .map(|change| format!("  {}", change_text(change)));

    let lines: Vec<_> = [head].into_iter().chain(changes).collect();

    lines.join("\n") + "\n"
}

/// A change on a line.
fn change_text(change: &Change) -> String {
    match change {
        Change::Unlocked { id, name } => format!("unlocked {id}  {name}"),
        Change::Locked {
            id,
            name,
            unlocked_at,
        } => {
            let since = unlocked_at.map_or_default(|at| {
                format!(" (had been unlocked {})", time_text(at.into(), "%Y-%m-%d"))
            });

            format!("locked {id}  {name}{since}")
        }
        Change::Set { id, name, from, to } => {
            let from = from.map_or_default(|from| format!("{from} to "));

            format!("set {id}  {name}: {from}{to}")
        }
    }
}

/// A time in seconds since 1970 where the player is, written like `format`.
fn time_text(seconds: i64, format: &str) -> String {
    Timestamp::from_second(seconds).map_or_default(|time| {
        time.to_zoned_datetime(TimeZone::system())
            .strftime(format)
            .to_string()
    })
}
