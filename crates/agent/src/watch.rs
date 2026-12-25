//! Not waiting for Steam for ever.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::consts::WATCH_INTERVAL;

/// Notices when something takes longer than it may, which whoever does it cannot.
pub(crate) struct Watch(Arc<Mutex<Option<Instant>>>);

impl Watch {
    /// Do `late` once something takes longer than `patience`.
    pub(crate) fn new(patience: Duration, late: impl FnOnce() + Send + 'static) -> Self {
        let since = Arc::new(Mutex::new(None::<Instant>));
        let watched = Arc::downgrade(&since);

        thread::spawn(move || {
            while let Some(since) = watched.upgrade() {
                let started = *since.lock().unwrap_or_else(PoisonError::into_inner);

                if started.is_some_and(|started| started.elapsed() >= patience) {
                    late();
                    return;
                }

                // Nothing is held on to meanwhile, for this to end with what it watches.
                drop(since);
                thread::sleep(WATCH_INTERVAL);
            }
        });

        Self(since)
    }

    /// Do something that is not to take too long.
    pub(crate) fn over<T>(&self, act: impl FnOnce() -> T) -> T {
        self.set(Some(Instant::now()));
        let done = act();
        self.set(None);

        done
    }

    /// Note since when something is done, or that nothing is.
    fn set(&self, since: Option<Instant>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = since;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn notices_only_what_takes_too_long() {
        let patience = WATCH_INTERVAL * 2;
        let (sender, late) = mpsc::channel();
        let watch = Watch::new(patience, move || sender.send(()).unwrap());

        // Many short things are not one long one.
        for _ in 0..6 {
            assert_eq!(watch.over(|| thread::sleep(WATCH_INTERVAL / 2)), ());
        }
        assert_eq!(late.try_recv(), Err(mpsc::TryRecvError::Empty));

        watch.over(|| late.recv_timeout(patience * 10)).unwrap();
    }
}
