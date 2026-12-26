//! Кадры готовятся вне UI. Замена обработчика закрывает очередь предыдущего фона.
use super::{AppWindow, Theme};
use image::{codecs::gif::GifDecoder, AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use slint::{ComponentHandle, Rgba8Pixel, SharedPixelBuffer};
use std::io::{BufRead, Seek};
use std::sync::mpsc::{sync_channel, SyncSender, TryRecvError};

type Pixels = SharedPixelBuffer<Rgba8Pixel>;
type Frame = (Pixels, i32);
const GIF_CACHE_BYTES: usize = 48 << 20;

fn background_bounds(blur: i32, gif: bool) -> (u32, u32) {
    if !gif || blur <= 0 {
        return (1600, 1000);
    }
    // После уменьшения оставляем радиус размытия около 1,2 пикселя.
    // При blur=6 даже 170 кадров помещаются в кэш и размываются один раз.
    let width = (1920 / blur).clamp(160, 800) as u32;
    (width, width * 5 / 8)
}

fn pixels(mut img: DynamicImage, blur: i32, gif: bool) -> Pixels {
    let (w, h) = background_bounds(blur, gif);
    if img.width() > w || img.height() > h {
        img = img.thumbnail(w, h);
    }
    if blur > 0 {
        let scale = (img.width() as f32 / 1600.).max(img.height() as f32 / 1000.);
        img = img.fast_blur((blur as f32 * scale).max(0.5));
    }
    let img = img.into_rgba8();
    Pixels::clone_from_slice(img.as_raw(), img.width(), img.height())
}

fn decode<R: BufRead + Seek>(
    mut reader: ImageReader<R>,
    blur: i32,
    tx: &SyncSender<Option<Frame>>,
) -> image::ImageResult<()> {
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 << 20);
    if reader.format() != Some(ImageFormat::Gif) {
        reader.limits(limits);
        let img = reader.decode()?;
        let _ = tx.send(Some((pixels(img, blur, false), 0)));
        return Ok(());
    }

    // Короткие ролики крутим из памяти. Для длинных заново читаем поток,
    // сохраняя в очереди только пару готовых кадров независимо от длины GIF.
    let mut input = reader.into_inner();
    let mut cache = Vec::new();
    let mut cacheable = true;
    loop {
        let mut decoder = GifDecoder::new(&mut input)?;
        decoder.set_limits(limits.clone())?;
        let mut count = 0;
        for frame in decoder.into_frames() {
            let frame = frame?;
            let (ms, den) = frame.delay().numer_denom_ms();
            let delay = (ms / den).max(20) as i32;
            let img = pixels(DynamicImage::ImageRgba8(frame.into_buffer()), blur, true);
            count += 1;
            if cacheable {
                if count <= 512 && count * img.as_bytes().len() <= GIF_CACHE_BYTES {
                    cache.push((img.clone(), delay));
                } else {
                    cache.clear();
                    cacheable = false;
                }
            }
            if tx.send(Some((img, delay))).is_err() {
                return Ok(());
            }
        }
        if count <= 1 {
            return Ok(());
        }
        if cacheable {
            for frame in cache.iter().cycle() {
                if tx.send(Some(frame.clone())).is_err() {
                    return Ok(());
                }
            }
        }
        input.rewind()?;
    }
}

pub(super) fn load(ui: &AppWindow, file: String, blur: i32) {
    let t = ui.global::<Theme>();
    t.set_frame_ms(0);
    t.set_photo_error(false);
    t.set_photo_loading(!file.is_empty());
    t.on_next_frame(|| {});
    if file.is_empty() {
        t.set_photo(Default::default());
        return;
    }
    let (tx, rx) = sync_channel(2);
    std::thread::spawn(move || {
        let result = ImageReader::open(file)
            .and_then(|r| r.with_guessed_format())
            .map_err(image::ImageError::IoError)
            .and_then(|r| decode(r, blur, &tx));
        if result.is_err() {
            let _ = tx.send(None);
        }
    });
    let weak = ui.as_weak();
    t.on_next_frame(move || {
        let Some(ui) = weak.upgrade() else { return };
        let t = ui.global::<Theme>();
        match rx.try_recv() {
            Ok(Some((img, delay))) => {
                t.set_photo(slint::Image::from_rgba8(img));
                t.set_photo_loading(false);
                t.set_frame_ms(delay);
            }
            Err(TryRecvError::Empty) => t.set_frame_ms(10),
            Err(TryRecvError::Disconnected) if !t.get_photo_loading() => t.set_frame_ms(0),
            _ => {
                t.set_photo(Default::default());
                t.set_photo_loading(false);
                t.set_photo_error(true);
                t.set_frame_ms(0);
            }
        }
    });
    t.set_frame_ms(10);
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{codecs::gif::GifEncoder, Delay, Rgba, RgbaImage};
    use std::{io::Cursor, time::Duration};

    #[test]
    fn blurred_gif_fits_in_cache_without_resizing_stills_or_sharp_gifs() {
        assert_eq!(background_bounds(6, false), (1600, 1000));
        assert_eq!(background_bounds(0, true), (1600, 1000));
        let frame = pixels(DynamicImage::new_rgba8(540, 359), 6, true);
        assert!(170 * frame.as_bytes().len() <= GIF_CACHE_BYTES);
        assert!((frame.width() as f32 / frame.height() as f32 - 540. / 359.).abs() < 0.01);
    }

    #[test]
    fn static_images_have_no_timer_and_bad_gifs_are_rejected() {
        let mut data = Cursor::new(Vec::new());
        DynamicImage::new_rgba8(16, 12).write_to(&mut data, ImageFormat::Png).unwrap();
        data.rewind().unwrap();
        let (tx, rx) = sync_channel(2);
        decode(ImageReader::new(data).with_guessed_format().unwrap(), 6, &tx).unwrap();
        let (image, delay) = rx.try_recv().unwrap().unwrap();
        assert_eq!((image.width(), image.height(), delay), (16, 12, 0));
        let broken = ImageReader::new(Cursor::new(b"GIF89a")).with_guessed_format().unwrap();
        assert!(decode(broken, 0, &tx).is_err());
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn gif_loops_with_frame_delays_and_stops_when_replaced() {
        let mut data = Vec::new();
        {
            let mut gif = GifEncoder::new(&mut data);
            for (red, ms) in [(255, 40), (0, 130)] {
                let img = RgbaImage::from_pixel(3, 2, Rgba([red, 0, 0, 255]));
                gif.encode_frame(image::Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(ms, 1)))
                    .unwrap();
            }
        }
        let (tx, rx) = sync_channel(2);
        let worker = std::thread::spawn(move || {
            let reader = ImageReader::new(Cursor::new(data)).with_guessed_format().unwrap();
            decode(reader, 0, &tx).unwrap();
        });
        for (red, ms) in [(255, 40), (0, 130), (255, 40)] {
            let (img, delay) = rx.recv_timeout(Duration::from_secs(2)).unwrap().unwrap();
            assert_eq!((img.as_bytes()[0], delay), (red, ms));
        }
        drop(rx);
        worker.join().unwrap();
    }
}
