// SWARM-STUB: replaced by render/ when the app agent switches over; pinned to the old wgpu until then.
use wgpu_old as wgpu;
use crate::assets::RuntimeAssets;
use crate::mesher::{self, Vertex};
use melon_core::game::Game;
use std::collections::HashMap;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuVertex { pos: [f32; 3], uv: [f32; 2], color: [f32; 3] }
impl GpuVertex {
    fn from(v: Vertex) -> Self { Self { pos: v.pos, uv: v.uv, color: v.color } }
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x3 },
                wgpu::VertexAttribute { offset: 12, shader_location: 1, format: wgpu::VertexFormat::Float32x2 },
                wgpu::VertexAttribute { offset: 20, shader_location: 2, format: wgpu::VertexFormat::Float32x3 },
            ],
        }
    }
}
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct CameraUniform { view_proj: [[f32;4];4] }

fn mat_perspective(fovy:f32, aspect:f32, near:f32, far:f32)->[[f32;4];4]{
    let f=1.0/(fovy/2.0).tan(); let nf = 1.0/(near-far);
    [[f/aspect,0.0,0.0,0.0],[0.0,f,0.0,0.0],[0.0,0.0,(far+near)*nf,-1.0],[0.0,0.0,(2.0*far*near)*nf,0.0]]
}
fn cross(a:[f32;3],b:[f32;3])->[f32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn dot(a:[f32;3],b:[f32;3])->f32{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn normalize(v:[f32;3])->[f32;3]{let l=(v[0]*v[0]+v[1]*v[1]+v[2]*v[2]).sqrt().max(1e-6); [v[0]/l,v[1]/l,v[2]/l]}
fn mat_look(eye:[f32;3], dir:[f32;3], up:[f32;3])->[[f32;4];4]{
    let f=normalize(dir); let s=normalize(cross(f,up)); let u=cross(s,f);
    [[s[0],u[0],-f[0],0.0],[s[1],u[1],-f[1],0.0],[s[2],u[2],-f[2],0.0],[-dot(s,eye),-dot(u,eye),dot(f,eye),1.0]]
}
fn mat_mul(a:[[f32;4];4], b:[[f32;4];4])->[[f32;4];4]{
    let mut r=[[0f32;4];4];
    for i in 0..4 { for j in 0..4 { r[i][j]=a[i][0]*b[0][j]+a[i][1]*b[1][j]+a[i][2]*b[2][j]+a[i][3]*b[3][j]; } }
    r
}

pub struct ChunkMesh { pub buf: wgpu::Buffer, pub count: u32 }
pub struct GpuState {
    pub surface: wgpu::Surface<'static>, pub device: wgpu::Device, pub queue: wgpu::Queue, pub config: wgpu::SurfaceConfiguration,
    pub pipeline: wgpu::RenderPipeline, pub camera_buf: wgpu::Buffer, pub camera_bg: wgpu::BindGroup,
    pub tex_bg: wgpu::BindGroup, pub depth_view: wgpu::TextureView, pub meshes: HashMap<(i32,i32), ChunkMesh>,
    pub ui_pipeline: wgpu::RenderPipeline,
    ui_tex_pipeline: wgpu::RenderPipeline, ui_tex_bgl: wgpu::BindGroupLayout, ui_sampler: wgpu::Sampler,
    menu_art: Option<MenuArt>, white: Tex,
}

/// Menu textures from the user's install (gui/background, gui/gui, title/mclogo, font/default).
struct Tex { bg: wgpu::BindGroup, w: f32, h: f32 }
struct MenuArt { background: Tex, gui: Tex, logo: Tex, font: Tex }

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct TexVertex { pos: [f32;2], uv: [f32;2], color: [f32;4] }
impl TexVertex {
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<TexVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute { offset:0, shader_location:0, format: wgpu::VertexFormat::Float32x2 },
                wgpu::VertexAttribute { offset:8, shader_location:1, format: wgpu::VertexFormat::Float32x2 },
                wgpu::VertexAttribute { offset:16, shader_location:2, format: wgpu::VertexFormat::Float32x4 },
            ],
        }
    }
}

