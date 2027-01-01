//! Draws the bonsai with Metal and hands each frame over in a buffer that GPUI shows without copying it.
use super::{mesh::Mesh, math::*};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_core_foundation::{CFDictionary, CFRetained, CFString, CFType, kCFBooleanTrue};
use objc2_core_video::*;
use objc2_foundation::NSString;
use objc2_metal::*;
use std::{f32::consts::FRAC_PI_4, ffi::c_void, ptr::NonNull};

type Handle<T> = Retained<ProtocolObject<T>>;
type Res<T> = Result<T, String>;

const SHADOW_SIDE: usize = 2048;
const SAMPLES: usize = 4;
const POND: [f32; 2] = [0.296_984_85, 2.418_305_2];
const LANTERN: V3 = [2.333_452_4, 1., -1.555_634_9];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Moment { Dawn, Day, Dusk, Night }

impl Moment {
    /// Dawn is at 5 a.m., dusk at 4 p.m. and night at 6:30 p.m.
    pub fn at_hour(h: f32) -> Self {
        match h { h if !(5. ..18.5).contains(&h) => Self::Night, h if h < 8. => Self::Dawn, h if h < 16. => Self::Day, _ => Self::Dusk }
    }
}

/// Light at one moment: sun, sun color, sky, floor, lantern glow and the two background colors of the card.
pub type Light = [f32; 19];
pub fn light(m: Moment) -> Light {
    match m {
        Moment::Dawn => [0.0511, 0.5166, 0.8547, 2.5, 1.65, 1.35, 0.66, 0.6, 0.86, 0.42, 0.3, 0.3, 0.35, 0.969, 0.718, 0.776, 0.992, 0.902, 0.812],
        Moment::Day => [0.0201, 0.8132, 0.5817, 2.6, 2.4, 2.05, 0.62, 0.76, 0.98, 0.36, 0.33, 0.27, 0.06, 0.561, 0.718, 0.941, 0.859, 0.914, 0.984],
        Moment::Dusk => [-0.2273, 0.45, 0.8636, 3., 1.75, 0.95, 0.62, 0.54, 0.74, 0.42, 0.27, 0.22, 0.5, 0.969, 0.604, 0.494, 0.988, 0.851, 0.627],
        Moment::Night => [0.5769, 0.8159, -0.0385, 0.42, 0.55, 1.05, 0.17, 0.2, 0.46, 0.07, 0.07, 0.16, 1.7, 0.102, 0.102, 0.2, 0.275, 0.259, 0.486],
    }
}

/// Everything needed to draw one frame.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub radius: f32,
    pub background: V3,
    pub light: Light,
    /// How far into the year: 0 is January 1, 1 is December 31.
    pub year: f32,
    pub flowers: usize,
    pub turn: f32,
    pub tilt: f32,
    pub zoom: f32,
    pub elapsed: f32,
    pub reduce_motion: bool,
}

/// A frame ready for the screen.
#[derive(Clone)]
pub struct Bitmap(pub CFRetained<CVPixelBuffer>);
// SAFETY: CoreVideo counts references atomically and nobody writes to the buffer while it is on screen.
unsafe impl Send for Bitmap {}

#[repr(C)]
#[derive(Clone, Copy)]
struct Scene { view: M4, light: M4, sun: [f32; 4], warmth: [f32; 4], sky: [f32; 4], floor_light: [f32; 4], lantern: [f32; 4], eye: [f32; 4], above: [f32; 4], below: [f32; 4], background: [f32; 4], size: [f32; 4] }
#[repr(C)]
#[derive(Clone, Copy)]
struct Part { place: M4, wind: f32, kind: f32, unused: [f32; 2] }

struct GpuMesh { points: Handle<dyn MTLBuffer>, faces: Handle<dyn MTLBuffer>, n: usize }
struct Canvas { color: Handle<dyn MTLTexture>, msaa: Handle<dyn MTLTexture>, depth: Handle<dyn MTLTexture>, output: Vec<CFRetained<CVPixelBuffer>>, size: (usize, usize) }
struct Programs { part: Handle<dyn MTLRenderPipelineState>, water: Handle<dyn MTLRenderPipelineState>, shadow: Handle<dyn MTLRenderPipelineState>, sky: Handle<dyn MTLRenderPipelineState>, ground: Handle<dyn MTLRenderPipelineState>, speck: Handle<dyn MTLRenderPipelineState>, glow: Handle<dyn MTLRenderPipelineState>, color: Handle<dyn MTLRenderPipelineState> }

