//! Talking to Steam without making the window wait.

use std::sync::{Arc, Mutex, PoisonError};

use gpui_kit::{App, AppContext as _, Entity, Global};
use samrr_agent::{Agent, AgentError};

/// Starts an agent as an app, or as none.
type Start = dyn Fn(Option<u32>) -> Result<Agent, AgentError> + Send + Sync;

/// How agents are started.
#[derive(Clone)]
pub struct Connector(Arc<Start>);

impl Global for Connector {}

impl Connector {
    /// Start agents with `start`, which is given the app each of them runs as.
    pub fn new(
        start: impl Fn(Option<u32>) -> Result<Agent, AgentError> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(start))
    }

    /// A connection to Steam as `app_id`, or as no app. Nothing is started before it is used.
    pub(crate) fn connect(&self, app_id: Option<u32>) -> Connection {
        Connection(Arc::new(Link {
            start: self.0.clone(),
            app_id,
            agent: Mutex::new(None),
        }))
    }

    /// The connector of the app.
    pub(crate) fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }
}

impl Default for Connector {
    /// Start this very program again as each agent.
    fn default() -> Self {
        Self::new(Agent::of_this_program)
    }
}

/// A connection to Steam as one app, whose agent ends once the last copy of it is dropped.
#[derive(Clone)]
pub(crate) struct Connection(Arc<Link>);

/// What the copies of a connection share.
struct Link {
    start: Arc<Start>,
    app_id: Option<u32>,
    agent: Mutex<Option<Agent>>,
}

impl Drop for Link {
    /// End the agent on a thread that may wait, as it takes a moment to be gone.
    fn drop(&mut self) {
        let agent = self
            .agent
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .take();

        blocking::unblock(move || drop(agent)).detach();
    }
}

impl Connection {
    /// Ask the agent for something, starting it first when it does not run.
    ///
    /// An agent that is of no more use is let go of, so that the next question starts a fresh one.
    fn ask<T>(
        &self,
        question: impl FnOnce(&mut Agent) -> Result<T, AgentError>,
    ) -> Result<T, AgentError> {
        let mut kept = self.0.agent.lock().unwrap_or_else(PoisonError::into_inner);

        let mut agent = match kept.take() {
            Some(agent) => agent,
            None => (self.0.start)(self.0.app_id)?,
        };

        let answer = question(&mut agent);

        if !answer
            .as_ref()
            .is_err_and(|error| error.kind.needs_a_new_agent())
        {
            *kept = Some(agent);
        }

        answer
    }
}

/// Ask for something on a thread that may wait, and give the answer when it comes.
pub(crate) async fn ask<T: Send + 'static>(
    connection: Connection,
    question: impl FnOnce(&mut Agent) -> Result<T, AgentError> + Send + 'static,
) -> Result<T, AgentError> {
    blocking::unblock(move || connection.ask(question)).await
}

/// How much Steam was asked to change without an answer so far. That goes on when the game it is
/// about is closed, but not without the program.
pub(crate) struct Unanswered(usize);

/// What every view knows of it.
struct GlobalUnanswered(Entity<Unanswered>);

impl Global for GlobalUnanswered {}

impl Unanswered {
    /// Start with nothing.
    pub(crate) fn init(cx: &mut App) {
        let unanswered = cx.new(|_| Self(0));

        cx.set_global(GlobalUnanswered(unanswered));
    }

    /// What every view knows of it.
    pub(crate) fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalUnanswered>().0.clone()
    }

    /// Whether there is anything.
    pub(crate) fn is_any(&self) -> bool {
        self.0 > 0
    }

    /// Steam is asked to change something.
    pub(crate) fn begin(cx: &mut App) {
        Self::global(cx).update(cx, |this, _| this.0 += 1);
    }

    /// Steam answered, or never will.
    pub(crate) fn end(cx: &mut App) {
        Self::global(cx).update(cx, |this, cx| {
            this.0 -= 1;
            cx.notify();
        });
    }
}
