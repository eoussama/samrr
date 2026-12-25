//! The pictures that are ready to be drawn.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    App, AppContext as _, Context, Entity, Global, ImageCacheError, Pixels, RenderImage, Task,
    Window,
};
use image::imageops::FilterType;
use image::{DynamicImage, Frame};

/// How many pictures are kept ready to be drawn: more than the largest screen shows at once.
const MOST: usize = 400;

/// How long the sizes have to stay as they are before a picture that is shown in another one is
/// made ready in its own.
const REST: Duration = Duration::from_millis(120);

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

    /// What was asked for while it is shown in another size, and since when no other size was.
    asked: HashSet<SizedPicture>,
    resting: Option<Task<()>>,

    /// What was asked for when the sizes came to rest, which is worth making ready.
    settled: HashSet<SizedPicture>,
}

/// A picture that is ready, or why there is none.
type Made = Result<Arc<RenderImage>, ImageCacheError>;

/// A picture, and when it was last drawn.
struct Decoded {
    /// The picture, or why it cannot be read, or `None` while it is not ready.
    image: Option<Made>,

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
            asked: HashSet::new(),
            resting: None,
            settled: HashSet::new(),
        });

        cx.set_global(GlobalDecodedPictures(pictures));
    }

    /// The pictures every view shares.
    pub(crate) fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalDecodedPictures>().0.clone()
    }

    /// A picture that fills a frame of a size, or `None` while it is not ready. Whatever asks is
    /// drawn again once it is.
    ///
    /// One that is ready in another size stands in for it until then. While the window is pulled
    /// larger or smaller every picture has a new size each time it is drawn, and none of those is
    /// made ready before the window comes to rest.
    pub(crate) fn at(
        &mut self,
        source: &PictureSource,
        (width, height): (Pixels, Pixels),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Made> {
        let key = SizedPicture {
            source: source.clone(),
            width: on_screen(width, window.scale_factor()),
            height: on_screen(height, window.scale_factor()),
        };
        self.clock += 1;

        if !self.pictures.contains_key(&key) {
            if let Some(stand_in) = self.in_another_size(source)
                && !self.settled.contains(&key)
            {
                self.wait_for_rest(key, cx);

                return Some(stand_in);
            }

            if self.pictures.len() >= MOST {
                self.make_room(window, cx);
            }

            let picture = Self::prepare(key.clone(), cx);
            self.pictures.insert(key.clone(), picture);
        }

        let picture = self.pictures.get_mut(&key)?;
        picture.drawn = self.clock;

        picture
            .image
            .clone()
            .or_else(|| self.in_another_size(source))
    }

    /// The picture that was drawn last of those from a source that are ready.
    fn in_another_size(&mut self, source: &PictureSource) -> Option<Made> {
        let picture = self
            .pictures
            .iter_mut()
            .filter(|(key, picture)| key.source == *source && matches!(picture.image, Some(Ok(_))))
            .map(|(_, picture)| picture)
            .max_by_key(|picture| picture.drawn)?;
        picture.drawn = self.clock;

        picture.image.clone()
    }

    /// Have what is shown in another size asked for again, once no new size was for a while.
    fn wait_for_rest(&mut self, key: SizedPicture, cx: &mut Context<Self>) {
        if !self.asked.insert(key) {
            return;
        }

        // The wait that was going on ends with this one taking its place.
        self.resting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;

            // Once the program ends, there is nobody to show it to.
            let _ = this.update(cx, |this, cx| {
                this.settled = std::mem::take(&mut this.asked);
                cx.notify();
            });
        }));
    }

    /// Make a picture ready, away from the window.
    fn prepare(key: SizedPicture, cx: &mut Context<Self>) -> Decoded {
        let task = cx.spawn(async move |this, cx| {
            let wanted = key.clone();
            let image = cx
                .background_spawn(async move { decode(&wanted).map(Arc::new) })
                .await;

            // Once the program ends, there is nobody to show it to.
            let _ = this.update(cx, |this, cx| {
                this.pictures
                    .entry(key)
                    .and_modify(|picture| picture.image = Some(image));
                cx.notify();
            });
        });

        Decoded {
            image: None,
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
fn on_screen(length: Pixels, scale: f32) -> u32 {
    (f32::from(length) * scale).round().max(1.) as u32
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
    use gpui_kit::{Empty, TestAppContext, px};
    use image::{Rgba, RgbaImage};
    use tempfile::tempdir;

    use super::*;

    /// Ask for a picture of a size, and give it as far as it is.
    fn ask(
        source: &PictureSource,
        size: f32,
        cx: &mut gpui_kit::VisualTestContext,
    ) -> Option<Made> {
        cx.update(|window, cx| {
            DecodedPictures::global(cx).update(cx, |pictures, cx| {
                pictures.at(source, (px(size), px(size)), window, cx)
            })
        })
    }

    #[gpui_kit::test]
    fn a_picture_is_made_once_for_each_size(cx: &mut TestAppContext) {
        cx.update(DecodedPictures::init);
        let (_, cx) = cx.add_window_view(|_, _| Empty);

        assert!(ask(&PictureSource::Logo, 20., cx).is_none());
        cx.run_until_parked();

        let small = ask(&PictureSource::Logo, 20., cx).unwrap().unwrap();
        let scale = cx.update(|window, _| window.scale_factor());
        assert_eq!(
            small.size(0).width.0,
            on_screen(px(20.), scale).cast_signed()
        );
        assert_eq!(ask(&PictureSource::Logo, 20., cx).unwrap().unwrap(), small);
    }

    #[gpui_kit::test]
    fn a_picture_is_made_in_a_new_size_once_the_window_comes_to_rest(cx: &mut TestAppContext) {
        /// Ask for the logo, and tell how large what stands for it is.
        fn drawn(size: f32, cx: &mut gpui_kit::VisualTestContext) -> i32 {
            let made = ask(&PictureSource::Logo, size, cx).unwrap().unwrap();
            cx.run_until_parked();

            made.size(0).width.0
        }

        fn wait(time: Duration, cx: &mut gpui_kit::VisualTestContext) {
            cx.executor().advance_clock(time);
            cx.run_until_parked();
        }

        cx.update(DecodedPictures::init);
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        let scale = cx.update(|window, _| window.scale_factor());
        let whole = |size| on_screen(px(size), scale).cast_signed();
        ask(&PictureSource::Logo, 20., cx);
        cx.run_until_parked();

        // Neither of the sizes lasts, so what there is stands in for them.
        assert_eq!(drawn(30., cx), whole(20.));
        wait(REST / 2, cx);
        assert_eq!(drawn(31., cx), whole(20.));
        wait(REST / 2, cx);
        assert_eq!(drawn(31., cx), whole(20.));

        // Being drawn again in the same size does not put it off, and what was there stands in
        // until it is ready.
        wait(REST / 2, cx);
        assert_eq!(drawn(31., cx), whole(20.));
        assert_eq!(drawn(31., cx), whole(31.));

        // The size that was passed on the way was never made.
        let made = cx.update(|_, cx| DecodedPictures::global(cx).read(cx).pictures.len());
        assert_eq!(made, 2);
    }

    #[gpui_kit::test]
    fn says_when_a_file_is_no_picture(cx: &mut TestAppContext) {
        cx.update(DecodedPictures::init);
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        let folder = tempdir().unwrap();
        let file = |name: &str| PictureSource::File(folder.path().join(name).into());
        fs::write(folder.path().join("text.jpg"), "not a picture").unwrap();

        ask(&file("text.jpg"), 10., cx);
        ask(&file("gone.jpg"), 10., cx);
        cx.run_until_parked();

        assert!(matches!(
            ask(&file("text.jpg"), 10., cx),
            Some(Err(ImageCacheError::Image(_)))
        ));
        assert!(matches!(
            ask(&file("gone.jpg"), 10., cx),
            Some(Err(ImageCacheError::Io(_)))
        ));
    }

    #[gpui_kit::test]
    fn the_picture_that_was_drawn_longest_ago_makes_room(cx: &mut TestAppContext) {
        cx.update(DecodedPictures::init);
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        let nowhere = |number: usize| PictureSource::File(Path::new(&format!("{number}")).into());

        ask(&PictureSource::Logo, 10., cx);
        ask(&nowhere(0), 10., cx);
        cx.run_until_parked();

        // The second is drawn again, so the first makes room for the last.
        ask(&nowhere(0), 10., cx);
        for number in 1..MOST {
            ask(&nowhere(number), 10., cx);
        }

        cx.update(|_, cx| {
            let pictures = &DecodedPictures::global(cx).read(cx).pictures;
            let has = |source: &PictureSource| pictures.keys().any(|key| key.source == *source);

            assert_eq!(pictures.len(), MOST);
            assert!(!has(&PictureSource::Logo));
            assert!(has(&nowhere(0)));
            assert!(has(&nowhere(MOST - 1)));
        });

        // One that could not be read makes room as well.
        ask(&nowhere(MOST), 10., cx);
        cx.update(|_, cx| {
            let pictures = &DecodedPictures::global(cx).read(cx).pictures;

            assert_eq!(pictures.len(), MOST);
            assert!(pictures.keys().all(|key| key.source != nowhere(0)));
        });
    }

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