fn make_tex(device:&wgpu::Device, queue:&wgpu::Queue, layout:&wgpu::BindGroupLayout, sampler:&wgpu::Sampler, w:u32, h:u32, rgba:&[u8]) -> Tex {
    let tex = device.create_texture(&wgpu::TextureDescriptor { label:Some("ui_tex"), size: wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1}, mip_level_count:1, sample_count:1, dimension:wgpu::TextureDimension::D2, format:wgpu::TextureFormat::Rgba8UnormSrgb, usage: wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST, view_formats:&[] });
    queue.write_texture(wgpu::ImageCopyTexture { texture:&tex, mip_level:0, origin:wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, rgba, wgpu::ImageDataLayout { offset:0, bytes_per_row: Some(4*w), rows_per_image: Some(h) }, wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1});
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label:Some("ui_tex_bg"), layout, entries:&[wgpu::BindGroupEntry{binding:0, resource: wgpu::BindingResource::TextureView(&view)}, wgpu::BindGroupEntry{binding:1, resource: wgpu::BindingResource::Sampler(sampler)}] });
    Tex { bg, w: w as f32, h: h as f32 }
}

fn load_menu_art(device:&wgpu::Device, queue:&wgpu::Queue, layout:&wgpu::BindGroupLayout, sampler:&wgpu::Sampler) -> Option<MenuArt> {
    let assets = RuntimeAssets::locate()?;
    let mut get = |name:&str| -> Option<Tex> { let (w,h,rgba) = assets.load_png_rgba(name)?; Some(make_tex(device, queue, layout, sampler, w, h, &rgba)) };
    Some(MenuArt { background: get("gui/background.png")?, gui: get("gui/gui.png")?, logo: get("title/mclogo.png")?, font: get("font/default.png")? })
}

/// Menu button rectangles in pixels, top to bottom: Singleplayer, Multiplayer, Mods and Texture Packs, Options..., Quit Game.
/// Only Singleplayer/Quit do anything yet; the others are drawn to match Beta's layout.
pub fn menu_buttons(w:f32, h:f32) -> [(f32,f32,f32,f32);5] {
    // Proportions measured from the Beta 1.7.3 title screen: buttons 46% of width, 8.2% of height, 9.8% apart.
    let bw = w * 0.46; let bh = h * 0.082;
    let x0 = (w - bw) * 0.5; let y0 = h * 0.444;
    let step = h * 0.098;
    std::array::from_fn(|i| {
        let extra = if i >= 4 { step * 0.5 } else { 0.0 }; // small gap before Quit
        let y = y0 + step * i as f32 + extra;
        (x0, y, x0 + bw, y + bh)
    })
}

/// Index of the menu button under a pixel position, if any.
pub fn menu_button_at(w:f32, h:f32, x:f32, y:f32) -> Option<usize> {
    menu_buttons(w,h).iter().position(|&(x0,y0,x1,y1)| x >= x0 && x <= x1 && y >= y0 && y <= y1)
}

/// Pause menu button rectangles in pixels: Back to Game, Save and Quit to Title.
pub fn pause_buttons(w:f32, h:f32) -> [(f32,f32,f32,f32);2] {
    let bw = w * 0.46; let bh = h * 0.082;
    let x0 = (w - bw) * 0.5; let y0 = h * 0.42;
    let step = h * 0.11;
    std::array::from_fn(|i| { let y = y0 + step * i as f32; (x0, y, x0 + bw, y + bh) })
}

/// Index of the pause button under a pixel position, if any.
pub fn pause_button_at(w:f32, h:f32, x:f32, y:f32) -> Option<usize> {
    pause_buttons(w,h).iter().position(|&(x0,y0,x1,y1)| x >= x0 && x <= x1 && y >= y0 && y <= y1)
}

fn px_to_ndc(x:f32, y:f32, w:f32, h:f32) -> [f32;2] { [x / w * 2.0 - 1.0, 1.0 - y / h * 2.0] }

fn push_quad(out:&mut Vec<TexVertex>, x0:f32,y0:f32,x1:f32,y1:f32, uv:[f32;4], color:[f32;4], w:f32, h:f32) {
    let a = px_to_ndc(x0,y0,w,h); let b = px_to_ndc(x1,y0,w,h); let c = px_to_ndc(x1,y1,w,h); let d = px_to_ndc(x0,y1,w,h);
    let [u0,v0,u1,v1] = uv;
    let v = |p:[f32;2], u:f32, vv:f32| TexVertex { pos:p, uv:[u,vv], color };
    for t in [v(a,u0,v0), v(b,u1,v0), v(c,u1,v1), v(a,u0,v0), v(c,u1,v1), v(d,u0,v1)] { out.push(t); }
}

