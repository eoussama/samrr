//! The pictures that are ready to be drawn.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use gpui_kit::{
    App, AppContext as _, Context, Entity, EntityId, Global, ImageCacheError, Pixels, RenderImage,
    Task, Window,
};
use image::imageops::FilterType;
use image::{DynamicImage, Frame};

/// How many pictures are kept ready to be drawn: more than the largest screen shows at once.
const MOST: usize = 400;

/// The logo, large enough for any size it is drawn in.
const LOGO: &[u8] = include_bytes!("../../../../assets/icons/icon.png");

/// Where a picture comes from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum PictureSource {
    /// A file on this computer.
    File(Arc<Path>),

    /// The logo of Samrr, which is part of the program.
    Logo,
}

/// A picture in the size it is drawn in, counted in the pixels of the screen.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SizedPicture {
    source: PictureSource,
    width: u32,
    height: u32,
}

/// The pictures that are ready to be drawn, up to a number of them.
///
/// The screen makes a picture smaller by leaving out most of it, which looks torn once it is
/// much smaller than its file. So each one is made smaller here, with care, and kept in the size
/// it is drawn in. A library has thousands: the one that was not drawn for the longest time makes
/// room for the next.
pub(crate) struct DecodedPictures {
    pictures: HashMap<SizedPicture, Decoded>,

    /// Counts how often a picture was drawn, which tells which one was drawn before another.
    clock: u64,
}

/// A picture that is ready, or why there is none.
type Made = Result<Arc<RenderImage>, ImageCacheError>;

/// A picture, and when it was last drawn.
struct Decoded {
    /// The picture, or why it cannot be read, or `None` while it is not ready.
    image: Option<Made>,

    /// The views to draw again once it is ready.
    waiting: HashSet<EntityId>,

    drawn: u64,

    /// Makes it ready. A picture that is let go of before is not made ready at all.
    _task: Task<()>,
}

/// The pictures every view shares.
struct GlobalDecodedPictures(Entity<DecodedPictures>);

impl Global for GlobalDecodedPictures {}

impl DecodedPictures {
    /// Start with no picture.
    pub(crate) fn init(cx: &mut App) {
        let pictures = cx.new(|_| Self {
            pictures: HashMap::new(),
            clock: 0,
        });

        cx.set_global(GlobalDecodedPictures(pictures));
    }

    /// The pictures every view shares.
    pub(crate) fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalDecodedPictures>().0.clone()
    }

    /// A picture that fills a frame of a size, or `None` while it is not ready. The view that
    /// asks is drawn again once it is.
    pub(crate) fn at(
        &mut self,
        source: &PictureSource,
        (width, height): (Pixels, Pixels),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Made> {
        let key = SizedPicture {
            source: source.clone(),
            width: on_screen(width, window),
            height: on_screen(height, window),
        };
        self.clock += 1;

        if !self.pictures.contains_key(&key) {
            if self.pictures.len() >= MOST {
                self.make_room(window, cx);
            }

            let picture = Self::prepare(key.clone(), cx);
            self.pictures.insert(key.clone(), picture);
        }

        let picture = self.pictures.get_mut(&key)?;
        picture.drawn = self.clock;

        if picture.image.is_none() {
            picture.waiting.insert(window.current_view());
        }

        picture.image.clone()
    }

    /// Make a picture ready, away from the window.
    fn prepare(key: SizedPicture, cx: &mut Context<Self>) -> Decoded {
        let task = cx.spawn(async move |this, cx| {
            let wanted = key.clone();
            let image = cx.background_spawn(async move { decode(&wanted) }).await;

            // Once the program ends, there is nobody to show it to.
            let _ = this.update(cx, |this, cx| {
                let Some(picture) = this.pictures.get_mut(&key) else {
                    return;
                };
                picture.image = Some(image.map(Arc::new));

                for view in picture.waiting.drain() {
                    App::notify(cx, view);
                }
            });
        });

        Decoded {
            image: None,
            waiting: HashSet::new(),
            drawn: 0,
            _task: task,
        }
    }

    /// Let go of the picture that was not drawn for the longest time.
    fn make_room(&mut self, window: &mut Window, cx: &mut App) {
        let oldest = self
            .pictures
            .iter()
            .min_by_key(|(_, it)| it.drawn)
            .map(|(key, _)| key.clone());

        if let Some(picture) = oldest.and_then(|key| self.pictures.remove(&key))
            && let Some(Ok(image)) = picture.image
        {
            cx.drop_image(image, Some(window));
        }
    }
}

