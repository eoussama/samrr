//! Downloading pictures in the background.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use crate::error::PictureError;
use crate::store::PictureStore;

/// Pictures that are to be downloaded, and the threads that do it.
///
/// The last picture asked for is the first to be downloaded. Dropping the queue ends the
/// threads once they are done with what they are at.
#[derive(Debug)]
pub struct PictureQueue {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

/// What the threads and the queue share.
#[derive(Debug, Default)]
struct Shared {
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

/// What is to be done.
#[derive(Debug, Default)]
struct Waiting {
    /// The addresses to download, the next one last.
    urls: Vec<String>,

    /// Every address that waits or is being downloaded.
    known: HashSet<String>,

    /// Whether the queue is gone.
    ended: bool,
}

impl Shared {
    /// What is to be done, to read or change. A thread that failed leaves it as good as it was.
    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PictureQueue {
    /// Download into `store` on as many threads as `workers`, and hand each picture to `done`
    /// with its address, on the thread that downloaded it.
    pub fn new(
        store: &PictureStore,
        workers: usize,
        done: impl Fn(&str, Result<PathBuf, PictureError>) + Send + Sync + 'static,
    ) -> Self {
        let shared = Arc::new(Shared::default());
        let done = Arc::new(done);

        let workers = (0..workers)
            .map(|_| {
                let (shared, store, done) = (shared.clone(), store.clone(), done.clone());

                thread::spawn(move || {
                    while let Some(url) = next(&shared) {
                        let picture = store.fetch(&url);

                        shared.waiting().known.remove(&url);
                        done(&url, picture);
                    }
                })
            })
            .collect();

        Self { shared, workers }
    }

    /// Ask for the picture at `url`. One that waits already moves to the front, and one that
    /// is being downloaded is left at that.
    pub fn request(&self, url: &str) {
        let mut waiting = self.shared.waiting();

        if waiting.known.insert(url.to_owned()) {
            waiting.urls.push(url.to_owned());
            self.shared.changed.notify_one();
        } else if let Some(place) = waiting.urls.iter().position(|waits| waits == url) {
            let url = waiting.urls.remove(place);
            waiting.urls.push(url);
        }
    }

    /// Download nothing more, and wait until nothing is written any more.
    ///
    /// What is being downloaded is still finished, which can take as long as a slow server.
    pub fn close(mut self) {
        self.end();

        for worker in self.workers.drain(..) {
            // One that failed writes nothing any more either.
            let _ = worker.join();
        }
    }

    /// Have the threads end once they are done with what they are at.
    fn end(&self) {
        self.shared.waiting().ended = true;
        self.shared.changed.notify_all();
    }
}

impl Drop for PictureQueue {
    fn drop(&mut self) {
        self.end();
    }
}

/// Wait for the next address to download, or for the queue to be gone.
fn next(shared: &Shared) -> Option<String> {
    let mut waiting = shared.waiting();

    loop {
        if waiting.ended {
            return None;
        }

        if let Some(url) = waiting.urls.pop() {
            return Some(url);
        }

        waiting = shared
            .changed
            .wait(waiting)
            .unwrap_or_else(PoisonError::into_inner);
    }
}
