//! The languages of the window, and what it says in each.
//!
//! What it says is in a file for each language, in the folder `texts`. A text goes by a name, which
//! is the same in all of them. Which language it is said in is known to the thread the window is
//! on, as everything it says is put together there.

mod direction;
mod known;
mod texts;

pub(crate) use direction::{h_flex, is_from_the_right, prose};
pub use known::Language;
pub(crate) use texts::{say, say_list, say_number, say_with, speak, spoken_language};
