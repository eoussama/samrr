//! The folder pictures are kept in.

use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use samrr_web::Web;

use crate::error::PictureError;

/// The largest a picture may be. Those of Steam are far smaller.
const LARGEST: u64 = 8 * 1024 * 1024;

/// The longest name a file is given, which every file system takes.
const LONGEST_NAME: usize = 180;

/// The folder pictures are kept in, and the way to get more of them.
#[derive(Debug, Clone)]
pub struct PictureStore {
    folder: PathBuf,
    web: Web,
}

impl PictureStore {
    /// Keep pictures in `folder`, which is made when the first one comes.
    #[must_use]
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            web: Web::new(),
        }
    }

    /// Where the picture at `url` is kept once it is downloaded.
    #[must_use]
    pub fn path(&self, url: &str) -> PathBuf {
        self.folder.join(file_name(url))
    }

    /// Where the picture at `url` is kept, or `None` when it was never downloaded.
    #[must_use]
    pub fn cached(&self, url: &str) -> Option<PathBuf> {
        Some(self.path(url)).filter(|path| path.is_file())
    }

    /// Give the picture at `url`, downloading it first when it is not kept yet.
    ///
    /// # Errors
    ///
    /// A [`PictureError`] when it does not download, is no picture, or cannot be saved.
    pub fn fetch(&self, url: &str) -> Result<PathBuf, PictureError> {
        if let Some(path) = self.cached(url) {
            return Ok(path);
        }

        let bytes = self
            .web
            .get(url, LARGEST)
            .map_err(|error| PictureError::Download(error.to_string()))?;

        if !is_picture(&bytes) {
            return Err(PictureError::NotPicture);
        }

        let path = self.path(url);
        self.save(&path, &bytes)
            .map_err(|error| PictureError::Save(error.to_string()))?;

        Ok(path)
    }

    /// Write a file under another name and then give it its own, so that no one ever finds
    /// half of it.
    fn save(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        /// Tells apart the files this program writes at the same time.
        static NEXT: AtomicU64 = AtomicU64::new(0);

        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let unfinished = self
            .folder
            .join(format!(".{}-{number}.part", process::id()));

        fs::create_dir_all(&self.folder)?;
        // One that is there is of a program that broke off, or a link that would lead elsewhere.
        let _ = fs::remove_file(&unfinished);
        File::create_new(&unfinished)
            .and_then(|mut file| file.write_all(bytes))
            .and_then(|()| fs::rename(&unfinished, path))
            .inspect_err(|_| drop(fs::remove_file(&unfinished)))
    }
}

/// The name of the file the picture at `url` is kept in: its address, with whatever a file
/// system may not take in a name replaced.
fn file_name(url: &str) -> String {
    let address = url.split_once("://").map_or(url, |(_, address)| address);

    let name: String = address
        .chars()
        .map(|character| match character {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '-' => character,
            _ => '_',
        })
        .collect();

    // Every character is a single byte by now. What sets addresses apart is at their end.
    name[name.len().saturating_sub(LONGEST_NAME)..].to_owned()
}

/// Whether bytes start the way a picture of a kind Steam uses does.
fn is_picture(bytes: &[u8]) -> bool {
    let webp = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP");

    webp || [&b"\xFF\xD8\xFF"[..], b"\x89PNG\r\n\x1A\n", b"GIF8"]
        .iter()
        .any(|start| bytes.starts_with(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_a_picture_by_how_it_starts() {
        for picture in [
            &b"\xFF\xD8\xFF\xE0"[..],
            b"\x89PNG\r\n\x1A\n",
            b"GIF89a",
            b"RIFF\x10\0\0\0WEBPVP8 ",
        ] {
            assert!(is_picture(picture), "{picture:?}");
        }

        // A sound starts as one kind of picture does, and a page may name it.
        for other in [
            &b"RIFF\x10\0\0\0WAVEfmt "[..],
            b"<html>  WEBP",
            b"RIFF",
            b"",
        ] {
            assert!(!is_picture(other), "{other:?}");
        }
    }
}
