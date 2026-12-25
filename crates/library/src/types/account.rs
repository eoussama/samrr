//! Whom the library belongs to.

/// What the library asks Steam about the account that is signed in.
pub trait Account {
    /// Whether the account owns an app.
    fn owns(&self, app_id: u32) -> bool;

    /// What the client knows about an app under `key`, such as its `name`.
    fn app_data(&self, app_id: u32, key: &str) -> Option<String>;
}
