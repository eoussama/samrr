//! Why what was asked for did not happen.

use std::fmt;
use std::io;

use samrr_agent::{AgentError, AgentErrorKind};

/// Why what was asked for did not happen, in words.
#[derive(Debug)]
pub(crate) struct Failure(String);

impl Failure {
    /// A failure that `message` explains.
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<AgentError> for Failure {
    fn from(error: AgentError) -> Self {
        let advice = match error.kind {
            AgentErrorKind::NotRunning => "\nStart Steam, sign in, and try again.",
            AgentErrorKind::Unanswered => "\nCheck with `show` before trying again.",
            _ => "",
        };

        Self(format!("{error}{advice}"))
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_to_do_about_what_can_be_helped() {
        let said = |kind| {
            Failure::from(AgentError {
                kind,
                message: "It went wrong".to_owned(),
            })
            .to_string()
        };

        assert!(said(AgentErrorKind::NotRunning).contains("Start Steam"));
        assert!(said(AgentErrorKind::Unanswered).contains("Check with `show`"));
        assert_eq!(said(AgentErrorKind::Refused), "It went wrong");
    }
}
