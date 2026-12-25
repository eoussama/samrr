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
                // Once the pictures are gone, so is this.
                let _ = this.update(cx, |this, cx| {
                    // Those that came meanwhile are drawn with it, at the cost of one.
                    let others = std::iter::from_fn(|| receiver.try_recv().ok());

                    for (url, picture) in std::iter::once(first).chain(others) {
                        this.known.insert(url, picture);
                    }

                    cx.notify();
                });
            }
        });

        Self {
            store,
            queue,
            _arrivals: arrivals,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::net::TcpListener;
    use std::thread;
    use std::time::{Duration, Instant};

    use gpui_kit::TestAppContext;
    use tempfile::{TempDir, tempdir};

    use super::*;

    /// A server that gives a picture for `/there.png`, and nothing for anything else.
    fn server() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());

        thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                let mut lines = BufReader::new(&stream).lines().map_while(Result::ok);
                let is_there = lines.next().unwrap().contains("/there.png");
                while lines.next().is_some_and(|line| !line.is_empty()) {}
                drop(lines);

                let (status, body) = if is_there {
                    ("200 OK", &b"\x89PNG\r\n\x1A\nthe rest"[..])
                } else {
                    ("404 Not Found", &b""[..])
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len(),
                );
                let _ = (&stream)
                    .write_all(head.as_bytes())
                    .and_then(|()| (&stream).write_all(body));
            }
        });

        address
    }

    /// Pictures that are kept in a folder of their own.
    fn pictures(downloads: bool, cx: &mut TestAppContext) -> (Entity<Pictures>, TempDir) {
        cx.executor().allow_parking();
        let folder = tempdir().unwrap();
        cx.update(|cx| Pictures::init(folder.path().to_owned(), downloads, cx));

        (cx.update(|cx| Pictures::global(cx)), folder)
    }

    /// How far a picture is once nothing more happens to it.
    fn settled(pictures: &Entity<Pictures>, url: &str, cx: &mut TestAppContext) -> Picture {
        let started = Instant::now();

        loop {
            cx.run_until_parked();
            let picture = pictures.update(cx, |pictures, _| pictures.at(url));

            if picture != Picture::Coming {
                return picture;
            }

            assert!(
                started.elapsed() < Duration::from_secs(20),
                "{url} never came"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[gpui_kit::test]
    fn a_picture_comes_or_is_found_missing(cx: &mut TestAppContext) {
        let (pictures, folder) = pictures(true, cx);
        let address = server();
        let (there, gone) = (
            format!("{address}/there.png"),
            format!("{address}/gone.png"),
        );

        pictures.update(cx, |pictures, _| {
            assert_eq!(pictures.at(&there), Picture::Coming);
            assert_eq!(
                pictures.artwork(&Artwork::Url(gone.clone())),
                Picture::Coming
            );
        });

        let path: Arc<Path> = PictureStore::new(folder.path()).path(&there).into();
        assert_eq!(settled(&pictures, &there, cx), Picture::Ready(path.clone()));
        assert_eq!(settled(&pictures, &gone, cx), Picture::Missing);

        // The one that is missing is asked for again, and the other is not.
        pictures.update(cx, |pictures, _| {
            pictures.retry();
            assert_eq!(pictures.at(&gone), Picture::Coming);
            assert_eq!(pictures.at(&there), Picture::Ready(path.clone()));
        });

        // One that was kept earlier is there at once.
        pictures.update(cx, |pictures, cx| {
            pictures.open(folder.path().to_owned(), cx);
            assert_eq!(pictures.at(&there), Picture::Ready(path));
        });
    }

    #[gpui_kit::test]
    fn nothing_is_asked_for_while_everything_moves(cx: &mut TestAppContext) {
        let (pictures, _folder) = pictures(true, cx);
        let url = format!("{}/there.png", server());

        pictures.update(cx, |pictures, _| {
            pictures.pause().unwrap().close();
            assert_eq!(pictures.at(&url), Picture::Coming);
            assert!(pictures.pause().is_none());
        });
    }

    #[gpui_kit::test]
    fn without_downloads_only_what_steam_keeps_is_there(cx: &mut TestAppContext) {
        let (pictures, folder) = pictures(false, cx);
        let kept = folder.path().join("header.jpg");

        pictures.update(cx, |pictures, _| {
            assert_eq!(pictures.at("http://nowhere.test/a.png"), Picture::Missing);
            assert_eq!(
                pictures.artwork(&Artwork::File(kept.clone())),
                Picture::Ready(kept.into())
            );
        });
    }
}