/// Draws a string with the 16x16 glyph grid of font/default.png (8px cells).
fn push_text(out:&mut Vec<TexVertex>, font:&Tex, text:&str, x:f32, y:f32, scale:f32, color:[f32;4], w:f32, h:f32) {
    let mut cx = x;
    for ch in text.bytes() {
        let (col, row) = ((ch % 16) as f32, (ch / 16) as f32);
        let uv = [col*8.0/font.w, row*8.0/font.h, (col*8.0+8.0)/font.w, (row*8.0+8.0)/font.h];
        push_quad(out, cx, y, cx + 8.0*scale, y + 8.0*scale, uv, color, w, h);
        cx += 8.0 * scale;
    }
}

pub fn text_width(text:&str, scale:f32) -> f32 { text.len() as f32 * 8.0 * scale }

impl GpuState {
    pub async fn new(window: std::sync::Arc<winit::window::Window>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone()).unwrap();
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::LowPower, compatible_surface: Some(&surface), force_fallback_adapter: false }).await.unwrap();
        let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor { label: Some("device"), required_features: wgpu::Features::empty(), required_limits: wgpu::Limits::default() }, None).await.unwrap();
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats[0];
        let config = wgpu::SurfaceConfiguration { usage: wgpu::TextureUsages::RENDER_ATTACHMENT, format, width: size.width.max(1), height: size.height.max(1), present_mode: wgpu::PresentMode::AutoVsync, alpha_mode: caps.alpha_modes[0], view_formats: vec![], desired_maximum_frame_latency: 2 };
        surface.configure(&device, &config);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("shader"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let cam = CameraUniform { view_proj: mat_perspective(70f32.to_radians(), config.width as f32/config.height as f32, 0.1, 200.0) };
        let camera_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("cam"), contents: bytemuck::bytes_of(&cam), usage: wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST });
        let cam_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("cam_bgl"), entries: &[wgpu::BindGroupLayoutEntry { binding:0, visibility: wgpu::ShaderStages::VERTEX, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset:false, min_binding_size:None }, count:None }]});
        let camera_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("cam_bg"), layout:&cam_bgl, entries:&[wgpu::BindGroupEntry { binding:0, resource: camera_buf.as_entire_binding() }]});

        let (tw,th,tdata) = load_terrain();
        let tex = device.create_texture(&wgpu::TextureDescriptor { label:Some("terrain"), size: wgpu::Extent3d{width:tw,height:th,depth_or_array_layers:1}, mip_level_count:1, sample_count:1, dimension:wgpu::TextureDimension::D2, format:wgpu::TextureFormat::Rgba8UnormSrgb, usage: wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST, view_formats:&[] });
        queue.write_texture(wgpu::ImageCopyTexture { texture:&tex, mip_level:0, origin:wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, &tdata, wgpu::ImageDataLayout { offset:0, bytes_per_row: Some(4*tw), rows_per_image: Some(th) }, wgpu::Extent3d{width:tw,height:th,depth_or_array_layers:1});
        let tex_view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: wgpu::AddressMode::ClampToEdge, address_mode_v: wgpu::AddressMode::ClampToEdge, mag_filter: wgpu::FilterMode::Nearest, min_filter: wgpu::FilterMode::Nearest, mipmap_filter: wgpu::FilterMode::Nearest, ..Default::default() });
        let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label:Some("tex_bgl"), entries: &[
            wgpu::BindGroupLayoutEntry { binding:0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled:false }, count:None },
            wgpu::BindGroupLayoutEntry { binding:1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count:None },
        ]});
        let tex_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label:Some("tex_bg"), layout:&tex_bgl, entries:&[wgpu::BindGroupEntry{binding:0, resource: wgpu::BindingResource::TextureView(&tex_view)}, wgpu::BindGroupEntry{binding:1, resource: wgpu::BindingResource::Sampler(&sampler)}] });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("pl"), bind_group_layouts: &[&cam_bgl,&tex_bgl], push_constant_ranges: &[] });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pipeline"), layout: Some(&pl),
            vertex: wgpu::VertexState { module:&shader, entry_point:"vs_main", buffers:&[GpuVertex::layout()], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module:&shader, entry_point:"fs_main", targets:&[Some(wgpu::ColorTargetState { format: config.format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled:true, depth_compare: wgpu::CompareFunction::Less, stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState::default(), multiview: None,
        });
        let ui_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ui"), source: wgpu::ShaderSource::Wgsl(UI_SHADER.into()) });
        let ui_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui_pipeline"), layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("uipl"), bind_group_layouts: &[], push_constant_ranges: &[] })),
            vertex: wgpu::VertexState { module:&ui_shader, entry_point:"vs_main", buffers:&[UiVertex::layout()], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module:&ui_shader, entry_point:"fs_main", targets:&[Some(wgpu::ColorTargetState { format: config.format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(), multiview: None,
        });
        let ui_sampler = device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat, mag_filter: wgpu::FilterMode::Nearest, min_filter: wgpu::FilterMode::Nearest, mipmap_filter: wgpu::FilterMode::Nearest, ..Default::default() });
        let ui_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label:Some("ui_tex_bgl"), entries: &[
            wgpu::BindGroupLayoutEntry { binding:0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled:false }, count:None },
            wgpu::BindGroupLayoutEntry { binding:1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count:None },
        ]});
        let ui_tex_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ui_tex"), source: wgpu::ShaderSource::Wgsl(UI_TEX_SHADER.into()) });
        let ui_tex_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("uitexpl"), bind_group_layouts: &[&ui_tex_bgl], push_constant_ranges: &[] });
        let ui_tex_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui_tex_pipeline"), layout: Some(&ui_tex_pl),
            vertex: wgpu::VertexState { module:&ui_tex_shader, entry_point:"vs_main", buffers:&[TexVertex::layout()], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module:&ui_tex_shader, entry_point:"fs_main", targets:&[Some(wgpu::ColorTargetState { format: config.format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(), multiview: None,
        });
        let menu_art = load_menu_art(&device, &queue, &ui_tex_bgl, &ui_sampler);
        let white = make_tex(&device, &queue, &ui_tex_bgl, &ui_sampler, 1, 1, &[255, 255, 255, 255]);
        if menu_art.is_none() { eprintln!("menu art not found (set MELON_BETA_JAR); menu will be untextured"); }
        let depth_view = make_depth(&device, &config);
        Self { surface, device, queue, config, pipeline, camera_buf, camera_bg, tex_bg, depth_view, meshes: HashMap::new(), ui_pipeline, ui_tex_pipeline, ui_tex_bgl, ui_sampler, menu_art, white }
    }

    pub fn resize(&mut self, w:u32,h:u32) { if w==0||h==0 { return; } self.config.width=w; self.config.height=h; self.surface.configure(&self.device,&self.config); self.depth_view = make_depth(&self.device, &self.config); }
    pub fn update_camera(&self, game:&Game) {
        let yaw=(game.player.yaw as f32).to_radians(); let pitch=(game.player.pitch as f32).to_radians();
        let dir=[yaw.sin()*pitch.cos(), -pitch.sin(), -yaw.cos()*pitch.cos()];
        let eye=[game.player.x as f32, game.player.y as f32, game.player.z as f32];
        let aspect = self.config.width as f32 / self.config.height.max(1) as f32;
        let cam = CameraUniform { view_proj: camera_view_proj(eye, dir, aspect) };
        self.queue.write_buffer(&self.camera_buf, 0, bytemuck::bytes_of(&cam));
    }
    pub fn ensure_chunk_mesh(&mut self, game:&Game, cx:i32, cz:i32) {
        if self.meshes.contains_key(&(cx,cz)) { return; }
        let Some(chunk) = game.world.get_chunk(cx,cz) else { return; };
        let verts = mesher::mesh_chunk(chunk, |x,y,z| game.world.get_block(x,y,z).unwrap_or(0));
        if verts.is_empty() { self.meshes.insert((cx,cz), ChunkMesh { buf: self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("empty"), contents:&[], usage:wgpu::BufferUsages::VERTEX}), count:0 }); return; }
        let gverts: Vec<GpuVertex> = verts.into_iter().map(GpuVertex::from).collect();
        let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("chunk"), contents: bytemuck::cast_slice(&gverts), usage: wgpu::BufferUsages::VERTEX });
        self.meshes.insert((cx,cz), ChunkMesh { buf, count: gverts.len() as u32 });
    }
    pub fn render(&mut self) -> Result<(), wgpu::SurfaceError> {
        let frame = self.surface.get_current_texture()?;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("enc") });
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rp"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view:&view, resolve_target:None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color{r:0.53,g:0.67,b:1.0,a:1.0}), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view:&self.depth_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: None, occlusion_query_set: None,
            });
            rp.set_pipeline(&self.pipeline);
            rp.set_bind_group(0, &self.camera_bg, &[]);
            rp.set_bind_group(1, &self.tex_bg, &[]);
            for m in self.meshes.values() { if m.count==0 { continue; } rp.set_vertex_buffer(0, m.buf.slice(..)); rp.draw(0..m.count, 0..1); }
        }
        // crosshair overlay
        {
            let (w,h) = (self.config.width as f32, self.config.height as f32);
            let (cx,cy) = (0.0f32,0.0f32);
            let dx = 10.0 / w; let dy = 10.0 / h; let t = 1.0 / w; let th = 1.0 / h;
            let verts: [UiVertex; 24] = [
                UiVertex{pos:[cx-dx,cy-th],color:[1.,1.,1.,0.9]}, UiVertex{pos:[cx+dx,cy-th],color:[1.,1.,1.,0.9]}, UiVertex{pos:[cx+dx,cy+th],color:[1.,1.,1.,0.9]},
                UiVertex{pos:[cx-dx,cy-th],color:[1.,1.,1.,0.9]}, UiVertex{pos:[cx+dx,cy+th],color:[1.,1.,1.,0.9]}, UiVertex{pos:[cx-dx,cy+th],color:[1.,1.,1.,0.9]},
                UiVertex{pos:[cx-t,cy-dy],color:[1.,1.,1.,0.9]}, UiVertex{pos:[cx+t,cy-dy],color:[1.,1.,1.,0.9]}, UiVertex{pos:[cx+t,cy+dy],color:[1.,1.,1.,0.9]},
                UiVertex{pos:[cx-t,cy-dy],color:[1.,1.,1.,0.9]}, UiVertex{pos:[cx+t,cy+dy],color:[1.,1.,1.,0.9]}, UiVertex{pos:[cx-t,cy+dy],color:[1.,1.,1.,0.9]},
                UiVertex{pos:[cx-dx-t,cy-th-th],color:[0.,0.,0.,0.6]}, UiVertex{pos:[cx+dx+t,cy-th-th],color:[0.,0.,0.,0.6]}, UiVertex{pos:[cx+dx+t,cy+th+th],color:[0.,0.,0.,0.6]},
                UiVertex{pos:[cx-dx-t,cy-th-th],color:[0.,0.,0.,0.6]}, UiVertex{pos:[cx+dx+t,cy+th+th],color:[0.,0.,0.,0.6]}, UiVertex{pos:[cx-dx-t,cy+th+th],color:[0.,0.,0.,0.6]},
                UiVertex{pos:[cx-t-t,cy-dy-th],color:[0.,0.,0.,0.6]}, UiVertex{pos:[cx+t+t,cy-dy-th],color:[0.,0.,0.,0.6]}, UiVertex{pos:[cx+t+t,cy+dy+th],color:[0.,0.,0.,0.6]},
                UiVertex{pos:[cx-t-t,cy-dy-th],color:[0.,0.,0.,0.6]}, UiVertex{pos:[cx+t+t,cy+dy+th],color:[0.,0.,0.,0.6]}, UiVertex{pos:[cx-t-t,cy+dy+th],color:[0.,0.,0.,0.6]},
            ];
            let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("ui"), contents: bytemuck::cast_slice(&verts), usage: wgpu::BufferUsages::VERTEX });
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view:&view, resolve_target:None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None,
            });
            rp.set_pipeline(&self.ui_pipeline);
            rp.set_vertex_buffer(0, buf.slice(..));
            rp.draw(0..verts.len() as u32, 0..1);
        }
        self.queue.submit(Some(enc.finish()));
        frame.present(); Ok(())
    }

    pub fn render_menu(&self, hover: Option<usize>) -> Result<(), wgpu::SurfaceError> {
        let frame = self.surface.get_current_texture()?;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("menu_enc") });
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        let buttons = menu_buttons(w, h);
        let white = [1.0f32, 1.0, 1.0, 1.0];
        // (kind, quads): kind 0=background 1=logo 2=button sprites 3=text 4=flat panel (no assets)
        let mut groups: Vec<(u8, Vec<TexVertex>)> = Vec::new();
        match self.menu_art.as_ref() {
            Some(art) => {
                let mut bg = Vec::new();
                // Dirt tile over the screen, darkened like the Beta title screen.
                let tile = 4.0;
                push_quad(&mut bg, 0.0, 0.0, w, h, [0.0, 0.0, w / (art.background.w * tile), h / (art.background.h * tile)], [0.25, 0.25, 0.25, 1.0], w, h);
                groups.push((0, bg));
                // Logo centred near the top. Beta splits title/mclogo.png into two 155x44 pieces (v=0 and v=45).
                let mut logo = Vec::new();
                let (src_w, src_h, src_v2) = (155.0f32, 44.0f32, 45.0f32);
                let lw = w * 0.625; let piece_w = lw * 0.5; let piece_h = piece_w * (src_h / src_w);
                let lx = (w - lw) * 0.5; let ly = h * 0.127;
                let u0 = 0.0f32; let u1 = src_w / art.logo.w;
                push_quad(&mut logo, lx, ly, lx + piece_w, ly + piece_h, [u0, 0.0 / art.logo.h, u1, src_h / art.logo.h], white, w, h);
                push_quad(&mut logo, lx + piece_w, ly, lx + lw, ly + piece_h, [u0, src_v2 / art.logo.h, u1, (src_v2 + src_h) / art.logo.h], white, w, h);
                groups.push((1, logo));
                // Buttons: gui.png sprite at y=66 (normal) or y=86 (hover), 200x20 px.
                let mut sprites = Vec::new();
                let mut labels = Vec::new();
                let names = ["Singleplayer", "Multiplayer", "Mods and Texture Packs", "Options...", "Quit Game"];
                // Small version label top-left, as on Beta's title screen.
                push_text(&mut labels, &art.font, "Minecraft Beta 1.7.3", 6.0, 6.0, 1.0, [0.45, 0.45, 0.45, 1.0], w, h);
                let copy = "Copyright Mojang AB. Do not distribute.";
                let cw = text_width(copy, 1.0);
                push_text(&mut labels, &art.font, copy, w - cw - 6.0, h - 14.0, 1.0, [1.0, 1.0, 1.0, 1.0], w, h);
                for (i, &(x0, y0, x1, y1)) in buttons.iter().enumerate() {
                    let v0 = if hover == Some(i) { 86.0 } else { 66.0 };
                    push_quad(&mut sprites, x0, y0, x1, y1, [0.0, v0 / art.gui.h, 200.0 / art.gui.w, (v0 + 20.0) / art.gui.h], white, w, h);
                    let scale = 2.0;
                    let tx = x0 + ((x1 - x0) - text_width(names[i], scale)) * 0.5;
                    let ty = y0 + ((y1 - y0) - 8.0 * scale) * 0.5;
                    let color = if hover == Some(i) { [1.0, 1.0, 0.63, 1.0] } else { [0.88, 0.88, 0.88, 1.0] };
                    push_text(&mut labels, &art.font, names[i], tx, ty, scale, color, w, h);
                }
                groups.push((2, sprites));
                groups.push((3, labels));
                self.draw_menu_groups(frame, enc, &view, groups, false)
            }
            None => {
                // No assets: flat panels so the layout still shows.
                let mut flat = Vec::new();
                for &(x0, y0, x1, y1) in buttons.iter() { push_quad(&mut flat, x0, y0, x1, y1, [0.0; 4], [0.45, 0.45, 0.45, 1.0], w, h); }
                groups.push((4, flat));
                self.draw_menu_groups(frame, enc, &view, groups, true)
            }
        }
    }

    pub fn render_pause_menu(&self, hover: Option<usize>) -> Result<(), wgpu::SurfaceError> {
        let frame = self.surface.get_current_texture()?;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("pause_enc") });
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        let buttons = pause_buttons(w, h);
        let white = [1.0f32, 1.0, 1.0, 1.0];
        let mut groups: Vec<(u8, Vec<TexVertex>)> = Vec::new();
        match self.menu_art.as_ref() {
            Some(art) => {
                let mut bg = Vec::new();
                let tile = 4.0;
                push_quad(&mut bg, 0.0, 0.0, w, h, [0.0, 0.0, w / (art.background.w * tile), h / (art.background.h * tile)], [0.18, 0.18, 0.18, 1.0], w, h);
                groups.push((0, bg));
                let mut sprites = Vec::new();
                let mut labels = Vec::new();
                let title = "Game menu";
                push_text(&mut labels, &art.font, title, (w - text_width(title, 2.0)) * 0.5, h * 0.28, 2.0, white, w, h);
                let names = ["Back to Game", "Save and Quit to Title"];
                for (i, &(x0, y0, x1, y1)) in buttons.iter().enumerate() {
                    let v0 = if hover == Some(i) { 86.0 } else { 66.0 };
                    push_quad(&mut sprites, x0, y0, x1, y1, [0.0, v0 / art.gui.h, 200.0 / art.gui.w, (v0 + 20.0) / art.gui.h], white, w, h);
                    let scale = 2.0;
                    let tx = x0 + ((x1 - x0) - text_width(names[i], scale)) * 0.5;
                    let ty = y0 + ((y1 - y0) - 8.0 * scale) * 0.5;
                    let color = if hover == Some(i) { [1.0, 1.0, 0.63, 1.0] } else { [0.88, 0.88, 0.88, 1.0] };
                    push_text(&mut labels, &art.font, names[i], tx, ty, scale, color, w, h);
                }
                groups.push((2, sprites));
                groups.push((3, labels));
                self.draw_menu_groups(frame, enc, &view, groups, false)
            }
            None => {
                let mut flat = Vec::new();
                for &(x0, y0, x1, y1) in buttons.iter() { push_quad(&mut flat, x0, y0, x1, y1, [0.0; 4], [0.45, 0.45, 0.45, 1.0], w, h); }
                groups.push((4, flat));
                self.draw_menu_groups(frame, enc, &view, groups, true)
            }
        }
    }

    fn draw_menu_groups(&self, frame: wgpu::SurfaceTexture, mut enc: wgpu::CommandEncoder, view: &wgpu::TextureView, groups: Vec<(u8, Vec<TexVertex>)>, flat: bool) -> Result<(), wgpu::SurfaceError> {
        let bufs: Vec<(wgpu::Buffer, u32, u8)> = groups.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| {
            let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("menu_group"), contents: bytemuck::cast_slice(v), usage: wgpu::BufferUsages::VERTEX });
            (buf, v.len() as u32, *k)
        }).collect();
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("menu_ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target:None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color{r:0.1,g:0.1,b:0.1,a:1.0}), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None,
            });
            rp.set_pipeline(&self.ui_tex_pipeline);
            for (buf, count, kind) in &bufs {
                let bind = if flat { &self.white.bg } else {
                    let Some(a) = self.menu_art.as_ref() else { continue };
                    match *kind { 0 => &a.background.bg, 1 => &a.logo.bg, 2 => &a.gui.bg, _ => &a.font.bg }
                };
                rp.set_bind_group(0, bind, &[]);
                rp.set_vertex_buffer(0, buf.slice(..));
                rp.draw(0..*count, 0..1);
            }
        }
        self.queue.submit(Some(enc.finish()));
        frame.present(); Ok(())
    }
}

