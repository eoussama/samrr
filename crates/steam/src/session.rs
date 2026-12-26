//! A conversation with the Steam client.

use std::env;
use std::ffi::{CStr, CString};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use crate::abi::{
    AppDataTable, AppsTable, CallCompleted, ClientTable, GetInterface, GetStat, Interface, SetStat,
    StatsReceived, StatsStored, UserStatsTable, UserTable, UtilsTable,
};
use crate::consts::{
    APP_DATA_LENGTH, APP_DATA_VERSION, APP_ID_ENV, APP_ID_MASK, APPS_VERSION, CALL_COMPLETED,
    DEFAULT_LANGUAGE, POLL_INTERVAL, RESULT_FAIL, RESULT_INVALID_PARAM, RESULT_OK, STATS_RECEIVED,
    STATS_STORED, USER_STATS_VERSION, USER_VERSION, UTILS_VERSION,
};
use crate::errors::SteamError;
use crate::helpers::{ClientLibrary, missing, owned_text, text_in};
use crate::types::{AchievementState, SteamId};

/// A conversation with the Steam client, for the account that is signed in.
///
/// A program talks to Steam as one app, or as none, for as long as it runs. Which one is
/// decided by [`APP_ID_ENV`] in the environment the program was started with. As an app, it
/// can read and change what the account achieved in it, and Steam shows the account as
/// playing it. As none, it can still ask what the account owns.
///
/// The conversation ends when the session is dropped.
#[derive(Debug)]
pub struct Session {
    connection: Connection,
    app_id: Option<u32>,
    user: Interface<UserTable>,
    user_stats: Interface<UserStatsTable>,
    apps: Interface<AppsTable>,
    app_data: Interface<AppDataTable>,
}

impl Session {
    /// Start talking to the client whose library is at `library`.
    ///
    /// # Errors
    ///
    /// A [`SteamError`] when the library does not load or is too old, when Steam is not
    /// running or has nobody signed in, or when it takes this program for another app than
    /// the one in its environment.
    pub fn connect(library: &Path) -> Result<Self, SteamError> {
        let app_id = running_app();
        let connection = Connection::open(ClientLibrary::load(library)?)?;

        let utils = connection.utils()?;
        // SAFETY: the method takes nothing but its object.
        let actual = unsafe { (utils.table().get_app_id)(utils.this()) };

        if let Some(expected) = app_id.filter(|expected| *expected != actual) {
            return Err(SteamError::AppMismatch { expected, actual });
        }

        Ok(Self {
            app_id,
            user: connection.interface(connection.client.table().get_user, USER_VERSION)?,
            user_stats: connection
                .interface(connection.client.table().get_user_stats, USER_STATS_VERSION)?,
            apps: connection.interface(connection.client.table().get_apps, APPS_VERSION)?,
            app_data: connection.interface(connection.client.table().get_apps, APP_DATA_VERSION)?,
            connection,
        })
    }

    /// The app this program runs as, or `None` when it runs as none.
    #[must_use]
    pub fn app_id(&self) -> Option<u32> {
        self.app_id
    }

    /// The account that is signed in.
    #[must_use]
    pub fn steam_id(&self) -> SteamId {
        let get_steam_id = self.user.table().get_steam_id;

        #[cfg(windows)]
        let id = {
            let mut id = 0;
            // SAFETY: the method writes the account where it is told to.
            unsafe { get_steam_id(self.user.this(), &raw mut id) };
            id
        };

        #[cfg(not(windows))]
        // SAFETY: the method takes nothing but its object.
        let id = unsafe { get_steam_id(self.user.this()) };

        SteamId(id)
    }

    /// Whether the client is connected to Steam's servers, rather than offline.
    #[must_use]
    pub fn is_online(&self) -> bool {
        // SAFETY: the method takes nothing but its object.
        unsafe { (self.user.table().is_logged_on)(self.user.this()) }
    }

    /// The language the player uses, as Steam names it, such as `english`.
    #[must_use]
    pub fn language(&self) -> String {
        // SAFETY: the method takes nothing but its object, and gives a text the client keeps.
        let language = unsafe {
            owned_text((self.apps.table().get_current_game_language)(
                self.apps.this(),
            ))
        };

        language.unwrap_or_else(|| DEFAULT_LANGUAGE.to_owned())
    }

    /// Whether the account owns an app.
    #[must_use]
    pub fn owns(&self, app_id: u32) -> bool {
        // SAFETY: the method takes any number.
        unsafe { (self.apps.table().is_subscribed_app)(self.apps.this(), app_id) }
    }

