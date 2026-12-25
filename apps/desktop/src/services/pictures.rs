//! The pictures of Steam, as the views ask for them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{App, AppContext as _, Context, Entity, Global, Task};
use samrr_library::Artwork;
use samrr_pictures::{PictureQueue, PictureStore};

/// How many pictures are downloaded at the same time.
const WORKERS: usize = 6;

/// The pictures of Steam. A view that shows them observes this, and is drawn again as they
/// come.
pub(crate) struct Pictures {
    /// Where they are kept and how they get there, or `None` to download nothing.
    source: Option<(PictureStore, PictureQueue)>,

    /// Where each picture that was asked for is, or `None` while it is not there.
    known: HashMap<String, Option<Arc<Path>>>,

    /// Takes in the pictures that were downloaded.
    _arrivals: Task<()>,
}

/// The pictures every view shares.
struct GlobalPictures(Entity<Pictures>);

impl Global for GlobalPictures {}

impl Pictures {
    /// Keep the pictures in `folder`, or download none without one.
    pub(crate) fn init(folder: Option<PathBuf>, cx: &mut App) {
        let pictures = cx.new(|cx| Self::new(folder, cx));

        cx.set_global(GlobalPictures(pictures));
    }

    /// The pictures every view shares.
    pub(crate) fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalPictures>().0.clone()
    }

    /// Keep the pictures in `folder`, and take in those that are downloaded.
    fn new(folder: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let (sender, receiver) = async_channel::unbounded::<(String, PathBuf)>();

        let source = folder.map(|folder| {
            let store = PictureStore::new(folder);
            let queue = PictureQueue::new(&store, WORKERS, move |url, picture| {
                // One that fails is left out: whatever stands in for it is there already.
                if let Ok(path) = picture {
                    let _ = sender.try_send((url.to_owned(), path));
                }
            });

            (store, queue)
        });

        let arrivals = cx.spawn(async move |this, cx| {
            while let Ok(first) = receiver.recv().await {
                let arrived = this.update(cx, |this, cx| {
                    // Those that came meanwhile are drawn with it, at the cost of one.
                    for (url, path) in std::iter::once(first)
                        .chain(std::iter::from_fn(|| receiver.try_recv().ok()))
                    {
                        this.known.insert(url, Some(path.into()));
                    }

                    cx.notify();
                });

                if arrived.is_err() {
                    break;
                }
            }
        });

        Self {
            source,
            known: HashMap::new(),
            _arrivals: arrivals,
        }
    }

    /// Where the picture at `url` is, or `None` while it is not there. One that is asked for
    /// for the first time is downloaded.
    pub(crate) fn at(&mut self, url: &str) -> Option<Arc<Path>> {
        if let Some(known) = self.known.get(url) {
            return known.clone();
        }

        let (store, queue) = self.source.as_ref()?;
        let kept = store.cached(url).map(Arc::<Path>::from);

        if kept.is_none() {
            queue.request(url);
        }

        self.known.insert(url.to_owned(), kept.clone());
        kept
    }

    /// Where the artwork of an app is, or `None` while it is not there.
    pub(crate) fn artwork(&mut self, artwork: &Artwork) -> Option<Arc<Path>> {
        match artwork {
            Artwork::File(path) => Some(path.as_path().into()),
            Artwork::Url(url) => self.at(url),
        }
    }
}