pub struct Renderer {
    gpu: Handle<dyn MTLDevice>,
    queue: Handle<dyn MTLCommandQueue>,
    p: Programs,
    depth_write: Handle<dyn MTLDepthStencilState>,
    depth_read: Handle<dyn MTLDepthStencilState>,
    map: Handle<dyn MTLTexture>,
    planes: CFRetained<CVMetalTextureCache>,
    island: GpuMesh, water: GpuMesh, flowers: GpuMesh, fishes: [GpuMesh; 3], clouds: [GpuMesh; 2],
    index_count: [usize; 31],
    tree: Option<(usize, GpuMesh)>,
    canvas: Option<Canvas>,
    slot: usize,
}
// SAFETY: the renderer moves whole from one thread to another and only one uses it at a time; Metal objects allow it.
unsafe impl Send for Renderer {}

fn upload_mesh(gpu: &ProtocolObject<dyn MTLDevice>, m: &Mesh) -> Res<GpuMesh> {
    let upload = |b: &[u8]| {
        // SAFETY: pointer and length come from the same slice, and Metal copies the bytes before returning.
        unsafe { gpu.newBufferWithBytes_length_options(NonNull::from(b).cast::<c_void>(), b.len(), MTLResourceOptions::StorageModeShared) }.ok_or("no memory for the mesh")
    };
    Ok(GpuMesh { points: upload(m.vertices())?, faces: upload(m.faces())?, n: m.indices })
}

fn texture(gpu: &ProtocolObject<dyn MTLDevice>, f: MTLPixelFormat, w: usize, h: usize, samples: usize, reads: bool) -> Res<Handle<dyn MTLTexture>> {
    let d = MTLTextureDescriptor::new();
    d.setPixelFormat(f);
    // SAFETY: the sizes are greater than zero and within what any Mac with Metal supports.
    unsafe { d.setWidth(w); d.setHeight(h); if samples > 1 { d.setTextureType(MTLTextureType::Type2DMultisample); d.setSampleCount(samples); } }
    d.setStorageMode(if reads { MTLStorageMode::Private } else { MTLStorageMode::Memoryless });
    d.setUsage(if reads { MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead } else { MTLTextureUsage::RenderTarget });
    gpu.newTextureWithDescriptor(&d).ok_or_else(|| "could not create a texture".into())
}

fn program(gpu: &ProtocolObject<dyn MTLDevice>, lib: &ProtocolObject<dyn MTLLibrary>, v: &str, f: Option<&str>, color: MTLPixelFormat, depth: bool, samples: usize, mix: bool) -> Res<Handle<dyn MTLRenderPipelineState>> {
    let find = |n: &str| lib.newFunctionWithName(&NSString::from_str(n)).ok_or(format!("missing {n}"));
    let d = MTLRenderPipelineDescriptor::new();
    d.setVertexFunction(Some(&*find(v)?));
    if let Some(f) = f { d.setFragmentFunction(Some(&*find(f)?)); }
    if color != MTLPixelFormat::Invalid {
        // SAFETY: index 0 always exists.
        let c = unsafe { d.colorAttachments().objectAtIndexedSubscript(0) };
        c.setPixelFormat(color);
        c.setBlendingEnabled(mix);
        c.setSourceRGBBlendFactor(MTLBlendFactor::One);
        c.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
    }
    if depth { d.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float); }
    d.setRasterSampleCount(samples);
    gpu.newRenderPipelineStateWithDescriptor_error(&d).map_err(|e| format!("{v}: {e}"))
}

