//! Texts and pieces the views share.

mod elements;
mod text;
mod twins;

pub(crate) use elements::{
    Clickable, DIALOG, answers, app_picture, artwork_height, ask_first, bone, button, logo, notice,
    picture_frame, search_field, text_bone,
};
pub(crate) use text::{count, date, error_title};
pub(crate) use twins::{difference_mark, difference_text};
