//! What the client tells a program about.

/// A callback: what it is about, and where what it says is.
///
/// The client packs it to 4 bytes outside Windows, which only takes away the padding at its
/// end. With the padding there is room for either.
#[repr(C)]
#[derive(Debug)]
pub(crate) struct CallbackMessage {
    /// The connection it is for.
    pub user: i32,

    /// What it is about.
    pub kind: i32,

    /// What it says. The client keeps it until the callback is let go of.
    pub data: *const u8,

    /// How many bytes it says it in.
    pub length: i32,
}

/// The answer to a request for the achievements and statistics of a player.
///
/// It holds nothing that a compiler would pad differently, so it is read as it is packed.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct StatsReceived {
    /// The game they are for.
    pub game: u64,

    /// Whether they were received.
    pub result: i32,

    /// The player they are of.
    pub user: u64,
}

/// The word that a request is done, whatever came of it.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct CallCompleted {
    /// The request.
    pub call: u64,

    /// What the answer to it is about.
    pub kind: i32,

    /// How many bytes the answer has.
    pub length: u32,
}

/// The answer to a request to store the achievements and statistics of the player.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct StatsStored {
    /// The game they are for.
    pub game: u64,

    /// Whether they were stored.
    pub result: i32,
}
