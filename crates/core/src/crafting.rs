use crate::items::ItemStack;

#[derive(Debug, Clone)]
pub struct Recipe {
    pub pattern: Vec<Option<u16>>, // row-major, width*height
    pub width: usize,
    pub height: usize,
    pub out: ItemStack,
    pub shapeless: bool,
}

pub fn recipe_book() -> Vec<Recipe> {
    let mut v = Vec::new();
    // shapeless/log->planks
    v.push(Recipe{pattern:vec![Some(17)], width:1, height:1, out:ItemStack::new(5,4,0), shapeless:true});
    // planks 2x2 -> crafting table
    v.push(Recipe{pattern:vec![Some(5),Some(5),Some(5),Some(5)], width:2, height:2, out:ItemStack::new(58,1,0), shapeless:false});
    // sticks
    v.push(Recipe{pattern:vec![Some(5),Some(5)], width:1, height:2, out:ItemStack::new(280,4,0), shapeless:false});
    // torch
    v.push(Recipe{pattern:vec![Some(263),Some(280)], width:1, height:2, out:ItemStack::new(50,4,0), shapeless:false});
    // furnace
    v.push(Recipe{pattern:vec![Some(4),Some(4),Some(4),Some(4),None,Some(4),Some(4),Some(4),Some(4)], width:3, height:3, out:ItemStack::new(61,1,0), shapeless:false});
    // chest
    v.push(Recipe{pattern:vec![Some(5),Some(5),Some(5),Some(5),None,Some(5),Some(5),Some(5),Some(5)], width:3, height:3, out:ItemStack::new(54,1,0), shapeless:false});
    // wooden pickaxe
    v.push(Recipe{pattern:vec![Some(5),Some(5),Some(5),None,Some(280),None,None,Some(280),None], width:3, height:3, out:ItemStack::new(270,1,0), shapeless:false});
    // stone pickaxe
    v.push(Recipe{pattern:vec![Some(4),Some(4),Some(4),None,Some(280),None,None,Some(280),None], width:3, height:3, out:ItemStack::new(274,1,0), shapeless:false});
    // iron ingot not craftable; but iron pickaxe
    v.push(Recipe{pattern:vec![Some(265),Some(265),Some(265),None,Some(280),None,None,Some(280),None], width:3, height:3, out:ItemStack::new(257,1,0), shapeless:false});
    // diamond pickaxe
    v.push(Recipe{pattern:vec![Some(264),Some(264),Some(264),None,Some(280),None,None,Some(280),None], width:3, height:3, out:ItemStack::new(278,1,0), shapeless:false});
    // wooden sword
    v.push(Recipe{pattern:vec![Some(5),Some(5),Some(280)], width:1, height:3, out:ItemStack::new(268,1,0), shapeless:false});
    // stone sword
    v.push(Recipe{pattern:vec![Some(4),Some(4),Some(280)], width:1, height:3, out:ItemStack::new(272,1,0), shapeless:false});
    // iron sword
    v.push(Recipe{pattern:vec![Some(265),Some(265),Some(280)], width:1, height:3, out:ItemStack::new(267,1,0), shapeless:false});
    // wooden axe
    v.push(Recipe{pattern:vec![Some(5),Some(5),Some(5),Some(280),None,Some(280)], width:2, height:3, out:ItemStack::new(271,1,0), shapeless:false});
    // wooden shovel
    v.push(Recipe{pattern:vec![Some(5),Some(280),Some(280)], width:1, height:3, out:ItemStack::new(269,1,0), shapeless:false});
    // bread
    v.push(Recipe{pattern:vec![Some(296),Some(296),Some(296)], width:3, height:1, out:ItemStack::new(297,1,0), shapeless:false});
    // ladder
    v.push(Recipe{pattern:vec![Some(280),None,Some(280),Some(280),Some(280),Some(280),Some(280),None,Some(280)], width:3, height:3, out:ItemStack::new(65,2,0), shapeless:false});
    // door
    v.push(Recipe{pattern:vec![Some(5),Some(5),Some(5),Some(5),Some(5),Some(5)], width:2, height:3, out:ItemStack::new(324,1,0), shapeless:false});
    // fence
    v.push(Recipe{pattern:vec![Some(280),Some(280),Some(280),Some(280),Some(280),Some(280)], width:3, height:2, out:ItemStack::new(85,2,0), shapeless:false});
    // stone slab
    v.push(Recipe{pattern:vec![Some(1),Some(1),Some(1)], width:3, height:1, out:ItemStack::new(44,3,0), shapeless:false});
    // boat
    v.push(Recipe{pattern:vec![Some(5),None,Some(5),Some(5),Some(5),Some(5)], width:3, height:2, out:ItemStack::new(333,1,0), shapeless:false});
    // bed
    v.push(Recipe{pattern:vec![Some(35),Some(35),Some(35),Some(5),Some(5),Some(5)], width:3, height:2, out:ItemStack::new(355,1,0), shapeless:false});
    // stone axe
    v.push(Recipe{pattern:vec![Some(4),Some(4),Some(4),Some(280),None,Some(280)], width:2, height:3, out:ItemStack::new(275,1,0), shapeless:false});
    // stone shovel
    v.push(Recipe{pattern:vec![Some(4),Some(280),Some(280)], width:1, height:3, out:ItemStack::new(273,1,0), shapeless:false});
    // iron pickaxe
    v.push(Recipe{pattern:vec![Some(265),Some(265),Some(265),None,Some(280),None,None,Some(280),None], width:3, height:3, out:ItemStack::new(257,1,0), shapeless:false});
    // iron axe
    v.push(Recipe{pattern:vec![Some(265),Some(265),Some(265),Some(280),None,Some(280)], width:2, height:3, out:ItemStack::new(258,1,0), shapeless:false});
    // iron shovel
    v.push(Recipe{pattern:vec![Some(265),Some(280),Some(280)], width:1, height:3, out:ItemStack::new(256,1,0), shapeless:false});
    // bowl
    v.push(Recipe{pattern:vec![Some(5),None,Some(5),None,Some(5),None], width:3, height:2, out:ItemStack::new(281,4,0), shapeless:false});
    // chest minecart shape? skip. sign
    v.push(Recipe{pattern:vec![Some(5),Some(5),Some(5),Some(5),Some(5),Some(5),None,Some(280),None], width:3, height:3, out:ItemStack::new(323,1,0), shapeless:false});
    // bucket
    v.push(Recipe{pattern:vec![Some(265),None,Some(265),None,Some(265),None], width:3, height:2, out:ItemStack::new(325,1,0), shapeless:false});
    // iron door
    v.push(Recipe{pattern:vec![Some(265),Some(265),Some(265),Some(265),Some(265),Some(265)], width:2, height:3, out:ItemStack::new(330,1,0), shapeless:false});
    // trapdoor
    v.push(Recipe{pattern:vec![Some(5),Some(5),Some(5),Some(5),Some(5),Some(5)], width:3, height:2, out:ItemStack::new(96,2,0), shapeless:false});
    // pressure plate wood
    v.push(Recipe{pattern:vec![Some(5),Some(5)], width:2, height:1, out:ItemStack::new(72,1,0), shapeless:false});
    // pressure plate stone
    v.push(Recipe{pattern:vec![Some(1),Some(1)], width:2, height:1, out:ItemStack::new(70,1,0), shapeless:false});
    // bow
    v.push(Recipe{pattern:vec![None,Some(280),Some(287),Some(280),None,Some(287),None,Some(280),Some(287)], width:3, height:3, out:ItemStack::new(261,1,0), shapeless:false});
    // arrow
    v.push(Recipe{pattern:vec![Some(318),Some(280),Some(288)], width:1, height:3, out:ItemStack::new(262,4,0), shapeless:false});
    // gold sword
    v.push(Recipe{pattern:vec![Some(266),Some(266),Some(280)], width:1, height:3, out:ItemStack::new(283,1,0), shapeless:false});
    // diamond sword
    v.push(Recipe{pattern:vec![Some(264),Some(264),Some(280)], width:1, height:3, out:ItemStack::new(276,1,0), shapeless:false});
    // diamond axe
    v.push(Recipe{pattern:vec![Some(264),Some(264),Some(264),Some(280),None,Some(280)], width:2, height:3, out:ItemStack::new(279,1,0), shapeless:false});
    // diamond shovel
    v.push(Recipe{pattern:vec![Some(264),Some(280),Some(280)], width:1, height:3, out:ItemStack::new(277,1,0), shapeless:false});
    v
}