type Encoder = ProtocolObject<dyn MTLRenderCommandEncoder>;
fn data<T: Copy>(l: &Encoder, x: &T, i: usize) {
    // SAFETY: `x` outlives the call, Metal copies the bytes, and the type has the same layout in the shader.
    unsafe { l.setVertexBytes_length_atIndex(NonNull::from(x).cast(), size_of::<T>(), i); l.setFragmentBytes_length_atIndex(NonNull::from(x).cast(), size_of::<T>(), i); }
}
fn draw_mesh(l: &Encoder, c: &GpuMesh, n: usize, place: M4, wind: f32, kind: f32) {
    if n == 0 { return; }
    data(l, &Part { place, wind, kind, unused: [0.; 2] }, 2);
    // SAFETY: the indices were already checked against the vertices, and `n` never exceeds the total.
    unsafe {
        l.setVertexBuffer_offset_atIndex(Some(&c.points), 0, 0);
        l.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(MTLPrimitiveType::Triangle, n.min(c.n), MTLIndexType::UInt32, &c.faces, 0);
    }
}

impl Renderer {
    pub fn new() -> Res<Self> {
        let gpu = MTLCreateSystemDefaultDevice().ok_or("this Mac has no Metal")?;
        let queue = gpu.newCommandQueue().ok_or("could not create the command queue")?;
        let lib = gpu.newLibraryWithSource_options_error(&NSString::from_str(include_str!("bonsai.metal")), None).map_err(|e| e.to_string())?;
        let (rgba, unused) = (MTLPixelFormat::RGBA8Unorm, MTLPixelFormat::Invalid);
        let p = Programs {
            part: program(&gpu, &lib, "part_v", Some("part_f"), rgba, true, SAMPLES, false)?,
            water: program(&gpu, &lib, "part_v", Some("part_f"), rgba, true, SAMPLES, true)?,
            shadow: program(&gpu, &lib, "shadow_v", None, unused, true, 1, false)?,
            sky: program(&gpu, &lib, "full_v", Some("sky_f"), rgba, true, SAMPLES, false)?,
            ground: program(&gpu, &lib, "ground_v", Some("ground_f"), rgba, true, SAMPLES, true)?,
            speck: program(&gpu, &lib, "speck_v", Some("speck_f"), rgba, true, SAMPLES, true)?,
            glow: program(&gpu, &lib, "full_v", Some("luma_f"), MTLPixelFormat::R8Unorm, false, 1, false)?,
            color: program(&gpu, &lib, "full_v", Some("chroma_f"), MTLPixelFormat::RG8Unorm, false, 1, false)?,
        };
        let depth_state = |compare, depth_write| {
            let d = MTLDepthStencilDescriptor::new(); d.setDepthCompareFunction(compare); d.setDepthWriteEnabled(depth_write);
            gpu.newDepthStencilStateWithDescriptor(&d).ok_or("could not set up depth")
        };
        let (depth_write, depth_read) = (depth_state(MTLCompareFunction::Less, true)?, depth_state(MTLCompareFunction::LessEqual, false)?);
        let map = texture(&gpu, MTLPixelFormat::Depth32Float, SHADOW_SIDE, SHADOW_SIDE, 1, true)?;
        let mut cache = std::ptr::null_mut();
        // SAFETY: the out pointer is valid and, on success, the returned reference is ours.
        let planes = unsafe {
            if CVMetalTextureCache::create(None, None, &gpu, None, NonNull::from(&mut cache)) != kCVReturnSuccess { return Err("could not set up the output".into()); }
            CFRetained::from_raw(NonNull::new(cache).ok_or("could not set up the output")?)
        };
        let reads = |n: &str| Mesh::read(n).ok_or(format!("missing mesh {n}"));
        let c = |n: &str| upload_mesh(&gpu, &reads(n)?);
        let fl = reads("flowers")?;
        Ok(Self {
            island: c("island")?, water: c("water")?, flowers: upload_mesh(&gpu, &fl)?, fishes: [c("fish1")?, c("fish2")?, c("fish3")?], clouds: [c("cloud1")?, c("cloud2")?],
            index_count: std::array::from_fn(|n| fl.index_count(n)), tree: None, canvas: None, slot: 0, gpu: gpu.clone(), queue, p, depth_write, depth_read, map, planes,
        })
    }