    /// What the client knows about an app under `key`, such as its `name`.
    #[must_use]
    pub fn app_data(&self, app_id: u32, key: &str) -> Option<String> {
        let key = CString::new(key).ok()?;
        let mut buffer = [0_u8; APP_DATA_LENGTH];
        let length = i32::try_from(buffer.len()).ok()?;

        // SAFETY: the key ends with a zero byte, and the buffer is as long as it is said to be.
        let written = unsafe {
            (self.app_data.table().get_app_data)(
                self.app_data.this(),
                app_id,
                key.as_ptr(),
                buffer.as_mut_ptr().cast(),
                length,
            )
        };

        if written > 0 { text_in(&buffer) } else { None }
    }

    /// Ask for the achievements and statistics of the app, and wait for them.
    ///
    /// Until they are received, Steam knows none of them. Asking again undoes what was changed
    /// and not stored.
    ///
    /// # Errors
    ///
    /// A [`SteamError`] when Steam does not give them, or does not answer in time.
    pub fn receive_stats(&self, timeout: Duration) -> Result<(), SteamError> {
        self.forget_callbacks();

        // SAFETY: the method takes any account.
        let call = unsafe {
            (self.user_stats.table().request_user_stats)(self.user_stats.this(), self.steam_id().0)
        };

        if call == 0 {
            return Err(SteamError::NotRunning);
        }

        match self.wait_for(STATS_RECEIVED, timeout)? {
            RESULT_OK => Ok(()),
            RESULT_FAIL => Err(SteamError::NoStats),
            result => Err(SteamError::StatsUnavailable { result }),
        }
    }

    /// Where the player stands with an achievement, or `None` when Steam does not know it.
    #[must_use]
    pub fn achievement(&self, id: &str) -> Option<AchievementState> {
        let id = CString::new(id).ok()?;
        let (mut unlocked, mut time) = (false, 0);

        // SAFETY: the name ends with a zero byte, and both places are there to be written to.
        let known = unsafe {
            (self.user_stats.table().get_achievement_and_unlock_time)(
                self.user_stats.this(),
                id.as_ptr(),
                &raw mut unlocked,
                &raw mut time,
            )
        };

        known.then(|| AchievementState {
            unlocked,
            unlocked_at: Some(time).filter(|time| unlocked && *time > 0),
        })
    }

    /// Unlock or lock an achievement. It takes hold once [`Session::store`] stores it.
    ///
    /// # Errors
    ///
    /// A [`SteamError`] when Steam does not know the achievement or does not let it change.
    pub fn set_achievement(&self, id: &str, unlocked: bool) -> Result<(), SteamError> {
        let table = self.user_stats.table();
        let change = if unlocked {
            table.set_achievement
        } else {
            table.clear_achievement
        };

        // SAFETY: the name ends with a zero byte.
        attempt(id, |id| unsafe {
            change(self.user_stats.this(), id.as_ptr())
        })
    }

    /// What a statistic that is a whole number is at, or `None` when Steam knows none by `id`.
    #[must_use]
    pub fn integer(&self, id: &str) -> Option<i32> {
        self.stat(self.user_stats.table().get_integer, id)
    }

    /// What a statistic with a fraction is at, or `None` when Steam knows none by `id`.
    #[must_use]
    pub fn float(&self, id: &str) -> Option<f32> {
        self.stat(self.user_stats.table().get_float, id)
    }

    /// What `read` says a statistic is at.
    fn stat<T: Default>(&self, read: GetStat<T>, id: &str) -> Option<T> {
        let id = CString::new(id).ok()?;
        let mut value = T::default();

        // SAFETY: the method is one of the object, the name ends with a zero byte, and the place
        // is there to be written to.
        let known = unsafe { read(self.user_stats.this(), id.as_ptr(), &raw mut value) };

        known.then_some(value)
    }

    /// Set a statistic that is a whole number. It takes hold once [`Session::store`] stores it.
    ///
    /// # Errors
    ///
    /// A [`SteamError`] when Steam does not know the statistic or does not let it change.
    pub fn set_integer(&self, id: &str, value: i32) -> Result<(), SteamError> {
        self.set_stat(self.user_stats.table().set_integer, id, value)
    }

    /// Set a statistic with a fraction. It takes hold once [`Session::store`] stores it.
    ///
    /// # Errors
    ///
    /// A [`SteamError`] when Steam does not know the statistic or does not let it change.
    pub fn set_float(&self, id: &str, value: f32) -> Result<(), SteamError> {
        self.set_stat(self.user_stats.table().set_float, id, value)
    }

