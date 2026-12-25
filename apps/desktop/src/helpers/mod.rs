//! Texts and pieces the views share.

mod elements;
mod text;
mod twins;

pub(crate) use elements::{
    Clickable, DIALOG, answers, bone, kind_icon, logo, notice, picture_frame, text_bone,
};
pub(crate) use text::{count, date, error_title};
pub(crate) use twins::{difference_mark, difference_text};
