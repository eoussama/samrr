//! The client library.

use std::ffi::CStr;
use std::path::Path;
use std::ptr;

use libloading::Library;

use crate::abi::{
    CallbackMessage, ClientTable, CreateInterface, FreeLastCallback, GetCallback, Interface,
};
use crate::consts::CLIENT_VERSION;
use crate::errors::SteamError;

/// The client library, and the functions it exports.
#[derive(Debug)]
pub(crate) struct ClientLibrary {
    create_interface: CreateInterface,
    get_callback: GetCallback,
    free_last_callback: FreeLastCallback,
}

impl ClientLibrary {
    /// Load the client library at `path`.
    ///
    /// It stays loaded for as long as the program runs: it starts threads of its own, which
    /// would be left running code that is no longer there.
    pub(crate) fn load(path: &Path) -> Result<Self, SteamError> {
        let failed = |error: libloading::Error| SteamError::Load {
            path: path.to_path_buf(),
            reason: error.to_string(),
        };

        // SAFETY: this is the library every game on this computer loads. What runs when it is
        // loaded is what it is made for.
        let library = unsafe { open(path) }.map_err(failed)?;
        let library: &'static Library = Box::leak(Box::new(library));

        // SAFETY: these are the types the client has given these functions since before the
        // interfaces Samrr asks it for.
        unsafe {
            Ok(Self {
                create_interface: *library.get(c"CreateInterface").map_err(failed)?,
                get_callback: *library.get(c"Steam_BGetCallback").map_err(failed)?,
                free_last_callback: *library.get(c"Steam_FreeLastCallback").map_err(failed)?,
            })
        }
    }

    /// The interface everything else is reached through.
    pub(crate) fn client(&self) -> Result<Interface<ClientTable>, SteamError> {
        // SAFETY: the version is a text that ends with a zero byte, and the function takes
        // null for a result nobody asks for. What it returns for this version is laid out as
        // the table says, in a library that stays loaded.
        unsafe {
            Interface::new((self.create_interface)(
                CLIENT_VERSION.as_ptr(),
                ptr::null_mut(),
            ))
        }
        .ok_or_else(|| missing(CLIENT_VERSION))
    }

    /// Hand every callback that waits in `pipe` to `handle`, as its kind and what it says.
    pub(crate) fn for_each_callback(&self, pipe: i32, mut handle: impl FnMut(i32, &[u8])) {
        let mut message = CallbackMessage {
            user: 0,
            kind: 0,
            data: ptr::null(),
            length: 0,
        };
        let mut call = 0;

        // SAFETY: both places are there to be written to.
        while unsafe { (self.get_callback)(pipe, &raw mut message, &raw mut call) } {
            let length = usize::try_from(message.length).unwrap_or(0);

            if message.data.is_null() || length == 0 {
                handle(message.kind, &[]);
            } else {
                // SAFETY: the client says there are this many bytes, and keeps them until the
                // callback is let go of, below.
                handle(message.kind, unsafe {
                    std::slice::from_raw_parts(message.data, length)
                });
            }

            // SAFETY: this lets go of the callback that was just given.
            unsafe { (self.free_last_callback)(pipe) };
        }
    }
}

/// The error for an interface the client does not have.
pub(crate) fn missing(version: &CStr) -> SteamError {
    SteamError::MissingInterface {
        interface: version.to_string_lossy().into_owned(),
    }
}

/// Open a library, with the libraries it needs taken from the folder it is in.
///
/// # Safety
///
/// Opening a library runs its code.
#[cfg(windows)]
unsafe fn open(path: &Path) -> Result<Library, libloading::Error> {
    use libloading::os::windows;

    // SAFETY: the caller vouches for the library.
    unsafe { windows::Library::load_with_flags(path, windows::LOAD_WITH_ALTERED_SEARCH_PATH) }
        .map(Library::from)
}

/// Open a library.
///
/// # Safety
///
/// Opening a library runs its code.
#[cfg(not(windows))]
unsafe fn open(path: &Path) -> Result<Library, libloading::Error> {
    // SAFETY: the caller vouches for the library.
    unsafe { Library::new(path) }
}
