//! Animation: turns movement into part angles. Parts follow the drawing order of `tables.rs`.

use super::part::Part;
use melon_core::math_helper::{cos, sin};
use std::f32::consts::PI;

const DEG: f32 = 57.295_776;
/// Limb phase per unit of walked distance.
const STRIDE: f32 = 0.6662;

pub mod biped {
    pub const HEAD: usize = 0;
    pub const BODY: usize = 1;
    pub const ARM_R: usize = 2;
    pub const ARM_L: usize = 3;
    pub const LEG_R: usize = 4;
    pub const LEG_L: usize = 5;
    pub const HAT: usize = 6;
    pub const EARS: usize = 7;
    pub const CLOAK: usize = 8;
}

/// Movement state at the drawn instant.
#[derive(Copy, Clone, Debug, Default)]
pub struct Motion {
    /// Walk cycle position and amplitude.
    pub limb: f32,
    pub amount: f32,
    /// Age in ticks; some mobs pass their own cycle here (wings, tail, tentacles).
    pub age: f32,
    /// Head angles relative to the body, in degrees.
    pub yaw: f32,
    pub pitch: f32,
    /// Attack swing, 0 to 1.
    pub swing: f32,
    pub riding: bool,
    pub sneaking: bool,
    /// Something is held in the right hand.
    pub holding: bool,
}

impl Motion {
    fn step(&self, phase: f32) -> f32 {
        cos(self.limb * STRIDE + phase)
    }
    fn leg(&self, phase: f32) -> f32 {
        self.step(phase) * 1.4 * self.amount
    }
    fn look(&self, part: &mut Part) {
        part.rot[0] = self.pitch / DEG;
        part.rot[1] = self.yaw / DEG;
    }
}

/// Arms never hang perfectly still.
fn breathe(p: &mut [Part], age: f32) {
    use biped::*;
    let (spread, nod) = (cos(age * 0.09) * 0.05 + 0.05, sin(age * 0.067) * 0.05);
    p[ARM_R].rot[2] += spread;
    p[ARM_L].rot[2] -= spread;
    p[ARM_R].rot[0] += nod;
    p[ARM_L].rot[0] -= nod;
}

/// Players, and the base of every two-legged mob.
pub fn biped(p: &mut [Part], m: &Motion) {
    use biped::*;
    m.look(&mut p[HEAD]);
    m.look(&mut p[HAT]);
    let (mut right, mut left) = (m.step(PI) * 2.0 * m.amount * 0.5, m.step(0.0) * 2.0 * m.amount * 0.5);
    p[LEG_R].rot = [m.leg(0.0), 0.0, 0.0];
    p[LEG_L].rot = [m.leg(PI), 0.0, 0.0];
    if m.riding {
        right -= PI / 5.0;
        left -= PI / 5.0;
        p[LEG_R].rot = [-PI * 0.4, PI * 0.1, 0.0];
        p[LEG_L].rot = [-PI * 0.4, -PI * 0.1, 0.0];
    }
    if m.holding {
        right = right * 0.5 - PI * 0.1;
    }

    // The whole upper body twists with a swing; the arms orbit with the shoulders.
    let twist = sin(m.swing.sqrt() * PI * 2.0) * 0.2;
    p[BODY].rot[1] = twist;
    p[ARM_R].pivot[2] = sin(twist) * 5.0;
    p[ARM_R].pivot[0] = -cos(twist) * 5.0;
    p[ARM_L].pivot[2] = -sin(twist) * 5.0;
    p[ARM_L].pivot[0] = cos(twist) * 5.0;
    let ease = 1.0 - (1.0 - m.swing).powi(4);
    let reach = sin(m.swing * PI) * -(p[HEAD].rot[0] - 0.7) * 0.75;
    p[ARM_R].rot = [right - (sin(ease * PI) * 1.2 + reach), twist * 3.0, sin(m.swing * PI) * -0.4];
    p[ARM_L].rot = [left + twist, twist, 0.0];

    if m.sneaking {
        p[BODY].rot[0] = 0.5;
        p[ARM_R].rot[0] += 0.4;
        p[ARM_L].rot[0] += 0.4;
        for leg in [LEG_R, LEG_L] {
            p[leg].pivot[1] = 9.0;
            p[leg].pivot[2] = 4.0;
        }
        p[HEAD].pivot[1] = 1.0;
    }
    breathe(p, m.age);
}

/// Zombies and skeletons hold both arms out.
pub fn undead(p: &mut [Part], m: &Motion) {
    use biped::*;
    biped(p, m);
    let hit = sin(m.swing * PI);
    let raise = sin((1.0 - (1.0 - m.swing) * (1.0 - m.swing)) * PI);
    let (pitch, yaw) = (-PI / 2.0 - (hit * 1.2 - raise * 0.4), 0.1 - hit * 0.6);
    p[ARM_R].rot = [pitch, -yaw, 0.0];
    p[ARM_L].rot = [pitch, yaw, 0.0];
    breathe(p, m.age);
}

