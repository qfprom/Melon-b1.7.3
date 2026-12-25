//! The drawing surface every client module shares.
//!
//! GUI, HUD, entity and world code emit [`Batch`]es; [`Renderer`] turns them into wgpu draws. All output goes
//! to an internal RGBA8 target, which is presented to a window when there is one, so an offscreen renderer
//! (`Renderer::new_offscreen`) produces the same pixels as a visible window.
//!
//! ```ignore
//! let mut r = Renderer::new_offscreen(854, 480);
//! r.begin_frame([0.0, 0.0, 0.0, 1.0]);
//! r.set_camera(&mat::ortho(0.0, 427.0, 240.0, 0.0, 1000.0, 3000.0), &gui_view); // gui_view = translate(0,0,-2000)
//! r.draw_batches(&batches);
//! r.end_frame();
//! r.save_png("out.png")?;
//! ```

use super::anaglyph;
use super::canvas::Channels;
use super::jar::{encode_png, Archive, Image};
use super::mat::{apply, mul, Mat4, IDENTITY};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    /// 0..1 across the whole texture.
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

/// Terrain vertex: same attributes, colour packed to bytes the way Beta's tessellator stores it.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PackedVertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct ClipVertex {
    pos: [f32; 4],
    color: [f32; 4],
}

/// Blend modes, named by effect. The `glBlendFunc` pair is in each comment.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Blend {
    /// Blending disabled.
    #[default]
    None,
    /// `SRC_ALPHA, ONE_MINUS_SRC_ALPHA`: the usual translucency.
    Alpha,
    /// `SRC_ALPHA, ONE`: stars, sun, moon, lightning, creeper charge.
    Additive,
    /// `ONE, ONE`: spider and enderman style glowing overlays.
    AddColor,
    /// `DST_COLOR, SRC_COLOR`: block breaking cracks.
    Multiply,
    /// `ONE_MINUS_DST_COLOR, ONE_MINUS_SRC_COLOR`: crosshair.
    Invert,
    /// `ZERO, ONE_MINUS_SRC_COLOR`: vignette.
    Darken,
}

/// Independent triangles sharing one texture and state.
#[derive(Clone, Debug)]
pub struct Batch {
    /// Path inside the jar (`gui/icons.png`, leading `/` optional), or a name registered with
    /// `Renderer::set_texture`. Empty means untextured. Beta's `%blur%` and `%clamp%` prefixes work.
    pub texture: String,
    /// Three vertices per triangle.
    pub verts: Vec<Vertex>,
    pub blend: Blend,
    pub depth_test: bool,
    pub depth_write: bool,
    /// Model matrix, column-major, applied before the camera set with `Renderer::set_camera`.
    pub transform: Mat4,
}

impl Default for Batch {
    fn default() -> Self {
        Self {
            texture: String::new(),
            verts: Vec::new(),
            blend: Blend::None,
            depth_test: true,
            depth_write: true,
            transform: IDENTITY,
        }
    }
}

impl Batch {
    pub fn new(texture: &str) -> Self {
        Self { texture: texture.to_string(), ..Self::default() }
    }
    /// A batch with the state GUI drawing uses: alpha blending, no depth.
    pub fn gui(texture: &str) -> Self {
        Self { blend: Blend::Alpha, depth_test: false, depth_write: false, ..Self::new(texture) }
    }
    /// Adds a quad given in GL quad order; split into triangles 0-1-2 and 0-2-3.
    pub fn quad(&mut self, q: [Vertex; 4]) {
        self.verts.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
    }
    /// Axis-aligned rectangle at depth `z` in a y-down GUI space. `uv` is `[u0, v0, u1, v1]`.
    pub fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, z: f32, uv: [f32; 4], color: [f32; 4]) {
        let v = |x, y, u, t| Vertex { pos: [x, y, z], uv: [u, t], color };
        self.quad([v(x0, y1, uv[0], uv[3]), v(x1, y1, uv[2], uv[3]), v(x1, y0, uv[2], uv[1]), v(x0, y0, uv[0], uv[1])]);
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum Fog {
    #[default]
    Off,
    Linear {
        color: [f32; 3],
        start: f32,
        end: f32,
    },
    Exp {
        color: [f32; 3],
        density: f32,
    },
}

impl Fog {
    pub fn color(&self) -> Option<[f32; 3]> {
        match *self {
            Fog::Off => None,
            Fog::Linear { color, .. } | Fog::Exp { color, .. } => Some(color),
        }
    }
    /// Fraction of the surface colour left at an eye distance.
    pub fn visibility(&self, dist: f32) -> f32 {
        match *self {
            Fog::Off => 1.0,
            Fog::Linear { start, end, .. } => ((end - dist) / (end - start)).clamp(0.0, 1.0),
            Fog::Exp { density, .. } => (-density * dist).exp().clamp(0.0, 1.0),
        }
    }
}

/// Full draw state, for callers that need more than a [`Batch`] carries.
#[derive(Copy, Clone, Debug)]
pub struct State {
    pub blend: Blend,
    pub depth_test: bool,
    /// Draw only where the depth buffer already holds this exact surface.
    pub depth_equal: bool,
    /// Draw over everything, but still write depth. Without `depth_test` nothing is written.
    pub depth_always: bool,
    pub depth_write: bool,
    pub color_write: bool,
    /// Cull clockwise faces.
    pub cull: bool,
    /// `glPolygonOffset(-3, -3)`, used by the breaking overlay.
    pub offset: bool,
    /// Fragments with alpha at or below this are dropped. GL default in Beta: 0.1.
    pub alpha_ref: f32,
    pub color: [f32; 4],
    pub uv_offset: [f32; 2],
    pub fog: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            blend: Blend::None,
            depth_test: true,
            depth_equal: false,
            depth_always: false,
            depth_write: true,
            color_write: true,
            cull: false,
            offset: false,
            alpha_ref: 0.1,
            color: [1.0; 4],
            uv_offset: [0.0; 2],
            fog: true,
        }
    }
}

