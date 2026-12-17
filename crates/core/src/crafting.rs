use crate::items::ItemStack;

#[derive(Debug, Clone)]
pub struct Recipe {
    pub pattern: Vec<Option<(u16, i16)>>, // (id, dmg). dmg -1 = any
    pub width: usize,
    pub height: usize,
    pub out: ItemStack,
    pub shapeless: bool,
}

pub fn recipe_book() -> Vec<Recipe> {
    let mut v = Vec::new();
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),None,Some((280,0)),None,None,Some((280,0)),None], width:3, height:3, out:ItemStack::new(270,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((4,-1)),Some((4,-1)),Some((4,-1)),None,Some((280,0)),None,None,Some((280,0)),None], width:3, height:3, out:ItemStack::new(274,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),Some((265,0)),Some((265,0)),None,Some((280,0)),None,None,Some((280,0)),None], width:3, height:3, out:ItemStack::new(257,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((264,0)),Some((264,0)),Some((264,0)),None,Some((280,0)),None,None,Some((280,0)),None], width:3, height:3, out:ItemStack::new(278,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),Some((266,0)),Some((266,0)),None,Some((280,0)),None,None,Some((280,0)),None], width:3, height:3, out:ItemStack::new(285,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![None,Some((280,0)),Some((287,0)),Some((280,0)),None,Some((287,0)),None,Some((280,0)),Some((287,0))], width:3, height:3, out:ItemStack::new(261,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0))], width:3, height:3, out:ItemStack::new(41,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0))], width:3, height:3, out:ItemStack::new(42,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0))], width:3, height:3, out:ItemStack::new(57,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((351,4)),Some((351,4)),Some((351,4)),Some((351,4)),Some((351,4)),Some((351,4)),Some((351,4)),Some((351,4)),Some((351,4))], width:3, height:3, out:ItemStack::new(22,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1)),None,Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1))], width:3, height:3, out:ItemStack::new(54,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((4,-1)),Some((4,-1)),Some((4,-1)),Some((4,-1)),None,Some((4,-1)),Some((4,-1)),Some((4,-1)),Some((4,-1))], width:3, height:3, out:ItemStack::new(61,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((334,0)),None,Some((334,0)),Some((334,0)),Some((334,0)),Some((334,0)),Some((334,0)),Some((334,0)),Some((334,0))], width:3, height:3, out:ItemStack::new(299,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((334,0)),Some((334,0)),Some((334,0)),Some((334,0)),None,Some((334,0)),Some((334,0)),None,Some((334,0))], width:3, height:3, out:ItemStack::new(300,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((51,-1)),None,Some((51,-1)),Some((51,-1)),Some((51,-1)),Some((51,-1)),Some((51,-1)),Some((51,-1)),Some((51,-1))], width:3, height:3, out:ItemStack::new(303,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((51,-1)),Some((51,-1)),Some((51,-1)),Some((51,-1)),None,Some((51,-1)),Some((51,-1)),None,Some((51,-1))], width:3, height:3, out:ItemStack::new(304,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),None,Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0))], width:3, height:3, out:ItemStack::new(307,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),None,Some((265,0)),Some((265,0)),None,Some((265,0))], width:3, height:3, out:ItemStack::new(308,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((264,0)),None,Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0))], width:3, height:3, out:ItemStack::new(311,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0)),None,Some((264,0)),Some((264,0)),None,Some((264,0))], width:3, height:3, out:ItemStack::new(312,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),None,Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0))], width:3, height:3, out:ItemStack::new(315,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0)),None,Some((266,0)),Some((266,0)),None,Some((266,0))], width:3, height:3, out:ItemStack::new(316,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((264,0)),Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1))], width:3, height:3, out:ItemStack::new(84,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((331,0)),Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1))], width:3, height:3, out:ItemStack::new(25,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((340,0)),Some((340,0)),Some((340,0)),Some((5,-1)),Some((5,-1)),Some((5,-1))], width:3, height:3, out:ItemStack::new(47,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((289,0)),Some((12,-1)),Some((289,0)),Some((12,-1)),Some((289,0)),Some((12,-1)),Some((289,0)),Some((12,-1)),Some((289,0))], width:3, height:3, out:ItemStack::new(46,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((280,0)),None,Some((280,0)),Some((280,0)),Some((280,0)),Some((280,0)),Some((280,0)),None,Some((280,0))], width:3, height:3, out:ItemStack::new(65,2,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1)),None,Some((280,0)),None], width:3, height:3, out:ItemStack::new(323,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((335,0)),Some((335,0)),Some((335,0)),Some((353,0)),Some((344,0)),Some((353,0)),Some((296,0)),Some((296,0)),Some((296,0))], width:3, height:3, out:ItemStack::new(354,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),None,Some((265,0)),Some((265,0)),Some((280,0)),Some((265,0)),Some((265,0)),None,Some((265,0))], width:3, height:3, out:ItemStack::new(66,16,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),None,Some((266,0)),Some((266,0)),Some((280,0)),Some((266,0)),Some((266,0)),Some((331,0)),Some((266,0))], width:3, height:3, out:ItemStack::new(27,6,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),None,Some((265,0)),Some((265,0)),Some((70,-1)),Some((265,0)),Some((265,0)),Some((331,0)),Some((265,0))], width:3, height:3, out:ItemStack::new(28,6,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),None,None,Some((5,-1)),Some((5,-1)),None,Some((5,-1)),Some((5,-1)),Some((5,-1))], width:3, height:3, out:ItemStack::new(53,4,0), shapeless:false});
    v.push(Recipe{pattern:vec![None,None,Some((280,0)),None,Some((280,0)),Some((287,0)),Some((280,0)),None,Some((287,0))], width:3, height:3, out:ItemStack::new(346,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((4,-1)),None,None,Some((4,-1)),Some((4,-1)),None,Some((4,-1)),Some((4,-1)),Some((4,-1))], width:3, height:3, out:ItemStack::new(67,4,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((280,0)),Some((280,0)),Some((280,0)),Some((280,0)),Some((35,-1)),Some((280,0)),Some((280,0)),Some((280,0)),Some((280,0))], width:3, height:3, out:ItemStack::new(321,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((41,-1)),Some((41,-1)),Some((41,-1)),Some((41,-1)),Some((260,0)),Some((41,-1)),Some((41,-1)),Some((41,-1)),Some((41,-1))], width:3, height:3, out:ItemStack::new(322,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![None,Some((266,0)),None,Some((266,0)),Some((331,0)),Some((266,0)),None,Some((266,0)),None], width:3, height:3, out:ItemStack::new(347,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![None,Some((265,0)),None,Some((265,0)),Some((331,0)),Some((265,0)),None,Some((265,0)),None], width:3, height:3, out:ItemStack::new(345,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((339,0)),Some((339,0)),Some((339,0)),Some((339,0)),Some((345,0)),Some((339,0)),Some((339,0)),Some((339,0)),Some((339,0))], width:3, height:3, out:ItemStack::new(358,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((4,-1)),Some((4,-1)),Some((4,-1)),Some((4,-1)),Some((261,0)),Some((4,-1)),Some((4,-1)),Some((331,0)),Some((4,-1))], width:3, height:3, out:ItemStack::new(23,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((4,-1)),Some((265,0)),Some((4,-1)),Some((4,-1)),Some((331,0)),Some((4,-1))], width:3, height:3, out:ItemStack::new(33,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((280,0)),None,Some((280,0))], width:2, height:3, out:ItemStack::new(271,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),None,Some((280,0)),None,Some((280,0))], width:2, height:3, out:ItemStack::new(290,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((4,-1)),Some((4,-1)),Some((4,-1)),Some((280,0)),None,Some((280,0))], width:2, height:3, out:ItemStack::new(275,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((4,-1)),Some((4,-1)),None,Some((280,0)),None,Some((280,0))], width:2, height:3, out:ItemStack::new(291,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),Some((265,0)),Some((265,0)),Some((280,0)),None,Some((280,0))], width:2, height:3, out:ItemStack::new(258,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),Some((265,0)),None,Some((280,0)),None,Some((280,0))], width:2, height:3, out:ItemStack::new(292,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((264,0)),Some((264,0)),Some((264,0)),Some((280,0)),None,Some((280,0))], width:2, height:3, out:ItemStack::new(279,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((264,0)),Some((264,0)),None,Some((280,0)),None,Some((280,0))], width:2, height:3, out:ItemStack::new(293,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),Some((266,0)),Some((266,0)),Some((280,0)),None,Some((280,0))], width:2, height:3, out:ItemStack::new(286,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),Some((266,0)),None,Some((280,0)),None,Some((280,0))], width:2, height:3, out:ItemStack::new(294,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((334,0)),Some((334,0)),Some((334,0)),Some((334,0)),None,Some((334,0))], width:3, height:2, out:ItemStack::new(298,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((334,0)),None,Some((334,0)),Some((334,0)),None,Some((334,0))], width:3, height:2, out:ItemStack::new(301,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((51,-1)),Some((51,-1)),Some((51,-1)),Some((51,-1)),None,Some((51,-1))], width:3, height:2, out:ItemStack::new(302,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((51,-1)),None,Some((51,-1)),Some((51,-1)),None,Some((51,-1))], width:3, height:2, out:ItemStack::new(305,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),None,Some((265,0))], width:3, height:2, out:ItemStack::new(306,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),None,Some((265,0)),Some((265,0)),None,Some((265,0))], width:3, height:2, out:ItemStack::new(309,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((264,0)),Some((264,0)),Some((264,0)),Some((264,0)),None,Some((264,0))], width:3, height:2, out:ItemStack::new(310,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((264,0)),None,Some((264,0)),Some((264,0)),None,Some((264,0))], width:3, height:2, out:ItemStack::new(313,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),Some((266,0)),Some((266,0)),Some((266,0)),None,Some((266,0))], width:3, height:2, out:ItemStack::new(314,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),None,Some((266,0)),Some((266,0)),None,Some((266,0))], width:3, height:2, out:ItemStack::new(317,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((280,0)),Some((280,0)),Some((280,0)),Some((280,0)),Some((280,0)),Some((280,0))], width:3, height:2, out:ItemStack::new(85,2,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1))], width:2, height:3, out:ItemStack::new(324,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1))], width:3, height:2, out:ItemStack::new(96,2,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0))], width:2, height:3, out:ItemStack::new(330,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),None,Some((5,-1)),None,Some((5,-1)),None], width:3, height:2, out:ItemStack::new(281,4,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),None,Some((265,0)),Some((265,0)),Some((265,0)),Some((265,0))], width:3, height:2, out:ItemStack::new(328,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),None,Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1))], width:3, height:2, out:ItemStack::new(333,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),None,Some((265,0)),None,Some((265,0)),None], width:3, height:2, out:ItemStack::new(325,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((76,-1)),Some((331,0)),Some((76,-1)),Some((1,-1)),Some((1,-1)),Some((1,-1))], width:3, height:2, out:ItemStack::new(356,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((35,-1)),Some((35,-1)),Some((35,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1))], width:3, height:2, out:ItemStack::new(355,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![None,Some((265,0)),Some((265,0)),None], width:2, height:2, out:ItemStack::new(359,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1)),Some((5,-1))], width:2, height:2, out:ItemStack::new(58,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((12,-1)),Some((12,-1)),Some((12,-1)),Some((12,-1))], width:2, height:2, out:ItemStack::new(24,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((332,0)),Some((332,0)),Some((332,0)),Some((332,0))], width:2, height:2, out:ItemStack::new(80,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((337,0)),Some((337,0)),Some((337,0)),Some((337,0))], width:2, height:2, out:ItemStack::new(82,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((336,0)),Some((336,0)),Some((336,0)),Some((336,0))], width:2, height:2, out:ItemStack::new(45,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((348,0)),Some((348,0)),Some((348,0)),Some((348,0))], width:2, height:2, out:ItemStack::new(89,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((287,0)),Some((287,0)),Some((287,0)),Some((287,0))], width:2, height:2, out:ItemStack::new(35,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),None,None,Some((318,0))], width:2, height:2, out:ItemStack::new(259,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((280,0)),Some((280,0))], width:1, height:3, out:ItemStack::new(269,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((4,-1)),Some((280,0)),Some((280,0))], width:1, height:3, out:ItemStack::new(273,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),Some((280,0)),Some((280,0))], width:1, height:3, out:ItemStack::new(256,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((264,0)),Some((280,0)),Some((280,0))], width:1, height:3, out:ItemStack::new(277,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),Some((280,0)),Some((280,0))], width:1, height:3, out:ItemStack::new(284,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((280,0))], width:1, height:3, out:ItemStack::new(268,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((4,-1)),Some((4,-1)),Some((280,0))], width:1, height:3, out:ItemStack::new(272,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((265,0)),Some((265,0)),Some((280,0))], width:1, height:3, out:ItemStack::new(267,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((264,0)),Some((264,0)),Some((280,0))], width:1, height:3, out:ItemStack::new(276,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((266,0)),Some((266,0)),Some((280,0))], width:1, height:3, out:ItemStack::new(283,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((318,0)),Some((280,0)),Some((288,0))], width:1, height:3, out:ItemStack::new(262,4,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((40,-1)),Some((39,-1)),Some((281,0))], width:1, height:3, out:ItemStack::new(282,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((39,-1)),Some((40,-1)),Some((281,0))], width:1, height:3, out:ItemStack::new(282,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((296,0)),Some((351,3)),Some((296,0))], width:3, height:1, out:ItemStack::new(357,8,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((338,0)),Some((338,0)),Some((338,0))], width:3, height:1, out:ItemStack::new(339,3,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((339,0)),Some((339,0)),Some((339,0))], width:1, height:3, out:ItemStack::new(340,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((4,-1)),Some((4,-1)),Some((4,-1))], width:3, height:1, out:ItemStack::new(44,3,3), shapeless:false});
    v.push(Recipe{pattern:vec![Some((1,-1)),Some((1,-1)),Some((1,-1))], width:3, height:1, out:ItemStack::new(44,3,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((24,-1)),Some((24,-1)),Some((24,-1))], width:3, height:1, out:ItemStack::new(44,3,1), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1)),Some((5,-1))], width:3, height:1, out:ItemStack::new(44,3,2), shapeless:false});
    v.push(Recipe{pattern:vec![Some((296,0)),Some((296,0)),Some((296,0))], width:3, height:1, out:ItemStack::new(297,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1))], width:1, height:2, out:ItemStack::new(280,4,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((263,0)),Some((280,0))], width:1, height:2, out:ItemStack::new(50,4,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((263,1)),Some((280,0))], width:1, height:2, out:ItemStack::new(50,4,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((86,-1)),Some((50,-1))], width:1, height:2, out:ItemStack::new(91,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((54,-1)),Some((328,0))], width:1, height:2, out:ItemStack::new(342,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((61,-1)),Some((328,0))], width:1, height:2, out:ItemStack::new(343,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((280,0)),Some((4,-1))], width:1, height:2, out:ItemStack::new(69,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((331,0)),Some((280,0))], width:1, height:2, out:ItemStack::new(76,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((1,-1)),Some((1,-1))], width:1, height:2, out:ItemStack::new(77,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((1,-1)),Some((1,-1))], width:2, height:1, out:ItemStack::new(70,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((5,-1)),Some((5,-1))], width:2, height:1, out:ItemStack::new(72,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((341,0)),Some((33,-1))], width:1, height:2, out:ItemStack::new(29,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((41,-1))], width:1, height:1, out:ItemStack::new(266,9,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((42,-1))], width:1, height:1, out:ItemStack::new(265,9,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((57,-1))], width:1, height:1, out:ItemStack::new(264,9,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((22,-1))], width:1, height:1, out:ItemStack::new(351,9,4), shapeless:false});
    v.push(Recipe{pattern:vec![Some((338,0))], width:1, height:1, out:ItemStack::new(353,1,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((17,-1))], width:1, height:1, out:ItemStack::new(5,4,0), shapeless:false});
    v.push(Recipe{pattern:vec![Some((351,4)),Some((351,1)),Some((351,1)),Some((351,15))], width:4, height:1, out:ItemStack::new(351,4,13), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,0)),Some((351,15)),Some((351,15))], width:3, height:1, out:ItemStack::new(351,3,7), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,4)),Some((351,1)),Some((351,9))], width:3, height:1, out:ItemStack::new(351,3,13), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,0)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,15), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,1)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,14), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,2)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,13), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,3)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,12), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,4)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,11), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,5)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,10), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,6)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,9), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,7)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,8), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,8)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,7), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,9)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,6), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,10)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,5), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,11)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,4), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,12)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,3), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,13)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,2), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,14)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,1), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,15)),Some((35,0))], width:2, height:1, out:ItemStack::new(35,1,0), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,1)),Some((351,15))], width:2, height:1, out:ItemStack::new(351,2,9), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,1)),Some((351,11))], width:2, height:1, out:ItemStack::new(351,2,14), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,2)),Some((351,15))], width:2, height:1, out:ItemStack::new(351,2,10), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,0)),Some((351,15))], width:2, height:1, out:ItemStack::new(351,2,8), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,8)),Some((351,15))], width:2, height:1, out:ItemStack::new(351,2,7), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,4)),Some((351,15))], width:2, height:1, out:ItemStack::new(351,2,12), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,4)),Some((351,2))], width:2, height:1, out:ItemStack::new(351,2,6), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,4)),Some((351,1))], width:2, height:1, out:ItemStack::new(351,2,5), shapeless:true});
    v.push(Recipe{pattern:vec![Some((351,5)),Some((351,9))], width:2, height:1, out:ItemStack::new(351,2,13), shapeless:true});
    v.push(Recipe{pattern:vec![Some((37,0))], width:1, height:1, out:ItemStack::new(351,2,11), shapeless:true});
    v.push(Recipe{pattern:vec![Some((38,0))], width:1, height:1, out:ItemStack::new(351,2,1), shapeless:true});
    v.push(Recipe{pattern:vec![Some((352,0))], width:1, height:1, out:ItemStack::new(351,3,15), shapeless:true});
    v
}