fn normalize(grid: &[Option<u16>], w:usize, h:usize) -> (Vec<Option<u16>>,usize,usize) {
    let mut min_x=w; let mut min_y=h; let mut max_x=0; let mut max_y=0; let mut any=false;
    for y in 0..h { for x in 0..w { if grid[y*w+x].is_some() { any=true; min_x=min_x.min(x); min_y=min_y.min(y); max_x=max_x.max(x); max_y=max_y.max(y); } } }
    if !any { return (vec![],0,0); }
    let nw=max_x-min_x+1; let nh=max_y-min_y+1;
    let mut out=vec![None;nw*nh];
    for y in 0..nh { for x in 0..nw { out[y*nw+x]=grid[(min_y+y)*w + (min_x+x)]; } }
    (out,nw,nh)
}

pub fn craft(grid:&[Option<u16>], w:usize, h:usize) -> Option<ItemStack> {
    let (ng,nw,nh)=normalize(grid,w,h);
    if ng.is_empty() { return None; }
    for r in recipe_book() {
        if r.shapeless {
            let mut a: Vec<u16> = ng.iter().filter_map(|x| *x).collect();
            let mut b: Vec<u16> = r.pattern.iter().filter_map(|x| *x).collect();
            a.sort(); b.sort();
            if a==b { return Some(r.out); }
        } else {
            if r.width==nw && r.height==nh && r.pattern==ng { return Some(r.out); }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn craft_planks_and_table() {
        let out = craft(&[Some(17)],1,1).unwrap();
        assert_eq!(out.id,5); assert_eq!(out.count,4);
        let out2 = craft(&[Some(5),Some(5),Some(5),Some(5)],2,2).unwrap();
        assert_eq!(out2.id,58);
    }
    #[test]
    fn craft_stick_and_pickaxe() {
        let stick = craft(&[Some(5),Some(5)],1,2).unwrap();
        assert_eq!(stick.id,280);
        let pick = craft(&[Some(4),Some(4),Some(4),None,Some(280),None,None,Some(280),None],3,3).unwrap();
        assert_eq!(pick.id,274);
    }
    #[test]
    fn craft_more_beta_items() {
        let sword = craft(&[Some(4),Some(4),Some(280)],1,3).unwrap();
        assert_eq!(sword.id,272);
        let bread = craft(&[Some(296),Some(296),Some(296)],3,1).unwrap();
        assert_eq!(bread.id,297);
        let bed = craft(&[Some(35),Some(35),Some(35),Some(5),Some(5),Some(5)],3,2).unwrap();
        assert_eq!(bed.id,355);
        let bucket = craft(&[Some(265),None,Some(265),None,Some(265),None],3,2).unwrap();
        assert_eq!(bucket.id,325);
        let sign = craft(&[Some(5),Some(5),Some(5),Some(5),Some(5),Some(5),None,Some(280),None],3,3).unwrap();
        assert_eq!(sign.id,323);
    }
}
