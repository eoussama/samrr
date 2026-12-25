//! What a file is held to, so that a damaged one cannot exhaust the reader.

/// How deep sections may nest. No file Steam writes comes close, and a damaged or hostile one
/// is refused before it overflows the stack.
pub const MAX_DEPTH: usize = 64;
