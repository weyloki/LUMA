//! Небольшая текстура фона растягивается рендерером. Два буфера для соседних кадров.
use super::{App, Theme};
use slint::{Image, Model, Rgb8Pixel, SharedPixelBuffer};
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

type Surface = SharedPixelBuffer<slint::Rgba8Pixel>;

// Освещение дорожек зависит от радиуса и направления. Маска неподвижна,
// а её цвет меняется вместе с обложкой без пересчёта текстуры.
fn groove_mask() -> Surface {
    const SIDE: u32 = 1024;
    let mut mask = Surface::new(SIDE, SIDE);
    let half = SIDE as f32 / 2.;
    for (i, pixel) in mask.make_mut_bytes().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (i as u32 % SIDE) as f32 + 0.5 - half;
        let y = (i as u32 / SIDE) as f32 + 0.5 - half;
        let radius = (x * x + y * y).sqrt();
        let r = radius / half;
        if !(0.32..1.).contains(&r) {
            continue;
        }
        let across = (x * 0.57 - y * 0.822) / radius;
        let along = (x * 0.822 + y * 0.57) / radius;
        let beam = across.powi(12) * (0.8 - across * 0.19)
            + (along * 0.97 + across * 0.24).powi(28) * 0.42;
        let phase = std::f32::consts::TAU * r * 104.;
        let groove = if (0.394..0.966).contains(&r) {
            let band = (r * 9. + 0.13).fract();
            if band < 0.075 { 0.33 } else { 0.76 + 0.24 * phase.sin() + 0.08 * (phase * 0.5).sin() }
        } else if (0.37..0.381).contains(&r) || (0.97..0.984).contains(&r) {
            1.1
        } else {
            0.32
        };
        let reflection = (17. + 104. * beam + 12. * across.powi(2)) * groove;
        let edge = (half - radius).min(1.);
        *pixel = [255, 255, 255, (reflection * edge) as u8];
    }
    mask
}

const W: usize = 208;
const H: usize = 117;
type Frame = SharedPixelBuffer<Rgb8Pixel>;
#[derive(Default)]
pub(super) struct Motion {
    last: Option<Instant>,
    phase: f32,
    disc: f32,
    pulse: f32,
    pending_surface: Option<Receiver<Surface>>,
    rpm: f32,
    energy: [f32; 3],
    key: Option<Palette>,
    buffers: [Option<Frame>; 2],
}
#[derive(PartialEq, Clone, Copy)]
struct Palette {
    settings: [i32; 5],
    base: [f32; 3],
    accent: [f32; 3],
    animated: bool,
}
fn rgb(c: slint::Color) -> [f32; 3] {
    [c.red() as f32, c.green() as f32, c.blue() as f32]
}

impl Motion {
    fn prepare_surface(&mut self, app: &App) {
        if app.get_disc_surface().size().width > 0 {
            return;
        }
        if let Some(rx) = &self.pending_surface {
            if let Ok(mask) = rx.try_recv() {
                app.set_disc_surface(Image::from_rgba8(mask));
                self.pending_surface = None;
            }
        } else {
            let (tx, rx) = mpsc::channel();
            self.pending_surface = Some(rx);
            std::thread::spawn(move || { let _ = tx.send(groove_mask()); });
        }
    }

    fn spin(&mut self, dt: f32, playing: bool) {
        let target = if playing { 1. } else { 0. };
        let speed = self.rpm;
        self.rpm += (target - speed).clamp(-dt * 1.6, dt * 1.6);
        self.disc = (self.disc + 100. * (speed + self.rpm) * dt) % 360.;
    }
    pub fn tick(&mut self, app: &App, theme: &Theme, awake: bool, levels: &[f32; 20]) {
        let vinyl = app.get_fullscreen() && app.get_vinyl();
        let live = theme.get_live_on();
        let motion = app.get_motion();
        if !live && self.key.take().is_some() {
            theme.set_live_frame(Image::default());
            self.buffers = Default::default();
        }
        if !awake || app.get_mini() || app.get_logged_out() || !(live || vinyl) {
            self.last = None;
            return;
        }
        let now = Instant::now();
        let dt = self.last.replace(now).map_or(0., |last| now.duration_since(last).as_secs_f32());
        if vinyl {
            self.prepare_surface(app);
            let playing = app.get_playing();
            if motion && (playing || self.rpm > 0.) {
                self.spin(dt, playing);
                app.set_disc_angle(self.disc);
            }
            let bass = if motion && playing { levels[..5].iter().sum::<f32>() / 5. } else { 0. };
            let response = if bass > self.pulse { 8. } else { 3. };
            self.pulse += (bass.clamp(0., 1.) - self.pulse) * (dt * response).min(1.);
            if !motion || self.pulse < 0.005 {
                self.pulse = 0.;
            }
            if (self.pulse - app.get_disc_pulse()).abs() >= 0.005 || (self.pulse == 0. && app.get_disc_pulse() != 0.) {
                app.set_disc_pulse(self.pulse);
            }
        }
        if !live {
            return;
        }
        let settings = theme.get_live();
        let settings = std::array::from_fn(|i| settings.row_data(i).unwrap_or_default());
        let cover = theme.get_track();
        let accent = if settings[1] == 1 && cover.alpha() > 0 {
            cover
        } else {
            theme.get_accent()
        };
        let animated = motion && app.get_playing() && theme.get_live_animated();
        let key = Palette {
            settings,
            base: rgb(theme.get_canvas()),
            accent: rgb(accent),
            animated,
        };
        if !animated && self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        let avg = |s: &[f32]| s.iter().sum::<f32>() / s.len() as f32;
        for (e, v) in self
            .energy
            .iter_mut()
            .zip([avg(&levels[..6]), avg(&levels[6..14]), avg(&levels[14..])])
        {
            *e += (v - *e) * 0.16;
        }
        if animated {
            self.phase += dt * (0.1 + settings[3] as f32 * 0.008) * (1. + self.energy[1] * 0.55);
        }
        self.buffers.swap(0, 1);
        let buf = self.buffers[0].get_or_insert_with(|| Frame::new(W as u32, H as u32));
        render(buf.make_mut_slice(), key, self.phase, self.energy);
        theme.set_live_frame(Image::from_rgb8(buf.clone()));
    }
}