/// Projection * view, in the column-major layout the shader expects.
/// `mat_mul(a, b)` yields `B * A` on the GPU, so the view matrix goes first.
pub fn camera_view_proj(eye:[f32;3], dir:[f32;3], aspect:f32)->[[f32;4];4]{
    let view = mat_look(eye, dir, [0.0,1.0,0.0]);
    let proj = mat_perspective(70f32.to_radians(), aspect, 0.1, 240.0);
    mat_mul(view, proj)
}

/// Applies a column-major matrix to a point and returns clip-space (x,y,z,w).
fn transform(m:[[f32;4];4], p:[f32;3])->[f32;4]{
    let v=[p[0],p[1],p[2],1.0];
    let mut r=[0f32;4];
    for row in 0..4 { r[row]=m[0][row]*v[0]+m[1][row]*v[1]+m[2][row]*v[2]+m[3][row]*v[3]; }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn view_centre_projects_to_ndc_centre_with_offset_eye() {
        // Eye away from the origin, looking down -Z: a point straight ahead must land at NDC (0,0).
        let eye=[2.0f32,64.0,3.0];
        let m = camera_view_proj(eye, [0.0,0.0,-1.0], 16.0/9.0);
        let c = transform(m, [2.0,64.0,-5.0]);
        assert!(c[3] > 0.0);
        assert!((c[0]/c[3]).abs() < 1e-4, "x ndc {}", c[0]/c[3]);
        assert!((c[1]/c[3]).abs() < 1e-4, "y ndc {}", c[1]/c[3]);
        // A point to the right of view centre must project to positive NDC x.
        let r = transform(m, [4.0,64.0,-5.0]);
        assert!(r[0]/r[3] > 0.0);
    }
    #[test]
    fn pause_button_at_hits_back_and_quit() {
        let btns = pause_buttons(1280.0, 720.0);
        assert_eq!(pause_button_at(1280.0, 720.0, (btns[0].0 + btns[0].2) * 0.5, (btns[0].1 + btns[0].3) * 0.5), Some(0));
        assert_eq!(pause_button_at(1280.0, 720.0, (btns[1].0 + btns[1].2) * 0.5, (btns[1].1 + btns[1].3) * 0.5), Some(1));
        assert_eq!(pause_button_at(1280.0, 720.0, 10.0, 10.0), None);
    }
}