    /// Set a statistic with `write`.
    fn set_stat<T>(&self, write: SetStat<T>, id: &str, value: T) -> Result<(), SteamError> {
        // SAFETY: the method is one of the object, and the name ends with a zero byte.
        attempt(id, |id| unsafe {
            write(self.user_stats.this(), id.as_ptr(), value)
        })
    }

    /// Store everything that was changed, and wait for Steam to say that it did.
    ///
    /// # Errors
    ///
    /// A [`SteamError`] when Steam stores nothing, when it finds a value that goes against
    /// what the game allows, or when it does not answer in time.
    pub fn store(&self, timeout: Duration) -> Result<(), SteamError> {
        self.forget_callbacks();

        // SAFETY: the method takes nothing but its object.
        if !unsafe { (self.user_stats.table().store_stats)(self.user_stats.this()) } {
            return Err(SteamError::StoreRefused);
        }

        self.wait_until_stored(timeout)
    }

    /// Set every statistic back to where it started, and lock every achievement when
    /// `achievements_too` says so. Steam stores this by itself, which is waited for.
    ///
    /// # Errors
    ///
    /// A [`SteamError`] when Steam refuses, or does not answer in time.
    pub fn reset(&self, achievements_too: bool, timeout: Duration) -> Result<(), SteamError> {
        self.forget_callbacks();

        // SAFETY: the method takes nothing but its object and a yes or no.
        let reset = unsafe {
            (self.user_stats.table().reset_all_stats)(self.user_stats.this(), achievements_too)
        };

        if !reset {
            return Err(SteamError::ResetRefused);
        }

        self.wait_until_stored(timeout)
    }

    /// Wait for Steam to say how storing went.
    fn wait_until_stored(&self, timeout: Duration) -> Result<(), SteamError> {
        match self.wait_for(STATS_STORED, timeout)? {
            RESULT_OK => Ok(()),
            RESULT_INVALID_PARAM => Err(SteamError::StoreRejected),
            result => Err(SteamError::StoreFailed { result }),
        }
    }

    /// How many of a hundred players of the app have each of some achievements, or `None` for those
    /// of which Steam does not say so.
    ///
    /// Steam asks its servers for that. What it does not know once the time is up is as if nobody
    /// had asked.
    #[must_use]
    pub fn percentages(&self, ids: &[String], timeout: Duration) -> Vec<Option<f32>> {
        self.forget_callbacks();

        // SAFETY: the method takes nothing but its object.
        let call = unsafe {
            (self
                .user_stats
                .table()
                .request_global_achievement_percentages)(self.user_stats.this())
        };
        let deadline = Instant::now() + timeout;

        loop {
            let is_over = call == 0 || self.is_completed(call) || Instant::now() >= deadline;
            let percentages: Vec<_> = ids.iter().map(|id| self.percentage(id)).collect();

            if is_over || percentages.iter().any(Option::is_some) {
                return percentages;
            }

            thread::sleep(POLL_INTERVAL);
        }
    }

    /// How many of a hundred players have an achievement, when Steam knows that already.
    fn percentage(&self, id: &str) -> Option<f32> {
        let read = self.user_stats.table().get_achievement_achieved_percent;

        self.stat(read, id)
            .filter(|percent| (0. ..=100.).contains(percent))
    }

    /// Whether Steam says that a request is done.
    fn is_completed(&self, call: u64) -> bool {
        let mut is_completed = false;

        self.connection
            .library
            .for_each_callback(self.connection.pipe, |kind, data| {
                let of = (kind == CALL_COMPLETED).then(|| read::<CallCompleted>(data));

                is_completed |= of.flatten().is_some_and(|done| done.call == call);
            });

        is_completed
    }

    /// Let go of everything Steam has said that nobody waited for.
    ///
    /// Every request does this first, so that an answer to an earlier one is not taken for its
    /// own. A program that waits for something else does it now and then, as Steam keeps what
    /// it said until it is let go of.
    pub fn forget_callbacks(&self) {
        self.connection
            .library
            .for_each_callback(self.connection.pipe, |_, _| {});
    }