fn normalize(grid: &[Option<(u16,i16)>], w:usize, h:usize) -> (Vec<Option<(u16,i16)>>,usize,usize) {
    let mut min_x=w; let mut min_y=h; let mut max_x=0; let mut max_y=0; let mut any=false;
    for y in 0..h { for x in 0..w { if grid[y*w+x].is_some() { any=true; min_x=min_x.min(x); min_y=min_y.min(y); max_x=max_x.max(x); max_y=max_y.max(y); } } }
    if !any { return (vec![],0,0); }
    let nw=max_x-min_x+1; let nh=max_y-min_y+1;
    let mut out=vec![None;nw*nh];
    for y in 0..nh { for x in 0..nw { out[y*nw+x]=grid[(min_y+y)*w + (min_x+x)]; } }
    (out,nw,nh)
}

fn ing_matches(recipe: (u16,i16), got: (u16,i16)) -> bool {
    recipe.0 == got.0 && (recipe.1 < 0 || recipe.1 == got.1)
}

fn pattern_matches(recipe: &[Option<(u16,i16)>], grid: &[Option<(u16,i16)>]) -> bool {
    if recipe.len() != grid.len() { return false; }
    for (r,g) in recipe.iter().zip(grid.iter()) {
        match (r,g) {
            (None,None) => {}
            (Some(rr), Some(gg)) => if !ing_matches(*rr,*gg) { return false; },
            _ => return false,
        }
    }
    true
}