/// Static quads on the GPU (terrain sections, sky lists).
pub struct Mesh {
    vertices: wgpu::Buffer,
    quads: u32,
}

impl Mesh {
    pub fn quads(&self) -> u32 {
        self.quads
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Hash)]
enum Layout {
    Full,
    Packed,
    Clip,
}

#[derive(Copy, Clone, PartialEq, Eq, Hash)]
struct PipelineKey {
    /// The viewport maps the depths, see `placed` in draw.wgsl.
    far_half: bool,
    layout: Layout,
    blend: Blend,
    depth_test: bool,
    depth_equal: bool,
    depth_write: bool,
    color_write: bool,
    channels: Channels,
    cull: bool,
    offset: bool,
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct DrawUniform {
    mvp: Mat4,
    model_view: Mat4,
    color: [f32; 4],
    fog_color: [f32; 4],
    fog: [f32; 4],
    misc: [f32; 4],
}

const UNIFORM_STRIDE: u64 = 256;
const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// As deep as Beta asks for: what lies closer together than a step of it is a tie, which the later surface wins.
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

enum Source {
    /// Byte range in the per-frame vertex buffer.
    Stream { offset: u64, count: u32 },
    /// Quads from a static mesh.
    Quads { vertices: Arc<Mesh> },
}

enum Command {
    Draw { key: PipelineKey, texture: usize, uniform: u32, source: Source },
    ClearDepth,
}

struct Texture {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    size: (u32, u32),
}

/// A smaller copy of an image that has more than `limit` pixels on a side.
fn shrunk(img: &Image, limit: u32) -> Option<Image> {
    let step = img.width.max(img.height).div_ceil(limit);
    if step <= 1 {
        return None;
    }
    let (width, height) = ((img.width / step).max(1), (img.height / step).max(1));
    let texel = |x: u32, y: u32| ((y * step * img.width + x * step) * 4) as usize;
    let places = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    Some(Image { width, height, rgba: places.flat_map(|(x, y)| img.rgba[texel(x, y)..][..4].to_vec()).collect() })
}

struct Window {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    blit: wgpu::RenderPipeline,
}

struct Target {
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    color_bind: wgpu::BindGroup,
    depth_view: wgpu::TextureView,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    window: Option<Window>,
    target: Target,
    size: (u32, u32),
    uniform_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    pipelines: HashMap<PipelineKey, wgpu::RenderPipeline>,
    uniforms: wgpu::Buffer,
    uniform_bind: wgpu::BindGroup,
    stream: wgpu::Buffer,
    quad_index: wgpu::Buffer,
    quad_capacity: u32,
    textures: Vec<Texture>,
    texture_ids: HashMap<String, usize>,
    /// Name and number of the texture asked for last.
    last_texture: (String, usize),
    archives: Vec<Archive>,
    /// Textures that did not come from a file, as they were given.
    given: HashMap<String, Image>,
    generation: u32,
    // frame being recorded
    commands: Vec<Command>,
    uniform_data: Vec<u8>,
    stream_data: Vec<u8>,
    clear: [f32; 4],
    projection: Mat4,
    view: Mat4,
    fog: Fog,
    channels: Channels,
    /// Mix textures for 3D glasses.
    anaglyph: bool,
    /// Fog by distance from the eye instead of view depth. Beta asks for this with `NV_fog_distance`,
    /// so it is on for NVIDIA adapters only.
    pub radial_fog: bool,
    /// Depths get OpenGL's rounding, see `placed` in draw.wgsl. Not every card can do that.
    exact_depth: bool,
    /// The first error of the graphics card.
    trouble: Arc<Mutex<Option<String>>>,
}

fn note(trouble: &Mutex<Option<String>>, error: String) {
    eprintln!("graphics: {error}");
    if let Ok(mut first) = trouble.lock() {
        first.get_or_insert(error);
    }
}

impl Renderer {
    /// Renders without any window; read the result with `read_image` or `save_png`.
    pub fn new_offscreen(width: u32, height: u32) -> Self {
        Self::try_offscreen(width, height).expect("offscreen renderer")
    }

