//! Downloading pictures from a server on this computer, and keeping them.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use samrr_pictures::{PictureError, PictureQueue, PictureStore};
use tempfile::tempdir;

/// The start of a PNG, which is all of one that matters here.
const PICTURE: &[u8] = b"\x89PNG\r\n\x1A\nthe rest";

/// How long something that happens is waited for.
const PATIENT: Duration = Duration::from_secs(10);

/// A server that gives the same bodies for as long as the tests run.
struct Server {
    address: String,

    /// The path of each request, in the order they came.
    requests: Arc<Mutex<Vec<String>>>,

    /// Lets one request for `/slow.png` be answered.
    release: Sender<()>,
}

impl Server {
    /// Start a server that gives a body for each path, and nothing for any other.
    fn start(bodies: &[(&'static str, &'static [u8])]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let bodies: HashMap<_, _> = bodies.iter().copied().collect();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (release, released) = mpsc::channel();

        let seen = requests.clone();
        thread::spawn(move || serve(&listener, &bodies, &seen, &released));

        Self {
            address,
            requests,
            release,
        }
    }

    /// The address of a path.
    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.address)
    }

    /// The path of each request so far.
    fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

/// Answer requests one after another.
fn serve(
    listener: &TcpListener,
    bodies: &HashMap<&str, &[u8]>,
    seen: &Mutex<Vec<String>>,
    released: &Receiver<()>,
) {
    for stream in listener.incoming() {
        let mut stream = stream.unwrap();
        let mut lines = BufReader::new(&stream).lines().map_while(Result::ok);
        let path = lines
            .next()
            .unwrap_or_default()
            .split(' ')
            .nth(1)
            .unwrap_or("")
            .to_owned();

        while lines.next().is_some_and(|line| !line.is_empty()) {}
        drop(lines);

        seen.lock().unwrap().push(path.clone());

        if path == "/slow.png" {
            released.recv().unwrap();
        }

        let (status, body) = match bodies.get(path.as_str()) {
            Some(body) => ("200 OK", *body),
            None => ("404 Not Found", &b""[..]),
        };

        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len(),
        );

        // A client that left already is no reason to stop serving the others.
        let _ = stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(body));
    }
}

#[test]
fn downloads_a_picture_once() {
    let folder = tempdir().unwrap();
    let server = Server::start(&[("/a.png", PICTURE)]);
    let store = PictureStore::new(folder.path().join("made/when/needed"));
    let url = server.url("/a.png");

    assert_eq!(store.cached(&url), None);

    let path = store.fetch(&url).unwrap();

    assert_eq!(fs::read(&path).unwrap(), PICTURE);
    assert_eq!(store.cached(&url), Some(path.clone()));
    assert_eq!(store.fetch(&url), Ok(path));
    assert_eq!(server.requests(), ["/a.png"]);
}

#[test]
fn keeps_nothing_but_whole_pictures() {
    let folder = tempdir().unwrap();
    let server = Server::start(&[("/page.png", b"<html>Sign in to go online</html>")]);
    let store = PictureStore::new(folder.path());

    assert_eq!(
        store.fetch(&server.url("/page.png")),
        Err(PictureError::NotPicture)
    );
    assert!(matches!(
        store.fetch(&server.url("/none.png")),
        Err(PictureError::Download(_))
    ));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn takes_no_picture_that_is_far_too_large() {
    let folder = tempdir().unwrap();
    let body = |megabytes: usize| -> &'static [u8] {
        let mut bytes = PICTURE.to_vec();
        bytes.resize(megabytes << 20, 0);

        bytes.leak()
    };
    let server = Server::start(&[("/large.png", body(7)), ("/huge.png", body(9))]);
    let store = PictureStore::new(folder.path());

    assert!(store.fetch(&server.url("/large.png")).is_ok());
    assert!(matches!(
        store.fetch(&server.url("/huge.png")),
        Err(PictureError::Download(_))
    ));
}

#[test]
fn says_when_a_picture_cannot_be_saved() {
    let folder = tempdir().unwrap();
    let occupied = folder.path().join("file");
    fs::write(&occupied, "").unwrap();
    let server = Server::start(&[("/a.png", PICTURE)]);

    let result = PictureStore::new(occupied).fetch(&server.url("/a.png"));

    assert!(matches!(result, Err(PictureError::Save(_))));
}