fn make_depth(device:&wgpu::Device, config:&wgpu::SurfaceConfiguration)->wgpu::TextureView{
    let tex = device.create_texture(&wgpu::TextureDescriptor{label:Some("depth"), size:wgpu::Extent3d{width:config.width.max(1),height:config.height.max(1),depth_or_array_layers:1}, mip_level_count:1, sample_count:1, dimension:wgpu::TextureDimension::D2, format:wgpu::TextureFormat::Depth32Float, usage:wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats:&[]});
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn load_terrain() -> (u32,u32,Vec<u8>) {
    if let Some(assets) = RuntimeAssets::locate() {
        if let Some((w,h,rgba)) = assets.load_png_rgba("terrain.png") {
            return (w,h,rgba);
        }
    }
    // fallback checker
    let (w,h)=(256u32,256u32);
    let mut rgba = vec![255u8; (w*h*4) as usize];
    for y in 0..h { for x in 0..w { let i=((y*w+x)*4) as usize; let c = if ((x/16)+(y/16))%2==0 { 180 } else { 120 }; rgba[i]=c; rgba[i+1]=c; rgba[i+2]=c; rgba[i+3]=255; }}
    (w,h,rgba)
}


#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct UiVertex { pos: [f32;2], color: [f32;4] }
impl UiVertex {
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<UiVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute { offset:0, shader_location:0, format: wgpu::VertexFormat::Float32x2 },
                wgpu::VertexAttribute { offset:8, shader_location:1, format: wgpu::VertexFormat::Float32x4 },
            ],
        }
    }
}