    fn prepare(&mut self, q: &Frame) -> Res<()> {
        let age = (q.year.clamp(0., 1.) * 20.).round() as usize;
        if self.tree.as_ref().is_none_or(|a| a.0 != age) {
            let m = Mesh::read(&format!("tree{age}")).ok_or("missing tree mesh")?;
            self.tree = Some((age, upload_mesh(&self.gpu, &m)?));
        }
        let size = (q.width, q.height);
        if self.canvas.as_ref().is_none_or(|l| l.size != size) {
            let (w, h) = size;
            let t = |f, m, reads| texture(&self.gpu, f, w, h, m, reads);
            self.canvas = Some(Canvas {
                color: t(MTLPixelFormat::RGBA8Unorm, 1, true)?, msaa: t(MTLPixelFormat::RGBA8Unorm, SAMPLES, false)?, depth: t(MTLPixelFormat::Depth32Float, SAMPLES, false)?,
                output: (0..3).map(|_| buffer(w, h)).collect::<Res<_>>()?, size,
            });
        }
        Ok(())
    }

    fn flat(&self, b: &CVPixelBuffer, i: usize, f: MTLPixelFormat) -> Res<(CFRetained<CVMetalTexture>, Handle<dyn MTLTexture>)> {
        let mut t = std::ptr::null_mut();
        // SAFETY: the buffer was created with two planes in these formats, and the out pointer is valid.
        let t = unsafe {
            let (w, h) = (CVPixelBufferGetWidthOfPlane(b, i), CVPixelBufferGetHeightOfPlane(b, i));
            if CVMetalTextureCache::create_texture_from_image(None, &self.planes, b, None, f, w, h, i, NonNull::from(&mut t)) != kCVReturnSuccess { return Err("could not open the frame".into()); }
            CFRetained::from_raw(NonNull::new(t).ok_or("could not open the frame")?)
        };
        let m = CVMetalTextureGetTexture(&t).ok_or("could not open the frame")?;
        Ok((t, m))
    }