#[test]
fn leaves_nothing_behind_when_the_place_of_a_picture_is_taken() {
    let folder = tempdir().unwrap();
    let server = Server::start(&[("/a.png", PICTURE)]);
    let store = PictureStore::new(folder.path());
    let url = server.url("/a.png");
    let place = store.path(&url);
    fs::create_dir(&place).unwrap();

    assert!(matches!(store.fetch(&url), Err(PictureError::Save(_))));

    let left: Vec<_> = fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(left, [place]);
}

#[test]
fn names_a_file_after_its_address() {
    let store = PictureStore::new("");
    let name = |url: &str| store.path(url).to_str().unwrap().to_owned();

    assert_eq!(
        name("https://cdn.test/apps/480/won.jpg?t=1"),
        "cdn.test_apps_480_won.jpg_t_1"
    );
    assert_ne!(
        name("https://cdn.test/480/a.jpg"),
        name("https://cdn.test/481/a.jpg")
    );

    let long = name(&format!("https://cdn.test/{}/won.jpg", "é".repeat(500)));

    assert!(long.len() <= 180);
    assert!(long.ends_with("_won.jpg"));
}

#[test]
fn a_queue_downloads_what_was_asked_for_last_first() {
    let folder = tempdir().unwrap();
    let server = Server::start(&[
        ("/slow.png", PICTURE),
        ("/first.png", PICTURE),
        ("/second.png", PICTURE),
        ("/third.png", PICTURE),
    ]);
    let (sender, receiver) = mpsc::channel();
    let queue = PictureQueue::new(&PictureStore::new(folder.path()), 1, move |url, picture| {
        sender.send((url.to_owned(), picture.is_ok())).unwrap();
    });

    // With its only thread held up by the first picture, what is asked for meanwhile waits.
    queue.request(&server.url("/slow.png"));
    while server.requests().is_empty() {
        thread::yield_now();
    }

    for path in [
        "/first.png",
        "/second.png",
        "/third.png",
        "/first.png",
        "/slow.png",
    ] {
        queue.request(&server.url(path));
    }
    server.release.send(()).unwrap();

    let done: Vec<_> = (0..4)
        .map(|_| receiver.recv_timeout(PATIENT).unwrap())
        .collect();
    let expected = ["/slow.png", "/first.png", "/third.png", "/second.png"];

    assert_eq!(done, expected.map(|path| (server.url(path), true)));
    assert_eq!(server.requests(), expected);
}

#[test]
fn a_picture_that_failed_can_be_asked_for_again() {
    let folder = tempdir().unwrap();
    let server = Server::start(&[]);
    let (sender, receiver) = mpsc::channel();
    let queue = PictureQueue::new(&PictureStore::new(folder.path()), 2, move |_, picture| {
        sender.send(picture.is_err()).unwrap();
    });

    for _ in 0..2 {
        queue.request(&server.url("/none.png"));
        assert_eq!(receiver.recv_timeout(PATIENT), Ok(true));
    }

    assert_eq!(server.requests().len(), 2);
}

#[test]
fn nothing_is_written_once_a_queue_is_closed() {
    let folder = tempdir().unwrap();
    let server = Server::start(&[("/slow.png", PICTURE), ("/next.png", PICTURE)]);
    let store = PictureStore::new(folder.path());
    let queue = PictureQueue::new(&store, 1, |_, _| {});

    queue.request(&server.url("/slow.png"));
    while server.requests().is_empty() {
        thread::yield_now();
    }
    queue.request(&server.url("/next.png"));

    // It is told to end while the first picture is on its way, which is still finished.
    let release = server.release.clone();
    let releasing = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        release.send(()).unwrap();
    });
    queue.close();
    assert!(store.cached(&server.url("/slow.png")).is_some());

    releasing.join().unwrap();
    assert_eq!(server.requests(), ["/slow.png"]);
}

#[test]
fn a_queue_that_is_let_go_of_asks_for_nothing_more() {
    let folder = tempdir().unwrap();
    let server = Server::start(&[("/slow.png", PICTURE), ("/next.png", PICTURE)]);
    let (sender, receiver) = mpsc::channel();
    let queue = PictureQueue::new(&PictureStore::new(folder.path()), 1, move |_, _| {
        sender.send(()).unwrap();
    });

    queue.request(&server.url("/slow.png"));
    while server.requests().is_empty() {
        thread::yield_now();
    }
    queue.request(&server.url("/next.png"));
    drop(queue);
    server.release.send(()).unwrap();

    // The first is finished, and with the thread goes what tells of the next.
    assert_eq!(receiver.recv_timeout(PATIENT), Ok(()));
    assert_eq!(
        receiver.recv_timeout(PATIENT),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
    assert_eq!(server.requests(), ["/slow.png"]);
}
