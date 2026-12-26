//! What the views need from outside: Steam, pictures, and what is remembered.

mod connection;
mod files;
mod icons;
mod image_cache;
mod pictures;
mod record;
mod settings;
mod speech;
mod theme;
mod updates;

pub use connection::Connector;
pub(crate) use connection::{Connection, ask};
pub use files::Files;
pub(crate) use icons::Icons;
pub(crate) use image_cache::{DecodedPictures, PictureSource};
pub(crate) use pictures::{Picture, Pictures};
pub(crate) use record::Record;
pub use settings::{Appearance, Settings};
pub(crate) use speech::{apply_language, init_language, when_spoken};
pub(crate) use theme::{apply_appearance, load_theme};
pub(crate) use updates::{Updates, VERSION};
