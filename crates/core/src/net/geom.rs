//! Boxes and the collision sweep that the server uses to replay a player's step.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Aabb {
    pub fn new(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Self {
        Self { min: [x0, y0, z0], max: [x1, y1, z1] }
    }

    /// Box of an entity that stands with its feet at `y`.
    pub fn standing(x: f64, y: f64, z: f64, width: f32, height: f32) -> Self {
        let r = (width / 2.0) as f64;
        Self::new(x - r, y, z - r, x + r, y + height as f64, z + r)
    }

    pub fn moved(mut self, d: [f64; 3]) -> Self {
        for i in 0..3 {
            self.min[i] += d[i];
            self.max[i] += d[i];
        }
        self
    }

    /// Stretched in the direction of travel only.
    pub fn swept(mut self, d: [f64; 3]) -> Self {
        for i in 0..3 {
            if d[i] < 0.0 { self.min[i] += d[i] } else { self.max[i] += d[i] }
        }
        self
    }

    pub fn grown(mut self, by: f64) -> Self {
        for i in 0..3 {
            self.min[i] -= by;
            self.max[i] += by;
        }
        self
    }

    pub fn intersects(&self, o: &Aabb) -> bool {
        (0..3).all(|i| o.max[i] > self.min[i] && o.min[i] < self.max[i])
    }

    /// Feet position: center of the base.
    pub fn feet(&self) -> [f64; 3] {
        [(self.min[0] + self.max[0]) / 2.0, self.min[1], (self.min[2] + self.max[2]) / 2.0]
    }

    /// Shorten a step of `mover` along `axis` so that it stops at this box.
    fn limit(&self, mover: &Aabb, axis: usize, d: f64) -> f64 {
        let clear = (0..3).any(|i| i != axis && (mover.max[i] <= self.min[i] || mover.min[i] >= self.max[i]));
        if clear {
            d
        } else if d > 0.0 && mover.max[axis] <= self.min[axis] {
            d.min(self.min[axis] - mover.max[axis])
        } else if d < 0.0 && mover.min[axis] >= self.max[axis] {
            d.max(self.max[axis] - mover.min[axis])
        } else {
            d
        }
    }
}

pub struct Step {
    pub shape: Aabb,
    /// Movement along each axis was cut short.
    pub blocked: [bool; 3],
    pub on_ground: bool,
}

const AXES: [usize; 3] = [1, 0, 2];

fn slide(solids: &[Aabb], shape: &mut Aabb, d: &mut [f64; 3]) {
    for axis in AXES {
        d[axis] = solids.iter().fold(d[axis], |left, s| s.limit(shape, axis, left));
        let mut part = [0.0; 3];
        part[axis] = d[axis];
        *shape = shape.moved(part);
    }
}

/// Move `shape` by `wanted`: vertical first, then x, then z, with a step up of `step_height` when grounded.
/// `solids` returns the collision boxes that touch an area. A sneaking, grounded mover stops at ledges.
pub fn move_box(
    shape: Aabb,
    mut wanted: [f64; 3],
    was_on_ground: bool,
    sneaking: bool,
    step_height: f64,
    solids: impl Fn(&Aabb) -> Vec<Aabb>,
) -> Step {
    if was_on_ground && sneaking {
        for axis in [0, 2] {
            while wanted[axis] != 0.0 {
                let mut probe = [0.0, -1.0, 0.0];
                probe[axis] = wanted[axis];
                if !solids(&shape.moved(probe)).is_empty() {
                    break;
                }
                wanted[axis] = if wanted[axis].abs() < 0.05 { 0.0 } else { wanted[axis] - 0.05f64.copysign(wanted[axis]) };
            }
        }
    }
    let mut end = shape;
    let mut d = wanted;
    slide(&solids(&shape.swept(wanted)), &mut end, &mut d);
    let grounded = was_on_ground || (wanted[1] != d[1] && wanted[1] < 0.0);
    if step_height > 0.0 && grounded && (wanted[0] != d[0] || wanted[2] != d[2]) {
        let mut up = [wanted[0], step_height, wanted[2]];
        let mut raised = shape;
        let around = solids(&shape.swept(up));
        slide(&around, &mut raised, &mut up);
        let drop = around.iter().fold(-step_height, |left, s| s.limit(&raised, 1, left));
        raised = raised.moved([0.0, drop, 0.0]);
        if up[0] * up[0] + up[2] * up[2] > d[0] * d[0] + d[2] * d[2] {
            end = raised;
            d = [up[0], drop, up[2]];
        }
    }
    Step {
        shape: end,
        blocked: [wanted[0] != d[0], wanted[1] != d[1], wanted[2] != d[2]],
        on_ground: wanted[1] != d[1] && wanted[1] < 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cubes(list: &'static [(i32, i32, i32, f64)]) -> impl Fn(&Aabb) -> Vec<Aabb> {
        move |area| {
            list.iter()
                .map(|&(x, y, z, h)| Aabb::new(x as f64, y as f64, z as f64, x as f64 + 1.0, y as f64 + h, z as f64 + 1.0))
                .filter(|b| b.intersects(area))
                .collect()
        }
    }

    #[test]
    fn lands_steps_and_stops() {
        let solids = cubes(&[(0, 0, 0, 1.0), (1, 0, 0, 1.0), (1, 1, 0, 0.5), (2, 0, 0, 1.0), (2, 1, 0, 1.0), (2, 2, 0, 1.0)]);
        let start = Aabb::standing(0.5, 1.3, 0.5, 0.6, 1.8);
        let fall = move_box(start, [0.0, -1.0, 0.0], false, false, 0.5, &solids);
        assert!(fall.on_ground);
        assert_eq!(fall.shape.feet()[1], 1.0);
        let step = move_box(fall.shape, [0.5, -0.08, 0.0], true, false, 0.5, &solids);
        assert_eq!(step.shape.feet()[1], 1.5);
        let wall = move_box(step.shape, [2.0, 0.0, 0.0], true, false, 0.5, &solids);
        assert!(wall.blocked[0]);
        assert!((wall.shape.max[0] - 2.0).abs() < 1e-9);
    }

    #[test]
    fn sneaking_stops_at_the_ledge() {
        let solids = cubes(&[(0, 0, 0, 1.0)]);
        let start = Aabb::standing(0.5, 1.0, 0.5, 0.6, 1.8);
        let moved = move_box(start, [2.0, 0.0, 0.0], true, true, 0.5, &solids);
        assert!(moved.shape.min[0] < 1.0);
    }
}
