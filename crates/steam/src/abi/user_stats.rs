//! The interface that knows achievements and statistics.

use std::ffi::c_char;

use super::{This, Unused};

/// Reads a statistic by its name.
pub(crate) type GetStat<T> = unsafe extern "C" fn(This, *const c_char, *mut T) -> bool;

/// Sets a statistic by its name.
pub(crate) type SetStat<T> = unsafe extern "C" fn(This, *const c_char, T) -> bool;

/// Changes an achievement by its name.
type ChangeAchievement = unsafe extern "C" fn(This, *const c_char) -> bool;

/// The methods of `ISteamUserStats`, version 013.
///
/// `GetStat` and `SetStat` are each declared for a whole number and then for one with a
/// fraction. Microsoft's compiler puts methods that share a name in the table last to first,
/// and every other compiler as they are declared.
#[repr(C)]
pub(crate) struct UserStatsTable {
    #[cfg(windows)]
    pub get_float: GetStat<f32>,
    pub get_integer: GetStat<i32>,
    #[cfg(not(windows))]
    pub get_float: GetStat<f32>,

    #[cfg(windows)]
    pub set_float: SetStat<f32>,
    pub set_integer: SetStat<i32>,
    #[cfg(not(windows))]
    pub set_float: SetStat<f32>,

    update_average_rate: Unused,
    get_achievement: Unused,
    pub set_achievement: ChangeAchievement,
    pub clear_achievement: ChangeAchievement,
    pub get_achievement_and_unlock_time:
        unsafe extern "C" fn(This, *const c_char, achieved: *mut bool, time: *mut u32) -> bool,
    pub store_stats: unsafe extern "C" fn(This) -> bool,
    get_achievement_icon: Unused,
    get_achievement_display_attribute: Unused,
    indicate_achievement_progress: Unused,
    get_achievement_count: Unused,
    get_achievement_name: Unused,
    pub request_user_stats: unsafe extern "C" fn(This, user: u64) -> u64,
    get_user_integer: Unused,
    get_user_float: Unused,
    get_user_achievement: Unused,
    get_user_achievement_and_unlock_time: Unused,
    pub reset_all_stats: unsafe extern "C" fn(This, achievements_too: bool) -> bool,
    find_or_create_leaderboard: Unused,
    find_leaderboard: Unused,
    get_leaderboard_name: Unused,
    get_leaderboard_entry_count: Unused,
    get_leaderboard_sort_method: Unused,
    get_leaderboard_display_type: Unused,
    download_leaderboard_entries: Unused,
    download_leaderboard_entries_for_users: Unused,
    get_downloaded_leaderboard_entry: Unused,
    upload_leaderboard_score: Unused,
    attach_leaderboard_ugc: Unused,
    get_number_of_current_players: Unused,
    pub request_global_achievement_percentages: unsafe extern "C" fn(This) -> u64,
    get_most_achieved_achievement_info: Unused,
    get_next_most_achieved_achievement_info: Unused,
    pub get_achievement_achieved_percent: GetStat<f32>,
}
