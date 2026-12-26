//! The pictures that are ready to be drawn.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    App, AppContext as _, Context, Entity, Global, ImageCacheError, Pixels, RenderImage, Size,
    Task, Window, px,
};
use image::imageops::FilterType;
use image::{DynamicImage, Frame};

/// How many pictures are kept ready to be drawn at least.
const MOST: usize = 400;

/// How long the window has to be left as it is before pictures are made ready in the size they
/// have in it.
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

/// How wide and high a picture is, counted in the pixels of the screen.
type Pixelated = (u32, u32);

/// The pictures that are ready to be drawn, up to a number of them.
///
/// The screen makes a picture smaller by leaving out most of it, which looks torn once it is
/// much smaller than its file. So each one is made smaller here, with care, and kept in the size
/// it is drawn in. A library has thousands: the one that was not drawn for the longest time makes
/// room for the next.
pub(crate) struct DecodedPictures {
    /// Each source, with its picture in every size that is kept.
    pictures: HashMap<PictureSource, Vec<Decoded>>,

    /// Counts how often a picture was drawn, which tells which one was drawn before another.
    clock: u64,

    /// Runs while the window is pulled larger or smaller, and until it was left alone for a while.
    resizing: Option<Task<()>>,
}

/// A picture that is ready, or why there is none.
type Made = Result<Arc<RenderImage>, ImageCacheError>;

/// A picture, and when it was last drawn.
struct Decoded {
    size: Pixelated,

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
            resizing: None,
        });

        cx.set_global(GlobalDecodedPictures(pictures));
    }

    /// The pictures every view shares.
    pub(crate) fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalDecodedPictures>().0.clone()
    }

    /// Make nothing in a new size until the window was left as it is for a while, as every size a
    /// picture has until then is gone again the next time it is drawn.
    pub(crate) fn wait_for_rest(&mut self, cx: &mut Context<Self>) {
        // The wait that was going on ends with this one taking its place.
        self.resizing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;

            // Once the program ends, there is nobody to show anything to.
            let _ = this.update(cx, |this, cx| {
                this.resizing = None;
                cx.notify();
            });
        }));
    }

    /// A picture that fills a frame of a size, or `None` while it is not ready. Whatever asks is
    /// drawn again once it is. One that is ready in another size stands in for it until then.
    pub(crate) fn at(
        &mut self,
        source: &PictureSource,
        (width, height): (Pixels, Pixels),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Made> {
        let scale = window.scale_factor();
        let size = (on_screen(width, scale), on_screen(height, scale));
        self.clock += 1;

        let own = self.kept(source, |picture| picture.size == size);
        let is_kept = own.is_some();

        if let Some(made) = own.and_then(|picture| picture.image.clone()) {
            return Some(made);
        }

        let stand_in = self
            .kept(source, |picture| matches!(picture.image, Some(Ok(_))))
            .and_then(|picture| picture.image.clone());

        if !is_kept && (stand_in.is_none() || self.resizing.is_none()) {
            if self.pictures.values().map(Vec::len).sum::<usize>() >= most(window.viewport_size()) {
                self.make_room(window, cx);
            }

            let picture = self.prepare(source.clone(), size, cx);
            self.pictures
                .entry(source.clone())
                .or_default()
                .push(picture);
        }

        stand_in
    }

    /// The picture that was drawn last of those from a source that are `wanted`. It counts as drawn
    /// again.
    fn kept(
        &mut self,
        source: &PictureSource,
        wanted: impl Fn(&Decoded) -> bool,
    ) -> Option<&Decoded> {
        let picture = self
            .pictures
            .get_mut(source)?
            .iter_mut()
            .filter(|picture| wanted(picture))
            .max_by_key(|picture| picture.drawn)?;
        picture.drawn = self.clock;

        Some(picture)
    }

    /// Make a picture ready, away from the window.
    fn prepare(&self, source: PictureSource, size: Pixelated, cx: &mut Context<Self>) -> Decoded {
        let task = cx.spawn(async move |this, cx| {
            let from = source.clone();
            let image = cx
                .background_spawn(async move { decode(&from, size).map(Arc::new) })
                .await;

            // Once the program ends, there is nobody to show it to.
            let _ = this.update(cx, |this, cx| {
                for picture in this.pictures.get_mut(&source).into_iter().flatten() {
                    if picture.size == size {
                        picture.image = Some(image.clone());
                    }
                }
                cx.notify();
            });
        });

        Decoded {
            size,
            image: None,
            drawn: self.clock,
            _task: task,
        }
    }

    /// Let go of the picture that was not drawn for the longest time, and of the one that stood in
    /// for it then.
    fn make_room(&mut self, window: &mut Window, cx: &mut App) {
        let oldest = self.pictures.values().flatten().map(|it| it.drawn).min();
        let mut gone: Vec<Decoded> = Vec::new();

        self.pictures.retain(|_, sizes| {
            gone.extend(sizes.extract_if(.., |it| Some(it.drawn) == oldest));

            !sizes.is_empty()
        });

        for image in gone.into_iter().filter_map(|it| it.image?.ok()) {
            cx.drop_image(image, Some(window));
        }
    }
}

/// How many pictures are kept for a window of a size: twice as many as fit in it, as one that is
/// in sight never makes room for another that is too.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn most(window: Size<Pixels>) -> usize {
    // The page of the library has the most, and none of its games takes less room than this.
    let fit = (window.width / px(190.)).ceil() * (window.height / px(120.)).ceil();

    MOST.max(2 * fit as usize)
}

