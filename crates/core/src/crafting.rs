//! Crafting recipes and matching. The table is checked, in order, against the jar's registry by
//! `tools/test_recipes_parity.py`.

use crate::item::ItemStack;
use std::sync::OnceLock;

/// Ingredient damage that accepts every variant.
pub const ANY: i16 = -1;

const fn out(id: i16, count: i8, damage: i16) -> ItemStack { ItemStack::new(id, count, damage) }

/// Letters used in the shaped patterns: (letter, item ID, damage). A space is an empty cell.
const LEGEND: &[(char, i16, i16)] = &[
    ('W', 5, ANY), ('C', 4, ANY), ('/', 280, 0), ('I', 265, 0), ('G', 266, 0), ('D', 264, 0), ('s', 287, 0),
    ('l', 351, 4), ('L', 334, 0), ('F', 51, ANY), ('R', 331, 0), ('B', 340, 0), ('g', 289, 0), ('n', 12, ANY),
    ('M', 335, 0), ('u', 353, 0), ('e', 344, 0), ('w', 296, 0), ('p', 70, ANY), ('c', 35, ANY), ('H', 41, ANY),
    ('a', 260, 0), ('P', 339, 0), ('k', 345, 0), ('b', 261, 0), ('t', 76, ANY), ('o', 1, ANY), ('z', 332, 0),
    ('y', 337, 0), ('r', 336, 0), ('d', 348, 0), ('f', 318, 0), ('q', 288, 0), ('m', 40, ANY), ('x', 39, ANY),
    ('v', 281, 0), ('h', 338, 0), ('N', 24, ANY), ('K', 263, 0), ('j', 263, 1), ('i', 351, 3), ('U', 86, ANY),
    ('T', 50, ANY), ('E', 54, ANY), ('V', 328, 0), ('O', 61, ANY), ('S', 341, 0), ('Y', 33, ANY), ('J', 42, ANY),
    ('Q', 57, ANY), ('Z', 22, ANY), ('X', 17, ANY),
];

