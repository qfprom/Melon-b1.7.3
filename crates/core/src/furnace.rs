use crate::items::ItemStack;

#[derive(Debug, Clone, Default)]
pub struct FurnaceState {
    pub input: Option<ItemStack>,
    pub fuel: Option<ItemStack>,
    pub output: Option<ItemStack>,
    pub burn_time: i16,
    pub burn_total: i16,
    pub cook_time: i16,
}

pub fn smelt_result(input_id: u16) -> Option<(u16, u16)> {
    match input_id {
        4 => Some((1, 0)),    // cobble -> stone
        12 => Some((20, 0)),  // sand -> glass
        14 => Some((266, 0)), // gold ore -> gold ingot
        15 => Some((265, 0)), // iron ore -> iron ingot
        17 => Some((263, 1)), // log -> charcoal
        56 => Some((264, 0)), // diamond ore -> diamond
        81 => Some((351, 2)), // cactus -> cactus green
        319 => Some((320, 0)),// raw pork -> cooked pork
        337 => Some((336, 0)),// clay ball -> brick
        349 => Some((350, 0)),// raw fish -> cooked fish
        _ => None,
    }
}

pub fn fuel_ticks(id: u16) -> i16 {
    match id {
        5 => 300, 280 => 100, 263 => 1600, 327 => 20000, 17 => 300, 58 => 300, 54 => 300, 47 => 300,
        _ => 0,
    }
}

impl FurnaceState {
    pub fn tick(&mut self) {
        let can_smelt = self.input.as_ref().and_then(|s| smelt_result(s.id)).is_some();
        if self.burn_time <= 0 && can_smelt {
            if let Some(fuel) = &mut self.fuel {
                let ft = fuel_ticks(fuel.id);
                if ft > 0 {
                    self.burn_total = ft; self.burn_time = ft;
                    if fuel.id == 327 {
                        fuel.id = 325; // lava bucket -> empty bucket
                    } else {
                        fuel.count = fuel.count.saturating_sub(1);
                        if fuel.count == 0 { self.fuel = None; }
                    }
                }
            }
        }
        if self.burn_time > 0 { self.burn_time -= 1; }
        if self.burn_time > 0 && can_smelt {
            if let Some(inp) = &self.input {
                if let Some((out_id, out_dmg)) = smelt_result(inp.id) {
                    let can_output = match &self.output { None => true, Some(o) => o.id==out_id && o.damage==out_dmg && o.count < 64, };
                    if can_output {
                        self.cook_time += 1;
                        if self.cook_time >= 200 {
                            self.cook_time = 0;
                            if let Some(inp2) = &mut self.input { inp2.count = inp2.count.saturating_sub(1); if inp2.count==0 { self.input=None; } }
                            match &mut self.output { Some(o)=>o.count+=1, None=>self.output=Some(ItemStack::new(out_id,1,out_dmg)) }
                        }
                        return;
                    }
                }
            }
        }
        if self.cook_time > 0 { self.cook_time -= 1; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smelts_iron() {
        let mut f = FurnaceState::default();
        f.input = Some(ItemStack::new(15,1,0));
        f.fuel = Some(ItemStack::new(263,1,0)); // coal
        for _ in 0..1605 { f.tick(); }
        assert_eq!(f.output.unwrap().id, 265);
        assert!(f.input.is_none());
    }

    #[test]
    fn lava_bucket_fuel_returns_bucket() {
        let mut f = FurnaceState::default();
        f.input = Some(ItemStack::new(15,1,0));
        f.fuel = Some(ItemStack::new(327,1,0)); // lava bucket
        f.tick(); // consumes fuel (then decrements once)
        assert_eq!(f.burn_time, 19999);
        let fuel = f.fuel.expect("bucket should remain");
        assert_eq!(fuel.id, 325);
        assert_eq!(fuel.count, 1);
    }
}