    /// Draws and waits for the GPU to finish. Called off the UI thread.
    pub fn draw(&mut self, q: &Frame) -> Res<Bitmap> {
        self.prepare(q)?;
        self.slot = (self.slot + 1) % 3;
        let (l, tree) = (self.canvas.as_ref().ok_or("no canvas")?, &self.tree.as_ref().ok_or("no tree")?.1);
        let output = l.output[self.slot].clone();
        let t = q.elapsed;
        let night = ((q.light[12] - 0.5) / 1.2).clamp(0., 1.);
        let (e, framing) = self.scene(q, night);
        let bob = if q.reduce_motion { 0. } else { (t * 0.7).sin() * 0.05 };
        let island = place(0., bob, 0., 0., 1.);
        let wind = if q.reduce_motion { 0. } else { 1. };
        let flowers = self.index_count[q.flowers.min(30)];
        let order = self.queue.commandBuffer().ok_or("no command buffer")?;
        let encoder = |d: &MTLRenderPassDescriptor| order.renderCommandEncoderWithDescriptor(d).ok_or("could not start drawing");

        // 1. the shadow, seen from the sun
        let d = MTLRenderPassDescriptor::new();
        let z = d.depthAttachment(); z.setTexture(Some(&self.map)); z.setLoadAction(MTLLoadAction::Clear); z.setClearDepth(1.); z.setStoreAction(MTLStoreAction::Store);
        let s = encoder(&d)?;
        s.setRenderPipelineState(&self.p.shadow); s.setDepthStencilState(Some(&self.depth_write)); s.setDepthBias_slopeScale_clamp(0.00005, 1.2, 0.01);
        data(&s, &e, 1);
        draw_mesh(&s, &self.island, self.island.n, island, 0., 0.); draw_mesh(&s, tree, tree.n, island, wind, 0.); draw_mesh(&s, &self.flowers, flowers, island, 0., 0.);
        for (k, fish) in self.fishes.iter().enumerate() { draw_mesh(&s, fish, fish.n, swim(k, t, bob), -1. - k as f32, 0.); }
        s.endEncoding();

        // 2. the scene, antialiased
        let d = MTLRenderPassDescriptor::new();
        // SAFETY: index 0 always exists.
        let c = unsafe { d.colorAttachments().objectAtIndexedSubscript(0) };
        c.setTexture(Some(&l.msaa)); c.setResolveTexture(Some(&l.color)); c.setLoadAction(MTLLoadAction::DontCare); c.setStoreAction(MTLStoreAction::MultisampleResolve);
        let z = d.depthAttachment(); z.setTexture(Some(&l.depth)); z.setLoadAction(MTLLoadAction::Clear); z.setClearDepth(1.); z.setStoreAction(MTLStoreAction::DontCare);
        let s = encoder(&d)?;
        data(&s, &e, 1);
        // SAFETY: the shaders generate these points without reading any buffer, and the texture lives until the end.
        unsafe {
            s.setDepthStencilState(Some(&self.depth_read));
            s.setRenderPipelineState(&self.p.sky); s.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
            s.setRenderPipelineState(&self.p.ground); s.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::TriangleStrip, 0, 4);
            s.setFragmentTexture_atIndex(Some(&self.map), 0);
        }
        s.setRenderPipelineState(&self.p.part); s.setDepthStencilState(Some(&self.depth_write));
        draw_mesh(&s, &self.island, self.island.n, island, 0., 0.); draw_mesh(&s, tree, tree.n, island, wind, 0.); draw_mesh(&s, &self.flowers, flowers, island, 0., 0.);
        for (k, fish) in self.fishes.iter().enumerate() { draw_mesh(&s, fish, fish.n, swim(k, t, bob), -1. - k as f32, 0.); }
        let growth = smoothstep(0., 0.75, q.year);
        let ny = if framing.wide { mix(2.9, 4.3, growth) } else { mix(3.1, 3.6, growth) };
        for (cloud, x, y, z, s_, k) in [(0, -3.2, ny, -0.8, 0.9, 0.), (1, 3.3, ny - 0.75, -1.3, 0.74, 2.), (1, 1.6, ny + 0.3, -2., 0.5, 4.)] {
            let x: f32 = x + if q.reduce_motion { 0. } else { (t * 0.09 + k).sin() * 0.4 };
            let n = &self.clouds[cloud];
            let r = std::f32::consts::FRAC_1_SQRT_2;
            draw_mesh(&s, n, n.n, place((x + z) * r, y + (t * 0.4 + k).sin() * 0.06, (z - x) * r, FRAC_PI_4, s_), 0., 2.);
        }
        // water goes last because it lets what is below show through
        s.setRenderPipelineState(&self.p.water);
        draw_mesh(&s, &self.water, self.water.n, island, 0., 1.);
        let specks = specks(t, night, smoothstep(0.72, 0.95, q.year), q.reduce_motion);
        if !specks.is_empty() {
            s.setRenderPipelineState(&self.p.speck); s.setDepthStencilState(Some(&self.depth_read));
            let b: &[[f32; 8]] = &specks;
            // SAFETY: at most 26 specks of 32 bytes, under the 4 KB Metal copies inline.
            unsafe { s.setVertexBytes_length_atIndex(NonNull::from(b).cast(), size_of_val(b), 0); s.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Point, 0, b.len()); }
        }
        s.endEncoding();

        // 3. into the two planes GPUI shows
        let planes = [self.flat(&output, 0, MTLPixelFormat::R8Unorm)?, self.flat(&output, 1, MTLPixelFormat::RG8Unorm)?];
        for (pl, pr) in planes.iter().zip([&self.p.glow, &self.p.color]) {
            let d = MTLRenderPassDescriptor::new();
            // SAFETY: index 0 always exists.
            let c = unsafe { d.colorAttachments().objectAtIndexedSubscript(0) };
            c.setTexture(Some(&pl.1)); c.setLoadAction(MTLLoadAction::DontCare); c.setStoreAction(MTLStoreAction::Store);
            let s = encoder(&d)?;
            s.setRenderPipelineState(pr); data(&s, &e, 1);
            // SAFETY: the shader generates the three points, and the texture lives until the end.
            unsafe { s.setFragmentTexture_atIndex(Some(&l.color), 0); s.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3); }
            s.endEncoding();
        }
        order.commit();
        order.waitUntilCompleted();
        if let Some(e) = order.error() { return Err(e.to_string()); }
        Ok(Bitmap(output))
    }

    fn scene(&self, q: &Frame, night: f32) -> (Scene, Framing) {
        let (w, h) = (q.width as f32, q.height as f32);
        let (aspect, growth, f) = (w / h, smoothstep(0., 0.75, q.year), 0.36f32);
        let wide = aspect > 1.45;
        let (height, near) = (mix(9.1, 11.1, growth) * (1.8 / aspect).max(1.), smoothstep(1., 2.2, q.zoom));
        let dist = (if wide { height } else { (9.3 / aspect).max(14.6) }) / 2. / (f / 2.).tan() / q.zoom;
        let cy = mix(if wide { mix(0.5, 1.5, growth) } else { mix(-0.2, -0.05, growth) }, mix(1.15, 2.7, growth), near);
        let gy = FRAC_PI_4 + q.turn + if q.reduce_motion { 0. } else { (q.elapsed * 0.22).sin() * 0.13 };
        let ci = 0.42 + q.tilt;
        let eye = [gy.sin() * ci.cos() * dist, cy + ci.sin() * dist, gy.cos() * ci.cos() * dist];
        let view = mul(&lens(f, aspect, 5., 90., if wide { (aspect * 0.16).clamp(0., 0.36) * (1. - near) } else { 0. }, (if wide { 0. } else { -0.2 }) * (1. - near)), &look_at(eye, [0., cy, 0.]));
        let sun = normalize([q.light[0], q.light[1], q.light[2]]);
        let light = mul(&flat(5.6, 1., 30.), &look_at([sun[0] * 15., 1. + sun[1] * 15., sun[2] * 15.], [0., 1., 0.]));
        let v = |i: usize, w: f32| [q.light[i], q.light[i + 1], q.light[i + 2], w];
        (Scene {
            view, light, sun: [sun[0], sun[1], sun[2], 0.], warmth: v(3, 0.), sky: v(6, 0.), floor_light: v(9, 0.), lantern: [LANTERN[0], LANTERN[1], LANTERN[2], q.light[12]], eye: [eye[0], eye[1], eye[2], q.elapsed],
            above: v(13, 1.), below: v(16, 1.), background: [q.background[0], q.background[1], q.background[2], mix(0.42, 0.6, night)], size: [w, h, q.radius, h / (2. * (f / 2.).tan() * dist)],
        }, Framing { wide })
    }
}
struct Framing { wide: bool }

