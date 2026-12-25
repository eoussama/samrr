//! The pictures of Steam, as the views ask for them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{App, AppContext as _, Context, Entity, Global, Task};
use samrr_library::Artwork;
use samrr_pictures::{PictureQueue, PictureStore};

/// How many pictures are downloaded at the same time.
const WORKERS: usize = 6;

/// How far a picture is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Picture {
    /// It is in this file.
    Ready(Arc<Path>),

    /// It is being downloaded.
    Coming,

    /// There is none.
    Missing,
}

/// The pictures of Steam. A view that shows them observes this, and is drawn again as they
/// come.
pub(crate) struct Pictures {
    /// Whether pictures are downloaded at all.
    downloads: bool,

    /// Where they are kept and how they get there, or `None` while none is downloaded.
    source: Option<Source>,

    /// How far each picture is that was asked for.
    known: HashMap<String, Picture>,
}

/// Where pictures are kept, and how they get there.
struct Source {
    store: PictureStore,
    queue: PictureQueue,

    /// Takes in the pictures that were downloaded.
    _arrivals: Task<()>,
}

/// The pictures every view shares.
struct GlobalPictures(Entity<Pictures>);

impl Global for GlobalPictures {}

impl Pictures {
    /// Keep the pictures in `folder`, or show only those Steam keeps when `downloads` says so.
    pub(crate) fn init(folder: PathBuf, downloads: bool, cx: &mut App) {
        let pictures = cx.new(|cx| {
            let mut this = Self {
                downloads,
                source: None,
                known: HashMap::new(),
            };
            this.open(folder, cx);
            this
        });

        cx.set_global(GlobalPictures(pictures));
    }

    /// The pictures every view shares.
    pub(crate) fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalPictures>().0.clone()
    }

    /// Keep the pictures in `folder` from here on, where those there are have been moved.
    pub(crate) fn open(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        self.known.clear();
        self.source = self.downloads.then(|| Source::new(folder, cx));
        cx.notify();
    }

    /// Download nothing until a folder is opened again, and give the queue to wait for: until
    /// it is closed, it may still write a picture.
    pub(crate) fn pause(&mut self) -> Option<PictureQueue> {
        self.source.take().map(|source| source.queue)
    }

    /// Ask again for the pictures that did not come, the next time they are to be shown.
    pub(crate) fn retry(&mut self) {
        self.known.retain(|_, picture| *picture != Picture::Missing);
    }

    /// How far the picture at `url` is. One that is asked for for the first time is downloaded.
    pub(crate) fn at(&mut self, url: &str) -> Picture {
        if let Some(known) = self.known.get(url) {
            return known.clone();
        }

        let Some(Source { store, queue, .. }) = &self.source else {
            // Nothing is downloaded while everything moves to another folder.
            return if self.downloads {
                Picture::Coming
            } else {
                Picture::Missing
            };
        };

        let picture = store.cached(url).map_or_else(
            || {
                queue.request(url);
                Picture::Coming
            },
            |path| Picture::Ready(path.into()),
        );

        self.known.insert(url.to_owned(), picture.clone());
        picture
    }

    /// How far the artwork of an app is.
    pub(crate) fn artwork(&mut self, artwork: &Artwork) -> Picture {
        match artwork {
            Artwork::File(path) => Picture::Ready(path.as_path().into()),
            Artwork::Url(url) => self.at(url),
        }
    }
}

impl Source {
    /// Keep pictures in `folder`, and take in those that are downloaded.
    fn new(folder: PathBuf, cx: &mut Context<Pictures>) -> Self {
        let (sender, receiver) = async_channel::unbounded::<(String, Picture)>();
        let store = PictureStore::new(folder);

        let queue = PictureQueue::new(&store, WORKERS, move |url, picture| {
            // Many apps have no picture at all, such as the servers that come with a game.
            let picture = picture.map_or(Picture::Missing, |path| Picture::Ready(path.into()));

            let _ = sender.try_send((url.to_owned(), picture));
        });

        let arrivals = cx.spawn(async move |this, cx| {
            while let Ok(first) = receiver.recv().await {
                let arrived = this.update(cx, |this, cx| {
                    // Those that came meanwhile are drawn with it, at the cost of one.
                    let others = std::iter::from_fn(|| receiver.try_recv().ok());

                    for (url, picture) in std::iter::once(first).chain(others) {
                        this.known.insert(url, picture);
                    }

                    cx.notify();
                });

                if arrived.is_err() {
                    break;
                }
            }
        });

        Self {
            store,
            queue,
            _arrivals: arrivals,
        }
    }
}