    /// The same for a caller that can do without a graphics card.
    pub fn try_offscreen(width: u32, height: u32) -> Result<Self, String> {
        Self::create(None, width, height)
    }

    /// Renders into a winit window.
    pub fn new_windowed(window: Arc<winit::window::Window>) -> Result<Self, String> {
        let size = window.inner_size();
        Self::create(Some(window), size.width, size.height)
    }

    fn create(window: Option<Arc<winit::window::Window>>, width: u32, height: u32) -> Result<Self, String> {
        const ADVICE: &str = "Melon needs a graphics card with Direct3D 12 or Vulkan. A newer graphics driver may help.";
        let size = (width.max(1), height.max(1));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = window.map(|w| instance.create_surface(w)).transpose().map_err(|e| format!("{ADVICE}\n\n{e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface.as_ref(),
            ..Default::default()
        }))
        .map_err(|e| format!("No graphics card was found. {ADVICE}\n\n{e}"))?;
        let radial_fog = adapter.get_info().vendor == 0x10de;
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("melon"),
                required_features: adapter.features() & wgpu::Features::DEPTH_CLIP_CONTROL,
                required_limits: adapter.limits(),
                ..Default::default()
            },
        ))
        .map_err(|e| format!("The graphics card could not be used. {ADVICE}\n\n{e}"))?;
        let device_can_skip_clipping = device.features().contains(wgpu::Features::DEPTH_CLIP_CONTROL);
        // Errors arrive on any thread. The next frame ends the game with the first of them, so the world is saved.
        let trouble = Arc::new(Mutex::new(None));
        let (errors, losses) = (trouble.clone(), trouble.clone());
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| note(&errors, e.to_string())));
        device.set_device_lost_callback(move |reason, text| {
            if reason != wgpu::DeviceLostReason::Destroyed {
                note(&losses, format!("The graphics card stopped working. {text}"));
            }
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("draw"),
            source: wgpu::ShaderSource::Wgsl(include_str!("draw.wgsl").into()),
        });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("uniform"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("draw"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let window = surface.map(|surface| {
            let caps = surface.get_capabilities(&adapter);
            let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
            let config = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width: size.0,
                height: size.1,
                present_mode: wgpu::PresentMode::AutoNoVsync,
                desired_maximum_frame_latency: 2,
                alpha_mode: caps.alpha_modes[0],
                color_space: Default::default(),
                view_formats: vec![],
            };
            surface.configure(&device, &config);
            let blit = blit_pipeline(&device, &texture_layout, format);
            Window { surface, config, blit }
        });
        let target = make_target(&device, &texture_layout, size);
        let uniforms = uniform_buffer(&device, 256);
        let uniform_bind = uniform_group(&device, &uniform_layout, &uniforms);
        let stream = stream_buffer(&device, 1 << 20);
        let quad_index = quad_index_buffer(&device, 4096);
        let mut r = Self {
            device,
            queue,
            window,
            target,
            size,
            uniform_layout,
            texture_layout,
            pipeline_layout,
            shader,
            pipelines: HashMap::new(),
            uniforms,
            uniform_bind,
            stream,
            quad_index,
            quad_capacity: 4096,
            textures: Vec::new(),
            texture_ids: HashMap::new(),
            last_texture: Default::default(),
            archives: Archive::open_default().into_iter().collect(),
            given: HashMap::new(),
            generation: 0,
            commands: Vec::new(),
            uniform_data: Vec::new(),
            stream_data: Vec::new(),
            clear: [0.0; 4],
            projection: IDENTITY,
            view: IDENTITY,
            fog: Fog::Off,
            channels: Channels::All,
            anaglyph: false,
            radial_fog,
            exact_depth: device_can_skip_clipping,
            trouble,
        };
        r.set_texture("", &Image { width: 1, height: 1, rgba: vec![255; 4] });
        Ok(r)
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == self.size {
            return;
        }
        self.size = (width, height);
        self.target = make_target(&self.device, &self.texture_layout, self.size);
        if let Some(w) = &mut self.window {
            w.config.width = width;
            w.config.height = height;
            w.surface.configure(&self.device, &w.config);
        }
    }

    pub fn set_vsync(&mut self, on: bool) {
        if let Some(w) = &mut self.window {
            w.config.present_mode =
                if on { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync };
            w.surface.configure(&self.device, &w.config);
        }
    }

    // ---- textures ----

    /// Puts a texture pack in front of the jar (`None` for the jar alone) and reloads every loaded texture that
    /// comes from a file. See `texture_pack::TexturePacks` for the list and selection.
    pub fn set_texture_pack(&mut self, pack: Option<Archive>) {
        self.archives = pack.into_iter().chain(Archive::open_default()).collect();
        self.generation += 1;
        self.reload_textures();
    }

    /// Turns the "3D Anaglyph" conversion of all textures on or off. Cheap when nothing changes, so call it
    /// every frame with the option's value, also in menus.
    pub fn set_anaglyph(&mut self, on: bool) {
        if std::mem::replace(&mut self.anaglyph, on) != on {
            self.reload_textures();
        }
    }

    fn reload_textures(&mut self) {
        let names: Vec<String> = self.texture_ids.keys().cloned().collect();
        for name in names {
            if let Some(img) = self.load_image(&name) {
                self.upload(&name, &img);
            } else if let Some(img) = self.given.remove(&name) {
                self.upload(&name, &img);
                self.given.insert(name, img);
            }
        }
    }

    /// Changes whenever the texture pack does. Whoever caches decoded images (colour maps, animated tiles)
    /// reloads them when this differs.
    pub fn texture_generation(&self) -> u32 {
        self.generation
    }

    fn load_image(&self, name: &str) -> Option<Image> {
        let path = strip_flags(name).0;
        // Beta reads its font past the texture pack.
        if path.trim_start_matches('/') == "font/default.png" {
            return self.archives.last()?.image(path);
        }
        self.archives.iter().find_map(|a| a.image(path))
    }

    /// The decoded image of a jar entry, pack override included.
    pub fn image(&self, path: &str) -> Option<Image> {
        self.load_image(path)
    }

    /// Like `image`, but always the game's own file.
    pub fn builtin_image(&self, path: &str) -> Option<Image> {
        self.archives.last()?.image(strip_flags(path).0)
    }

    /// A file of the jar that no texture pack replaces (`font.txt`, language files, ...).
    pub fn resource(&self, path: &str) -> Option<Vec<u8>> {
        self.archives.last()?.read(path)
    }

    /// Creates or replaces a texture under a name that batches can refer to.
    pub fn set_texture(&mut self, name: &str, img: &Image) {
        self.given.insert(normalise(name), Image { width: img.width, height: img.height, rgba: img.rgba.clone() });
        self.upload(name, img);
    }

    fn upload(&mut self, name: &str, img: &Image) {
        let small = shrunk(img, self.device.limits().max_texture_dimension_2d);
        let img = small.as_ref().unwrap_or(img);
        let key = normalise(name);
        if let Some(&id) = self.texture_ids.get(&key) {
            if self.textures[id].size == (img.width, img.height) {
                self.write_texture(id, 0, 0, img);
                return;
            }
        }
        let (_, blur, clamp) = strip_flags(&key);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&key),
            size: extent(img.width, img.height),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let bind = texture_group(&self.device, &self.texture_layout, &texture, blur, clamp);
        let entry = Texture { texture, bind, size: (img.width, img.height) };
        let id = match self.texture_ids.get(&key) {
            Some(&id) => {
                self.textures[id] = entry;
                id
            }
            None => {
                self.textures.push(entry);
                self.texture_ids.insert(key, self.textures.len() - 1);
                self.textures.len() - 1
            }
        };
        self.write_texture(id, 0, 0, img);
    }

    /// Replaces part of an existing texture (animated tiles). Loads the texture first when needed.
    pub fn update_texture(&mut self, name: &str, x: u32, y: u32, img: &Image) {
        let id = self.texture(name);
        let (w, h) = self.textures[id].size;
        if x + img.width <= w && y + img.height <= h {
            self.write_texture(id, x, y, img);
        }
    }

    pub fn texture_size(&mut self, name: &str) -> (u32, u32) {
        let id = self.texture(name);
        self.textures[id].size
    }

    fn write_texture(&self, id: usize, x: u32, y: u32, img: &Image) {
        let mixed = self.anaglyph.then(|| anaglyph::mixed(img));
        let img = mixed.as_ref().unwrap_or(img);
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.textures[id].texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &img.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(img.width * 4), rows_per_image: None },
            extent(img.width, img.height),
        );
    }

    fn texture(&mut self, name: &str) -> usize {
        // One texture is often used many times in a row. A texture keeps its number for good.
        if self.last_texture.0 != name {
            self.last_texture = (name.into(), self.find_texture(name));
        }
        self.last_texture.1
    }

    fn find_texture(&mut self, name: &str) -> usize {
        let key = normalise(name);
        if let Some(&id) = self.texture_ids.get(&key) {
            return id;
        }
        let img = self.load_image(&key).unwrap_or_else(|| {
            eprintln!("missing texture: {name}");
            Image { width: 64, height: 64, rgba: vec![255; 64 * 64 * 4] }
        });
        self.upload(&key, &img);
        self.texture_ids[&key]
    }

    // ---- frame ----

    pub fn begin_frame(&mut self, clear: [f32; 4]) {
        self.commands.clear();
        self.uniform_data.clear();
        self.stream_data.clear();
        self.clear = clear;
        self.projection = IDENTITY;
        self.view = IDENTITY;
        self.fog = Fog::Off;
        self.channels = Channels::All;
    }

    /// Limits following draws to some colour channels.
    pub fn set_channels(&mut self, channels: Channels) {
        self.channels = channels;
    }

    /// Sets projection and view for following draws. The projection uses OpenGL clip space (see `mat`).
    pub fn set_camera(&mut self, projection: &Mat4, view: &Mat4) {
        self.projection = *projection;
        self.view = *view;
    }

    pub fn camera(&self) -> (Mat4, Mat4) {
        (self.projection, self.view)
    }

    /// Fog for following draws whose state allows it. Off at frame start.
    pub fn set_fog(&mut self, fog: Fog) {
        self.fog = fog;
    }

    /// Starts a fresh depth range: Beta clears depth before the held item and before the GUI.
    pub fn clear_depth(&mut self) {
        self.commands.push(Command::ClearDepth);
    }

    /// Starts the overlay part of a frame, as Beta does before drawing the GUI: fresh depth and no fog.
    pub fn begin_gui(&mut self) {
        self.clear_depth();
        self.fog = Fog::Off;
    }

    pub fn draw_batches(&mut self, batches: &[Batch]) {
        for b in batches {
            let state = State {
                blend: b.blend,
                depth_test: b.depth_test,
                depth_write: b.depth_write,
                ..State::default()
            };
            self.draw_vertices(&b.texture, &b.verts, &b.transform, &state);
        }
    }

    /// Triangles with full control over the state.
    pub fn draw_vertices(&mut self, texture: &str, verts: &[Vertex], transform: &Mat4, state: &State) {
        if verts.is_empty() {
            return;
        }
        let texture = self.texture(texture);
        let mut offset = self.stream_data.len() as u64;
        self.stream_data.extend_from_slice(bytemuck::cast_slice(verts));
        let mut uniforms = [None; 2];
        for (count, far_half) in self.runs(verts, transform) {
            let known = uniforms[usize::from(far_half)];
            let uniform = known.unwrap_or_else(|| self.push_uniform(transform, state, far_half));
            uniforms[usize::from(far_half)] = Some(uniform);
            self.push_draw(Layout::Full, texture, uniform, state, far_half, Source::Stream { offset, count });
            offset += u64::from(count) * size_of::<Vertex>() as u64;
        }
    }

    /// Uploads quads (four vertices each, GL order).
    pub fn create_mesh(&mut self, verts: &[PackedVertex]) -> Arc<Mesh> {
        let bytes: &[u8] = bytemuck::cast_slice(verts);
        let vertices = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh"),
            size: (bytes.len() as u64).max(4),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&vertices, 0, bytes);
        let quads = verts.len() as u32 / 4;
        if quads > self.quad_capacity {
            self.quad_capacity = quads.next_power_of_two();
            self.quad_index = quad_index_buffer(&self.device, self.quad_capacity);
        }
        Arc::new(Mesh { vertices, quads })
    }

    pub fn draw_mesh(&mut self, texture: &str, mesh: &Arc<Mesh>, transform: &Mat4, state: &State) {
        if mesh.quads == 0 {
            return;
        }
        let texture = self.texture(texture);
        let far_half = self.far_half();
        let uniform = self.push_uniform(transform, state, far_half);
        self.push_draw(Layout::Packed, texture, uniform, state, far_half, Source::Quads { vertices: mesh.clone() });
    }

    /// `GL_LINES` with a pixel width. Each pair of points is one segment. GL widens aliased lines along the
    /// minor axis, so that is what happens here.
    pub fn draw_lines(&mut self, points: &[([f32; 3], [f32; 4])], width: f32, transform: &Mat4, state: &State) {
        let model_view = mul(&self.view, transform);
        let mvp = mul(&self.projection, &model_view);
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let mut out: Vec<ClipVertex> = Vec::with_capacity(points.len() * 3);
        for pair in points.chunks_exact(2) {
            let mut ends = [[0.0; 4]; 2];
            let mut colors = [[0.0; 4]; 2];
            for i in 0..2 {
                let p = [pair[i].0[0], pair[i].0[1], pair[i].0[2], 1.0];
                ends[i] = apply(&mvp, p);
                let mut c = pair[i].1;
                (0..4).for_each(|k| c[k] *= state.color[k]);
                if let (true, Some(fog)) = (state.fog, self.fog.color()) {
                    let e = apply(&model_view, p);
                    let dist = if self.radial_fog { (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt() } else { e[2].abs() };
                    let keep = self.fog.visibility(dist);
                    (0..3).for_each(|k| c[k] = fog[k] + (c[k] - fog[k]) * keep);
                }
                colors[i] = c;
            }
            // clip against the near plane (z >= -w)
            let d = [ends[0][2] + ends[0][3], ends[1][2] + ends[1][3]];
            if d[0] <= 0.0 && d[1] <= 0.0 {
                continue;
            }
            for i in 0..2 {
                if d[i] <= 0.0 {
                    let t = d[i] / (d[i] - d[1 - i]) + 1e-5;
                    let (from, to) = (ends[i], ends[1 - i]);
                    (0..4).for_each(|k| ends[i][k] = from[k] + (to[k] - from[k]) * t);
                }
            }
            let px = |e: [f32; 4]| (e[0] / e[3] * w, e[1] / e[3] * h);
            let (a, b) = (px(ends[0]), px(ends[1]));
            let steep = (b.1 - a.1).abs() > (b.0 - a.0).abs();
            let shift = |e: [f32; 4], side: f32| {
                let mut e = e;
                if steep {
                    e[0] += side * width / w * e[3];
                } else {
                    e[1] += side * width / h * e[3];
                }
                e
            };
            let v = |i: usize, side: f32| ClipVertex { pos: shift(ends[i], side), color: colors[i] };
            out.extend_from_slice(&[v(0, -1.0), v(1, -1.0), v(1, 1.0), v(0, -1.0), v(1, 1.0), v(0, 1.0)]);
        }
        if out.is_empty() {
            return;
        }
        let white = self.texture("");
        let state = State { cull: false, fog: false, ..*state };
        let far_half = self.far_half();
        let uniform = self.push_uniform(&IDENTITY, &state, far_half);
        let offset = self.stream_data.len() as u64;
        self.stream_data.extend_from_slice(bytemuck::cast_slice(&out));
        self.push_draw(Layout::Clip, white, uniform, &state, far_half, Source::Stream { offset, count: out.len() as u32 });
    }

    /// Whether the viewport maps the depths of the next draw, see `placed` in draw.wgsl. Only with perspective: menus
    /// are flat, there the near half of the depths holds as much as the far half.
    fn far_half(&self) -> bool {
        self.exact_depth && self.projection[2][3] != 0.0
    }

    /// The same for each of these triangles, as runs of (vertices, answer). When a triangle reaches behind the near
    /// plane, the card has to cut it as OpenGL does, and works out the depths of the rest from the new corners. It only
    /// does so without the mapping.
    fn runs(&self, verts: &[Vertex], transform: &Mat4) -> Vec<(u32, bool)> {
        if !self.far_half() {
            return vec![(verts.len() as u32, false)];
        }
        let m = mul(&self.projection, &mul(&self.view, transform));
        let row = [0, 1, 2, 3].map(|c| m[c][2] + m[c][3]);
        let before = |v: &Vertex| v.pos[0] * row[0] + v.pos[1] * row[1] + v.pos[2] * row[2] + row[3] >= 0.0;
        let mut runs: Vec<(u32, bool)> = Vec::new();
        for triangle in verts.chunks(3) {
            let whole = triangle.iter().all(before);
            match runs.last_mut() {
                Some((count, same)) if *same == whole => *count += triangle.len() as u32,
                _ => runs.push((triangle.len() as u32, whole)),
            }
        }
        runs
    }

    fn push_uniform(&mut self, transform: &Mat4, state: &State, far_half: bool) -> u32 {
        let model_view = mul(&self.view, transform);
        let radial = if self.radial_fog { 1.0 } else { 0.0 };
        let (fog_color, fog) = match self.fog {
            _ if !state.fog => ([0.0; 3], [0.0; 4]),
            Fog::Off => ([0.0; 3], [0.0; 4]),
            Fog::Linear { color, start, end } => (color, [1.0, start, end, radial]),
            Fog::Exp { color, density } => (color, [2.0, density, 0.0, radial]),
        };
        let u = DrawUniform {
            mvp: mul(&self.projection, &model_view),
            model_view,
            color: state.color,
            fog_color: [fog_color[0], fog_color[1], fog_color[2], 1.0],
            fog,
            misc: [state.alpha_ref, state.uv_offset[0], state.uv_offset[1], f32::from(u8::from(far_half))],
        };
        let at = self.uniform_data.len();
        self.uniform_data.extend_from_slice(bytemuck::bytes_of(&u));
        self.uniform_data.resize(at + UNIFORM_STRIDE as usize, 0);
        at as u32
    }

    fn push_draw(&mut self, layout: Layout, texture: usize, uniform: u32, state: &State, far_half: bool, source: Source) {
        let key = PipelineKey {
            far_half,
            layout,
            blend: state.blend,
            depth_test: state.depth_test && !state.depth_always,
            depth_equal: state.depth_equal,
            // GL never writes depth while the depth test is disabled
            depth_write: state.depth_write && state.depth_test,
            color_write: state.color_write,
            channels: self.channels,
            cull: state.cull,
            offset: state.offset,
        };
        if !self.pipelines.contains_key(&key) {
            let p = draw_pipeline(&self.device, &self.pipeline_layout, &self.shader, key);
            self.pipelines.insert(key, p);
        }
        self.commands.push(Command::Draw { key, texture, uniform, source });
    }

    /// Submits everything recorded since `begin_frame` and presents it when there is a window.
    pub fn end_frame(&mut self) {
        let error = self.trouble.lock().ok().and_then(|mut t| t.take());
        if let Some(e) = error {
            panic!("{e}");
        }
        if self.uniform_data.len() as u64 > self.uniforms.size() {
            let slots = (self.uniform_data.len() as u64 / UNIFORM_STRIDE).next_power_of_two();
            self.uniforms = uniform_buffer(&self.device, slots);
            self.uniform_bind = uniform_group(&self.device, &self.uniform_layout, &self.uniforms);
        }
        if self.stream_data.len() as u64 > self.stream.size() {
            self.stream = stream_buffer(&self.device, (self.stream_data.len() as u64).next_power_of_two());
        }
        self.queue.write_buffer(&self.uniforms, 0, &self.uniform_data);
        self.queue.write_buffer(&self.stream, 0, &self.stream_data);

        let mut encoder = self.device.create_command_encoder(&Default::default());
        let segments: Vec<&[Command]> = self.commands.split(|c| matches!(c, Command::ClearDepth)).collect();
        for (i, segment) in segments.iter().enumerate() {
            let c = self.clear.map(f64::from);
            let load = if i == 0 {
                wgpu::LoadOp::Clear(wgpu::Color { r: c[0], g: c[1], b: c[2], a: c[3] })
            } else {
                wgpu::LoadOp::Load
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.target.color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.target.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            let mut bound: (Option<PipelineKey>, Option<usize>) = (None, None);
            let mut nearest = 0.0;
            for command in segment.iter() {
                let Command::Draw { key, texture, uniform, source } = command else { continue };
                if bound.0 != Some(*key) {
                    pass.set_pipeline(&self.pipelines[key]);
                    bound.0 = Some(*key);
                }
                if bound.1 != Some(*texture) {
                    pass.set_bind_group(1, &self.textures[*texture].bind, &[]);
                    bound.1 = Some(*texture);
                }
                let from = if key.far_half { 0.5 } else { 0.0 };
                if nearest != from {
                    pass.set_viewport(0.0, 0.0, self.size.0 as f32, self.size.1 as f32, from, 1.0);
                    nearest = from;
                }
                pass.set_bind_group(0, &self.uniform_bind, &[*uniform]);
                match source {
                    Source::Stream { offset, count } => {
                        pass.set_vertex_buffer(0, self.stream.slice(*offset..));
                        pass.draw(0..*count, 0..1);
                    }
                    Source::Quads { vertices } => {
                        pass.set_vertex_buffer(0, vertices.vertices.slice(..));
                        pass.set_index_buffer(self.quad_index.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..vertices.quads * 6, 0, 0..1);
                    }
                }
            }
        }

        use wgpu::CurrentSurfaceTexture as Next;
        let frame = self.window.as_ref().and_then(|w| match w.surface.get_current_texture() {
            Next::Success(f) | Next::Suboptimal(f) => Some(f),
            Next::Lost | Next::Outdated => {
                w.surface.configure(&self.device, &w.config);
                match w.surface.get_current_texture() {
                    Next::Success(f) | Next::Suboptimal(f) => Some(f),
                    _ => None,
                }
            }
            _ => None,
        });
        if let (Some(w), Some(f)) = (&self.window, &frame) {
            let view = f.texture.create_view(&Default::default());
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("present"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&w.blit);
            pass.set_bind_group(0, &self.target.color_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        if let Some(f) = frame {
            self.queue.present(f);
        }
        self.commands.clear();
    }

    /// The last finished frame, alpha forced opaque.
    pub fn read_image(&self) -> Image {
        let (w, h) = self.size;
        let stride = (w * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (stride * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.target.color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) },
            },
            extent(w, h),
        );
        self.queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("wait for readback");
        let mapped = buffer.slice(..).get_mapped_range().expect("readback range");
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        // The target stands on its head, see draw.wgsl.
        for row in mapped.chunks_exact(stride as usize).rev() {
            rgba.extend_from_slice(&row[..(w * 4) as usize]);
        }
        rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        Image { width: w, height: h, rgba }
    }

    pub fn save_png(&self, path: impl AsRef<std::path::Path>) -> std::io::Result<()> {
        std::fs::write(path, encode_png(&self.read_image()))
    }
}

/// Splits Beta's texture flags off a name: `(path, blur, clamp)`.
fn strip_flags(name: &str) -> (&str, bool, bool) {
    let (mut path, mut blur, mut clamp) = (name, false, false);
    loop {
        if let Some(rest) = path.strip_prefix("%blur%") {
            (path, blur) = (rest, true);
        } else if let Some(rest) = path.strip_prefix("%clamp%") {
            (path, clamp) = (rest, true);
        } else {
            return (path.trim_start_matches('/'), blur, clamp);
        }
    }
}

fn normalise(name: &str) -> String {
    let (path, blur, clamp) = strip_flags(name);
    format!("{}{}{path}", if blur { "%blur%" } else { "" }, if clamp { "%clamp%" } else { "" })
}

fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d { width, height, depth_or_array_layers: 1 }
}

