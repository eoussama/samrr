//! Asking a server on this computer for what was released.

use std::env::consts;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::thread;

use samrr_updates::{UpdateError, newer_than};

/// Answer one request with `body`, and give the address to ask.
fn answer_once(body: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());

    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _asked = BufReader::new(stream.try_clone().unwrap())
            .lines()
            .map_while(Result::ok)
            .take_while(|line| !line.is_empty())
            .count();

        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });

    address
}

/// The list of releases as GitHub gives it, with more in it than is read, for one version.
fn list(version: &str) -> String {
    let file = format!("samrr-{version}-{}-{}.zip", consts::ARCH, consts::OS);

    format!(
        r#"[{{"tag_name":"v{version}","name":"Equinox","draft":false,"prerelease":false,
           "assets":[{{"name":"{file}","size":12}}],"body":"What is new"}}]"#
    )
}

#[test]
fn tells_of_a_newer_version_and_of_no_other() {
    assert_eq!(
        newer_than("0.3.0", &answer_once(list("0.4.0"))),
        Ok(Some("0.4.0".to_owned())),
    );
    assert_eq!(newer_than("0.4.0", &answer_once(list("0.4.0"))), Ok(None));
    assert_eq!(newer_than("0.4.0", &answer_once("[]".to_owned())), Ok(None));
}

#[test]
fn says_when_it_cannot_tell() {
    let page = answer_once("<html>Sign in to the network of this hotel</html>".to_owned());
    assert_eq!(newer_than("0.3.0", &page), Err(UpdateError::NotReleases));

    // Nobody listens there any more.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    assert!(matches!(
        newer_than("0.3.0", &address),
        Err(UpdateError::Download(_))
    ));
}

#[test]
fn a_list_of_a_few_megabytes_is_read() {
    let list = format!("{}{}", list("0.4.0"), " ".repeat(2 << 20));

    assert_eq!(
        newer_than("0.3.0", &answer_once(list)),
        Ok(Some("0.4.0".to_owned())),
    );
}
