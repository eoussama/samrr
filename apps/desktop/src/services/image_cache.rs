//! The pictures that are ready to be drawn.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{
    App, Context, ImageCache, ImageCacheError, ImageCacheItem, RenderImage, Resource, Window, hash,
};

/// The pictures that are ready to be drawn, up to a number of them.
///
/// A picture takes far more room decoded than in its file, and a library has thousands. The
/// one that was not drawn for the longest time makes room for the next.
pub(crate) struct DecodedPictures {
    most: usize,
    pictures: HashMap<u64, Decoded>,

    /// Counts how often a picture was drawn, which tells which one was drawn before another.
    clock: u64,
}

/// A picture, and when it was last drawn.
struct Decoded {
    item: ImageCacheItem,
    drawn: u64,
}

impl DecodedPictures {
    /// Keep as many as `most` pictures.
    pub(crate) fn new(most: usize, cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            for (_, picture) in this.pictures.drain() {
                if let Some(Ok(image)) = picture.item.get() {
                    cx.drop_image(image, None);
                }
            }
        })
        .detach();

        Self {
            most,
            pictures: HashMap::new(),
            clock: 0,
        }
    }

    /// Let go of the picture that was not drawn for the longest time.
    fn make_room(&mut self, window: &mut Window, cx: &mut App) {
        let oldest = self
            .pictures
            .iter()
            .min_by_key(|(_, it)| it.drawn)
            .map(|(key, _)| *key);

        if let Some(picture) = oldest.and_then(|key| self.pictures.remove(&key))
            && let Some(Ok(image)) = picture.item.get()
        {
            cx.drop_image(image, Some(window));
        }
    }
}

impl ImageCache for DecodedPictures {
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let key = hash(resource);
        self.clock += 1;

        if !self.pictures.contains_key(&key) && self.pictures.len() >= self.most {
            self.make_room(window, cx);
        }

        let picture = self.pictures.entry(key).or_insert_with(|| Decoded {
            item: ImageCacheItem::new(resource, cx),
            drawn: 0,
        });
        picture.drawn = self.clock;

        picture.item.use_image(window)
    }
}
