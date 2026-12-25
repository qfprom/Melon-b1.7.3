//! Draws the logo of the start as `main` does, offscreen: `logo_probe GAME_FOLDER WIDTH HEIGHT OUT.png`.
//! The picture contains a Beta texture: do not commit it.

use melon_client::options::OptionsFile;
use melon_client::painter::show_splash;
use melon_client::render::Renderer;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, width, height, out] = args.as_slice() else { panic!("usage: logo_probe GAME_FOLDER WIDTH HEIGHT OUT.png") };
    let (width, height): (i32, i32) = (width.parse().expect("width"), height.parse().expect("height"));
    let dir = std::path::Path::new(dir);
    let mut surface = Renderer::new_offscreen(width as u32, height as u32);
    show_splash(&mut surface, dir, &OptionsFile::new(dir).load(), (width, height));
    surface.save_png(out).expect("the picture was not written");
}
