//! Dibuja el bonsái con Metal y entrega cada cuadro en un búfer que GPUI muestra sin copiarlo.
use super::{malla::Malla, mat::*};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_core_foundation::{CFDictionary, CFRetained, CFString, CFType, kCFBooleanTrue};
use objc2_core_video::*;
use objc2_foundation::NSString;
use objc2_metal::*;
use std::{f32::consts::FRAC_PI_4, ffi::c_void, ptr::NonNull};

type Cosa<T> = Retained<ProtocolObject<T>>;
type Res<T> = Result<T, String>;

const LADO_SOMBRA: usize = 2048;
const MUESTRAS: usize = 4;
const ESTANQUE: [f32; 2] = [0.296_984_85, 2.418_305_2];
const FAROL: V3 = [2.333_452_4, 1., -1.555_634_9];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Momento { Alba, Dia, Tarde, Noche }

impl Momento {
    /// Amanece a las 5, atardece a las 4 p. m. y anochece a las 6:30 p. m.
    pub fn a_las(h: f32) -> Self {
        match h { h if !(5. ..18.5).contains(&h) => Self::Noche, h if h < 8. => Self::Alba, h if h < 16. => Self::Dia, _ => Self::Tarde }
    }
}

/// Luz de un momento: sol, color del sol, cielo, suelo, brillo del farol y los dos colores de fondo de la tarjeta.
pub type Luz = [f32; 19];
pub fn luz(m: Momento) -> Luz {
    match m {
        Momento::Alba => [0.0511, 0.5166, 0.8547, 2.5, 1.65, 1.35, 0.66, 0.6, 0.86, 0.42, 0.3, 0.3, 0.35, 0.969, 0.718, 0.776, 0.992, 0.902, 0.812],
        Momento::Dia => [0.0201, 0.8132, 0.5817, 2.6, 2.4, 2.05, 0.62, 0.76, 0.98, 0.36, 0.33, 0.27, 0.06, 0.561, 0.718, 0.941, 0.859, 0.914, 0.984],
        Momento::Tarde => [-0.2273, 0.45, 0.8636, 3., 1.75, 0.95, 0.62, 0.54, 0.74, 0.42, 0.27, 0.22, 0.5, 0.969, 0.604, 0.494, 0.988, 0.851, 0.627],
        Momento::Noche => [0.5769, 0.8159, -0.0385, 0.42, 0.55, 1.05, 0.17, 0.2, 0.46, 0.07, 0.07, 0.16, 1.7, 0.102, 0.102, 0.2, 0.275, 0.259, 0.486],
    }
}

/// Todo lo que hace falta para dibujar un cuadro.
#[derive(Clone, Copy, Debug)]
pub struct Cuadro {
    pub ancho: usize,
    pub alto: usize,
    pub radio: f32,
    pub fondo: V3,
    pub luz: Luz,
    /// Qué tanto va del año: 0 es el 1 de enero, 1 el 31 de diciembre.
    pub anio: f32,
    pub flores: usize,
    pub giro: f32,
    pub alza: f32,
    pub acerco: f32,
    pub tiempo: f32,
    pub quieto: bool,
}

/// Un cuadro listo para la pantalla.
#[derive(Clone)]
pub struct Imagen(pub CFRetained<CVPixelBuffer>);
// SAFETY: CoreVideo cuenta las referencias de forma atómica y nadie escribe el búfer mientras se muestra.
unsafe impl Send for Imagen {}

#[repr(C)]
#[derive(Clone, Copy)]
struct Escena { vista: M4, luz: M4, sol: [f32; 4], calor: [f32; 4], cielo: [f32; 4], suelo: [f32; 4], farol: [f32; 4], ojo: [f32; 4], arriba: [f32; 4], abajo: [f32; 4], fondo: [f32; 4], medida: [f32; 4] }
#[repr(C)]
#[derive(Clone, Copy)]
struct Pieza { lugar: M4, viento: f32, tipo: f32, nada: [f32; 2] }

