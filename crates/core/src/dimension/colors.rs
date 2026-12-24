//! Sky, fog, cloud and star brightness per dimension.

use super::Dimension;
use crate::math_helper::{cos, sin};
use std::f32::consts::PI;

/// Colours are red, green, blue in 0.0..=1.0.
pub type Rgb = [f32; 3];

/// What the sky depends on at one moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct SkyState {
    pub time: i64,
    /// Part of the tick that has passed, 0.0..1.0.
    pub partial: f32,
    /// Rain strength, already interpolated.
    pub rain: f32,
    /// Thunder strength times rain strength.
    pub thunder: f32,
    /// Ticks left of a lightning flash.
    pub flash: i32,
}

/// Daylight curve: 1 for most of the day, 0 for most of the night.
fn daylight(angle: f32, bias: f32) -> f32 {
    (cos(angle * PI * 2.0) * 2.0 + bias).clamp(0.0, 1.0)
}

/// Pulls a colour towards a dimmed grey.
fn grey_out(c: Rgb, grey: f32, keep: f32) -> Rgb {
    let mean = (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11) * grey;
    c.map(|v| v * keep + mean * (1.0 - keep))
}

fn unpack(rgb: u32) -> Rgb {
    [rgb >> 16, rgb >> 8, rgb].map(|v| (v & 255) as f32 / 255.0)
}

/// Java's HSB to RGB conversion for a brightness of 1.
fn from_hue(hue: f32, saturation: f32) -> u32 {
    let h = (hue - hue.floor()) * 6.0;
    let f = h - h.floor();
    let p = 1.0 - saturation;
    let q = 1.0 - saturation * f;
    let t = 1.0 - saturation * (1.0 - f);
    let c = match h as i32 {
        0 => [1.0, t, p],
        1 => [q, 1.0, p],
        2 => [p, 1.0, t],
        3 => [p, q, 1.0],
        4 => [t, p, 1.0],
        _ => [1.0, p, q],
    };
    c.iter().fold(0, |acc, v| acc << 8 | (v * 255.0 + 0.5) as u32)
}

impl Dimension {
    pub fn angle(self, s: &SkyState) -> f32 {
        self.celestial_angle(s.time, s.partial)
    }

    /// Colour and strength of the sunrise or sunset glow, when there is one.
    pub fn sunrise(self, angle: f32) -> Option<[f32; 4]> {
        const WIDTH: f32 = 0.4;
        let height = cos(angle * PI * 2.0);
        if self == Self::Sky || !(-WIDTH..=WIDTH).contains(&height) {
            return None;
        }
        let t = height / WIDTH * 0.5 + 0.5;
        let glow = 1.0 - (1.0 - sin(t * PI)) * 0.99;
        Some([t * 0.3 + 0.7, t * t * 0.7 + 0.2, 0.2, glow * glow])
    }

    /// Fog colour before it is blended with the sky, see [`Dimension::view_fog`].
    pub fn fog(self, angle: f32) -> Rgb {
        let base = match self {
            Self::Nether => return [0.2, 0.03, 0.03],
            Self::Overworld => [0.7529412, 0.84705883, 1.0],
            Self::Sky => unpack(0x8080A0),
        };
        let light = daylight(angle, 0.5);
        [base[0] * (light * 0.94 + 0.06), base[1] * (light * 0.94 + 0.06), base[2] * (light * 0.91 + 0.09)]
    }

    /// Packed sky colour of the biome at the camera. Only the overworld uses the temperature.
    pub fn biome_sky(self, temperature: f32) -> u32 {
        if self == Self::Sky {
            return 0xC0C0FF;
        }
        let t = (temperature / 3.0).clamp(-1.0, 1.0);
        from_hue(0.62222224 - t * 0.05, 0.5 + t * 0.1)
    }

    /// Sky colour at the camera. `temperature` is the biome temperature there, 1.0 in the Nether.
    pub fn sky(self, s: &SkyState, temperature: f32) -> Rgb {
        let light = daylight(self.angle(s), 0.5);
        let mut c = unpack(self.biome_sky(temperature)).map(|v| v * light);
        if s.rain > 0.0 {
            c = grey_out(c, 0.6, 1.0 - s.rain * 0.75);
        }
        if s.thunder > 0.0 {
            c = grey_out(c, 0.2, 1.0 - s.thunder * 0.75);
        }
        if s.flash > 0 {
            let f = (s.flash as f32 - s.partial).min(1.0) * 0.45;
            c = [c[0] * (1.0 - f) + 0.8 * f, c[1] * (1.0 - f) + 0.8 * f, c[2] * (1.0 - f) + f];
        }
        c
    }

    pub fn clouds(self, s: &SkyState) -> Rgb {
        let light = daylight(self.angle(s), 0.5);
        let mut c = [1.0; 3];
        if s.rain > 0.0 {
            c = grey_out(c, 0.6, 1.0 - s.rain * 0.95);
        }
        c = [c[0] * (light * 0.9 + 0.1), c[1] * (light * 0.9 + 0.1), c[2] * (light * 0.85 + 0.15)];
        if s.thunder > 0.0 {
            c = grey_out(c, 0.2, 1.0 - s.thunder * 0.95);
        }
        c
    }

    /// Star brightness. Multiply by `1 - rain` when drawing.
    pub fn stars(self, s: &SkyState) -> f32 {
        let dark = (1.0 - (cos(self.angle(s) * PI * 2.0) * 2.0 + 0.75)).clamp(0.0, 1.0);
        dark * dark * 0.5
    }

    /// Levels of sky light lost to night and weather, 0..=11.
    pub fn sky_light_loss(self, s: &SkyState) -> u8 {
        let mut light = 1.0 - (1.0 - (cos(self.angle(s) * PI * 2.0) * 2.0 + 0.5)).clamp(0.0, 1.0);
        for weather in [s.rain, s.thunder] {
            light = (light as f64 * (1.0 - (weather * 5.0) as f64 / 16.0)) as f32;
        }
        ((1.0 - light) * 11.0) as u8
    }

    /// Clear colour and fog colour in open air. `view` is the render distance option: 0 far to 3 tiny.
    /// `eye_light` is the smoothed brightness at the camera.
    pub fn view_fog(self, s: &SkyState, temperature: f32, view: u8, eye_light: f32) -> Rgb {
        let blend = 1.0 - ((1.0f32 / (4 - view as i32) as f32) as f64).powf(0.25) as f32;
        let sky = self.sky(s, temperature);
        let fog = self.fog(self.angle(s));
        let mut c: Rgb = std::array::from_fn(|i| fog[i] + (sky[i] - fog[i]) * blend);
        if s.rain > 0.0 {
            let (rg, b) = (1.0 - s.rain * 0.5, 1.0 - s.rain * 0.4);
            c = [c[0] * rg, c[1] * rg, c[2] * b];
        }
        if s.thunder > 0.0 {
            c = c.map(|v| v * (1.0 - s.thunder * 0.5));
        }
        c.map(|v| v * eye_light)
    }
}
