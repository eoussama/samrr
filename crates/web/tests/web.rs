//! Downloading from a server on this computer.

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

use samrr_web::Web;

/// Answer one request with `answer`, and give the address to ask and what was asked.
fn answer_once(answer: &'static str) -> (String, mpsc::Receiver<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/there", listener.local_addr().unwrap());
    let (told, asked) = mpsc::channel();

    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let lines = BufReader::new(stream.try_clone().unwrap())
            .lines()
            .map_while(Result::ok)
            .take_while(|line| !line.is_empty())
            .collect();

        stream.write_all(answer.as_bytes()).unwrap();
        told.send(lines).unwrap();
    });

    (address, asked)
}

#[test]
fn gives_what_is_there_and_says_who_asks() {
    let (address, asked) = answer_once("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello");

    assert_eq!(Web::default().get(&address, 5).unwrap(), b"hello");

    let asked = asked.recv().unwrap();
    assert_eq!(asked[0], "GET /there HTTP/1.1");
    assert!(asked.iter().any(|line| {
        line.eq_ignore_ascii_case(concat!("user-agent: samrr/", env!("CARGO_PKG_VERSION")))
    }));
}

#[test]
fn says_when_it_is_not_there_or_too_much() {
    let (address, _asked) = answer_once("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
    let error = Web::new().get(&address, 5).unwrap_err();
    assert!(error.to_string().contains("404"), "{error}");

    let (address, _asked) = answer_once("HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nhello!");
    assert!(Web::new().get(&address, 5).is_err());
}
