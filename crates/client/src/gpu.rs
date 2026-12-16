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
}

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
        let depth_view = make_depth(&device, &config);
        Self { surface, device, queue, config, pipeline, camera_buf, camera_bg, tex_bg, depth_view, meshes: HashMap::new(), ui_pipeline }
    }

    pub fn resize(&mut self, w:u32,h:u32) { if w==0||h==0 { return; } self.config.width=w; self.config.height=h; self.surface.configure(&self.device,&self.config); self.depth_view = make_depth(&self.device, &self.config); }
    pub fn update_camera(&self, game:&Game) {
        let yaw=(game.player.yaw as f32).to_radians(); let pitch=(game.player.pitch as f32).to_radians();
        let dir=[yaw.sin()*pitch.cos(), -pitch.sin(), -yaw.cos()*pitch.cos()];
        let eye=[game.player.x as f32, game.player.y as f32, game.player.z as f32];
        let view = mat_look(eye, dir, [0.0,1.0,0.0]);
        let proj = mat_perspective(70f32.to_radians(), self.config.width as f32 / self.config.height.max(1) as f32, 0.1, 240.0);
        let cam = CameraUniform { view_proj: mat_mul(proj, view) };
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

    pub fn render_menu(&mut self) -> Result<(), wgpu::SurfaceError> {
        let frame = self.surface.get_current_texture()?;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("menu_enc") });
        {
            // background
            let _rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("menu_bg"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view:&view, resolve_target:None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color{r:0.25,g:0.25,b:0.25,a:1.0}), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None,
            });
        }
        // buttons as quads
        let verts: [UiVertex; 18] = [
            // title bar
            UiVertex{pos:[-0.5,0.35],color:[0.2,0.2,0.2,0.9]}, UiVertex{pos:[0.5,0.35],color:[0.2,0.2,0.2,0.9]}, UiVertex{pos:[0.5,0.55],color:[0.2,0.2,0.2,0.9]},
            UiVertex{pos:[-0.5,0.35],color:[0.2,0.2,0.2,0.9]}, UiVertex{pos:[0.5,0.55],color:[0.2,0.2,0.2,0.9]}, UiVertex{pos:[-0.5,0.55],color:[0.2,0.2,0.2,0.9]},
            // singleplayer button
            UiVertex{pos:[-0.4,-0.05],color:[0.45,0.45,0.45,1.0]}, UiVertex{pos:[0.4,-0.05],color:[0.45,0.45,0.45,1.0]}, UiVertex{pos:[0.4,0.10],color:[0.45,0.45,0.45,1.0]},
            UiVertex{pos:[-0.4,-0.05],color:[0.45,0.45,0.45,1.0]}, UiVertex{pos:[0.4,0.10],color:[0.45,0.45,0.45,1.0]}, UiVertex{pos:[-0.4,0.10],color:[0.45,0.45,0.45,1.0]},
            // quit button
            UiVertex{pos:[-0.4,-0.30],color:[0.35,0.35,0.35,1.0]}, UiVertex{pos:[0.4,-0.30],color:[0.35,0.35,0.35,1.0]}, UiVertex{pos:[0.4,-0.15],color:[0.35,0.35,0.35,1.0]},
            UiVertex{pos:[-0.4,-0.30],color:[0.35,0.35,0.35,1.0]}, UiVertex{pos:[0.4,-0.15],color:[0.35,0.35,0.35,1.0]}, UiVertex{pos:[-0.4,-0.15],color:[0.35,0.35,0.35,1.0]},
        ];
        let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("menu"), contents: bytemuck::cast_slice(&verts), usage: wgpu::BufferUsages::VERTEX });
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("menu_ui"),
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