/// Pig, sheep and cow: head, body, four legs, then (cow) parts fixed to the head.
pub fn quadruped(p: &mut [Part], m: &Motion) {
    m.look(&mut p[0]);
    p[1].rot[0] = PI / 2.0;
    for (i, phase) in [(2, 0.0), (3, PI), (4, PI), (5, 0.0)] {
        p[i].rot[0] = m.leg(phase);
    }
    if p.len() > 6 {
        m.look(&mut p[6]);
        m.look(&mut p[7]);
    }
}

pub fn creeper(p: &mut [Part], m: &Motion) {
    m.look(&mut p[0]);
    for (i, phase) in [(2, 0.0), (3, PI), (4, PI), (5, 0.0)] {
        p[i].rot[0] = m.leg(phase);
    }
}

/// `age` is the wing angle. Head parts nod the opposite way to other mobs.
pub fn chicken(p: &mut [Part], m: &Motion) {
    for head in &mut p[0..3] {
        head.rot = [-(m.pitch / DEG), m.yaw / DEG, 0.0];
    }
    p[3].rot[0] = PI / 2.0;
    p[4].rot[0] = m.leg(0.0);
    p[5].rot[0] = m.leg(PI);
    p[6].rot[2] = m.age;
    p[7].rot[2] = -m.age;
}

/// Head, neck, body, then legs in left/right pairs from back to front.
pub fn spider(p: &mut [Part], m: &Motion) {
    m.look(&mut p[0]);
    for pair in 0..4 {
        let outer = pair == 0 || pair == 3;
        let droop = PI / 4.0 * if outer { 1.0 } else { 0.74 };
        let fan = PI / 8.0 * [2.0, 1.0, -1.0, -2.0][pair];
        let phase = [0.0, PI, PI / 2.0, PI * 1.5][pair];
        let sweep = -(cos(m.limb * STRIDE * 2.0 + phase) * 0.4) * m.amount;
        let lift = (sin(m.limb * STRIDE + phase) * 0.4).abs() * m.amount;
        p[3 + pair * 2].rot = [0.0, fan + sweep, -droop + lift];
        p[4 + pair * 2].rot = [0.0, -fan - sweep, droop - lift];
    }
}

pub fn ghast(p: &mut [Part], m: &Motion) {
    for (i, tentacle) in p[1..].iter_mut().enumerate() {
        tentacle.rot[0] = 0.2 * sin(m.age * 0.3 + i as f32) + 0.4;
    }
}

/// `age` is the tentacle spread.
pub fn squid(p: &mut [Part], m: &Motion) {
    for tentacle in &mut p[1..] {
        tentacle.rot[0] = m.age;
    }
}

/// `age` is the tail angle.
#[derive(Copy, Clone, Debug, Default)]
pub struct WolfPose {
    pub sitting: bool,
    pub angry: bool,
    /// Head tilt while begging, radians.
    pub tilt: f32,
    /// Roll of head, mane, body and tail while shaking off water, radians.
    pub shake: [f32; 4],
}

/// Head, body, legs, right ear, left ear, snout, tail, mane.
pub fn wolf(p: &mut [Part], m: &Motion, w: &WolfPose) {
    const HEAD_PARTS: [usize; 4] = [0, 6, 7, 8];
    let legs = [(2, 0.0), (3, PI), (4, PI), (5, 0.0)];
    for i in HEAD_PARTS {
        m.look(&mut p[i]);
        p[i].rot[2] = w.tilt + w.shake[0];
        p[i].yaw_first = true;
    }
    if w.sitting {
        p[1].pivot = [0.0, 18.0, 0.0];
        p[1].rot[0] = PI / 4.0;
        p[10].pivot = [-1.0, 16.0, -3.0];
        p[10].rot[0] = PI * 0.4;
        p[9].pivot = [-1.0, 21.0, 6.0];
        for (i, x) in [(2, -2.5), (3, 0.5)] {
            p[i].pivot = [x, 22.0, 2.0];
            p[i].rot[0] = PI * 1.5;
        }
        for (i, x) in [(4, -2.49), (5, 0.51)] {
            p[i].pivot = [x, 17.0, -4.0];
            p[i].rot[0] = PI * 1.85;
        }
    } else {
        p[1].rot[0] = PI / 2.0;
        p[10].pivot = [-1.0, 14.0, -3.0];
        p[10].rot[0] = PI / 2.0;
        for (i, phase) in legs {
            p[i].rot[0] = m.leg(phase);
        }
    }
    p[10].rot[2] = w.shake[1];
    p[1].rot[2] = w.shake[2];
    p[9].rot = [m.age, if w.angry { 0.0 } else { m.leg(0.0) }, w.shake[3]];
    p[9].yaw_first = true;
}