const UI_TEX_SHADER: &str = r#"
@group(0) @binding(0) var ui_tex: texture_2d<f32>;
@group(0) @binding(1) var ui_samp: sampler;
struct Vin { @location(0) pos: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32> };
struct Vout { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) color: vec4<f32> };
@vertex fn vs_main(v: Vin) -> Vout { var o:Vout; o.pos=vec4<f32>(v.pos,0.0,1.0); o.uv=v.uv; o.color=v.color; return o; }
@fragment fn fs_main(v: Vout) -> @location(0) vec4<f32> { return textureSample(ui_tex, ui_samp, v.uv) * v.color; }
"#;
const UI_SHADER: &str = r#"
struct Vin { @location(0) pos: vec2<f32>, @location(1) color: vec4<f32> };
struct Vout { @builtin(position) pos: vec4<f32>, @location(0) color: vec4<f32> };
@vertex fn vs_main(v: Vin) -> Vout { var o:Vout; o.pos=vec4<f32>(v.pos,0.0,1.0); o.color=v.color; return o; }
@fragment fn fs_main(v: Vout) -> @location(0) vec4<f32> { return v.color; }
"#;
const SHADER: &str = r#"
struct Cam { view_proj: mat4x4<f32> };
@group(0) @binding(0) var<uniform> cam: Cam;
@group(1) @binding(0) var tdiff: texture_2d<f32>;
@group(1) @binding(1) var sdiff: sampler;
struct Vin { @location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec3<f32> };
struct Vout { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) color: vec3<f32>, @location(2) dist: f32 };
@vertex fn vs_main(v: Vin) -> Vout { var o:Vout; let p = cam.view_proj * vec4<f32>(v.pos, 1.0); o.pos=p; o.uv=v.uv; o.color=v.color; o.dist=p.w; return o; }
@fragment fn fs_main(v: Vout) -> @location(0) vec4<f32> {
  let tex = textureSample(tdiff, sdiff, v.uv);
  if (tex.a < 0.1) { discard; }
  let fog = clamp((v.dist - 80.0) / 120.0, 0.0, 1.0);
  let col = tex.rgb * v.color;
  let sky = vec3<f32>(0.53, 0.67, 1.0);
  return vec4<f32>(mix(col, sky, fog), tex.a);
}
"#;