fn render(dst: &mut [Rgb8Pixel], key: Palette, p: f32, [bass, _, high]: [f32; 3]) {
    let [kind, _, intensity, _, shade] = key.settings;
    let amount = intensity as f32 * 0.01;
    let light = 1. - shade as f32 * 0.01;
    let x0 = 0.5 + 0.32 * p.cos();
    let y0 = 0.5 + 0.32 * (p * 1.4).sin();
    for x in 0..W {
        let u = x as f32 / W as f32;
        let a = 0.5 + (u * 5.2 + p).sin() * (0.13 + 0.17 * bass) + (u * 13. - p * 1.3).sin() * 0.055;
        let b = 0.44 + (u * 6.7 - p * 0.7).cos() * 0.2;
        for y in 0..H {
            let v = y as f32 / H as f32;
            let glow = (1. - (u - x0).powi(2) - (v - y0).powi(2)).max(0.);
            let weight = match kind {
                1 => 0.25 * glow + 0.55 / (1. + 120. * (v - a).powi(2)) + (0.22 + high * 0.2) / (1. + 600. * (v - b).powi(2)),
                2 => glow * (0.28 + bass * 0.16),
                _ => glow * glow * (0.65 + bass * 0.16) + high * 0.08 * (1. - (v - a).abs()),
            };
            let f = (weight * amount).clamp(0., 1.);
            let c = |i: usize| ((key.base[i] + (key.accent[i] - key.base[i]) * f) * light) as u8;
            dst[y * W + x] = Rgb8Pixel::new(c(0), c(1), c(2));
        }
    }
    if kind == 2 {
        for i in 0..54 {
            let k = i as f32;
            let x = (0.5 + (k * 71. + p * 0.36).sin() * 0.51) * W as f32;
            let y = (k * 0.618 - p * (0.03 + 0.01 * (k % 5.))).rem_euclid(1.) * H as f32;
            let radius = 1.2 + k % 3. + bass * 2.;
            for yy in (y as usize).saturating_sub(6)..H.min(y as usize + 7) {
                for xx in (x as usize).saturating_sub(6)..W.min(x as usize + 7) {
                    let d = (xx as f32 - x).powi(2) + (yy as f32 - y).powi(2);
                    let f = (1. - d / (radius * radius)).max(0.).powi(2) * amount * (0.65 + 0.3 * high);
                    let pixel = &mut dst[yy * W + xx];
                    let c = |a: u8, i: usize| (a as f32 * (1. - f) + key.accent[i] * f * light) as u8;
                    *pixel = Rgb8Pixel::new(c(pixel.r, 0), c(pixel.g, 1), c(pixel.b, 2));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grooves_leave_label_and_corners_clear() {
        let mask = groove_mask();
        let alpha = |x: usize, y: usize| mask.as_bytes()[(1024 * y + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(512, 512), 0);
        assert!(alpha(512, 160) > 0);
        assert_ne!(alpha(512, 160), alpha(512, 162));
    }

    #[test]
    fn disc_timing_and_brake() {
        for fps in [10, 20, 60] {
            let mut m = Motion {
                rpm: 1.,
                ..Default::default()
            };
            for _ in 0..fps {
                m.spin(1. / fps as f32, true);
            }
            assert!((m.disc - 200.).abs() < 0.01);
            for _ in 0..fps {
                m.spin(1. / fps as f32, false);
            }
            assert_eq!(m.rpm, 0.);
        }
    }
}
