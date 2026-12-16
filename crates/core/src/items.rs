#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemStack { pub id: u16, pub count: u8, pub damage: u16 }
impl ItemStack {
    pub fn new(id:u16,count:u8,damage:u16)->Self{Self{id,count,damage}}
    pub fn is_empty(&self)->bool{ self.id==0 || self.count==0 }
    pub fn max_stack(&self)->u8{
        match self.id {
            256..=258|267..=279|282..=286|290..=294|298..=317|323..=330|333|335|342|343|346|354|355|2256..=2267 => 1,
            _ => 64,
        }
    }
    pub fn is_tool(&self) -> bool { matches!(self.id, 256..=286 | 290..=294 | 346) }
    pub fn max_damage(&self) -> u16 {
        match self.id {
            268|269|270|271|290 => 59,
            272|273|274|275|291 => 131,
            256|257|258|267|292 => 250,
            276|277|278|279|293 => 1561,
            283|284|285|286|294 => 32,
            346 => 64,
            _ => 0,
        }
    }
    pub fn damage_one(&mut self) -> bool {
        if self.max_damage() == 0 { return false; }
        self.damage = self.damage.saturating_add(1);
        self.damage >= self.max_damage()
    }
}

#[derive(Debug, Clone)]
pub struct Inventory {
    pub slots: Vec<Option<ItemStack>>, // 36 main slots, 0-8 hotbar
    pub selected: usize,
}
impl Inventory {
    pub fn new()->Self{ Self{slots: vec![None;36], selected:0} }
    pub fn add(&mut self, mut stack: ItemStack) -> Option<ItemStack> {
        if stack.is_empty() { return None; }
        // merge
        for i in 0..self.slots.len() {
            if let Some(s) = &mut self.slots[i] {
                if s.id==stack.id && s.damage==stack.damage && s.count < s.max_stack() {
                    let can = s.max_stack()-s.count;
                    let take = can.min(stack.count);
                    s.count += take; stack.count -= take;
                    if stack.count==0 { return None; }
                }
            }
        }
        // empty
        for i in 0..self.slots.len() {
            if self.slots[i].is_none() {
                self.slots[i]=Some(stack); return None;
            }
        }
        Some(stack)
    }
    pub fn selected_stack(&self)->Option<ItemStack>{ self.slots.get(self.selected).cloned().flatten() }
}

#[derive(Debug, Clone)]
pub struct ItemEntity { pub id:u32, pub x:f64, pub y:f64, pub z:f64, pub vx:f64, pub vy:f64, pub vz:f64, pub stack: ItemStack, pub age:u32 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stack_and_pickup() {
        let mut inv = Inventory::new();
        assert!(inv.add(ItemStack::new(3,32,0)).is_none());
        assert!(inv.add(ItemStack::new(3,40,0)).is_none());
        let s = inv.slots[0].unwrap();
        assert_eq!(s.id,3); assert_eq!(s.count,64);
        let s2 = inv.slots[1].unwrap();
        assert_eq!(s2.count,8);
    }
    #[test]
    fn unstackable_tool() {
        let mut inv = Inventory::new();
        inv.add(ItemStack::new(277,1,0));
        inv.add(ItemStack::new(277,1,0));
        assert!(inv.slots[0].is_some());
        assert!(inv.slots[1].is_some());
    }
    #[test]
    fn tool_durability() {
        let mut tool = ItemStack::new(270,1,0);
        let mut broke = false;
        for _ in 0..59 { broke = tool.damage_one(); }
        assert!(broke);
    }

    #[test]
    fn mushroom_stew_does_not_stack() {
        let mut inv = Inventory::new();
        inv.add(ItemStack::new(282,1,0));
        inv.add(ItemStack::new(282,1,0));
        assert_eq!(inv.slots[0].unwrap().count, 1);
        assert_eq!(inv.slots[1].unwrap().count, 1);
    }
}
