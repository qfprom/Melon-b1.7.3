use crate::java_random::JavaRandom;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeatherState {
    pub raining: bool,
    pub rain_time: i32,
    pub thundering: bool,
    pub thunder_time: i32,
}

impl Default for WeatherState {
    fn default() -> Self {
        Self {
            raining: false,
            rain_time: 12000,
            thundering: false,
            thunder_time: 12000,
        }
    }
}

impl WeatherState {
    pub fn tick(&mut self, rng: &mut JavaRandom) {
        self.rain_time -= 1;
        if self.rain_time <= 0 {
            self.raining = !self.raining;
            self.rain_time = if self.raining {
                rng.next_i32_bound(12000) + 12000
            } else {
                rng.next_i32_bound(168000) + 12000
            };
        }
        self.thunder_time -= 1;
        if self.thunder_time <= 0 {
            self.thundering = !self.thundering;
            self.thunder_time = if self.thundering {
                rng.next_i32_bound(12000) + 3600
            } else {
                rng.next_i32_bound(168000) + 12000
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_toggles_when_timer_expires() {
        let mut w = WeatherState { raining: false, rain_time: 1, thundering: false, thunder_time: 100 };
        let mut rng = JavaRandom::new(42);
        w.tick(&mut rng);
        assert!(w.raining);
        assert!(w.rain_time >= 12000);
    }

    #[test]
    fn thunder_toggles_when_timer_expires() {
        let mut w = WeatherState { raining: true, rain_time: 100, thundering: false, thunder_time: 1 };
        let mut rng = JavaRandom::new(42);
        w.tick(&mut rng);
        assert!(w.thundering);
        assert!(w.thunder_time >= 3600);
    }
}
