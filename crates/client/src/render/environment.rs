//! Colours of sky, fog, clouds and stars from time, weather and dimension.

use super::snapshot;
use super::util::{cos, sin};
use std::f32::consts::PI;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Dimension {
    Nether,
    #[default]
    Overworld,
    Sky,
}

impl Dimension {
    pub fn from_id(id: i32) -> Self {
        match id {
            -1 => Self::Nether,
            1 => Self::Sky,
            _ => Self::Overworld,
        }
    }
    pub fn cloud_height(self) -> f32 {
        if self == Self::Sky { 8.0 } else { 108.0 }
    }
    pub fn brightness_table(self) -> [f32; 16] {
        snapshot::brightness_table(self == Self::Nether)
    }
}

type Rgb = [f32; 3];

/// Everything the colours depend on, at one moment.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Environment {
    pub dimension: Dimension,
    pub time: i64,
    pub partial: f32,
    pub rain: f32,
    pub thunder: f32,
    pub flash: i32,
}

/// Pulls a colour towards a dark grey of the same brightness.
fn wash_out(c: Rgb, gray: f32, amount: f32) -> Rgb {
    let level = (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11) * gray;
    let keep = 1.0 - amount;
    c.map(|v| v * keep + level * (1.0 - keep))
}

/// Java's HSB to RGB conversion, rounded to bytes like its colour type.
fn hsb(hue: f32, saturation: f32, value: f32) -> Rgb {
    let h = (hue - hue.floor()) * 6.0;
    let f = h - h.floor();
    let (p, q, t) =
        (value * (1.0 - saturation), value * (1.0 - saturation * f), value * (1.0 - saturation * (1.0 - f)));
    let rgb = match h as i32 {
        0 => [value, t, p],
        1 => [q, value, p],
        2 => [p, value, t],
        3 => [p, q, value],
        4 => [t, p, value],
        _ => [value, p, q],
    };
    rgb.map(|v| (v * 255.0 + 0.5).floor() / 255.0)
}

impl Environment {
    /// Position of the sun, 0..1 with 0 at noon.
    pub fn sun_angle(&self) -> f32 {
        match self.dimension {
            Dimension::Nether => return 0.5,
            Dimension::Sky => return 0.0,
            Dimension::Overworld => {}
        }
        let mut day = ((self.time % 24000) as i32 as f32 + self.partial) / 24000.0 - 0.25;
        if day < 0.0 {
            day += 1.0;
        }
        if day > 1.0 {
            day -= 1.0;
        }
        // the sun lingers a little at noon and midnight
        let eased = 1.0 - (((f64::from(day) * std::f64::consts::PI).cos() + 1.0) / 2.0) as f32;
        day + (eased - day) / 3.0
    }

    fn sun_height(&self) -> f32 {
        cos(self.sun_angle() * PI * 2.0)
    }

    fn daylight(&self) -> f32 {
        (self.sun_height() * 2.0 + 0.5).clamp(0.0, 1.0)
    }

    /// `climate_sky` is the raw climate noise of the viewer's column.
    pub fn sky_color(&self, climate_sky: f64) -> Rgb {
        let base = if self.dimension == Dimension::Sky {
            [0xc0, 0xc0, 0xff].map(|v| v as f32 / 255.0)
        } else {
            let warmth = (climate_sky as f32 / 3.0).clamp(-1.0, 1.0);
            hsb(0.62222224 - warmth * 0.05, 0.5 + warmth * 0.1, 1.0)
        };
        let day = self.daylight();
        let mut c = base.map(|v| v * day);
        if self.rain > 0.0 {
            c = wash_out(c, 0.6, self.rain * 0.75);
        }
        if self.thunder > 0.0 {
            c = wash_out(c, 0.2, self.thunder * 0.75);
        }
        if self.flash > 0 {
            let glow = (self.flash as f32 - self.partial).min(1.0) * 0.45;
            c = [0, 1, 2].map(|i| c[i] * (1.0 - glow) + [0.8, 0.8, 1.0][i] * glow);
        }
        c
    }

    pub fn cloud_color(&self) -> Rgb {
        let day = self.daylight();
        let mut c = [1.0; 3];
        if self.rain > 0.0 {
            c = wash_out(c, 0.6, self.rain * 0.95);
        }
        c = [c[0] * (day * 0.9 + 0.1), c[1] * (day * 0.9 + 0.1), c[2] * (day * 0.85 + 0.15)];
        if self.thunder > 0.0 {
            c = wash_out(c, 0.2, self.thunder * 0.95);
        }
        c
    }

    /// Horizon colour in clear weather, before mixing with the sky.
    pub fn horizon_color(&self) -> Rgb {
        let base = match self.dimension {
            Dimension::Nether => return [0.2, 0.03, 0.03],
            Dimension::Overworld => [0.7529412, 0.84705883, 1.0],
            Dimension::Sky => [0x80, 0x80, 0xa0].map(|v| v as f32 / 255.0),
        };
        let day = self.daylight();
        [base[0] * (day * 0.94 + 0.06), base[1] * (day * 0.94 + 0.06), base[2] * (day * 0.91 + 0.09)]
    }

    /// The colour everything fades to. `render_distance` is 0 (far) to 3 (tiny).
    pub fn fog_color(&self, climate_sky: f64, render_distance: u8) -> Rgb {
        let near = 1.0 / (4 - i32::from(render_distance)) as f32;
        let toward_sky = 1.0 - f64::from(near).powf(0.25) as f32;
        let (sky, mut c) = (self.sky_color(climate_sky), self.horizon_color());
        for i in 0..3 {
            c[i] += (sky[i] - c[i]) * toward_sky;
        }
        if self.rain > 0.0 {
            let (rg, b) = (1.0 - self.rain * 0.5, 1.0 - self.rain * 0.4);
            c = [c[0] * rg, c[1] * rg, c[2] * b];
        }
        if self.thunder > 0.0 {
            c = c.map(|v| v * (1.0 - self.thunder * 0.5));
        }
        c
    }

    pub fn star_brightness(&self) -> f32 {
        let night = (1.0 - (self.sun_height() * 2.0 + 0.75)).clamp(0.0, 1.0);
        night * night * 0.5
    }

    /// Colour and strength of the glow at sunrise and sunset.
    pub fn sunrise(&self) -> Option<[f32; 4]> {
        const REACH: f32 = 0.4;
        let height = self.sun_height();
        if self.dimension == Dimension::Sky || !(-REACH..=REACH).contains(&height) {
            return None;
        }
        let t = height / REACH * 0.5 + 0.5;
        let strength = 1.0 - (1.0 - sin(t * PI)) * 0.99;
        Some([t * 0.3 + 0.7, t * t * 0.7 + 0.2, t * t * 0.0 + 0.2, strength * strength])
    }
}
