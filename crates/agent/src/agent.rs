//! The side that asks.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use samrr_core::{Changes, Game};
use samrr_library::{App, Details};
use samrr_steam::{APP_ID_ENV, GAME_ID_ENVS};

use crate::errors::{AgentError, AgentErrorKind};
use crate::helpers::{agent_command, decode, encode};
use crate::types::{AccountInfo, AppListing, Outcome, Request, Response};

/// A program that talks to Steam as one app, or as none.
///
/// Each method asks it for something and waits for the answer, which can take as long as
/// Steam needs to ask its servers. A window asks from a thread of its own.
///
/// The agent ends when this is dropped.
#[derive(Debug)]
pub struct Agent {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    account: AccountInfo,
}

impl Agent {
    /// Start `command` as an agent that talks to Steam as `app_id`, or as no app, which is
    /// enough to ask for the library.
    ///
    /// # Errors
    ///
    /// An [`AgentError`] when the program does not start, or cannot talk to Steam.
    pub fn start(mut command: Command, app_id: Option<u32>) -> Result<Self, AgentError> {
        // Whatever app Samrr itself was started as, such as when it is in the library of Steam, is
        // none of the agent's business.
        match app_id {
            Some(app_id) => command.env(APP_ID_ENV, app_id.to_string()),
            None => command.env_remove(APP_ID_ENV),
        };

        for name in GAME_ID_ENVS {
            command.env_remove(name);
        }

        hide_window(&mut command);

        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(AgentError::lost)?;

        let (input, output) = Option::zip(child.stdin.take(), child.stdout.take())
            .ok_or(AgentError::lost("it cannot be talked to"))?;
        let mut output = BufReader::new(output);

        match listen(&mut output) {
            Ok(Response::Ready(account)) => Ok(Self {
                child,
                input,
                output,
                account,
            }),
            other => {
                end(&mut child);

                Err(unexpected(other))
            }
        }
    }

    /// Start this very program again as an agent, as `app_id` or as no app.
    ///
    /// # Errors
    ///
    /// An [`AgentError`] when the system does not say where this program is, or when the agent
    /// does not start.
    pub fn of_this_program(app_id: Option<u32>) -> Result<Self, AgentError> {
        Self::start(agent_command().map_err(AgentError::lost)?, app_id)
    }

    /// Whom and what the agent talks to.
    #[must_use]
    pub fn account(&self) -> &AccountInfo {
        &self.account
    }

    /// Ask for every app the account owns.
    ///
    /// # Errors
    ///
    /// An [`AgentError`] when the agent ended.
    pub fn list_apps(&mut self) -> Result<AppListing, AgentError> {
        match self.ask(&Request::ListApps) {
            Ok(Response::Apps(apps)) => Ok(apps),
            other => Err(unexpected(other)),
        }
    }

    /// Ask for one app by its number.
    ///
    /// # Errors
    ///
    /// An [`AgentError`] when the account does not own it, or the agent ended.
    pub fn describe_app(&mut self, app_id: u32) -> Result<App, AgentError> {
        match self.ask(&Request::DescribeApp(app_id)) {
            Ok(Response::App(app)) => Ok(app),
            other => Err(unexpected(other)),
        }
    }

    /// Ask what there is to know about one app by its number.
    ///
    /// # Errors
    ///
    /// An [`AgentError`] when the account does not own it, or the agent ended.
    pub fn details(&mut self, app_id: u32) -> Result<Details, AgentError> {
        match self.ask(&Request::Details(app_id)) {
            Ok(Response::Details(details)) => Ok(details),
            other => Err(unexpected(other)),
        }
    }

    /// Ask how many of a hundred players have each achievement of a game, in the order of the game.
    /// What Steam does not know in a while is left open.
    ///
    /// # Errors
    ///
    /// An [`AgentError`] when the agent ended.
    pub fn percentages(&mut self, game: &Game) -> Result<Vec<Option<f32>>, AgentError> {
        let ids = game.achievements.iter().map(|it| it.id.clone()).collect();

        match self.ask(&Request::Percentages(ids)) {
            Ok(Response::Percentages(percentages)) => Ok(percentages),
            other => Err(unexpected(other)),
        }
    }

