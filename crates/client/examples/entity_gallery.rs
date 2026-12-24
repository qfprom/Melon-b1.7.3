//! Draws a row of everything `entity_render` can draw and writes a PNG, without a window:
//! `entity_gallery out.png [held item id]`. The picture contains Beta textures: do not commit it.

#[path = "../src/entity_render/mod.rs"]
#[allow(dead_code, unused_imports)]
mod entity_render;
#[path = "../src/render/mod.rs"]
#[allow(dead_code, unused_imports)]
mod render;

use entity_render::living::{Living, Mob, Player, Wolf};
use entity_render::{hand, item, living, objects, tiles, Canvas, Font, Span, Surroundings, View};
use render::{jar::Archive, mat, Renderer};

struct Floor;

impl Surroundings for Floor {
    fn carries_shadow(&self, _: i32, y: i32, _: i32) -> bool {
        y == -1
    }
    fn light_level(&self, _: i32, _: i32, _: i32) -> i32 {
        15
    }
    fn brightness(&self, _: i32, _: i32, _: i32) -> f32 {
        1.0
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("usage: entity_gallery out.png [held item id]");
    let held = args.next().map(|id| item::Stack::new(id.parse().expect("item id"), 0));
    let jar = Archive::open_default().expect("Beta jar not found");
    let chars = String::from_utf8(jar.read("font.txt").unwrap()).unwrap();
    let font = Font::new(&jar.image(entity_render::text::FONT_SHEET).unwrap(), &chars);

    let (w, h) = (1280, 720);
    let mut r = Renderer::new_offscreen(w, h);
    // fire replaces the jar's placeholder tile and needs a moment to grow
    let mut animated = render::scene::Scene::new(&mut r, 0);
    (0..40).for_each(|_| animated.tick_textures(&mut r, None));
    r.begin_frame([0.5, 0.7, 1.0, 1.0]);
    let view = View { partial: 1.0, yaw: 180.0, pitch: 12.0, camera: [0.0, 4.2, 11.0], viewer: [0.0, 4.2, 11.0], shadows: true, third_person: false };
    let rotation = mat::Mat::identity().rotate(view.pitch, 1.0, 0.0, 0.0).rotate(view.yaw + 180.0, 0.0, 1.0, 0.0);
    let projection = mat::perspective(70.0, w as f32 / h as f32, 0.05, 200.0);
    r.set_camera(&projection, &rotation.0);

    let mut c = Canvas::new();
    let base = Living { body_yaw: Span::still(25.0), head_yaw: Span::still(5.0), limb: 3.0, limb_speed: Span::still(0.5), age: 30, ..Living::default() };
    let iron = |id| Some(item::Stack::new(id, 0));
    let mobs: Vec<Living> = vec![
        Living {
            held: Some(item::Stack::new(276, 0)),
            label: Some("Player".into()),
            mob: Mob::Player(Player { armor: [iron(309), iron(312), iron(307), None], ..Player::default() }),
            ..base.clone()
        },
        Living {
            hurt_time: 5,
            held: Some(item::Stack::new(1, 0)),
            mob: Mob::Player(Player { sneaking: true, armor: [None, None, None, iron(86)], ..Player::default() }),
            ..base.clone()
        },
        Living { mob: Mob::Pig { saddled: true }, ..base.clone() },
        Living { mob: Mob::Sheep { wool: 14, sheared: false }, ..base.clone() },
        Living { mob: Mob::Cow, ..base.clone() },
        Living { mob: Mob::Wolf(Wolf { tame: true, health: 20, sitting: true, ..Wolf::default() }), ..base.clone() },
        Living { mob: Mob::Chicken { flap: Span::still(1.0), spread: Span::still(0.5) }, ..base.clone() },
        Living { mob: Mob::Creeper { charged: true, fuse: Span::still(0) }, ..base.clone() },
        Living { held: Some(item::Stack::new(261, 0)), mob: Mob::Skeleton, ..base.clone() },
        Living { burning: true, mob: Mob::Zombie, ..base.clone() },
        Living { mob: Mob::Spider, light: 0.4, ..base.clone() },
        Living { mob: Mob::Slime { size: 2, squish: Span::still(0.0) }, ..base.clone() },
        Living { mob: Mob::Squid { tilt: Span::still(0.0), spin: Span::still(0.0), tentacles: Span::still(0.4) }, ..base.clone() },
    ];
    for (i, mut mob) in mobs.into_iter().enumerate() {
        let (row, column) = (i / 7, i % 7);
        mob.pos = Span::still([column as f64 * 2.3 - 6.9, 0.0, 3.0 - row as f64 * 3.5]);
        living::draw(&mut c, &view, &Floor, &font, &mob);
    }

    let body = |x: f64, y: f64, z: f64| objects::Body { pos: Span::still([x, y, z]), yaw: Span::still(30.0), ..objects::Body::default() };
    for (i, id) in [3, 6, 264, 50, 53, 54].into_iter().enumerate() {
        let stack = item::Stack { id, damage: 0, count: 6 };
        let e = objects::DroppedItem { body: objects::Body { height: 0.25, ..body(i as f64 * 1.1 - 3.0, 0.125, 6.0) }, stack, age: 20, phase: 1.0 };
        objects::dropped_item(&mut c, &view, &Floor, &e);
    }
    objects::boat(&mut c, &view, &Floor, &body(-6.0, 0.3, -4.0), objects::Rocking::default());
    objects::minecart(&mut c, &view, &Floor, &body(-3.5, 0.35, -4.0), objects::CartKind::Chest, objects::Rocking::default(), None);
    objects::primed_tnt(&mut c, &view, &Floor, &body(-1.0, 0.49, -4.0), 31);
    objects::arrow(&mut c, &view, &objects::Body { pitch: Span::still(20.0), ..body(0.5, 1.0, -4.0) }, 0);
    let flat = |x, y| objects::Body { yaw: Span::still(180.0), ..body(x, y, -6.0) };
    objects::painting(&mut c, &view, &Floor, &flat(7.0, 3.0), 23, 2);
    let lines = ["Hello".into(), "world".into(), String::new(), "> <".into()];
    tiles::sign(&mut c, &view, &font, &tiles::Sign { pos: [2, 0, -5], post: true, lines, light: 1.0, ..tiles::Sign::default() });
    let pig = Living { mob: Mob::Pig { saddled: false }, ..Living::default() };
    tiles::spawner(&mut c, &view, [4, 0, -5], Span::still(3.0), 1.0, &pig);
    c.present(&mut r, false);

    r.clear_depth();
    r.set_camera(&projection, &mat::IDENTITY);
    let map = hand::MapView { name: "map_0".into(), markers: vec![hand::MapMarker { icon: 0, x: 10, z: -20, turn: 4 }] };
    if held.is_some_and(|s| s.id == hand::MAP) {
        let cells: Vec<u8> = (0..16384).map(|i: i32| ((i % 128 / 10 + i / 1280) % 14 * 4 + i % 3) as u8).collect();
        let mut img = render::jar::Image::new(128, 128);
        img.rgba = hand::map_pixels(&cells, false);
        r.set_texture(hand::MAP_TEXTURE, &img);
    }
    let mut c = Canvas::new();
    hand::draw(&mut c, 1.0, &hand::Hand { item: held, pitch: 12.0, yaw: view.yaw, map: Some(map), ..hand::Hand::default() }, &font);
    c.present(&mut r, false);
    r.end_frame();
    r.save_png(&out).expect("write png");
}
