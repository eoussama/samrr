//! Reading what the client knows about every app it has met.

use samrr_keyvalues::{Section, Value, read_binary_with_keys};

use crate::consts::{CHECKSUM_LENGTH, HEADER_LENGTH, MAGIC_V2A, MAGIC_V27, MAGIC_V28, MAGIC_V29};
use crate::errors::AppInfoError;

/// The file in which the client keeps what it knows about every app it has met, or one of the
/// many it splits them over since the end of 2026.
///
/// It describes far more apps than an account owns, at length. So it is opened without being
/// read: [`AppInfoFile::read_all`] reads those that are wanted, and [`AppInfoFile::read`] one.
#[derive(Debug)]
pub struct AppInfoFile<'a> {
    /// Where each app is described, in the order of the file.
    entries: Vec<(u32, &'a [u8])>,

    /// The table keys are written in, for a file that has one.
    keys: Option<Vec<String>>,

    /// Whether every app the file is to describe is in it.
    is_whole: bool,
}

impl<'a> AppInfoFile<'a> {
    /// Open the file whose bytes are `bytes`.
    ///
    /// A file that is cut short still gives the apps that come before the cut, and
    /// [`AppInfoFile::is_whole`] says that it is.
    ///
    /// # Errors
    ///
    /// An [`AppInfoError`] when the file is in a format that is not known, or has no table of
    /// keys where it should.
    pub fn open(bytes: &'a [u8]) -> Result<Self, AppInfoError> {
        let mut cursor = Cursor(bytes);
        let magic = cursor.u32().ok_or(AppInfoError::Damaged)?;
        cursor.u32().ok_or(AppInfoError::Damaged)?;

        let (header, keys) = match magic {
            MAGIC_V27 => (HEADER_LENGTH, None),
            MAGIC_V28 => (HEADER_LENGTH + CHECKSUM_LENGTH, None),
            MAGIC_V29 => {
                let offset = cursor.u64().and_then(|offset| usize::try_from(offset).ok());
                let table = offset.and_then(|offset| bytes.get(offset..));
                let keys = table
                    .and_then(read_counted_keys)
                    .ok_or(AppInfoError::Damaged)?;

                (HEADER_LENGTH + CHECKSUM_LENGTH, Some(keys))
            }
            MAGIC_V2A => return Self::open_part(cursor).ok_or(AppInfoError::Damaged),
            _ => return Err(AppInfoError::UnknownFormat { magic }),
        };

        let mut entries = Vec::new();

        // The last app is followed by the number zero.
        let is_whole = loop {
            match cursor.u32() {
                Some(0) => break true,
                Some(app_id) => {
                    let length = cursor.length();
                    let entry = length.and_then(|length| cursor.take(length));
                    let Some(body) = entry.and_then(|entry| entry.get(header..)) else {
                        break false;
                    };

                    entries.push((app_id, body));
                }
                None => break false,
            }
        };

        Ok(Self {
            entries,
            keys,
            is_whole,
        })
    }

    /// Open one of the files the apps are split over, from what follows its first two numbers.
    ///
    /// It is made of a header, an index that says where each app is, the table of keys, and the
    /// apps. An app that lies past the end of a file that was cut short is left out.
    fn open_part(mut cursor: Cursor<'a>) -> Option<Self> {
        // Which of the files it is, and how many there are.
        cursor.take(8)?;

        let apps = cursor.length()?;
        let index_length = cursor.length()?;
        let key_count = cursor.length()?;
        let keys_length = cursor.length()?;

        // How long the apps are together, and two checksums.
        cursor.take(12)?;

        let mut index = Cursor(cursor.take(index_length)?);
        let keys = read_keys(cursor.take(keys_length)?, key_count)?;
        let Cursor(bodies) = cursor;
        let mut entries = Vec::new();

        for _ in 0..apps {
            let app_id = index.u32()?;
            let start = index.length()?;
            let length = index.length()?;

            // What the client wants at hand without reading the app, which is in the app too.
            let summary = index.length()?;
            index.take(summary)?;

            entries.extend(
                bodies
                    .get(start..)
                    .and_then(|rest| rest.get(CHECKSUM_LENGTH..length))
                    .map(|body| (app_id, body)),
            );
        }

        Some(Self {
            is_whole: entries.len() == apps,
            entries,
            keys: Some(keys),
        })
    }

    /// Whether every app the file is to describe is in it, and the file is not cut short.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.is_whole
    }

    /// What the client knows about an app, or `None` when it does not describe it, or not in
    /// a way that can be read.
    #[must_use]
    pub fn read(&self, app_id: u32) -> Option<Section> {
        let (_, body) = self.entries.iter().find(|(id, _)| *id == app_id)?;

        self.read_body(body)
    }

    /// What the client knows about each app that `wanted` lets through, in the order of the file,
    /// or `None` for one that is not described in a way that can be read.
    pub fn read_all<'b>(
        &'b self,
        mut wanted: impl FnMut(u32) -> bool + 'b,
    ) -> impl Iterator<Item = (u32, Option<Section>)> + 'b {
        self.entries
            .iter()
            .filter(move |(app_id, _)| wanted(*app_id))
            .map(|(app_id, body)| (*app_id, self.read_body(body)))
    }

    /// Read how an app is described.
    fn read_body(&self, body: &[u8]) -> Option<Section> {
        let file = read_binary_with_keys(body, self.keys.as_deref()).ok()?;

        // An app is described at length, so it is taken out and not copied.
        file.into_iter().find_map(|entry| match entry.value {
            Value::Section(info) if entry.key.eq_ignore_ascii_case("appinfo") => Some(info),
            _ => None,
        })
    }
}

/// Read a table of keys that starts with how many there are.
fn read_counted_keys(table: &[u8]) -> Option<Vec<String>> {
    let mut cursor = Cursor(table);
    let count = cursor.length()?;

    read_keys(cursor.0, count)
}

/// Read `count` keys, each with the zero byte that ends it.
fn read_keys(table: &[u8], count: usize) -> Option<Vec<String>> {
    // The count is not trusted to reserve room: a damaged one could ask for all there is.
    let keys: Vec<String> = table
        .split_inclusive(|byte| *byte == 0)
        .take(count)
        .filter_map(|key| key.strip_suffix(&[0]))
        .map(|key| String::from_utf8_lossy(key).into_owned())
        .collect();

    (keys.len() == count).then_some(keys)
}

/// The bytes of a file that were not read yet.
struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    /// The next `length` bytes, or `None` when fewer are left.
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        self.0.split_off(..length)
    }

    /// The next 32-bit number.
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// The next 32-bit number, as the length of something.
    fn length(&mut self) -> Option<usize> {
        usize::try_from(self.u32()?).ok()
    }

    /// The next 64-bit number.
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
}