    /// Make sure that an account is still the one that is signed in, before something is done that
    /// was decided about that one.
    ///
    /// # Errors
    ///
    /// An [`AgentError`] when another one is.
    pub fn expect_account(&self, steam_id: u64) -> Result<(), AgentError> {
        if self.account.steam_id == steam_id {
            return Ok(());
        }

        Err(AgentError::new(
            AgentErrorKind::OtherAccount,
            "another account is signed in to Steam now, and this is about the one before; reload to \
             see where the new one stands",
        ))
    }

    /// Ask where the player stands with the game the agent runs as.
    ///
    /// # Errors
    ///
    /// An [`AgentError`] when the account does not own the game, when the game has nothing to
    /// manage, when Steam does not answer, or when the agent ended.
    pub fn load(&mut self) -> Result<Game, AgentError> {
        self.game(&Request::Load)
    }

    /// Store changes to the game, and tell what came of it. When one is refused, none is stored.
    /// Those that go against the limits Steam knows are taken back, and the others are stored.
    ///
    /// # Errors
    ///
    /// An [`AgentError`] when Steam does not take a change or does not answer, or when the
    /// agent ended. One of the kind [`Unread`](crate::AgentErrorKind::Unread) says that all of
    /// them are stored, and one of the kind [`Unanswered`](crate::AgentErrorKind::Unanswered)
    /// that some may be.
    pub fn store(&mut self, changes: Changes) -> Result<Outcome, AgentError> {
        match self.ask(&Request::Store(changes)) {
            Ok(Response::Stored(outcome)) => Ok(outcome),
            other => Err(unexpected(other)),
        }
    }

    /// Set the statistics of the game back to where they started, lock its achievements too
    /// when told so, and tell where the player then stands.
    ///
    /// # Errors
    ///
    /// An [`AgentError`] when Steam refuses or does not answer, or when the agent ended. One of
    /// the kind [`Unread`](crate::AgentErrorKind::Unread) says that it is done all the same.
    pub fn reset(&mut self, achievements_too: bool) -> Result<Game, AgentError> {
        self.game(&Request::Reset { achievements_too })
    }

    /// Ask for something that is answered with where the player stands.
    fn game(&mut self, request: &Request) -> Result<Game, AgentError> {
        match self.ask(request) {
            Ok(Response::Game(game)) => Ok(game),
            other => Err(unexpected(other)),
        }
    }

    /// Ask for something, and wait for the answer.
    fn ask(&mut self, request: &Request) -> Result<Response, AgentError> {
        let request = encode(request).map_err(AgentError::lost)?;

        self.input
            .write_all(request.as_bytes())
            .and_then(|()| self.input.flush())
            .map_err(AgentError::lost)?;

        listen(&mut self.output)
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        end(&mut self.child);
    }
}

/// End an agent, and wait until it is gone, so that Steam no longer takes it for a game.
fn end(child: &mut Child) {
    // It may have ended by itself, which is as good.
    let _ = child.kill();
    let _ = child.wait();
}

/// Wait for the next answer, passing over whatever else is printed.
fn listen(output: &mut impl BufRead) -> Result<Response, AgentError> {
    let mut line = Vec::new();

    loop {
        line.clear();

        if output
            .read_until(b'\n', &mut line)
            .map_err(AgentError::lost)?
            == 0
        {
            return Err(AgentError::lost("it ended without an answer"));
        }

        if let Some(response) = decode(&String::from_utf8_lossy(&line)) {
            return response.map_err(AgentError::lost);
        }
    }
}

/// The error an answer stands for, when it is not the one that was waited for.
fn unexpected(answer: Result<Response, AgentError>) -> AgentError {
    match answer {
        Ok(Response::Failed(error)) | Err(error) => error,
        Ok(_) => AgentError::lost("it answered something else than it was asked"),
    }
}

/// Keep a program that writes to a console from opening one.
#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    /// The flag that starts a program without a console of its own.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    command.creation_flags(CREATE_NO_WINDOW);
}

/// Only Windows opens a console for a program.
#[cfg(not(windows))]
fn hide_window(_command: &mut Command) {}