    /// Wait for a callback of a kind that is about this app and this account, and give the
    /// result it holds.
    fn wait_for(&self, kind: i32, timeout: Duration) -> Result<i32, SteamError> {
        // A callback only has room for this much of the number of an app.
        let app_id = u64::from(self.app_id.unwrap_or(0)) & APP_ID_MASK;
        let user = self.steam_id().0;
        let deadline = Instant::now() + timeout;

        loop {
            let mut answer = None;

            self.connection
                .library
                .for_each_callback(self.connection.pipe, |received, data| {
                    if received != kind {
                        return;
                    }

                    let (game, result, about) = match kind {
                        STATS_RECEIVED => match read::<StatsReceived>(data) {
                            Some(callback) => (callback.game, callback.result, callback.user),
                            None => return,
                        },
                        _ => match read::<StatsStored>(data) {
                            Some(callback) => (callback.game, callback.result, user),
                            None => return,
                        },
                    };

                    if game & APP_ID_MASK == app_id && about == user {
                        answer = Some(result);
                    }
                });

            if let Some(result) = answer {
                return Ok(result);
            }

            if Instant::now() >= deadline {
                return Err(SteamError::TimedOut { waited: timeout });
            }

            thread::sleep(POLL_INTERVAL);
        }
    }
}

/// Make a change to what is called `id`, and tell whether Steam took it.
fn attempt(id: &str, change: impl FnOnce(&CStr) -> bool) -> Result<(), SteamError> {
    let taken = CString::new(id).is_ok_and(|id| change(&id));

    if taken {
        Ok(())
    } else {
        Err(SteamError::ChangeRefused {
            name: id.to_owned(),
        })
    }
}

/// The app this program was started as, or `None` when it was started as none.
fn running_app() -> Option<u32> {
    env::var(APP_ID_ENV)
        .ok()?
        .parse()
        .ok()
        .filter(|app_id| *app_id != 0)
}

/// What a callback says, or `None` when it says less than it should.
fn read<T: Callback>(data: &[u8]) -> Option<T> {
    // SAFETY: there are as many bytes as the callback takes, and any bytes make one.
    (data.len() >= size_of::<T>()).then(|| unsafe { data.as_ptr().cast::<T>().read_unaligned() })
}

/// What a callback says, which holds nothing but numbers.
trait Callback: Copy {}

impl Callback for CallCompleted {}
impl Callback for StatsReceived {}
impl Callback for StatsStored {}

/// The connection to the client that a session goes through.
#[derive(Debug)]
struct Connection {
    library: ClientLibrary,
    client: Interface<ClientTable>,
    pipe: i32,
    user: i32,
}

impl Connection {
    /// Connect to the client that runs, for the account that is signed in to it.
    fn open(library: ClientLibrary) -> Result<Self, SteamError> {
        let client = library.client()?;
        let table = client.table();

        // SAFETY: the method takes nothing but its object.
        let pipe = unsafe { (table.create_steam_pipe)(client.this()) };

        if pipe == 0 {
            return Err(SteamError::NotRunning);
        }

        // SAFETY: the pipe is one the client just gave.
        let user = unsafe { (table.connect_to_global_user)(client.this(), pipe) };
        let connection = Self {
            library,
            client,
            pipe,
            user,
        };

        // Dropping the connection gives the pipe back.
        if user == 0 {
            Err(SteamError::NotRunning)
        } else {
            Ok(connection)
        }
    }

    /// The interface `get` gives for `version`.
    fn interface<T>(&self, get: GetInterface, version: &CStr) -> Result<Interface<T>, SteamError> {
        // SAFETY: the version is a text that ends with a zero byte. Each caller asks for the
        // version its table is written for.
        unsafe {
            Interface::new(get(
                self.client.this(),
                self.user,
                self.pipe,
                version.as_ptr(),
            ))
        }
        .ok_or_else(|| missing(version))
    }

    /// The interface that knows which app this program runs as.
    fn utils(&self) -> Result<Interface<UtilsTable>, SteamError> {
        // SAFETY: the version is a text that ends with a zero byte, and is the one the table
        // is written for.
        unsafe {
            Interface::new((self.client.table().get_utils)(
                self.client.this(),
                self.pipe,
                UTILS_VERSION.as_ptr(),
            ))
        }
        .ok_or_else(|| missing(UTILS_VERSION))
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        let table = self.client.table();

        if self.user != 0 {
            // SAFETY: the client gave both, and neither is used after this.
            unsafe { (table.release_user)(self.client.this(), self.pipe, self.user) };
        }

        // SAFETY: the client gave the pipe, and it is not used after this.
        unsafe { (table.release_steam_pipe)(self.client.this(), self.pipe) };
    }
}
