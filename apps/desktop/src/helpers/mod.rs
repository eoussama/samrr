//! Texts and pieces the views share.

mod elements;
mod files;
mod text;
mod twins;

pub(crate) use elements::{
    Clickable, OVER_PADDING, Question, answers, app_picture, artwork_height, bone, button,
    choice_button, logo, long, menu_row, named_choice_button, notice, open_over, passing,
    picture_frame, search_field, show_in_steam, spoken, text_bone, told,
};
pub(crate) use files::{chosen_path, documents, file_name};
pub(crate) use text::{
    at_length, backup_error_text, date, day_of_today, duration, error_text, error_title,
    genre_name, moment, now, percent, progress_text, stat_error_text, storage_error_text,
};
pub(crate) use twins::{difference_mark, difference_text};