/// Where each koi is: all three circle the pond at the same speed, so they never catch up.
fn swim(k: usize, t: f32, bob: f32) -> M4 {
    let k = k as f32;
    let path = |t: f32| {
        let (a, r) = (t * 0.3 + k * 2.094 + 0.3 * (t * 0.21 + k * 2.4).sin(), 0.42 + 0.06 * (t * 0.17 + k * 1.9).sin());
        [a.cos() * r, a.sin() * r * 0.78]
    };
    let ([x, z], [a, b]) = (path(t), path(t + 0.05));
    place(POND[0] + x, -0.195 - 0.008 * k + bob, POND[1] + z, (z - b).atan2(a - x), 1.3)
}

/// Pseudo-random numbers that are always the same for the same seed.
fn random(s: u32) -> [f32; 4] {
    let mut x = s.wrapping_mul(0x9e37_79b9) | 1;
    std::array::from_fn(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; (x >> 8) as f32 / 16_777_216. })
}
fn specks(t: f32, night: f32, blooms: f32, reduce_motion: bool) -> Vec<[f32; 8]> {
    if reduce_motion { return vec![]; }
    (0..26u32).filter_map(|i| {
        let [a, b, c, k] = random(i + 90);
        if i % 2 == 1 && night > 0.05 {
            let pulse = (t * 1.6 + k * 20.).sin();
            Some([(a - 0.5) * 6. + (t * 0.5 + k * 9.).sin() * 0.4, 0.35 + b * 2.6 + (t * 0.7 + a * 9.).sin() * 0.3, (c - 0.5) * 6. + (t * 0.4 + b * 9.).cos() * 0.4, 0.2, 1., 0.85, 0.4, night * (0.35 + 0.65 * pulse * pulse)])
        } else if i % 2 == 0 && blooms > 0.05 {
            let f = (t * 0.07 * (0.7 + k * 0.6) + a).fract();
            Some([(b - 0.5) * 4.6 + (t * 0.8 + k * 9.).sin() * 0.4, 4.6 - f * 5.2, (c - 0.5) * 4.6 + (t * 0.6 + a * 9.).cos() * 0.4, 0.13, 1., 0.74, 0.84, blooms * (f * std::f32::consts::PI).sin().max(0.).powf(0.4)])
        } else { None }
    }).collect()
}

