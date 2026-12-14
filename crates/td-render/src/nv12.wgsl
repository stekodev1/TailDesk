// WGSL shader: full-screen triangle NV12 (Y + interleaved UV, BT.709) -> RGBA8.
struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 2.0),
        vec2<f32>(2.0, 0.0),
        vec2<f32>(0.0, 0.0),
    );
    var out: VertexOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

@group(0) @binding(0) var tex_y: texture_2d<f32>;
@group(0) @binding(1) var tex_uv: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let y = textureSample(tex_y, samp, in.uv).r;
    let uv = textureSample(tex_uv, samp, in.uv).rg - vec2<f32>(0.5, 0.5);
    let r = clamp(y + 1.5748 * uv.y, 0.0, 1.0);
    let g = clamp(y - 0.1873 * uv.x - 0.4681 * uv.y, 0.0, 1.0);
    let b = clamp(y + 1.8556 * uv.x, 0.0, 1.0);
    return vec4<f32>(r, g, b, 1.0);
}
