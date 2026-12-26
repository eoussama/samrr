//! Samrr on a Steam that is not there.
//!
//! `cargo run -p samrr-demo -- <folder> <program> [arguments]` puts a Steam with made-up games
//! in a folder, and runs a program that finds it in place of the real one. Nothing it does
//! reaches Steam or its servers.

mod artwork;
mod games;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs, io};

use samrr_fake_steam::{FakeApp, FakeSteam};
use samrr_library::achievement_icon_url;
use samrr_pictures::PictureStore;
use samrr_storage::{Homes, Storage, write_whole};

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);

    let (Some(folder), Some(program)) = (arguments.next(), arguments.next()) else {
        eprintln!("Usage: samrr-demo <folder> <program> [arguments]");

        return ExitCode::FAILURE;
    };

    let ran = prepare(Path::new(&folder), Path::new(&program)).and_then(|(program, steam)| {
        Command::new(program)
            .args(arguments)
            .envs(steam.environment())
            .status()
    });

    match ran {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("error: {error}");

            ExitCode::FAILURE
        }
    }
}

/// Put a Steam in `folder` and the program beside it, and give both.
///
/// Samrr keeps what it saves beside itself. In a folder of its own it leaves the settings of
/// whoever runs this alone, and finds pictures there that were never downloaded.
fn prepare(folder: &Path, program: &Path) -> io::Result<(PathBuf, FakeSteam)> {
    let home = folder.join("app");
    fs::create_dir_all(&home)?;

    let folder = folder.canonicalize()?;
    let home = folder.join("app");
    let program = bring(program, &home)?;

    let games = games::all();
    let everything = [games.clone(), games::without_pictures()].concat();
    let options = env::var("SAMRR_DEMO_OPTIONS").unwrap_or_default();
    let options: Vec<&str> = options
        .split(',')
        .filter(|option| !option.is_empty())
        .collect();
    let steam = FakeSteam::install_in(&folder.join("steam"), &everything, &options)?;
    let storage = Storage::open(Homes {
        program: Some(home),
        ..Homes::default()
    });
    let pictures = PictureStore::new(storage.pictures());

    // Whoever tries this out wants to see the games, and nothing here reaches for the internet.
    // Settings that are there already are those of whoever put them there.
    let settings = storage.settings();

    if !settings.exists() {
        write_whole(&settings, br#"{ "understood": true, "updates": false }"#)?;
    }

    for game in &games {
        draw(game, &steam, &pictures)?;
    }

    Ok((program, steam))
}

/// Put a program in a folder, in place of one that was put there before.
fn bring(program: &Path, folder: &Path) -> io::Result<PathBuf> {
    let name = program.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let place = folder.join(name);

    // What stays is in the way of the program, which then says so.
    let _ = fs::remove_file(&place);

    // The same file under another name takes no room, but has to be on the same disk.
    fs::hard_link(program, &place).or_else(|_| fs::copy(program, &place).map(drop))?;

    Ok(place)
}

/// Draw the pictures of a game where Steam and Samrr would keep them.
fn draw(game: &FakeApp, steam: &FakeSteam, pictures: &PictureStore) -> io::Result<()> {
    let header = steam
        .install()
        .library_cache()
        .join(game.id.to_string())
        .join("header.jpg");
    artwork::draw(&header, 460, 215, game.id, false)?;

    for (number, achievement) in (0..).zip(&game.achievements) {
        let icon = achievement.id.to_lowercase();
        let seed = game.id.wrapping_mul(31).wrapping_add(number);

        for (file, faded) in [
            (format!("{icon}.jpg"), false),
            (format!("{icon}_locked.jpg"), true),
        ] {
            let path = pictures.path(&achievement_icon_url(game.id, &file));

            artwork::draw(&path, 64, 64, seed, faded)?;
        }
    }

    Ok(())
}