const SHAPED: &[(ItemStack, &str)] = &[
    (out(270, 1, 0), "WWW| / | / "), // pickaxeWood
    (out(274, 1, 0), "CCC| / | / "), // pickaxeStone
    (out(257, 1, 0), "III| / | / "), // pickaxeIron
    (out(278, 1, 0), "DDD| / | / "), // pickaxeDiamond
    (out(285, 1, 0), "GGG| / | / "), // pickaxeGold
    (out(261, 1, 0), " /s|/ s| /s"), // bow
    (out(41, 1, 0), "GGG|GGG|GGG"), // blockGold
    (out(42, 1, 0), "III|III|III"), // blockIron
    (out(57, 1, 0), "DDD|DDD|DDD"), // blockDiamond
    (out(22, 1, 0), "lll|lll|lll"), // blockLapis
    (out(54, 1, 0), "WWW|W W|WWW"), // chest
    (out(61, 1, 0), "CCC|C C|CCC"), // furnace
    (out(299, 1, 0), "L L|LLL|LLL"), // chestplateCloth
    (out(300, 1, 0), "LLL|L L|L L"), // leggingsCloth
    (out(303, 1, 0), "F F|FFF|FFF"), // chestplateChain
    (out(304, 1, 0), "FFF|F F|F F"), // leggingsChain
    (out(307, 1, 0), "I I|III|III"), // chestplateIron
    (out(308, 1, 0), "III|I I|I I"), // leggingsIron
    (out(311, 1, 0), "D D|DDD|DDD"), // chestplateDiamond
    (out(312, 1, 0), "DDD|D D|D D"), // leggingsDiamond
    (out(315, 1, 0), "G G|GGG|GGG"), // chestplateGold
    (out(316, 1, 0), "GGG|G G|G G"), // leggingsGold
    (out(84, 1, 0), "WWW|WDW|WWW"), // jukebox
    (out(25, 1, 0), "WWW|WRW|WWW"), // musicBlock
    (out(47, 1, 0), "WWW|BBB|WWW"), // bookshelf
    (out(46, 1, 0), "gng|ngn|gng"), // tnt
    (out(65, 2, 0), "/ /|///|/ /"), // ladder
    (out(323, 1, 0), "WWW|WWW| / "), // sign
    (out(354, 1, 0), "MMM|ueu|www"), // cake
    (out(66, 16, 0), "I I|I/I|I I"), // rail
    (out(27, 6, 0), "G G|G/G|GRG"), // goldenRail
    (out(28, 6, 0), "I I|IpI|IRI"), // detectorRail
    (out(53, 4, 0), "W  |WW |WWW"), // stairsWood
    (out(346, 1, 0), "  /| /s|/ s"), // fishingRod
    (out(67, 4, 0), "C  |CC |CCC"), // stairsStone
    (out(321, 1, 0), "///|/c/|///"), // painting
    (out(322, 1, 0), "HHH|HaH|HHH"), // appleGold
    (out(347, 1, 0), " G |GRG| G "), // clock
    (out(345, 1, 0), " I |IRI| I "), // compass
    (out(358, 1, 0), "PPP|PkP|PPP"), // map
    (out(23, 1, 0), "CCC|CbC|CRC"), // dispenser
    (out(33, 1, 0), "WWW|CIC|CRC"), // pistonBase
    (out(271, 1, 0), "WW|W/| /"), // hatchetWood
    (out(290, 1, 0), "WW| /| /"), // hoeWood
    (out(275, 1, 0), "CC|C/| /"), // hatchetStone
    (out(291, 1, 0), "CC| /| /"), // hoeStone
    (out(258, 1, 0), "II|I/| /"), // hatchetIron
    (out(292, 1, 0), "II| /| /"), // hoeIron
    (out(279, 1, 0), "DD|D/| /"), // hatchetDiamond
    (out(293, 1, 0), "DD| /| /"), // hoeDiamond
    (out(286, 1, 0), "GG|G/| /"), // hatchetGold
    (out(294, 1, 0), "GG| /| /"), // hoeGold
    (out(298, 1, 0), "LLL|L L"), // helmetCloth
    (out(301, 1, 0), "L L|L L"), // bootsCloth
    (out(302, 1, 0), "FFF|F F"), // helmetChain
    (out(305, 1, 0), "F F|F F"), // bootsChain
    (out(306, 1, 0), "III|I I"), // helmetIron
    (out(309, 1, 0), "I I|I I"), // bootsIron
    (out(310, 1, 0), "DDD|D D"), // helmetDiamond
    (out(313, 1, 0), "D D|D D"), // bootsDiamond
    (out(314, 1, 0), "GGG|G G"), // helmetGold
    (out(317, 1, 0), "G G|G G"), // bootsGold
    (out(85, 2, 0), "///|///"), // fence
    (out(324, 1, 0), "WW|WW|WW"), // doorWood
    (out(96, 2, 0), "WWW|WWW"), // trapdoor
    (out(330, 1, 0), "II|II|II"), // doorIron
    (out(281, 4, 0), "W W| W "), // bowl
    (out(328, 1, 0), "I I|III"), // minecart
    (out(333, 1, 0), "W W|WWW"), // boat
    (out(325, 1, 0), "I I| I "), // bucket
    (out(356, 1, 0), "tRt|ooo"), // diode
    (out(355, 1, 0), "ccc|WWW"), // bed
    (out(359, 1, 0), " I|I "), // shears
    (out(58, 1, 0), "WW|WW"), // workbench
    (out(24, 1, 0), "nn|nn"), // sandStone
    (out(80, 1, 0), "zz|zz"), // snow
    (out(82, 1, 0), "yy|yy"), // clay
    (out(45, 1, 0), "rr|rr"), // brick
    (out(89, 1, 0), "dd|dd"), // lightgem
    (out(35, 1, 0), "ss|ss"), // cloth.white
    (out(259, 1, 0), "I | f"), // flintAndSteel
    (out(269, 1, 0), "W|/|/"), // shovelWood
    (out(273, 1, 0), "C|/|/"), // shovelStone
    (out(256, 1, 0), "I|/|/"), // shovelIron
    (out(277, 1, 0), "D|/|/"), // shovelDiamond
    (out(284, 1, 0), "G|/|/"), // shovelGold
    (out(268, 1, 0), "W|W|/"), // swordWood
    (out(272, 1, 0), "C|C|/"), // swordStone
    (out(267, 1, 0), "I|I|/"), // swordIron
    (out(276, 1, 0), "D|D|/"), // swordDiamond
    (out(283, 1, 0), "G|G|/"), // swordGold
    (out(262, 4, 0), "f|/|q"), // arrow
    (out(282, 1, 0), "m|x|v"), // mushroomStew
    (out(282, 1, 0), "x|m|v"), // mushroomStew
    (out(357, 8, 0), "wiw"), // cookie
    (out(339, 3, 0), "hhh"), // paper
    (out(340, 1, 0), "P|P|P"), // book
    (out(44, 3, 3), "CCC"), // stoneSlab.cobble
    (out(44, 3, 0), "ooo"), // stoneSlab.stone
    (out(44, 3, 1), "NNN"), // stoneSlab.sand
    (out(44, 3, 2), "WWW"), // stoneSlab.wood
    (out(297, 1, 0), "www"), // bread
    (out(280, 4, 0), "W|W"), // stick
    (out(50, 4, 0), "K|/"), // torch
    (out(50, 4, 0), "j|/"), // torch
    (out(91, 1, 0), "U|T"), // litpumpkin
    (out(342, 1, 0), "E|V"), // minecartChest
    (out(343, 1, 0), "O|V"), // minecartFurnace
    (out(69, 1, 0), "/|C"), // lever
    (out(76, 1, 0), "R|/"), // notGate
    (out(77, 1, 0), "o|o"), // button
    (out(70, 1, 0), "oo"), // pressurePlate
    (out(72, 1, 0), "WW"), // pressurePlate
    (out(29, 1, 0), "S|Y"), // pistonStickyBase
    (out(266, 9, 0), "H"), // ingotGold
    (out(265, 9, 0), "J"), // ingotIron
    (out(264, 9, 0), "Q"), // emerald
    (out(351, 9, 4), "Z"), // dyePowder.blue
    (out(353, 1, 0), "h"), // sugar
    (out(5, 4, 0), "X"), // wood
];