/// How many pixels of the screen a length takes, and at least one.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn on_screen(length: Pixels, scale: f32) -> u32 {
    (f32::from(length) * scale).round().max(1.) as u32
}

/// Read a picture and bring it to its size.
fn decode(
    source: &PictureSource,
    (width, height): Pixelated,
) -> Result<RenderImage, ImageCacheError> {
    let picture = match source {
        PictureSource::File(path) => image::load_from_memory(
            &fs::read(path).map_err(|error| ImageCacheError::Io(Arc::new(error)))?,
        ),
        PictureSource::Logo => image::load_from_memory(LOGO),
    }
    .map_err(|error| ImageCacheError::Image(Arc::new(error)))?;

    Ok(RenderImage::new(vec![Frame::new(resize(
        &picture, width, height,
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
    use gpui_kit::{Empty, TestAppContext};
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

    /// How many pictures are kept, whatever their size.
    fn count(cx: &mut gpui_kit::VisualTestContext) -> usize {
        cx.update(|_, cx| {
            let pictures = &DecodedPictures::global(cx).read(cx).pictures;

            pictures.values().map(Vec::len).sum()
        })
    }

    /// Ask for the logo, and tell how large what stands for it is.
    fn drawn(size: f32, cx: &mut gpui_kit::VisualTestContext) -> i32 {
        let made = ask(&PictureSource::Logo, size, cx).unwrap().unwrap();
        cx.run_until_parked();

        made.size(0).width.0
    }

    #[gpui_kit::test]
    fn a_picture_stands_in_for_itself_in_another_size(cx: &mut TestAppContext) {
        cx.update(DecodedPictures::init);
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        let scale = cx.update(|window, _| window.scale_factor());
        let whole = |size| on_screen(px(size), scale).cast_signed();
        ask(&PictureSource::Logo, 20., cx);
        cx.run_until_parked();

        // The one that was drawn last does, until its own is ready.
        assert_eq!(drawn(30., cx), whole(20.));
        assert_eq!(drawn(20., cx), whole(20.));
        assert_eq!(drawn(40., cx), whole(20.));
        assert_eq!(drawn(40., cx), whole(40.));
        assert_eq!(drawn(50., cx), whole(40.));
    }

    #[gpui_kit::test]
    fn nothing_is_made_in_the_sizes_a_window_only_passes(cx: &mut TestAppContext) {
        /// Pull the window, and let some time pass.
        fn pull(cx: &mut gpui_kit::VisualTestContext) {
            cx.update(|_, cx| {
                DecodedPictures::global(cx).update(cx, DecodedPictures::wait_for_rest);
            });
            wait(REST / 2, cx);
        }

        fn wait(time: Duration, cx: &mut gpui_kit::VisualTestContext) {
            cx.executor().advance_clock(time);
            cx.run_until_parked();
        }

        cx.update(DecodedPictures::init);
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        ask(&PictureSource::Logo, 20., cx);
        cx.run_until_parked();

        for size in [30., 31., 32.] {
            pull(cx);
            drawn(size, cx);
        }
        assert_eq!(count(cx), 1);

        // One that nothing can stand in for is made all the same.
        let gone = PictureSource::File(Path::new("there is no such file").into());
        ask(&gone, 32., cx);
        assert_eq!(count(cx), 2);

        wait(REST / 2, cx);
        drawn(32., cx);
        assert_eq!(count(cx), 3);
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

        assert_eq!(count(cx), MOST);
        cx.update(|_, cx| {
            let pictures = &DecodedPictures::global(cx).read(cx).pictures;

            assert!(!pictures.contains_key(&PictureSource::Logo));
            assert!(pictures.contains_key(&nowhere(0)));
            assert!(pictures.contains_key(&nowhere(MOST - 1)));
        });

        // One that could not be read makes room as well.
        ask(&nowhere(MOST), 10., cx);
        assert_eq!(count(cx), MOST);
        cx.update(|_, cx| {
            let pictures = &DecodedPictures::global(cx).read(cx).pictures;

            assert!(!pictures.contains_key(&nowhere(0)));
        });
    }

    #[test]
    fn keeps_more_than_the_largest_window_shows() {
        let most = |width, height| most(Size::new(px(width), px(height)));

        assert_eq!(most(1180., 760.), MOST);
        assert_eq!(most(1920., 1080.), MOST);

        // As many as are on the page there, with a row that is half out of sight on both ends.
        assert!(most(5120., 2880.) > 24 * 23);
        assert_eq!(most(5120., 2880.), 2 * 27 * 24);
        assert!(most(7680., 4320.) > 36 * 33);
    }

    #[test]
    fn a_length_takes_as_many_pixels_as_the_screen_has_for_it() {
        assert_eq!(on_screen(px(20.), 1.5), 30);
        assert_eq!(on_screen(px(0.2), 1.), 1);
    }

    #[test]
    fn what_is_half_seen_through_keeps_its_color() {
        let picture = RgbaImage::from_pixel(40, 40, Rgba([200, 100, 50, 128]));

        let resized = resize(&picture.into(), 10, 10);

        for (is, was) in resized
            .get_pixel(5, 5)
            .0
            .into_iter()
            .zip([50, 100, 200, 128])
        {
            assert!(u8::abs_diff(is, was) <= 2, "{is} was {was}");
        }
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
