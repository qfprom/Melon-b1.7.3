// One shader stands in for the fixed-function pipeline Beta uses:
// vertex colour * constant colour * texture, alpha test, then fog.

struct Draw {
    mvp: mat4x4<f32>,
    model_view: mat4x4<f32>,
    color: vec4<f32>,
    fog_color: vec4<f32>,
    // x: mode (0 off, 1 linear, 2 exp), y: start or density, z: end, w: 1 = radial eye distance
    fog: vec4<f32>,
    // x: alpha reference (discard at or below), yz: uv offset, w: 1 = the viewport maps the depths
    misc: vec4<f32>,
};

@group(0) @binding(0) var<uniform> draw: Draw;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var tex_sampler: sampler;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VertexOut {
    // invariant: tints drawn with the depth-equal test must hit the same depths as the model below them
    @invariant @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    // How far inside the near and the far plane, and the distance for the fog.
    @location(2) eye: vec3<f32>,
};

// From OpenGL's clip space to wgpu's. The picture is drawn upside down, because OpenGL counts its rows from below: an
// edge that runs exactly through the middle of a row of pixels goes to the other side then. Present.wgsl and
// `Renderer::read_image` turn the picture back.
//
// OpenGL's depth range -w..w has to become 0..w, but doing that here costs the last bit of a depth, which decides
// between faces that share a plane. So the viewport does it, as in OpenGL: it maps 0..w to the far half of the depth
// buffer. With perspective the near half ends a tenth of a block from the eye, and there all depths are equal. The card
// must not cut anything off at 0 then; `fs` does it at the right place. Flat menus use both halves, so they are
// converted here, and the viewport leaves them alone. So are loose triangles that the card has to cut, see `runs`.
fn placed(c: vec4<f32>) -> vec4<f32> {
    let z = select((c.z + c.w) * 0.5, c.z, draw.misc.w > 0.5);
    return vec4<f32>(c.x, -c.y, z, c.w);
}

// Above 0 between the near and the far plane.
fn room(c: vec4<f32>) -> vec2<f32> {
    return vec2<f32>(c.w + c.z, c.w - c.z);
}

// Column by column with one rounding each, as the driver does it for the fixed-function pipeline.
fn transform(m: mat4x4<f32>, p: vec3<f32>) -> vec4<f32> {
    return fma(vec4<f32>(p.z), m[2], fma(vec4<f32>(p.y), m[1], p.x * m[0])) + m[3];
}

@vertex
fn vs(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    let c = transform(draw.mvp, v.pos);
    out.clip = placed(c);
    out.uv = v.uv + draw.misc.yz;
    out.color = v.color * draw.color;
    let eye = transform(draw.model_view, v.pos).xyz;
    out.eye = vec3<f32>(room(c), select(abs(eye.z), length(eye), draw.fog.w > 0.5));
    return out;
}

// Lines arrive already in OpenGL clip space, so perspective survives the CPU-side widening.
struct ClipIn {
    @location(0) pos: vec4<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_clip(v: ClipIn) -> VertexOut {
    var out: VertexOut;
    out.clip = placed(v.pos);
    out.uv = vec2<f32>(0.0);
    out.color = v.color;
    out.eye = vec3<f32>(room(v.pos), 0.0);
    return out;
}

@fragment
fn fs(in: VertexOut) -> @location(0) vec4<f32> {
    let sampled = textureSample(tex, tex_sampler, in.uv);
    var c = sampled * in.color;
    if (c.a <= draw.misc.x || min(in.eye.x, in.eye.y) < 0.0) {
        discard;
    }
    if (draw.fog.x > 0.5) {
        let dist = in.eye.z;
        var f: f32;
        if (draw.fog.x < 1.5) {
            f = (draw.fog.z - dist) / (draw.fog.z - draw.fog.y);
        } else {
            f = exp(-draw.fog.y * dist);
        }
        c = vec4<f32>(mix(draw.fog_color.rgb, c.rgb, clamp(f, 0.0, 1.0)), c.a);
    }
    return c;
}