struct Cuerpo { puntos: Cosa<dyn MTLBuffer>, caras: Cosa<dyn MTLBuffer>, n: usize }
struct Lienzo { color: Cosa<dyn MTLTexture>, suave: Cosa<dyn MTLTexture>, hondo: Cosa<dyn MTLTexture>, salida: Vec<CFRetained<CVPixelBuffer>>, medida: (usize, usize) }
struct Programas { pieza: Cosa<dyn MTLRenderPipelineState>, agua: Cosa<dyn MTLRenderPipelineState>, sombra: Cosa<dyn MTLRenderPipelineState>, cielo: Cosa<dyn MTLRenderPipelineState>, piso: Cosa<dyn MTLRenderPipelineState>, mota: Cosa<dyn MTLRenderPipelineState>, brillo: Cosa<dyn MTLRenderPipelineState>, color: Cosa<dyn MTLRenderPipelineState> }

pub struct Motor {
    gpu: Cosa<dyn MTLDevice>,
    cola: Cosa<dyn MTLCommandQueue>,
    p: Programas,
    escribe: Cosa<dyn MTLDepthStencilState>,
    mira: Cosa<dyn MTLDepthStencilState>,
    mapa: Cosa<dyn MTLTexture>,
    planos: CFRetained<CVMetalTextureCache>,
    isla: Cuerpo, agua: Cuerpo, flores: Cuerpo, peces: [Cuerpo; 3], nubes: [Cuerpo; 2],
    hasta: [usize; 31],
    arbol: Option<(usize, Cuerpo)>,
    lienzo: Option<Lienzo>,
    turno: usize,
}
// SAFETY: el motor se pasa entero de un hilo a otro y solo lo usa uno a la vez; los objetos de Metal lo permiten.
unsafe impl Send for Motor {}

fn cuerpo(gpu: &ProtocolObject<dyn MTLDevice>, m: &Malla) -> Res<Cuerpo> {
    let sube = |b: &[u8]| {
        // SAFETY: el puntero y el largo salen de la misma porción y Metal copia los bytes antes de volver.
        unsafe { gpu.newBufferWithBytes_length_options(NonNull::from(b).cast::<c_void>(), b.len(), MTLResourceOptions::StorageModeShared) }.ok_or("sin memoria para la malla")
    };
    Ok(Cuerpo { puntos: sube(m.vertices())?, caras: sube(m.caras())?, n: m.indices })
}

fn textura(gpu: &ProtocolObject<dyn MTLDevice>, f: MTLPixelFormat, w: usize, h: usize, muestras: usize, lee: bool) -> Res<Cosa<dyn MTLTexture>> {
    let d = MTLTextureDescriptor::new();
    d.setPixelFormat(f);
    // SAFETY: las medidas son mayores que cero y caben en lo que admite cualquier Mac con Metal.
    unsafe { d.setWidth(w); d.setHeight(h); if muestras > 1 { d.setTextureType(MTLTextureType::Type2DMultisample); d.setSampleCount(muestras); } }
    d.setStorageMode(if lee { MTLStorageMode::Private } else { MTLStorageMode::Memoryless });
    d.setUsage(if lee { MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead } else { MTLTextureUsage::RenderTarget });
    gpu.newTextureWithDescriptor(&d).ok_or_else(|| "no se pudo crear una textura".into())
}

fn programa(gpu: &ProtocolObject<dyn MTLDevice>, lib: &ProtocolObject<dyn MTLLibrary>, v: &str, f: Option<&str>, color: MTLPixelFormat, hondo: bool, muestras: usize, mezcla: bool) -> Res<Cosa<dyn MTLRenderPipelineState>> {
    let busca = |n: &str| lib.newFunctionWithName(&NSString::from_str(n)).ok_or(format!("falta {n}"));
    let d = MTLRenderPipelineDescriptor::new();
    d.setVertexFunction(Some(&*busca(v)?));
    if let Some(f) = f { d.setFragmentFunction(Some(&*busca(f)?)); }
    if color != MTLPixelFormat::Invalid {
        // SAFETY: el índice 0 siempre existe.
        let c = unsafe { d.colorAttachments().objectAtIndexedSubscript(0) };
        c.setPixelFormat(color);
        c.setBlendingEnabled(mezcla);
        c.setSourceRGBBlendFactor(MTLBlendFactor::One);
        c.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
    }
    if hondo { d.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float); }
    d.setRasterSampleCount(muestras);
    gpu.newRenderPipelineStateWithDescriptor_error(&d).map_err(|e| format!("{v}: {e}"))
}

