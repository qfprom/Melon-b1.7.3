//! Draws a few batches without a window and writes a PNG: `render_batches out.png [scene_w scene_h]`.
//! With a scene size, the 3D part is rendered at that size and scaled up under a native-size GUI.

#[path = "../src/render/mod.rs"]
#[allow(dead_code)]
mod render;

use render::{mat, Batch, Blend, Renderer, SceneCamera, State, Vertex};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "render_batches.png".into());
    let mut r = Renderer::new_offscreen(640, 480);
    let size: Vec<u32> = std::env::args().skip(2).filter_map(|a| a.parse().ok()).collect();
    if let [w, h] = size[..] {
        r.set_scene_size(Some((w, h)));
    }
    r.begin_frame([0.5, 0.7, 1.0, 1.0]);

    let view = mat::Mat::identity().rotate(30.0, 1.0, 0.0, 0.0).translate(0.0, -1.5, -3.0);
    let projection = mat::perspective(70.0, 640.0 / 480.0, 0.05, 100.0);
    r.set_scene_camera(SceneCamera { projection, view: view.0, eye: [0.0; 3] });
    let mut ground = Batch::new("terrain.png");
    let v = |x: f32, z: f32, u: f32, t: f32| Vertex { pos: [x, 0.0, z], uv: [u / 16.0, t / 16.0], color: [1.0; 4] };
    for i in 0..4 {
        for k in 0..4 {
            let (x, z, u) = (i as f32 - 2.0, k as f32 - 4.0, (i + k) as f32);
            ground.quad([v(x, z + 1.0, u, 1.0), v(x + 1.0, z + 1.0, u + 1.0, 1.0), v(x + 1.0, z, u + 1.0, 0.0), v(x, z, u, 0.0)]);
        }
    }
    r.draw_batches(&[ground]);
    let c = [0.0, 0.0, 0.0, 1.0];
    r.draw_lines(&[([-2.0, 0.01, 0.0], c), ([2.0, 0.01, 0.0], c), ([-2.0, 0.01, 0.0], c), ([-2.0, 0.01, -4.0], c)], 2.0, &mat::IDENTITY, &State::default());

    r.begin_gui();
    r.set_camera(&mat::ortho(0.0, 320.0, 240.0, 0.0, 1000.0, 3000.0), &mat::Mat::identity().translate(0.0, 0.0, -2000.0).0);
    let mut hotbar = Batch::gui("gui/gui.png");
    hotbar.rect(69.0, 218.0, 251.0, 240.0, 0.0, [0.0, 0.0, 182.0 / 256.0, 22.0 / 256.0], [1.0; 4]);
    let mut cross = Batch::gui("gui/icons.png");
    cross.blend = Blend::Invert;
    cross.rect(153.0, 113.0, 169.0, 129.0, 0.0, [0.0, 0.0, 16.0 / 256.0, 16.0 / 256.0], [1.0; 4]);
    r.draw_batches(&[hotbar, cross]);
    r.end_frame();
    r.save_png(&out).expect("write png");
    println!("{out}");
}
