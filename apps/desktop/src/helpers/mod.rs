//! Texts and pieces the views share.

mod elements;
mod files;
mod text;
mod twins;

pub(crate) use elements::{
    Clickable, Question, answers, app_picture, artwork_height, bone, button, choice_button,
    dialog_title, logo, long, menu_row, notice, passing, picture_frame, search_field, spoken,
    text_bone, told,
};
pub(crate) use files::{documents, file_name};
pub(crate) use text::{
    backup_error_text, date, day_of_today, duration, error_text, error_title, genre_name, listed,
    moment, now, percent, stat_error_text, storage_error_text,
};
pub(crate) use twins::{difference_mark, difference_text};
