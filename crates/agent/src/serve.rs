//! The side that answers.

use std::io::{self, BufRead, Write};
use std::process::{self, ExitCode};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;
use std::{env, thread};

use samrr_library::{Library, app_details, describe_app, list_apps};
use samrr_locate::{SteamInstall, find_install};
use samrr_steam::Session;

use crate::consts::{IDLE_INTERVAL, PATIENCE, PATIENCE_ENV, PERCENTAGES_TIMEOUT};
use crate::errors::{AgentError, AgentErrorKind};
use crate::helpers::{SteamAccount, decode, encode, load, reset, store};
use crate::types::{AccountInfo, AppListing, Request, Response};
use crate::watch::Watch;

/// Talk to Steam for whoever started this program, until they are done.
///
/// Requests come in on the standard input and answers go out on the standard output. The
/// agent ends when its input does, which is also what happens when the program that started
/// it is gone.
pub fn serve() -> ExitCode {
    let watch = Watch::new(patience(), give_up);
    let steam = watch.over(|| {
        let install = find_install()?;
        let session = Session::connect(install.client_library())?;
        let account = account(&session);

        Ok((install, session, account))
    });

    let (install, session, account) = match steam {
        Ok(steam) => steam,
        Err(error) => {
            // Whoever started it is gone when this fails, and there is nobody else to tell.
            let _ = say(&Response::Failed(error));

            return ExitCode::FAILURE;
        }
    };

    let requests = listen();
    let ready = say(&Response::Ready(account));

    let answered = ready.and_then(|()| answer_all(&install, &session, &requests, &watch));

    // Letting go of the client is a call into it as well.
    watch.over(|| drop(session));

    match answered {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// How long Steam is waited for.
fn patience() -> Duration {
    env::var(PATIENCE_ENV)
        .ok()
        .and_then(|seconds| seconds.parse().ok())
        .map_or(PATIENCE, Duration::from_secs)
}

/// Say that Steam does not answer, and end, as nothing else ends what waits for it.
fn give_up() {
    // Whoever asked is gone when this fails.
    let _ = say(&Response::Failed(AgentError::new(
        AgentErrorKind::Unanswered,
        format!(
            "Steam did not answer within {} seconds and may be frozen",
            patience().as_secs()
        ),
    )));

    process::exit(1);
}

/// Answer each request until there are no more.
fn answer_all(
    install: &SteamInstall,
    session: &Session,
    requests: &Receiver<Request>,
    watch: &Watch,
) -> io::Result<()> {
    loop {
        match requests.recv_timeout(IDLE_INTERVAL) {
            Ok(request) => {
                let answer = watch.over(|| answer(install, session, request));

                say(&answer.unwrap_or_else(Response::Failed))?;
            }
            Err(RecvTimeoutError::Timeout) => watch.over(|| session.forget_callbacks()),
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
            .ok_or_else(|| not_owned(app_id)),
        Request::Details(app_id) => app_details(&library, app_id)
            .map(Response::Details)
            .ok_or_else(|| not_owned(app_id)),
        Request::Load => load(session, install).map(Response::Game),
        Request::Percentages(ids) => Ok(Response::Percentages(if session.is_online() {
            session.percentages(&ids, PERCENTAGES_TIMEOUT)
        } else {
            // They come from the servers of Steam, and nobody has to wait for that.
            vec![None; ids.len()]
        })),
        Request::Store(changes) => store(session, install, &changes).map(Response::Stored),
        Request::Reset { achievements_too } => {
            reset(session, install, achievements_too).map(Response::Game)
        }
    }
}

/// Why an app is not told of.
fn not_owned(app_id: u32) -> AgentError {
    AgentError::new(
        AgentErrorKind::NotOwned,
        format!("this account does not own app {app_id}"),
    )
}

/// What the agent talks to.
fn account(session: &Session) -> AccountInfo {
    AccountInfo {
        steam_id: session.steam_id().0,
        online: session.is_online(),
        language: session.language(),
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