type Lapiz = ProtocolObject<dyn MTLRenderCommandEncoder>;
fn datos<T: Copy>(l: &Lapiz, x: &T, i: usize) {
    // SAFETY: `x` vive durante la llamada, Metal copia los bytes y el tipo tiene la misma forma en el sombreador.
    unsafe { l.setVertexBytes_length_atIndex(NonNull::from(x).cast(), size_of::<T>(), i); l.setFragmentBytes_length_atIndex(NonNull::from(x).cast(), size_of::<T>(), i); }
}
fn traza(l: &Lapiz, c: &Cuerpo, n: usize, lugar: M4, viento: f32, tipo: f32) {
    if n == 0 { return; }
    datos(l, &Pieza { lugar, viento, tipo, nada: [0.; 2] }, 2);
    // SAFETY: los índices ya se revisaron contra los vértices y `n` nunca pasa del total.
    unsafe {
        l.setVertexBuffer_offset_atIndex(Some(&c.puntos), 0, 0);
        l.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(MTLPrimitiveType::Triangle, n.min(c.n), MTLIndexType::UInt32, &c.caras, 0);
    }
}

impl Motor {
    pub fn nuevo() -> Res<Self> {
        let gpu = MTLCreateSystemDefaultDevice().ok_or("este Mac no tiene Metal")?;
        let cola = gpu.newCommandQueue().ok_or("no se pudo crear la cola de dibujo")?;
        let lib = gpu.newLibraryWithSource_options_error(&NSString::from_str(include_str!("bonsai.metal")), None).map_err(|e| e.to_string())?;
        let (rgba, nada) = (MTLPixelFormat::RGBA8Unorm, MTLPixelFormat::Invalid);
        let p = Programas {
            pieza: programa(&gpu, &lib, "pieza_v", Some("pieza_f"), rgba, true, MUESTRAS, false)?,
            agua: programa(&gpu, &lib, "pieza_v", Some("pieza_f"), rgba, true, MUESTRAS, true)?,
            sombra: programa(&gpu, &lib, "sombra_v", None, nada, true, 1, false)?,
            cielo: programa(&gpu, &lib, "lleno_v", Some("cielo_f"), rgba, true, MUESTRAS, false)?,
            piso: programa(&gpu, &lib, "piso_v", Some("piso_f"), rgba, true, MUESTRAS, true)?,
            mota: programa(&gpu, &lib, "mota_v", Some("mota_f"), rgba, true, MUESTRAS, true)?,
            brillo: programa(&gpu, &lib, "lleno_v", Some("brillo_f"), MTLPixelFormat::R8Unorm, false, 1, false)?,
            color: programa(&gpu, &lib, "lleno_v", Some("color_f"), MTLPixelFormat::RG8Unorm, false, 1, false)?,
        };
        let hondura = |compara, escribe| {
            let d = MTLDepthStencilDescriptor::new(); d.setDepthCompareFunction(compara); d.setDepthWriteEnabled(escribe);
            gpu.newDepthStencilStateWithDescriptor(&d).ok_or("no se pudo preparar la profundidad")
        };
        let (escribe, mira) = (hondura(MTLCompareFunction::Less, true)?, hondura(MTLCompareFunction::LessEqual, false)?);
        let mapa = textura(&gpu, MTLPixelFormat::Depth32Float, LADO_SOMBRA, LADO_SOMBRA, 1, true)?;
        let mut cache = std::ptr::null_mut();
        // SAFETY: el puntero de salida es válido y, si todo va bien, la referencia que llega es nuestra.
        let planos = unsafe {
            if CVMetalTextureCache::create(None, None, &gpu, None, NonNull::from(&mut cache)) != kCVReturnSuccess { return Err("no se pudo preparar la salida".into()); }
            CFRetained::from_raw(NonNull::new(cache).ok_or("no se pudo preparar la salida")?)
        };
        let lee = |n: &str| Malla::leer(n).ok_or(format!("falta la malla {n}"));
        let c = |n: &str| cuerpo(&gpu, &lee(n)?);
        let fl = lee("flores")?;
        Ok(Self {
            isla: c("isla")?, agua: c("agua")?, flores: cuerpo(&gpu, &fl)?, peces: [c("pez1")?, c("pez2")?, c("pez3")?], nubes: [c("nube1")?, c("nube2")?],
            hasta: std::array::from_fn(|n| fl.hasta(n)), arbol: None, lienzo: None, turno: 0, gpu: gpu.clone(), cola, p, escribe, mira, mapa, planos,
        })
    }