pub fn craft(grid:&[Option<u16>], w:usize, h:usize) -> Option<ItemStack> {
    let g2: Vec<Option<(u16,i16)>> = grid.iter().map(|x| x.map(|id| (id, 0i16))).collect();
    craft_dmg(&g2, w, h)
}

pub fn craft_dmg(grid:&[Option<(u16,i16)>], w:usize, h:usize) -> Option<ItemStack> {
    let (ng,nw,nh)=normalize(grid,w,h);
    if ng.is_empty() { return None; }
    for r in recipe_book() {
        if r.shapeless {
            let mut a: Vec<(u16,i16)> = ng.iter().filter_map(|x| *x).collect();
            let mut b: Vec<(u16,i16)> = r.pattern.iter().filter_map(|x| *x).collect();
            // match shapeless with wildcard damage: try to assign each recipe ingredient to a grid item
            if a.len() != b.len() { continue; }
            let mut used = vec![false; a.len()];
            let mut ok = true;
            // sort for determinism (wildcards last)
            b.sort_by_key(|x| (x.0, x.1));
            a.sort_by_key(|x| (x.0, x.1));
            // greedy with wildcard support
            let mut used2 = vec![false; a.len()];
            let mut all_ok = true;
            for need in &b {
                let mut found = false;
                for (i,got) in a.iter().enumerate() {
                    if !used2[i] && ing_matches(*need, *got) { used2[i]=true; found=true; break; }
                }
                if !found { all_ok=false; break; }
            }
            if all_ok { return Some(r.out); }
        } else {
            if r.width==nw && r.height==nh && pattern_matches(&r.pattern, &ng) { return Some(r.out); }
            // try mirrored
            if r.width==nw && r.height==nh {
                let mut mirrored = vec![None; r.pattern.len()];
                for y in 0..r.height { for x in 0..r.width { mirrored[y*r.width + (r.width-1-x)] = r.pattern[y*r.width + x]; } }
                if pattern_matches(&mirrored, &ng) { return Some(r.out); }
            }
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
