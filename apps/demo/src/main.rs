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

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);

    let (Some(folder), Some(program)) = (arguments.next(), arguments.next()) else {
        eprintln!("Usage: samrr-demo <folder> <program> [arguments]");

        return ExitCode::FAILURE;
    };

    let ran = prepare(&PathBuf::from(folder)).and_then(|environment| {
        Command::new(program)
            .args(arguments)
            .envs(environment)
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

/// Put the Steam in `folder`, and give the variables that lead a program to it.
///
/// The settings and the pictures of whoever runs this are left alone: the program is given
/// folders of its own for them, as far as the system lets it be told.
fn prepare(folder: &Path) -> io::Result<Vec<(&'static str, PathBuf)>> {
    fs::create_dir_all(folder)?;
    let folder = folder.canonicalize()?;

    let games = games::all();
    let options = env::var("SAMRR_DEMO_OPTIONS").unwrap_or_default();
    let options: Vec<&str> = options
        .split(',')
        .filter(|option| !option.is_empty())
        .collect();
    let steam = FakeSteam::install_in(&folder.join("steam"), &games, &options)?;

    let cache = folder.join("cache");
    let pictures = PictureStore::new(cache.join("samrr/pictures"));

    for game in &games {
        draw(game, &steam, &pictures)?;
    }

    let mut environment: Vec<_> = steam.environment().into();
    environment.push(("XDG_CACHE_HOME", cache));
    environment.push(("XDG_CONFIG_HOME", folder.join("config")));

    Ok(environment)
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