fn make_target(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, size: (u32, u32)) -> Target {
    let make = |format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
            size: extent(size.0, size.1),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let color =
        make(COLOR_FORMAT, attach | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING);
    let depth = make(DEPTH_FORMAT, attach);
    Target {
        color_view: color.create_view(&Default::default()),
        color_bind: texture_group(device, layout, &color, false, true),
        depth_view: depth.create_view(&Default::default()),
        color,
    }
}

fn texture_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
    blur: bool,
    clamp: bool,
) -> wgpu::BindGroup {
    let filter = if blur { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest };
    let mode = if clamp { wgpu::AddressMode::ClampToEdge } else { wgpu::AddressMode::Repeat };
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: mode,
        address_mode_v: mode,
        mag_filter: filter,
        min_filter: filter,
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
            },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
        ],
    })
}

fn uniform_buffer(device: &wgpu::Device, slots: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("uniforms"),
        size: slots * UNIFORM_STRIDE,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn uniform_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, buffer: &wgpu::Buffer) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: std::num::NonZeroU64::new(std::mem::size_of::<DrawUniform>() as u64),
            }),
        }],
    })
}

fn stream_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("stream"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn quad_index_buffer(device: &wgpu::Device, quads: u32) -> wgpu::Buffer {
    use wgpu::util::DeviceExt;
    let indices: Vec<u32> = (0..quads).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| q * 4 + i)).collect();
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("quad indices"),
        contents: bytemuck::cast_slice(&indices),
        usage: wgpu::BufferUsages::INDEX,
    })
}