    fn preparar(&mut self, q: &Cuadro) -> Res<()> {
        let edad = (q.anio.clamp(0., 1.) * 20.).round() as usize;
        if self.arbol.as_ref().is_none_or(|a| a.0 != edad) {
            let m = Malla::leer(&format!("arbol{edad}")).ok_or("falta la malla del árbol")?;
            self.arbol = Some((edad, cuerpo(&self.gpu, &m)?));
        }
        let medida = (q.ancho, q.alto);
        if self.lienzo.as_ref().is_none_or(|l| l.medida != medida) {
            let (w, h) = medida;
            let t = |f, m, lee| textura(&self.gpu, f, w, h, m, lee);
            self.lienzo = Some(Lienzo {
                color: t(MTLPixelFormat::RGBA8Unorm, 1, true)?, suave: t(MTLPixelFormat::RGBA8Unorm, MUESTRAS, false)?, hondo: t(MTLPixelFormat::Depth32Float, MUESTRAS, false)?,
                salida: (0..3).map(|_| bufer(w, h)).collect::<Res<_>>()?, medida,
            });
        }
        Ok(())
    }

    fn plano(&self, b: &CVPixelBuffer, i: usize, f: MTLPixelFormat) -> Res<(CFRetained<CVMetalTexture>, Cosa<dyn MTLTexture>)> {
        let mut t = std::ptr::null_mut();
        // SAFETY: el búfer se creó con dos planos de estos formatos y el puntero de salida es válido.
        let t = unsafe {
            let (w, h) = (CVPixelBufferGetWidthOfPlane(b, i), CVPixelBufferGetHeightOfPlane(b, i));
            if CVMetalTextureCache::create_texture_from_image(None, &self.planos, b, None, f, w, h, i, NonNull::from(&mut t)) != kCVReturnSuccess { return Err("no se pudo abrir el cuadro".into()); }
            CFRetained::from_raw(NonNull::new(t).ok_or("no se pudo abrir el cuadro")?)
        };
        let m = CVMetalTextureGetTexture(&t).ok_or("no se pudo abrir el cuadro")?;
        Ok((t, m))
    }

