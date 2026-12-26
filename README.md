<p align="center">
  <img width="100" src="./assets/logo.png" alt="Samrr logo">
</p>

<h1 align="center">Samrr</h1>
<p align="center">Steam Achievement Manager Rust Rewrite: manage the achievements and statistics of your Steam games, on Windows, Linux and macOS.</p>
<p align="center"><a href="https://to.ouss.es/samrr/live">samrr.ouss.es</a></p>

<p align="center">
    <img src="https://img.shields.io/github/v/tag/eoussama/samrr" alt="Latest tag" />
    <img src="https://img.shields.io/github/license/eoussama/samrr" alt="License" />
    <img src="https://img.shields.io/github/languages/code-size/eoussama/samrr" alt="Code size" />
    <a href="https://github.com/eoussama/samrr/actions/workflows/ci.yml"><img src="https://github.com/eoussama/samrr/actions/workflows/ci.yml/badge.svg" alt="Check workflow status" /></a>
    <a href="https://github.com/eoussama/samrr/actions/workflows/release.yml"><img src="https://github.com/eoussama/samrr/actions/workflows/release.yml/badge.svg" alt="Release workflow status" /></a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./assets/screenshots/dark.webp">
  <img src="./assets/screenshots/light.webp" alt="Samrr with Bongo Cat open: its achievements in a table with how many players have each and the day it was unlocked, and beside it two changes that are not stored yet">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./assets/screenshots/library-dark.webp">
  <img src="./assets/screenshots/library-light.webp" alt="The first page of Samrr: the games of the account with their pictures, and over them a search, the kinds that are shown, and their order">
</picture>

## Description