fn blend_state(blend: Blend) -> Option<wgpu::BlendState> {
    use wgpu::BlendFactor as F;
    let (src, dst) = match blend {
        Blend::None => return None,
        Blend::Alpha => (F::SrcAlpha, F::OneMinusSrcAlpha),
        Blend::Additive => (F::SrcAlpha, F::One),
        Blend::AddColor => (F::One, F::One),
        Blend::Multiply => (F::Dst, F::Src),
        Blend::Invert => (F::OneMinusDst, F::OneMinusSrc),
        Blend::Darken => (F::Zero, F::OneMinusSrc),
    };
    Some(wgpu::BlendState {
        color: wgpu::BlendComponent { src_factor: src, dst_factor: dst, operation: wgpu::BlendOperation::Add },
        alpha: wgpu::BlendComponent::OVER,
    })
}

fn draw_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    key: PipelineKey,
) -> wgpu::RenderPipeline {
    let full = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x4];
    let packed = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Unorm8x4];
    let clip = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
    let (entry, stride, attributes): (_, usize, &[wgpu::VertexAttribute]) = match key.layout {
        Layout::Full => ("vs", std::mem::size_of::<Vertex>(), &full),
        Layout::Packed => ("vs", std::mem::size_of::<PackedVertex>(), &packed),
        Layout::Clip => ("vs_clip", std::mem::size_of::<ClipVertex>(), &clip),
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("draw"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: stride as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: blend_state(key.blend),
                write_mask: match key.channels {
                    _ if !key.color_write => wgpu::ColorWrites::empty(),
                    Channels::All => wgpu::ColorWrites::ALL,
                    Channels::Red => wgpu::ColorWrites::RED,
                    Channels::Cyan => wgpu::ColorWrites::GREEN | wgpu::ColorWrites::BLUE,
                },
            })],
        }),
        primitive: wgpu::PrimitiveState {
            // Upside down, faces turn the other way.
            front_face: wgpu::FrontFace::Cw,
            cull_mode: key.cull.then_some(wgpu::Face::Back),
            unclipped_depth: key.far_half,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(key.depth_write),
            depth_compare: Some(match (key.depth_test, key.depth_equal) {
                (false, _) => wgpu::CompareFunction::Always,
                (true, true) => wgpu::CompareFunction::Equal,
                (true, false) => wgpu::CompareFunction::LessEqual,
            }),
            stencil: Default::default(),
            bias: if key.offset {
                wgpu::DepthBiasState { constant: -3, slope_scale: -3.0, clamp: 0.0 }
            } else {
                Default::default()
            },
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn blit_pipeline(
    device: &wgpu::Device,
    texture_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("present"),
        source: wgpu::ShaderSource::Wgsl(include_str!("present.wgsl").into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("present"),
        bind_group_layouts: &[Some(texture_layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("present"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