    /// Dibuja y espera a que la tarjeta gráfica termine. Se llama fuera del hilo de la interfaz.
    pub fn dibujar(&mut self, q: &Cuadro) -> Res<Imagen> {
        self.preparar(q)?;
        self.turno = (self.turno + 1) % 3;
        let (l, arbol) = (self.lienzo.as_ref().ok_or("sin lienzo")?, &self.arbol.as_ref().ok_or("sin árbol")?.1);
        let salida = l.salida[self.turno].clone();
        let t = q.tiempo;
        let noche = ((q.luz[12] - 0.5) / 1.2).clamp(0., 1.);
        let (e, medio) = self.escena(q, noche);
        let flota = if q.quieto { 0. } else { (t * 0.7).sin() * 0.05 };
        let isla = lugar(0., flota, 0., 0., 1.);
        let viento = if q.quieto { 0. } else { 1. };
        let flores = self.hasta[q.flores.min(30)];
        let orden = self.cola.commandBuffer().ok_or("sin orden de dibujo")?;
        let lapiz = |d: &MTLRenderPassDescriptor| orden.renderCommandEncoderWithDescriptor(d).ok_or("no se pudo empezar a dibujar");

        // 1. la sombra, vista desde el sol
        let d = MTLRenderPassDescriptor::new();
        let z = d.depthAttachment(); z.setTexture(Some(&self.mapa)); z.setLoadAction(MTLLoadAction::Clear); z.setClearDepth(1.); z.setStoreAction(MTLStoreAction::Store);
        let s = lapiz(&d)?;
        s.setRenderPipelineState(&self.p.sombra); s.setDepthStencilState(Some(&self.escribe)); s.setDepthBias_slopeScale_clamp(0.00005, 1.2, 0.01);
        datos(&s, &e, 1);
        traza(&s, &self.isla, self.isla.n, isla, 0., 0.); traza(&s, arbol, arbol.n, isla, viento, 0.); traza(&s, &self.flores, flores, isla, 0., 0.);
        for (k, pez) in self.peces.iter().enumerate() { traza(&s, pez, pez.n, nado(k, t, flota), -1. - k as f32, 0.); }
        s.endEncoding();

        // 2. la escena, con bordes suaves
        let d = MTLRenderPassDescriptor::new();
        // SAFETY: el índice 0 siempre existe.
        let c = unsafe { d.colorAttachments().objectAtIndexedSubscript(0) };
        c.setTexture(Some(&l.suave)); c.setResolveTexture(Some(&l.color)); c.setLoadAction(MTLLoadAction::DontCare); c.setStoreAction(MTLStoreAction::MultisampleResolve);
        let z = d.depthAttachment(); z.setTexture(Some(&l.hondo)); z.setLoadAction(MTLLoadAction::Clear); z.setClearDepth(1.); z.setStoreAction(MTLStoreAction::DontCare);
        let s = lapiz(&d)?;
        datos(&s, &e, 1);
        // SAFETY: los sombreadores generan estos puntos sin leer ningún búfer y la textura sigue viva hasta el final.
        unsafe {
            s.setDepthStencilState(Some(&self.mira));
            s.setRenderPipelineState(&self.p.cielo); s.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
            s.setRenderPipelineState(&self.p.piso); s.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::TriangleStrip, 0, 4);
            s.setFragmentTexture_atIndex(Some(&self.mapa), 0);
        }
        s.setRenderPipelineState(&self.p.pieza); s.setDepthStencilState(Some(&self.escribe));
        traza(&s, &self.isla, self.isla.n, isla, 0., 0.); traza(&s, arbol, arbol.n, isla, viento, 0.); traza(&s, &self.flores, flores, isla, 0., 0.);
        for (k, pez) in self.peces.iter().enumerate() { traza(&s, pez, pez.n, nado(k, t, flota), -1. - k as f32, 0.); }
        let crece = suave(0., 0.75, q.anio);
        let ny = if medio.ancho { mezcla(2.9, 4.3, crece) } else { mezcla(3.1, 3.6, crece) };
        for (nube, x, y, z, s_, k) in [(0, -3.2, ny, -0.8, 0.9, 0.), (1, 3.3, ny - 0.75, -1.3, 0.74, 2.), (1, 1.6, ny + 0.3, -2., 0.5, 4.)] {
            let x: f32 = x + if q.quieto { 0. } else { (t * 0.09 + k).sin() * 0.4 };
            let n = &self.nubes[nube];
            let r = std::f32::consts::FRAC_1_SQRT_2;
            traza(&s, n, n.n, lugar((x + z) * r, y + (t * 0.4 + k).sin() * 0.06, (z - x) * r, FRAC_PI_4, s_), 0., 2.);
        }
        // el agua va de última porque deja ver lo que hay debajo
        s.setRenderPipelineState(&self.p.agua);
        traza(&s, &self.agua, self.agua.n, isla, 0., 1.);
        let motas = motas(t, noche, suave(0.72, 0.95, q.anio), q.quieto);
        if !motas.is_empty() {
            s.setRenderPipelineState(&self.p.mota); s.setDepthStencilState(Some(&self.mira));
            let b: &[[f32; 8]] = &motas;
            // SAFETY: son a lo sumo 26 motas de 32 bytes, menos de los 4 KB que Metal copia en el momento.
            unsafe { s.setVertexBytes_length_atIndex(NonNull::from(b).cast(), size_of_val(b), 0); s.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Point, 0, b.len()); }
        }
        s.endEncoding();

        // 3. a los dos planos que muestra GPUI
        let planos = [self.plano(&salida, 0, MTLPixelFormat::R8Unorm)?, self.plano(&salida, 1, MTLPixelFormat::RG8Unorm)?];
        for (pl, pr) in planos.iter().zip([&self.p.brillo, &self.p.color]) {
            let d = MTLRenderPassDescriptor::new();
            // SAFETY: el índice 0 siempre existe.
            let c = unsafe { d.colorAttachments().objectAtIndexedSubscript(0) };
            c.setTexture(Some(&pl.1)); c.setLoadAction(MTLLoadAction::DontCare); c.setStoreAction(MTLStoreAction::Store);
            let s = lapiz(&d)?;
            s.setRenderPipelineState(pr); datos(&s, &e, 1);
            // SAFETY: el sombreador genera los tres puntos y la textura sigue viva hasta el final.
            unsafe { s.setFragmentTexture_atIndex(Some(&l.color), 0); s.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3); }
            s.endEncoding();
        }
        orden.commit();
        orden.waitUntilCompleted();
        if let Some(e) = orden.error() { return Err(e.to_string()); }
        Ok(Imagen(salida))
    }

    fn escena(&self, q: &Cuadro, noche: f32) -> (Escena, Encuadre) {
        let (w, h) = (q.ancho as f32, q.alto as f32);
        let (asp, crece, f) = (w / h, suave(0., 0.75, q.anio), 0.36f32);
        let ancho = asp > 1.45;
        let (alto, cerca) = (mezcla(9.1, 11.1, crece) * (1.8 / asp).max(1.), suave(1., 2.2, q.acerco));
        let dist = (if ancho { alto } else { (9.3 / asp).max(14.6) }) / 2. / (f / 2.).tan() / q.acerco;
        let cy = mezcla(if ancho { mezcla(0.5, 1.5, crece) } else { mezcla(-0.2, -0.05, crece) }, mezcla(1.15, 2.7, crece), cerca);
        let gy = FRAC_PI_4 + q.giro + if q.quieto { 0. } else { (q.tiempo * 0.22).sin() * 0.13 };
        let ci = 0.42 + q.alza;
        let ojo = [gy.sin() * ci.cos() * dist, cy + ci.sin() * dist, gy.cos() * ci.cos() * dist];
        let vista = por(&lente(f, asp, 5., 90., if ancho { (asp * 0.16).clamp(0., 0.36) * (1. - cerca) } else { 0. }, (if ancho { 0. } else { -0.2 }) * (1. - cerca)), &mirar(ojo, [0., cy, 0.]));
        let sol = uni([q.luz[0], q.luz[1], q.luz[2]]);
        let luz = por(&plano(5.6, 1., 30.), &mirar([sol[0] * 15., 1. + sol[1] * 15., sol[2] * 15.], [0., 1., 0.]));
        let v = |i: usize, w: f32| [q.luz[i], q.luz[i + 1], q.luz[i + 2], w];
        (Escena {
            vista, luz, sol: [sol[0], sol[1], sol[2], 0.], calor: v(3, 0.), cielo: v(6, 0.), suelo: v(9, 0.), farol: [FAROL[0], FAROL[1], FAROL[2], q.luz[12]], ojo: [ojo[0], ojo[1], ojo[2], q.tiempo],
            arriba: v(13, 1.), abajo: v(16, 1.), fondo: [q.fondo[0], q.fondo[1], q.fondo[2], mezcla(0.42, 0.6, noche)], medida: [w, h, q.radio, h / (2. * (f / 2.).tan() * dist)],
        }, Encuadre { ancho })
    }
}
struct Encuadre { ancho: bool }

