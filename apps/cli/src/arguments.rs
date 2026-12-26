//! What can be asked for.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

/// Manage the achievements and statistics of the games on a Steam account.
///
/// Steam has to be running, with the account signed in.
#[derive(Debug, Parser)]
#[command(
    name = "samrr-cli",
    version,
    about,
    after_help = "Use it at your own risk. Changing achievements and statistics can go against the \
                  rules of Steam or of a game: https://samrr.ouss.es/disclaimer.html"
)]
pub(crate) struct Arguments {
    /// What to do.
    #[command(subcommand)]
    pub command: Command,
}

/// What to do.
#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Print what Samrr finds of Steam, and what it does not
    Doctor,

    /// List the games the account owns
    Games {
        /// Only those with this in their name, or with this number
        #[arg(short, long, default_value = "")]
        search: String,

        /// Demos, mods and software too, and what has no achievements
        #[arg(short, long)]
        all: bool,

        /// What to print them in the order of
        #[arg(long, value_enum, default_value_t)]
        sort: Order,

        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },

    /// Print the achievements and statistics of a game
    Show {
        /// The number Steam knows the game by
        app_id: u32,

        /// Print JSON instead of text
        #[arg(long)]
        json: bool,

        /// Print a table with commas between its values instead of text
        #[arg(long, conflicts_with = "json")]
        csv: bool,
    },

    /// Unlock achievements of a game
    Unlock(Which),

    /// Lock achievements of a game
    Lock {
        #[command(flatten)]
        which: Which,

        /// Do it, which loses the dates they were unlocked
        #[arg(long)]
        yes: bool,
    },

    /// Set a statistic of a game
    SetStat {
        /// The number Steam knows the game by
        app_id: u32,

        /// The id of the statistic, as `show` prints it
        id: String,

        /// What to set it to
        #[arg(allow_hyphen_values = true)]
        value: String,
    },

    /// Save where you stand with a game as a file
    Backup {
        /// The number Steam knows the game by
        app_id: u32,

        /// The file to save it as
        file: PathBuf,
    },

    /// Go back to where you stood with a game when a backup was saved
    Restore {
        /// The number Steam knows the game by
        app_id: u32,

        /// The backup
        file: PathBuf,

        /// Do it even if it locks achievements, which loses the dates they were unlocked
        #[arg(long)]
        yes: bool,
    },

    /// List what Samrr changed in Steam, the latest first
    History {
        /// The number Steam knows a game by, for that game only
        app_id: Option<u32>,

        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },

    /// Set every statistic of a game back to where it started
    Reset {
        /// The number Steam knows the game by
        app_id: u32,

        /// Lock every achievement too
        #[arg(long)]
        achievements: bool,

        /// Do it, which cannot be undone
        #[arg(long)]
        yes: bool,
    },
}

/// What games are printed in the order of.
#[derive(Debug, Clone, Copy, Default, ValueEnum)]
pub(crate) enum Order {
    /// Their names
    #[default]
    Name,

    /// When they were started last, the latest first
    LastPlayed,

    /// For how long they were played, the longest first
    Played,

    /// How much of their achievements is unlocked, the most first
    Progress,
}

/// Which achievements of a game.
#[derive(Debug, Args)]
pub(crate) struct Which {
    /// The number Steam knows the game by
    pub app_id: u32,

    /// The ids of the achievements, as `show` prints them
    #[arg(required_unless_present = "all")]
    pub ids: Vec<String>,

    /// Every achievement but the protected ones
    #[arg(long, conflicts_with = "ids")]
    pub all: bool,
}
