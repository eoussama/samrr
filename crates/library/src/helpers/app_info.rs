//! Reading what the client knows about every app it has met.

use samrr_keyvalues::{BinaryOptions, Section, read_binary_with};

use crate::consts::{CHECKSUM_LENGTH, HEADER_LENGTH, MAGIC_V27, MAGIC_V28, MAGIC_V29};
use crate::errors::AppInfoError;

/// The file in which the client keeps what it knows about every app it has met.
///
/// It describes far more apps than an account owns, at length. So it is opened without being
/// read: [`AppInfoFile::app_ids`] goes from one app to the next, and [`AppInfoFile::read`]
/// reads one.
#[derive(Debug)]
pub struct AppInfoFile<'a> {
    /// Where each app is described, in the order of the file.
    entries: Vec<(u32, &'a [u8])>,

    /// The table keys are written in, for a file that has one.
    keys: Option<Vec<String>>,
}

impl<'a> AppInfoFile<'a> {
    /// Open the file whose bytes are `bytes`.
    ///
    /// A file that is cut short still gives the apps that come before the cut.
    ///
    /// # Errors
    ///
    /// An [`AppInfoError`] when the file is in a format that is not known, or has no table of
    /// keys where it should.
    pub fn open(bytes: &'a [u8]) -> Result<Self, AppInfoError> {
        let mut cursor = Cursor { bytes, offset: 0 };
        let magic = cursor.u32().ok_or(AppInfoError::Damaged)?;
        cursor.u32().ok_or(AppInfoError::Damaged)?;

        let (header, keys) = match magic {
            MAGIC_V27 => (HEADER_LENGTH, None),
            MAGIC_V28 => (HEADER_LENGTH + CHECKSUM_LENGTH, None),
            MAGIC_V29 => {
                let offset = cursor.u64().and_then(|offset| usize::try_from(offset).ok());
                let table = offset.and_then(|offset| bytes.get(offset..));
                let keys = table.and_then(read_keys).ok_or(AppInfoError::Damaged)?;

                (HEADER_LENGTH + CHECKSUM_LENGTH, Some(keys))
            }
            _ => return Err(AppInfoError::UnknownFormat { magic }),
        };

        let mut entries = Vec::new();

        while let Some(app_id) = cursor.u32().filter(|app_id| *app_id != 0) {
            let length = cursor.u32().and_then(|length| usize::try_from(length).ok());
            let Some(entry) = length.and_then(|length| cursor.take(length)) else {
                break;
            };

            entries.extend(entry.get(header..).map(|body| (app_id, body)));
        }

        Ok(Self { entries, keys })
    }

    /// The number of every app the file describes.
    pub fn app_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.entries.iter().map(|(app_id, _)| *app_id)
    }

    /// What the client knows about an app, or `None` when it does not describe it, or not in
    /// a way that can be read.
    #[must_use]
    pub fn read(&self, app_id: u32) -> Option<Section> {
        let (_, body) = self.entries.iter().find(|(id, _)| *id == app_id)?;

        self.read_body(body)
    }

    /// What the client knows about each app that `wanted` lets through, in the order of the file.
    pub fn read_all<'b>(
        &'b self,
        mut wanted: impl FnMut(u32) -> bool + 'b,
    ) -> impl Iterator<Item = (u32, Section)> + 'b {
        self.entries
            .iter()
            .filter(move |(app_id, _)| wanted(*app_id))
            .filter_map(|(app_id, body)| Some((*app_id, self.read_body(body)?)))
    }

    /// Read how an app is described.
    fn read_body(&self, body: &[u8]) -> Option<Section> {
        let file = read_binary_with(
            body,
            BinaryOptions {
                keys: self.keys.as_deref(),
            },
        )
        .ok()?;

        file.section("appinfo").cloned()
    }
}

/// Read a table of keys: how many there are, then each with the zero byte that ends it.
fn read_keys(table: &[u8]) -> Option<Vec<String>> {
    let mut cursor = Cursor {
        bytes: table,
        offset: 0,
    };
    let count = usize::try_from(cursor.u32()?).ok()?;

    // The count is not trusted to reserve room: a damaged one could ask for all there is.
    let keys: Vec<String> = table
        .get(cursor.offset..)?
        .split_inclusive(|byte| *byte == 0)
        .take(count)
        .filter_map(|key| key.strip_suffix(&[0]))
        .map(|key| String::from_utf8_lossy(key).into_owned())
        .collect();

    (keys.len() == count).then_some(keys)
}

/// A place in the bytes of a file.
struct Cursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Cursor<'a> {
    /// The next `length` bytes, or `None` when fewer are left.
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.offset.checked_add(length)?;
        let taken = self.bytes.get(self.offset..end)?;
        self.offset = end;

        Some(taken)
    }

    /// The next 32-bit number.
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// The next 64-bit number.
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
}