/// Dónde va cada koi: los tres dan vueltas al estanque con la misma prisa, sin alcanzarse.
fn nado(k: usize, t: f32, flota: f32) -> M4 {
    let k = k as f32;
    let ruta = |t: f32| {
        let (a, r) = (t * 0.3 + k * 2.094 + 0.3 * (t * 0.21 + k * 2.4).sin(), 0.42 + 0.06 * (t * 0.17 + k * 1.9).sin());
        [a.cos() * r, a.sin() * r * 0.78]
    };
    let ([x, z], [a, b]) = (ruta(t), ruta(t + 0.05));
    lugar(ESTANQUE[0] + x, -0.195 - 0.008 * k + flota, ESTANQUE[1] + z, (z - b).atan2(a - x), 1.3)
}

/// Azar que siempre da lo mismo para la misma semilla.
fn azar(s: u32) -> [f32; 4] {
    let mut x = s.wrapping_mul(0x9e37_79b9) | 1;
    std::array::from_fn(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; (x >> 8) as f32 / 16_777_216. })
}
fn motas(t: f32, noche: f32, florece: f32, quieto: bool) -> Vec<[f32; 8]> {
    if quieto { return vec![]; }
    (0..26u32).filter_map(|i| {
        let [a, b, c, k] = azar(i + 90);
        if i % 2 == 1 && noche > 0.05 {
            let pulso = (t * 1.6 + k * 20.).sin();
            Some([(a - 0.5) * 6. + (t * 0.5 + k * 9.).sin() * 0.4, 0.35 + b * 2.6 + (t * 0.7 + a * 9.).sin() * 0.3, (c - 0.5) * 6. + (t * 0.4 + b * 9.).cos() * 0.4, 0.2, 1., 0.85, 0.4, noche * (0.35 + 0.65 * pulso * pulso)])
        } else if i % 2 == 0 && florece > 0.05 {
            let f = (t * 0.07 * (0.7 + k * 0.6) + a).fract();
            Some([(b - 0.5) * 4.6 + (t * 0.8 + k * 9.).sin() * 0.4, 4.6 - f * 5.2, (c - 0.5) * 4.6 + (t * 0.6 + a * 9.).cos() * 0.4, 0.13, 1., 0.74, 0.84, florece * (f * std::f32::consts::PI).sin().max(0.).powf(0.4)])
        } else { None }
    }).collect()
}