fn buffer(w: usize, h: usize) -> Res<CFRetained<CVPixelBuffer>> {
    let mut b = std::ptr::null_mut();
    // SAFETY: the keys are system constants, the out pointer is valid and the returned reference is ours.
    unsafe {
        let empty = CFDictionary::<CFString, CFType>::empty();
        let on: &CFType = kCFBooleanTrue.ok_or("missing system value")?.as_ref();
        let op = CFDictionary::<CFString, CFType>::from_slices(&[kCVPixelBufferIOSurfacePropertiesKey, kCVPixelBufferMetalCompatibilityKey], &[empty.as_ref(), on]);
        let r = CVPixelBufferCreate(None, w, h, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange, Some(op.as_opaque()), NonNull::from(&mut b));
        if r != kCVReturnSuccess { return Err(format!("could not create the frame ({r})")); }
        Ok(CFRetained::from_raw(NonNull::new(b).ok_or("could not create the frame")?))
    }
}

/// Copies a frame to RGB pixels, for the tests and for saving a picture.
#[cfg(test)]
pub fn pixels(i: &Bitmap) -> (usize, usize, Vec<u8>) {
    let b = &*i.0;
    // SAFETY: the buffer stays locked for reading, and we never go past the rows it declares.
    unsafe {
        CVPixelBufferLockBaseAddress(b, CVPixelBufferLockFlags::ReadOnly);
        let (w, h) = (CVPixelBufferGetWidth(b), CVPixelBufferGetHeight(b));
        let pl = |k| (CVPixelBufferGetBaseAddressOfPlane(b, k) as *const u8, CVPixelBufferGetBytesPerRowOfPlane(b, k));
        let ((y, py), (c, pc)) = (pl(0), pl(1));
        let mut o = Vec::with_capacity(w * h * 3);
        for j in 0..h { for i in 0..w {
            let (l, a) = (*y.add(j * py + i) as f32, c.add(j / 2 * pc + i / 2 * 2));
            let (cb, cr) = (*a as f32 - 127.5, *a.add(1) as f32 - 127.5);
            for v in [l + 1.402 * cr, l - 0.3441 * cb - 0.7141 * cr, l + 1.772 * cb] { o.push(v.clamp(0., 255.) as u8); }
        } }
        CVPixelBufferUnlockBaseAddress(b, CVPixelBufferLockFlags::ReadOnly);
        (w, h, o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn frame(m: Moment, year: f32) -> Frame { Frame { width: 1600, height: 800, radius: 56., background: [0.082, 0.078, 0.118], light: light(m), year, flowers: 13, turn: 0., tilt: 0., zoom: 1., elapsed: 3., reduce_motion: false } }

    #[test]
    fn each_hour_has_its_light() {
        assert_eq!([4.9, 5., 8., 16., 18.5, 23.].map(Moment::at_hour), [Moment::Night, Moment::Dawn, Moment::Day, Moment::Dusk, Moment::Night, Moment::Night]);
    }
    #[test]
    fn draws_rounded_corners_and_is_darker_at_night() {
        let mut m = Renderer::new().unwrap();
        let glow = |p: &[u8]| p.iter().map(|x| *x as f64).sum::<f64>() / p.len() as f64;
        let (w, h, day) = pixels(&m.draw(&frame(Moment::Day, 0.5)).unwrap());
        assert_eq!((w, h), (1600, 800));
        assert!(day[0].abs_diff(21) < 4 && day[2].abs_diff(30) < 4, "the corner must match the app background: {:?}", &day[..3]);
        let night = pixels(&m.draw(&frame(Moment::Night, 0.5)).unwrap()).2;
        assert!(glow(&day) > glow(&night) * 1.6);
        if let Ok(d) = std::env::var("PHOTOS") {
            for (n, m_, a) in [("dawn", Moment::Dawn, 0.), ("day", Moment::Day, 0.5), ("dusk", Moment::Dusk, 0.75), ("night", Moment::Night, 1.)] {
                let (w, h, p) = pixels(&m.draw(&frame(m_, a)).unwrap());
                let mut f = format!("P6\n{w} {h}\n255\n").into_bytes(); f.extend(p); std::fs::write(format!("{d}/{n}.ppm"), f).unwrap();
            }
        }
    }
}
