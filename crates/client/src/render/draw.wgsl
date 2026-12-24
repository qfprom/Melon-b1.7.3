// One shader stands in for the fixed-function pipeline Beta uses:
// vertex colour * constant colour * texture, alpha test, then fog.

struct Draw {
    mvp: mat4x4<f32>,
    model_view: mat4x4<f32>,
    color: vec4<f32>,
    fog_color: vec4<f32>,
    // x: mode (0 off, 1 linear, 2 exp), y: start or density, z: end, w: 1 = radial eye distance
    fog: vec4<f32>,
    // x: alpha reference (discard at or below), yz: uv offset, w: unused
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
    @location(2) eye: vec3<f32>,
};

@vertex
fn vs(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    let p = vec4<f32>(v.pos, 1.0);
    let c = draw.mvp * p;
    // OpenGL depth range (-w..w) to wgpu's (0..w)
    out.clip = vec4<f32>(c.xy, (c.z + c.w) * 0.5, c.w);
    out.uv = v.uv + draw.misc.yz;
    out.color = v.color * draw.color;
    let eye = (draw.model_view * p).xyz;
    out.eye = vec3<f32>(0.0, 0.0, select(abs(eye.z), length(eye), draw.fog.w > 0.5));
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
    out.clip = vec4<f32>(v.pos.xy, (v.pos.z + v.pos.w) * 0.5, v.pos.w);
    out.uv = vec2<f32>(0.0);
    out.color = v.color;
    out.eye = vec3<f32>(0.0);
    return out;
}

@fragment
fn fs(in: VertexOut) -> @location(0) vec4<f32> {
    let sampled = textureSample(tex, tex_sampler, in.uv);
    var c = sampled * in.color;
    if (c.a <= draw.misc.x) {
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
