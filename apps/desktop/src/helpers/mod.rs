//! Texts and pieces the views share.

mod elements;
mod files;
mod text;
mod twins;

pub(crate) use elements::{
    Clickable, Question, answers, app_picture, artwork_height, bone, button, choice_button,
    dialog_title, logo, menu_row, notice, picture_frame, search_field, spoken, text_bone,
};
pub(crate) use files::{documents, file_name};
pub(crate) use text::{count, date, day_of_today, duration, error_title, moment, now};
pub(crate) use twins::{difference_mark, difference_text};