fn bufer(w: usize, h: usize) -> Res<CFRetained<CVPixelBuffer>> {
    let mut b = std::ptr::null_mut();
    // SAFETY: las claves son constantes del sistema, el puntero de salida es válido y la referencia que llega es nuestra.
    unsafe {
        let vacio = CFDictionary::<CFString, CFType>::empty();
        let si: &CFType = kCFBooleanTrue.ok_or("falta un valor del sistema")?.as_ref();
        let op = CFDictionary::<CFString, CFType>::from_slices(&[kCVPixelBufferIOSurfacePropertiesKey, kCVPixelBufferMetalCompatibilityKey], &[vacio.as_ref(), si]);
        let r = CVPixelBufferCreate(None, w, h, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange, Some(op.as_opaque()), NonNull::from(&mut b));
        if r != kCVReturnSuccess { return Err(format!("no se pudo crear el cuadro ({r})")); }
        Ok(CFRetained::from_raw(NonNull::new(b).ok_or("no se pudo crear el cuadro")?))
    }
}

/// Copia un cuadro a píxeles RGB, para las pruebas y para guardar una foto.
#[cfg(test)]
pub fn pixeles(i: &Imagen) -> (usize, usize, Vec<u8>) {
    let b = &*i.0;
    // SAFETY: el búfer queda bloqueado para leer y nunca se pasa de las filas que él mismo declara.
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
mod pruebas {
    use super::*;
    pub fn cuadro(m: Momento, anio: f32) -> Cuadro { Cuadro { ancho: 1600, alto: 800, radio: 56., fondo: [0.082, 0.078, 0.118], luz: luz(m), anio, flores: 13, giro: 0., alza: 0., acerco: 1., tiempo: 3., quieto: false } }

    #[test]
    fn cada_hora_tiene_su_luz() {
        assert_eq!([4.9, 5., 8., 16., 18.5, 23.].map(Momento::a_las), [Momento::Noche, Momento::Alba, Momento::Dia, Momento::Tarde, Momento::Noche, Momento::Noche]);
    }
    #[test]
    fn dibuja_la_isla_con_esquinas_redondas_y_de_noche_es_mas_oscura() {
        let mut m = Motor::nuevo().unwrap();
        let brillo = |p: &[u8]| p.iter().map(|x| *x as f64).sum::<f64>() / p.len() as f64;
        let (w, h, dia) = pixeles(&m.dibujar(&cuadro(Momento::Dia, 0.5)).unwrap());
        assert_eq!((w, h), (1600, 800));
        assert!(dia[0].abs_diff(21) < 4 && dia[2].abs_diff(30) < 4, "la esquina debe ser el fondo de la app: {:?}", &dia[..3]);
        let noche = pixeles(&m.dibujar(&cuadro(Momento::Noche, 0.5)).unwrap()).2;
        assert!(brillo(&dia) > brillo(&noche) * 1.6);
        if let Ok(d) = std::env::var("FOTOS") {
            for (n, m_, a) in [("alba", Momento::Alba, 0.), ("dia", Momento::Dia, 0.5), ("tarde", Momento::Tarde, 0.75), ("noche", Momento::Noche, 1.)] {
                let (w, h, p) = pixeles(&m.dibujar(&cuadro(m_, a)).unwrap());
                let mut f = format!("P6\n{w} {h}\n255\n").into_bytes(); f.extend(p); std::fs::write(format!("{d}/{n}.ppm"), f).unwrap();
            }
        }
    }
}