Samrr, also SAMRR, S.A.M.R.R or Summer, does what [Steam Achievement Manager](https://github.com/gibbed/SteamAchievementManager) does, rewritten from the ground up in Rust. It lists the games on your account, shows where you stand with each, and unlocks, locks and edits what you tell it to.

- **Native and light.** It is drawn on the GPU with [GPUI](https://gpui.rs), with no browser inside.
- **Windows, Linux and macOS.** The one for a Mac with a chip from Intel has not been tried with a real Steam yet.
- **Nothing is stored until you say so.** Every change is listed first, can be taken back one by one, and goes to Steam with the others. When Steam does not accept one, Samrr says so. What was stored can be undone, and Samrr asks before anything is lost for good.
- **It knows the rules.** Values a game does not allow are refused as you write them, and what only the game's servers can change is marked.
- **You can go back.** Where you stand with a game can be backed up and restored, and a history keeps what was changed and when, with the dates that locked achievements had.
- **It finds its way in a large library.** Search it, sort it by what was played last or is the most complete, and pin what you open often. Achievements can be sorted by how many players have them.
- **Ten languages.** English, Arabic, Chinese (simplified and traditional), French, German, Italian, Japanese, Korean and Spanish.
- **Portable.** Its settings, its history and the pictures it downloads stay in a folder beside it. Take its folder along, and everything comes with it.
- **It keeps to your computer.** The library is read from the files Steam keeps there. Pictures come from Steam's own servers, and once a day Samrr asks GitHub whether there is a newer version, which the settings can turn off.

> [!WARNING]
> Changing achievements and statistics is at your own risk. It may go against the Steam Subscriber Agreement or the terms of a game, and what comes of it for your account is your own responsibility. Samrr is not made for games that are played against others, where a changed statistic can be taken for cheating. While a game is open in Samrr, Steam shows the account as playing it. The [disclaimer](https://samrr.ouss.es/disclaimer.html) says more.

Samrr is not affiliated with Valve. Steam is a trademark of Valve Corporation. The [privacy policy](https://samrr.ouss.es/privacy.html) says what Samrr reads, saves and sends.

## Installation

Get the package for your system from the [latest release](https://to.ouss.es/samrr/download). Steam has to be running, with your account signed in.

| System  | Package                | How                                                                                         |
| ------- | ---------------------- | ------------------------------------------------------------------------------------------- |
| Windows | `samrr-*-windows.zip`  | Unpack it anywhere and start `samrr.exe`                                                    |
| Linux   | `samrr-*-linux.tar.gz` | Unpack it anywhere and start `samrr`. `./install.sh` adds it to your menu, if you want that |
| macOS   | `samrr-*-macos.tar.gz` | Unpack it anywhere and open `Samrr.app`, as told [below](#on-a-mac)                         |

Nothing has to be installed. What Samrr saves goes in `samrr-data` beside it, and the settings offer two other places: your user profile, or a folder you choose. Samrr moves everything there, and leaves a small `samrr-location.json` beside itself to find it again. In a folder it cannot write to, such as `Program Files`, it uses your user profile.

To update, put the files of the new version over the old ones. `samrr-data` is not among them, so everything stays.

It needs a 64-bit system: Windows 10 or later, macOS 12 or later, or a Linux with a Vulkan driver, which any that runs Steam games has.

### On a Mac

`aarch64` is for a Mac with a chip from Apple, and `x86_64` for one with a chip from Intel. Samrr loads a part of Steam, and both have to be made for the same chip. If Samrr says it cannot load it on a Mac with a chip from Apple, take the one for Intel.

Samrr is not signed with an account at Apple, so macOS does not open it at first. Either of these lets it, once:

- Open `Samrr.app`, and once it is refused, choose **Open Anyway** in **System Settings > Privacy & Security**. Then move `Samrr.app` to another folder in Finder: until then macOS runs it from a temporary place, and what it saves goes in your user profile.
- Or write this in Terminal with a space after it, drag the unpacked folder from Finder into the window, and press Enter. It covers `samrr-cli` too:

  ```bash
  xattr -dr com.apple.quarantine
  ```

## Command line

`samrr-cli` does the same from a terminal, and prints JSON for scripts with `--json`.

```bash
samrr-cli doctor                       # what is found of Steam, and what is not
samrr-cli games --search portal        # the games on the account, in another order with --sort
samrr-cli show 480                     # where you stand with a game, or a table with --csv
samrr-cli unlock 480 ACH_WIN_ONE_GAME  # one achievement, several, or --all
samrr-cli lock 480 --all --yes         # the same, which loses the dates they were unlocked
samrr-cli set-stat 480 NumGames 10     # a statistic, within the limits of the game
samrr-cli reset 480 --yes              # every statistic, and with --achievements those too
samrr-cli backup 480 spacewar.json     # where you stand, as a file
samrr-cli restore 480 spacewar.json    # back to it
samrr-cli history                      # what was changed, and when
```

When Samrr does not find Steam, `samrr-cli doctor` says where it looked. `SAMRR_STEAM_ROOT` tells it where to look instead.

## Packages

Samrr is a [Cargo](https://doc.rust-lang.org/cargo/) workspace. Each package tests itself and is used only through what it exports, and the apps bring them together.

| Package                                   | Description                                                                                                                  |
| ----------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| [`samrr-keyvalues`](crates/keyvalues)     | Valve's KeyValues format, read from its binary and its text form                                                             |
| [`samrr-schema`](crates/schema)           | What a game defines in Steam: its achievements and its statistics                                                            |
| [`samrr-locate`](crates/locate)           | Where Steam is installed, and where it keeps what Samrr reads                                                                |
| [`samrr-steam`](crates/steam)             | The Steam client, loaded from where it is installed and called through its own interfaces. Everything unsafe is in here      |
| [`samrr-library`](crates/library)         | What the account owns: each app with its name, its kind and its artwork                                                      |
| [`samrr-core`](crates/core)               | The changes made to a game, and which of them the game allows                                                                |
| [`samrr-agent`](crates/agent)             | The program that talks to Steam as one game, and the conversation the rest of Samrr has with it                              |
| [`samrr-pictures`](crates/pictures)       | The pictures of Steam, downloaded once and kept                                                                              |
| [`samrr-web`](crates/web)                 | What is downloaded, and from whom                                                                                            |
| [`samrr-updates`](crates/updates)         | Whether there is a newer Samrr                                                                                               |
| [`samrr-backup`](crates/backup)           | Where a player stood with a game, as a file                                                                                  |
| [`samrr-history`](crates/history)         | What was changed in Steam, and when                                                                                          |
| [`samrr-export`](crates/export)           | A game as a table for other programs                                                                                         |
| [`samrr-storage`](crates/storage)         | Where everything Samrr saves is, and moving it                                                                               |
| [`samrr-fake-steam`](crates/fake-steam)   | A Steam that is not there, with a client library in C++, for the tests                                                       |
| [`samrr`](apps/desktop)                   | The window                                                                                                                   |
| [`samrr-cli`](apps/cli)                   | The command line                                                                                                             |
| [`samrr-demo`](apps/demo)                 | Samrr on made-up games, to try it with no Steam and no account                                                               |

[How Samrr talks to Steam](docs/steam.md) explains the interfaces it calls, the files it reads, and why there is an agent.

## Development

Requires [Rust](https://rustup.rs), which installs the version the project is pinned to, and a C++ compiler for the tests: Visual Studio's on Windows. On Debian and Ubuntu, the window also needs:

```bash
sudo apt install build-essential pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev
```

```bash
cargo run -p samrr
```

| Command               | Description                                                                             |
| --------------------- | --------------------------------------------------------------------------------------- |
| `cargo run -p samrr`  | Start the window                                                                        |
| `cargo xtask audit`   | Look for known vulnerabilities, with [`cargo-audit`](https://crates.io/crates/cargo-audit) |
| `cargo xtask format`  | Check the format. `cargo fmt` applies it                                                |
| `cargo xtask lint`    | Lint the workspace                                                                      |
| `cargo xtask test`    | Run every test, those that use the window included. None needs Steam or a screen        |
| `cargo xtask build`   | Build the release                                                                       |
| `cargo xtask check`   | Run all of the above but the first, in order                                            |
| `cargo xtask package` | Put together what a release hands out, with [`cargo-about`](https://crates.io/crates/cargo-about) |
| `cargo xtask website` | Put together [the website](https://to.ouss.es/samrr/live), in `dist/website`                      |

To try the window on made-up games:

```bash
cargo build -p samrr
cargo run -p samrr-demo -- target/demo target/debug/samrr
```

For contributing guidelines, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