const SHAPELESS: &[(ItemStack, &[(i16, i16)])] = &[
    (out(351, 4, 13), &[(351, 4), (351, 1), (351, 1), (351, 15)]), // dyePowder.magenta
    (out(351, 3, 7), &[(351, 0), (351, 15), (351, 15)]), // dyePowder.silver
    (out(351, 3, 13), &[(351, 4), (351, 1), (351, 9)]), // dyePowder.magenta
    (out(35, 1, 15), &[(351, 0), (35, 0)]), // cloth.black
    (out(35, 1, 14), &[(351, 1), (35, 0)]), // cloth.red
    (out(35, 1, 13), &[(351, 2), (35, 0)]), // cloth.green
    (out(35, 1, 12), &[(351, 3), (35, 0)]), // cloth.brown
    (out(35, 1, 11), &[(351, 4), (35, 0)]), // cloth.blue
    (out(35, 1, 10), &[(351, 5), (35, 0)]), // cloth.purple
    (out(35, 1, 9), &[(351, 6), (35, 0)]), // cloth.cyan
    (out(35, 1, 8), &[(351, 7), (35, 0)]), // cloth.silver
    (out(35, 1, 7), &[(351, 8), (35, 0)]), // cloth.gray
    (out(35, 1, 6), &[(351, 9), (35, 0)]), // cloth.pink
    (out(35, 1, 5), &[(351, 10), (35, 0)]), // cloth.lime
    (out(35, 1, 4), &[(351, 11), (35, 0)]), // cloth.yellow
    (out(35, 1, 3), &[(351, 12), (35, 0)]), // cloth.lightBlue
    (out(35, 1, 2), &[(351, 13), (35, 0)]), // cloth.magenta
    (out(35, 1, 1), &[(351, 14), (35, 0)]), // cloth.orange
    (out(35, 1, 0), &[(351, 15), (35, 0)]), // cloth.white
    (out(351, 2, 9), &[(351, 1), (351, 15)]), // dyePowder.pink
    (out(351, 2, 14), &[(351, 1), (351, 11)]), // dyePowder.orange
    (out(351, 2, 10), &[(351, 2), (351, 15)]), // dyePowder.lime
    (out(351, 2, 8), &[(351, 0), (351, 15)]), // dyePowder.gray
    (out(351, 2, 7), &[(351, 8), (351, 15)]), // dyePowder.silver
    (out(351, 2, 12), &[(351, 4), (351, 15)]), // dyePowder.lightBlue
    (out(351, 2, 6), &[(351, 4), (351, 2)]), // dyePowder.cyan
    (out(351, 2, 5), &[(351, 4), (351, 1)]), // dyePowder.purple
    (out(351, 2, 13), &[(351, 5), (351, 9)]), // dyePowder.magenta
    (out(351, 2, 11), &[(37, 0)]), // dyePowder.yellow
    (out(351, 2, 1), &[(38, 0)]), // dyePowder.red
    (out(351, 3, 15), &[(352, 0)]), // dyePowder.white
];

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    /// `cells` row by row, `width` cells per row.
    Shaped { width: usize, cells: Vec<Option<(i16, i16)>> },
    Shapeless(Vec<(i16, i16)>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Recipe { pub output: ItemStack, pub pattern: Pattern }

fn accepts(want: (i16, i16), have: &ItemStack) -> bool { want.0 == have.id && (want.1 == ANY || want.1 == have.damage) }

impl Recipe {
    pub fn matches(&self, grid: &Grid) -> bool {
        match &self.pattern {
            Pattern::Shaped { width, cells } => grid.trimmed().is_some_and(|(x0, y0, w, h)| {
                // Every pattern fills its own bounding box, so the filled part of the grid must have the same size.
                let fits = |mirror: bool| {
                    (0..w * h).all(|i| {
                        let (x, y) = (i % w, i / w);
                        let want = cells[y * w + if mirror { w - 1 - x } else { x }];
                        match (want, grid.0[y0 + y][x0 + x]) {
                            (None, None) => true,
                            (Some(want), Some(have)) => accepts(want, &have),
                            _ => false,
                        }
                    })
                };
                w == *width && w * h == cells.len() && (fits(true) || fits(false))
            }),
            Pattern::Shapeless(parts) => {
                let mut left = parts.clone();
                grid.0.iter().flatten().flatten().all(|have| {
                    left.iter().position(|&want| accepts(want, have)).map(|i| left.remove(i)).is_some()
                }) && left.is_empty()
            }
        }
    }
}

/// Crafting input as a 3x3 square; a 2x2 grid uses its top left corner.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Grid(pub [[Option<ItemStack>; 3]; 3]);

impl Grid {
    /// `cells` row by row, `width` cells per row.
    pub fn new(cells: &[Option<ItemStack>], width: usize) -> Self {
        let mut grid = Self::default();
        for (i, cell) in cells.iter().enumerate() { grid.0[i / width][i % width] = *cell; }
        grid
    }

    /// (x, y, width, height) of the smallest box holding every filled cell.
    fn trimmed(&self) -> Option<(usize, usize, usize, usize)> {
        let columns: Vec<usize> = (0..3).filter(|&x| (0..3).any(|y| self.0[y][x].is_some())).collect();
        let rows: Vec<usize> = (0..3).filter(|&y| self.0[y].iter().any(Option::is_some)).collect();
        let (x0, y0) = (*columns.first()?, *rows.first()?);
        Some((x0, y0, columns.last()? - x0 + 1, rows.last()? - y0 + 1))
    }
}

/// All recipes in the order the game tries them.
pub fn recipes() -> &'static [Recipe] {
    static BOOK: OnceLock<Vec<Recipe>> = OnceLock::new();
    BOOK.get_or_init(|| {
        let letter = |c: char| LEGEND.iter().find(|l| l.0 == c).map(|&(_, id, damage)| (id, damage));
        let shaped = SHAPED.iter().map(|&(output, rows)| Recipe {
            output,
            pattern: Pattern::Shaped {
                width: rows.split('|').next().map_or(0, str::len),
                cells: rows.chars().filter(|&c| c != '|').map(letter).collect(),
            },
        });
        let shapeless = SHAPELESS.iter().map(|&(output, parts)| Recipe { output, pattern: Pattern::Shapeless(parts.to_vec()) });
        shaped.chain(shapeless).collect()
    })
}

/// What a crafting grid makes. `cells` row by row, `width` 2 or 3 cells per row.
pub fn craft(cells: &[Option<ItemStack>], width: usize) -> Option<ItemStack> {
    let grid = Grid::new(cells, width);
    recipes().iter().find(|r| r.matches(&grid)).map(|r| r.output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hoe_works_mirrored_and_in_any_corner() {
        let (p, s) = (Some(ItemStack::new(5, 1, 0)), Some(ItemStack::one(280)));
        assert_eq!(craft(&[p, p, None, s, None, None, s, None, None], 3), Some(ItemStack::one(290)));
        assert_eq!(craft(&[None, p, p, None, None, s, None, None, s], 3), Some(ItemStack::one(290)));
        assert_eq!(craft(&[None, p, p, None, s, None, None, s, None], 3), Some(ItemStack::one(290)));
        assert_eq!(craft(&[p, p, None, s, None, None, None, s, None], 3), None);
    }
}
