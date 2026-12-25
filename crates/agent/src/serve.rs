//! The side that answers.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;

use samrr_library::{Library, describe_app, list_apps};
use samrr_locate::{SteamInstall, find_install};
use samrr_steam::Session;

use crate::consts::IDLE_INTERVAL;
use crate::errors::{AgentError, AgentErrorKind};
use crate::helpers::{SteamAccount, decode, encode, load, reset, store};
use crate::types::{AccountInfo, AppListing, Request, Response};

/// Talk to Steam for whoever started this program, until they are done.
///
/// Requests come in on the standard input and answers go out on the standard output. The
/// agent ends when its input does, which is also what happens when the program that started
/// it is gone.
pub fn serve() -> ExitCode {
    let steam = find_install()
        .map_err(AgentError::from)
        .and_then(|install| {
            let session = Session::connect(install.client_library())?;

            Ok((install, session))
        });

    let (install, session) = match steam {
        Ok(steam) => steam,
        Err(error) => {
            // Whoever started it is gone when this fails, and there is nobody else to tell.
            let _ = say(&Response::Failed(error));

            return ExitCode::FAILURE;
        }
    };

    let requests = listen();
    let ready = say(&Response::Ready(account(&install, &session)));

    match ready.and_then(|()| answer_all(&install, &session, &requests)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// Answer each request until there are no more.
fn answer_all(
    install: &SteamInstall,
    session: &Session,
    requests: &Receiver<Request>,
) -> io::Result<()> {
    loop {
        match requests.recv_timeout(IDLE_INTERVAL) {
            Ok(request) => {
                say(&answer(install, session, request).unwrap_or_else(Response::Failed))?;
            }
            Err(RecvTimeoutError::Timeout) => session.forget_callbacks(),
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

/// Do what a request asks for.
fn answer(
    install: &SteamInstall,
    session: &Session,
    request: Request,
) -> Result<Response, AgentError> {
    let account = SteamAccount(session);
    let language = session.language();
    let library = Library {
        install,
        account: &account,
        account_id: session.steam_id().account_id(),
        language: &language,
    };

    match request {
        Request::ListApps => {
            let list = list_apps(&library);

            Ok(Response::Apps(AppListing {
                apps: list.apps,
                warning: list.incomplete.map(|error| error.to_string()),
            }))
        }
        Request::DescribeApp(app_id) => describe_app(&library, app_id)
            .map(Response::App)
            .ok_or_else(|| {
                AgentError::new(
                    AgentErrorKind::NotOwned,
                    format!("this account does not own app {app_id}"),
                )
            }),
        Request::Load => load(session, install).map(Response::Game),
        Request::Store(changes) => store(session, install, &changes).map(Response::Game),
        Request::Reset { achievements_too } => {
            reset(session, install, achievements_too).map(Response::Game)
        }
    }
}

/// Whom and what the agent talks to.
fn account(install: &SteamInstall, session: &Session) -> AccountInfo {
    AccountInfo {
        steam_id: session.steam_id().0,
        online: session.is_online(),
        language: session.language(),
        steam_root: install.root().to_path_buf(),
        client_library: install.client_library().to_path_buf(),
    }
}

/// Read requests as they come, apart from the thread that talks to Steam, so that it can let
/// go of what Steam says while there are none.
fn listen() -> Receiver<Request> {
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            // A line that is not a request ends the conversation: whoever asked waits for an
            // answer that would never come, and learns more from the agent ending.
            let request = match decode(&line) {
                Some(Ok(request)) => request,
                Some(Err(_)) => break,
                None => continue,
            };

            if sender.send(request).is_err() {
                break;
            }
        }
    });

    receiver
}

/// Give an answer.
fn say(response: &Response) -> io::Result<()> {
    let mut output = io::stdout().lock();
    output.write_all(encode(response)?.as_bytes())?;

    output.flush()
}