/// How many pixels of the screen a length takes, and at least one.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn on_screen(length: Pixels, window: &Window) -> u32 {
    (f32::from(length) * window.scale_factor()).round().max(1.) as u32
}

/// Read a picture and bring it to its size.
fn decode(wanted: &SizedPicture) -> Result<RenderImage, ImageCacheError> {
    let picture = match &wanted.source {
        PictureSource::File(path) => image::load_from_memory(
            &fs::read(path).map_err(|error| ImageCacheError::Io(Arc::new(error)))?,
        ),
        PictureSource::Logo => image::load_from_memory(LOGO),
    }
    .map_err(|error| ImageCacheError::Image(Arc::new(error)))?;

    Ok(RenderImage::new(vec![Frame::new(resize(
        &picture,
        wanted.width,
        wanted.height,
    ))]))
}

/// Bring a picture to a size it fills, with what does not fit cut off on both sides. The result
/// has blue where red is expected, which is how the screen takes it.
fn resize(picture: &DynamicImage, width: u32, height: u32) -> image::RgbaImage {
    let see_through = picture.color().has_alpha();
    let mut picture = picture.to_rgba8();

    // What cannot be seen has a color too, which is not to bleed into what can.
    if see_through {
        for pixel in picture.pixels_mut() {
            let alpha = u16::from(pixel[3]);

            for color in &mut pixel.0[..3] {
                *color = u8::try_from(u16::from(*color) * alpha / 255).unwrap_or(u8::MAX);
            }
        }
    }

    let mut resized = DynamicImage::from(picture)
        .resize_to_fill(width, height, FilterType::Lanczos3)
        .into_rgba8();

    for pixel in resized.pixels_mut() {
        let alpha = u16::from(pixel[3]);

        if see_through && alpha > 0 {
            for color in &mut pixel.0[..3] {
                *color = u8::try_from(u16::from(*color) * 255 / alpha).unwrap_or(u8::MAX);
            }
        }

        pixel.0.swap(0, 2);
    }

    resized
}

#[cfg(test)]
mod tests {
    use image::{DynamicImage, Rgba, RgbaImage};

    use super::resize;

    #[test]
    fn fills_the_size_and_cuts_off_what_does_not_fit() {
        // Red on the left and on the right, green in the middle.
        let picture = RgbaImage::from_fn(300, 100, |x, _| {
            if (100..200).contains(&x) {
                Rgba([0, 255, 0, 255])
            } else {
                Rgba([255, 0, 0, 255])
            }
        });

        let resized = resize(&DynamicImage::from(picture), 10, 10);

        assert_eq!(resized.dimensions(), (10, 10));
        assert_eq!(resized.get_pixel(5, 5), &Rgba([0, 255, 0, 255]));
    }

    #[test]
    fn what_cannot_be_seen_does_not_darken_the_edge() {
        // Half of it is red, and the other half nothing, which is black in the file.
        let picture = RgbaImage::from_fn(80, 80, |x, _| {
            if x < 40 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 0, 0])
            }
        });

        let resized = resize(&DynamicImage::from(picture), 9, 9);
        let edge = resized
            .pixels()
            .find(|pixel| (1..255).contains(&pixel[3]))
            .unwrap();

        // Blue and red change places on the way to the screen.
        assert!(edge[2] > 240, "{edge:?}");
        assert_eq!(resized.get_pixel(0, 0), &Rgba([0, 0, 255, 255]));
    }
}
