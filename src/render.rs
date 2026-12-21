//! Rendu Direct2D. L'îlot dessine sur le GPU (chaîne d'échange DXGI + DirectComposition) ;
//! le menu, et l'îlot si le GPU est indisponible, passent par une image 32 bits et une fenêtre en couches.
use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use windows::core::*;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

pub const IDENTITY: Matrix3x2 = Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 };

/// `a` then `b` (Direct2D uses row vectors: p' = p · a · b).
pub fn mul(a: &Matrix3x2, b: &Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        M11: a.M11 * b.M11 + a.M12 * b.M21,
        M12: a.M11 * b.M12 + a.M12 * b.M22,
        M21: a.M21 * b.M11 + a.M22 * b.M21,
        M22: a.M21 * b.M12 + a.M22 * b.M22,
        M31: a.M31 * b.M11 + a.M32 * b.M21 + b.M31,
        M32: a.M31 * b.M12 + a.M32 * b.M22 + b.M32,
    }
}

/// Scale by `k` around (cx, cy), then move by (dx, dy).
pub fn scale_about(cx: f32, cy: f32, k: f32, dx: f32, dy: f32) -> Matrix3x2 {
    Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: cx * (1.0 - k) + dx, M32: cy * (1.0 - k) + dy }
}

/// How a content layer is put back on screen.
#[derive(Clone, Copy)]
pub struct Composite {
    pub opacity: f32,
    pub scale: f32,
    pub center: (f32, f32),
    pub offset: (f32, f32),
    /// Gaussian blur, in DIPs (0 = sharp).
    pub blur: f32,
    /// Top-to-bottom reveal: everything above `y` is visible, fading out over `feather` below it.
    pub reveal: Option<(f32, f32)>,
}

struct Cpu {
    dcrt: ID2D1DCRenderTarget,
    dc: HDC,
    bitmap: HBITMAP,
    original_bitmap: HGDIOBJ,
    bits: *mut core::ffi::c_void,
}

struct Gpu {
    ctx: ID2D1DeviceContext,
    swap: IDXGISwapChain1,
    target: Option<ID2D1Bitmap1>,
    /// Content layers: the one being drawn, and the previous view during a page transition.
    scene: RefCell<Option<ID2D1Bitmap1>>,
    previous: RefCell<Option<ID2D1Bitmap1>>,
    blur: ID2D1Effect,
    _dcomp: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
}

enum Backend {
    Cpu(Cpu),
    Gpu(Gpu),
    /// The GPU was reset (driver update, TDR): `recover` builds a new device.
    Lost,
}

fn pt((x, y): (f32, f32)) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

pub type Rect = (f32, f32, f32, f32); // x, y, largeur, hauteur

fn d2r((x, y, w, h): Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

pub fn rgba(hex: u32, a: f32) -> D2D1_COLOR_F {
    let c = |s: u32| ((hex >> s) & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: c(16), g: c(8), b: c(0), a }
}

pub struct Renderer {
    pub rt: ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    backend: Backend,
    dpi: f32,
    /// Drawing failed because the GPU went away.
    lost: Cell<bool>,
    /// Snapshot support: keep a copy of the next presented frame (premultiplied BGRA).
    pub capture: Cell<bool>,
    captured: RefCell<Vec<u8>>,
    pub small: IDWriteTextFormat,
    /// Dedicated formats let DirectWrite select script-appropriate shaping and fallback.
    pub lyric: IDWriteTextFormat,
    pub lyric_cjk: IDWriteTextFormat,
    pub lyric_cyrillic: IDWriteTextFormat,
    pub lyric_korean: IDWriteTextFormat,
    pub body: IDWriteTextFormat,
    pub big: IDWriteTextFormat,
    /// Page titles: smaller than the clock so headers never crowd their action buttons.
    pub h1: IDWriteTextFormat,
    /// Secondary captions (module hints, dock labels).
    pub tiny: IDWriteTextFormat,
    /// Segoe Fluent Icons (Windows 11) or Segoe MDL2 Assets (Windows 10).
    pub icon: IDWriteTextFormat,
    pub icon_lg: IDWriteTextFormat,
    size: (i32, i32),
    wic: IWICImagingFactory,
    factory: ID2D1Factory,
    writer: IDWriteFactory,
    /// Opacité appliquée à tout ce qui est dessiné (fondus).
    pub alpha: std::cell::Cell<f32>,
    /// Polices des grandes paroles, dans l'ordre de `lyrics::Script`.
    pub lyr_fonts: Vec<IDWriteTextFormat>,
    /// Les idéogrammes sans kana sont dessinés à la japonaise quand le morceau est japonais.
    pub han_japanese: std::cell::Cell<bool>,
}

impl Renderer {
    /// Image in memory, shown with `UpdateLayeredWindow` (window created with WS_EX_LAYERED).
    pub unsafe fn new(w: i32, h: i32, dpi: f32) -> Result<Self> {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dcrt = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: dpi,
            dpiY: dpi,
            ..Default::default()
        })?;
        let dc = CreateCompatibleDC(None);
        let (bmp, bits) = dib(dc, w, h)?;
        let original_bitmap = SelectObject(dc, bmp);
        dcrt.BindDC(dc, &RECT { left: 0, top: 0, right: w, bottom: h })?;
        let rt: ID2D1RenderTarget = dcrt.cast()?;
        Self::build(factory, rt, Backend::Cpu(Cpu { dcrt, dc, bitmap: bmp, original_bitmap, bits }), w, h, dpi)
    }

    /// The D3D11 device: the graphics card, or WARP (software) when there is none.
    unsafe fn device() -> Result<ID3D11Device> {
        for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
            let mut device = None;
            let created = D3D11CreateDevice(None, driver, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None);
            if let (Ok(()), Some(device)) = (created, device) {
                return Ok(device);
            }
        }
        Err(Error::from(E_FAIL))
    }

    unsafe fn gpu(factory: &ID2D1Factory1, hwnd: HWND, w: i32, h: i32, dpi: f32) -> Result<Gpu> {
        let device = Self::device()?;
        let dxgi: IDXGIDevice1 = device.cast()?;
        // One frame in flight: Present waits for the next refresh, so each frame is drawn for a known vsync.
        let _ = dxgi.SetMaximumFrameLatency(1);
        let ctx = factory.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let dxgi_factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w.max(1) as u32,
            Height: h.max(1) as u32,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        let swap = dxgi_factory.CreateSwapChainForComposition(&device, &desc, None)?;
        let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
        let target = dcomp.CreateTargetForHwnd(hwnd, true)?;
        let visual = dcomp.CreateVisual()?;
        visual.SetContent(&swap)?;
        target.SetRoot(&visual)?;
        dcomp.Commit()?;
        let blur = ctx.CreateEffect(&CLSID_D2D1GaussianBlur)?;
        let mut gpu = Gpu { ctx, swap, target: None, scene: RefCell::new(None), previous: RefCell::new(None), blur, _dcomp: dcomp, _target: target, _visual: visual };
        gpu.bind(dpi)?;
        Ok(gpu)
    }

    /// GPU drawing straight into the window's composition surface (window created with WS_EX_NOREDIRECTIONBITMAP).
    pub unsafe fn new_gpu(hwnd: HWND, w: i32, h: i32, dpi: f32) -> Result<Self> {
        let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let gpu = Self::gpu(&factory, hwnd, w, h, dpi)?;
        let rt: ID2D1RenderTarget = gpu.ctx.cast()?;
        Self::build(factory.cast()?, rt, Backend::Gpu(gpu), w, h, dpi)
    }

    pub fn is_gpu(&self) -> bool {
        matches!(self.backend, Backend::Gpu(_))
    }

    pub fn lost(&self) -> bool {
        self.lost.get()
    }

    /// Rebuilds the GPU device after a reset. Images made by the old device (album art) must be decoded again.
    pub unsafe fn recover(&mut self, hwnd: HWND) -> Result<()> {
        self.backend = Backend::Lost;
        let factory: ID2D1Factory1 = self.factory.cast()?;
        let gpu = Self::gpu(&factory, hwnd, self.size.0, self.size.1, self.dpi)?;
        self.rt = gpu.ctx.cast()?;
        self.rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        self.brush = self.rt.CreateSolidColorBrush(&rgba(0xffffff, 1.0), None)?;
        self.backend = Backend::Gpu(gpu);
        self.lost.set(false);
        Ok(())
    }

    unsafe fn build(factory: ID2D1Factory, rt: ID2D1RenderTarget, backend: Backend, w: i32, h: i32, dpi: f32) -> Result<Self> {
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush = rt.CreateSolidColorBrush(&rgba(0xffffff, 1.0), None)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let font = |size: f32, weight: DWRITE_FONT_WEIGHT| -> Result<IDWriteTextFormat> {
            let f = dw.CreateTextFormat(w!("Segoe UI Variable Display"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("fr-FR"))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(f)
        };
        // Text that does not fit ends with "…" instead of being cut mid-glyph.
        let trimmed = |size: f32, weight: DWRITE_FONT_WEIGHT| -> Result<IDWriteTextFormat> {
            let f = font(size, weight)?;
            if let Ok(sign) = dw.CreateEllipsisTrimmingSign(&f) {
                let trim = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                let _ = f.SetTrimming(&trim, &sign);
            }
            Ok(f)
        };
        let icon_family = {
            let mut collection = None;
            let mut index = 0u32;
            let mut exists = BOOL(0);
            let fluent = dw.GetSystemFontCollection(&mut collection, false).is_ok()
                && collection.is_some_and(|c| c.FindFamilyName(w!("Segoe Fluent Icons"), &mut index, &mut exists).is_ok() && exists.as_bool());
            if fluent { w!("Segoe Fluent Icons") } else { w!("Segoe MDL2 Assets") }
        };
        let icon_font = |size: f32| -> Result<IDWriteTextFormat> {
            let f = dw.CreateTextFormat(icon_family, None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-US"))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(f)
        };
        let lyric_font = |family: PCWSTR, locale: PCWSTR| -> Result<IDWriteTextFormat> {
            let f = dw.CreateTextFormat(family, None, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL, 13.0, locale).or_else(|_| font(13.0, DWRITE_FONT_WEIGHT_MEDIUM))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if let Ok(sign) = dw.CreateEllipsisTrimmingSign(&f) {
                let trim = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                let _ = f.SetTrimming(&trim, &sign);
            }
            Ok(f)
        };
        let lyric = lyric_font(w!("Segoe UI"), w!("en-US"))?;
        let lyric_cjk = lyric_font(w!("Yu Gothic UI"), w!("ja-JP"))?;
        let lyric_cyrillic = lyric_font(w!("Segoe UI"), w!("ru-RU"))?;
        let lyric_korean = lyric_font(w!("Malgun Gothic"), w!("ko-KR"))?;
        let big = |family: PCWSTR, locale: PCWSTR, rtl: bool| -> Result<IDWriteTextFormat> {
            let f = dw.CreateTextFormat(family, None, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 24.0, locale)
                .or_else(|_| font(24.0, DWRITE_FONT_WEIGHT_SEMI_BOLD))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if rtl { f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?; }
            Ok(f)
        };
        let lyr_fonts = vec![
            big(w!("Segoe UI Variable Display"), w!("en-US"), false)?, big(w!("Yu Gothic UI"), w!("ja-JP"), false)?,
            big(w!("Microsoft YaHei UI"), w!("zh-CN"), false)?, big(w!("Malgun Gothic"), w!("ko-KR"), false)?,
            big(w!("Segoe UI"), w!("ru-RU"), false)?, big(w!("Segoe UI"), w!("ar-SA"), true)?,
            big(w!("Segoe UI"), w!("he-IL"), true)?, big(w!("Leelawadee UI"), w!("th-TH"), false)?,
            big(w!("Nirmala UI"), w!("hi-IN"), false)?,
        ];
        Ok(Self {
            lyr_fonts,
            small: trimmed(12.0, DWRITE_FONT_WEIGHT_NORMAL)?,
            lyric,
            lyric_cjk,
            lyric_cyrillic,
            lyric_korean,
            body: trimmed(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            big: trimmed(30.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            h1: trimmed(22.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            tiny: trimmed(11.0, DWRITE_FONT_WEIGHT_NORMAL)?,
            icon: icon_font(14.0)?,
            icon_lg: icon_font(17.0)?,
            writer: dw,
            wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
            rt,
            factory,
            alpha: Cell::new(1.0),
            han_japanese: Cell::new(false),
            brush,
            backend,
            dpi,
            lost: Cell::new(false),
            capture: Cell::new(false),
            captured: RefCell::new(Vec::new()),
            size: (w, h),
        })
    }

    pub unsafe fn resize(&mut self, w: i32, h: i32, dpi: f32) -> Result<()> {
        match &mut self.backend {
            Backend::Cpu(cpu) => {
                let (bitmap, bits) = dib(cpu.dc, w, h)?;
                let previous = SelectObject(cpu.dc, bitmap);
                if let Err(error) = cpu.dcrt.BindDC(cpu.dc, &RECT { left: 0, top: 0, right: w, bottom: h }) {
                    let _ = SelectObject(cpu.dc, previous);
                    let _ = DeleteObject(bitmap);
                    return Err(error);
                }
                let _ = DeleteObject(previous);
                cpu.bitmap = bitmap;
                cpu.bits = bits;
            }
            Backend::Gpu(gpu) => {
                gpu.ctx.SetTarget(None::<&ID2D1Image>);
                gpu.target = None;
                *gpu.scene.borrow_mut() = None;
                *gpu.previous.borrow_mut() = None;
                gpu.swap.ResizeBuffers(0, w.max(1) as u32, h.max(1) as u32, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                gpu.bind(dpi)?;
            }
            Backend::Lost => {}
        }
        self.rt.SetDpi(dpi, dpi);
        self.dpi = dpi;
        self.size = (w, h);
        Ok(())
    }

    /// Draws into a content layer instead of the screen, so it can be faded, scaled and blurred as one piece.
    /// Returns false without a GPU: the caller then draws directly.
    pub unsafe fn begin_layer(&self) -> bool {
        let Backend::Gpu(gpu) = &self.backend else { return false };
        if gpu.scene.borrow().is_none() {
            *gpu.scene.borrow_mut() = gpu.layer_bitmap(self.size, self.dpi).ok();
        }
        let scene = gpu.scene.borrow();
        let Some(scene) = scene.as_ref() else { return false };
        gpu.ctx.SetTarget(scene);
        gpu.ctx.Clear(Some(&rgba(0, 0.0)));
        true
    }

    pub unsafe fn end_layer(&self) {
        if let Backend::Gpu(gpu) = &self.backend {
            if let Some(target) = &gpu.target {
                gpu.ctx.SetTarget(target);
            }
        }
    }

    /// Keeps the last drawn layer as the "previous view" (page transitions); the next layer starts empty.
    pub fn keep_layer(&self) {
        if let Backend::Gpu(gpu) = &self.backend {
            std::mem::swap(&mut *gpu.scene.borrow_mut(), &mut *gpu.previous.borrow_mut());
        }
    }

    /// Puts a content layer on screen with opacity, scale, offset, blur and top-down reveal.
    pub unsafe fn composite(&self, previous: bool, c: &Composite) {
        let Backend::Gpu(gpu) = &self.backend else { return };
        let source = if previous { gpu.previous.borrow() } else { gpu.scene.borrow() };
        let Some(bitmap) = source.as_ref() else { return };
        let opacity = c.opacity.clamp(0.0, 1.0);
        if opacity <= 0.003 {
            return;
        }
        let ctx = &gpu.ctx;
        let identity = (c.scale - 1.0).abs() < 1e-4 && c.offset.0.abs() < 1e-3 && c.offset.1.abs() < 1e-3;
        let layered = opacity < 0.999 || c.reveal.is_some();
        if layered {
            let brush: Option<ID2D1Brush> = c.reveal.and_then(|(y, feather)| {
                let stops = [
                    D2D1_GRADIENT_STOP { position: 0.0, color: rgba(0, 1.0) },
                    D2D1_GRADIENT_STOP { position: 1.0, color: rgba(0, 0.0) },
                ];
                let collection = self.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt((0.0, y - feather)), endPoint: pt((0.0, y)) };
                self.rt.CreateLinearGradientBrush(&props, None, &collection).ok().and_then(|b| b.cast().ok())
            });
            let params = D2D1_LAYER_PARAMETERS1 {
                contentBounds: D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 },
                geometricMask: ManuallyDrop::new(None),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: IDENTITY,
                opacity,
                opacityBrush: ManuallyDrop::new(brush),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            ctx.PushLayer(&params, None::<&ID2D1Layer>);
            ManuallyDrop::into_inner(params.opacityBrush);
        }
        let mut old = IDENTITY;
        ctx.GetTransform(&mut old);
        ctx.SetTransform(&mul(&scale_about(c.center.0, c.center.1, c.scale, c.offset.0, c.offset.1), &old));
        let interpolation = if identity { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_LINEAR };
        if c.blur > 0.25 {
            gpu.blur.SetInput(0, bitmap, true);
            let _ = gpu.blur.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &c.blur.to_le_bytes());
            if let Ok(image) = gpu.blur.GetOutput() {
                ctx.DrawImage(&image, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
            }
            gpu.blur.SetInput(0, None::<&ID2D1Image>, false);
        } else {
            ctx.DrawImage(bitmap, None, None, interpolation, D2D1_COMPOSITE_MODE_SOURCE_OVER);
        }
        ctx.SetTransform(&old);
        if layered {
            ctx.PopLayer();
        }
    }

    /// Scales what follows by `k` around (cx, cy), on top of the current transform. Returns the transform to restore.
    pub unsafe fn push_scale(&self, cx: f32, cy: f32, k: f32) -> Matrix3x2 {
        let mut old = IDENTITY;
        self.rt.GetTransform(&mut old);
        self.rt.SetTransform(&mul(&scale_about(cx, cy, k, 0.0, 0.0), &old));
        old
    }

    pub unsafe fn set_transform(&self, m: &Matrix3x2) {
        self.rt.SetTransform(m);
    }

    /// Pixels of the last captured frame (premultiplied BGRA, top-down), see `capture`. Used by snapshot tooling.
    #[allow(dead_code)]
    pub fn pixels(&self) -> (i32, i32, Vec<u8>) {
        (self.size.0, self.size.1, self.captured.borrow().clone())
    }

    unsafe fn paint(&self, mut c: D2D1_COLOR_F) {
        c.a *= self.alpha.get();
        self.brush.SetColor(&c);
    }

    pub unsafe fn round(&self, r: Rect, radius: f32, color: D2D1_COLOR_F) {
        if r.2 <= 0.0 || r.3 <= 0.0 {
            return;
        }
        self.paint(color);
        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: d2r(r), radiusX: radius, radiusY: radius }, &self.brush);
    }

    pub unsafe fn line(&self, from: (f32, f32), to: (f32, f32), width: f32, color: D2D1_COLOR_F) {
        self.paint(color);
        self.rt.DrawLine(pt(from), pt(to), &self.brush, width, None::<&ID2D1StrokeStyle>);
    }

    unsafe fn geometry(&self, start: (f32, f32), build: impl FnOnce(&ID2D1GeometrySink), closed: bool) -> Option<ID2D1PathGeometry> {
        let g = self.factory.CreatePathGeometry().ok()?;
        let s = g.Open().ok()?;
        s.BeginFigure(pt(start), if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
        build(&s);
        s.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        s.Close().ok()?;
        Some(g)
    }

    unsafe fn path(&self, start: (f32, f32), build: impl FnOnce(&ID2D1GeometrySink), color: D2D1_COLOR_F) {
        if let Some(g) = self.geometry(start, build, true) {
            self.paint(color);
            self.rt.FillGeometry(&g, &self.brush, None::<&ID2D1Brush>);
        }
    }

    /// Contour d'un rectangle arrondi (séparation nette sur fond clair).
    pub unsafe fn outline(&self, r: Rect, radius: f32, width: f32, color: D2D1_COLOR_F) {
        if r.2 <= 0.0 || r.3 <= 0.0 {
            return;
        }
        self.paint(color);
        let inset = width / 2.0;
        let rect = d2r((r.0 + inset, r.1 + inset, r.2 - width, r.3 - width));
        self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }, &self.brush, width, None::<&ID2D1StrokeStyle>);
    }

    /// Icône (glyphe Segoe Fluent Icons) centrée dans `r`.
    pub unsafe fn glyph(&self, g: &str, r: Rect, large: bool, color: D2D1_COLOR_F) {
        self.text(g, if large { &self.icon_lg } else { &self.icon }, r, color, 1);
    }

    /// Encoche collée au bord haut : épaules concaves, coins bas à courbure douce.
    pub unsafe fn notch(&self, cx: f32, w: f32, h: f32, color: D2D1_COLOR_F) {
        self.notch_shape(cx, w, h, None, color);
    }

    /// Bord de l'encoche, sans le bord haut (collé à l'écran).
    pub unsafe fn notch_outline(&self, cx: f32, w: f32, h: f32, width: f32, color: D2D1_COLOR_F) {
        self.notch_shape(cx, w, h, Some(width), color);
    }

    unsafe fn notch_shape(&self, cx: f32, w: f32, h: f32, stroke: Option<f32>, color: D2D1_COLOR_F) {
        let ear = (h * 0.5).min(14.0);
        let rad = (h - ear).clamp(0.0, 32.0);
        let (e, b) = (ear * 0.38, rad * 0.38);
        let (l, r) = (cx - w / 2.0, cx + w / 2.0);
        let curve = |s: &ID2D1GeometrySink, a, c, d| s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(a), point2: pt(c), point3: pt(d) });
        let build = |s: &ID2D1GeometrySink| {
            curve(s, (l - e, 0.0), (l, e), (l, ear));
            s.AddLine(pt((l, h - rad)));
            curve(s, (l, h - b), (l + b, h), (l + rad, h));
            s.AddLine(pt((r - rad, h)));
            curve(s, (r - b, h), (r, h - b), (r, h - rad));
            s.AddLine(pt((r, ear)));
            curve(s, (r, e), (r + e, 0.0), (r + ear, 0.0));
        };
        match stroke {
            None => self.path((l - ear, 0.0), build, color),
            Some(width) => {
                if let Some(g) = self.geometry((l - ear, 0.0), build, false) {
                    self.paint(color);
                    self.rt.DrawGeometry(&g, &self.brush, width, None::<&ID2D1StrokeStyle>);
                }
            }
        }
    }

    pub unsafe fn triangle(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: D2D1_COLOR_F) {
        self.path(a, |s| {
            s.AddLine(pt(b));
            s.AddLine(pt(c));
        }, color);
    }

    /// Langue à donner à DirectWrite pour un texte CJK : elle choisit la forme des idéogrammes
    /// (japonaise ou chinoise) et la police de secours. `None` pour les autres écritures.
    fn cjk_locale(&self, s: &str) -> Option<PCWSTR> {
        let mut han = false;
        for c in s.chars() {
            match c as u32 {
                0x3040..=0x30ff | 0x31f0..=0x31ff | 0xff66..=0xff9d => return Some(w!("ja-JP")),
                0xac00..=0xd7af | 0x1100..=0x11ff | 0x3130..=0x318f => return Some(w!("ko-KR")),
                0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af => han = true,
                _ => {}
            }
        }
        han.then(|| if self.han_japanese.get() { w!("ja-JP") } else { w!("zh-CN") })
    }

    unsafe fn layout(&self, s: &str, wide: &[u16], f: &IDWriteTextFormat, w: f32, h: f32) -> Option<IDWriteTextLayout> {
        let layout = self.writer.CreateTextLayout(wide, f, w.max(0.0), h.max(0.0)).ok()?;
        if let Some(locale) = self.cjk_locale(s) {
            let _ = layout.SetLocaleName(locale, DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 });
        }
        Some(layout)
    }

    /// Dessine `wide` dans `r`. Le texte CJK passe par une mise en page avec la bonne langue.
    unsafe fn draw_wide(&self, s: &str, wide: &[u16], f: &IDWriteTextFormat, r: Rect) {
        // NO_SNAP : le texte glisse au sous-pixel, sans saccades.
        let opts = D2D1_DRAW_TEXT_OPTIONS_NO_SNAP;
        if self.cjk_locale(s).is_some() {
            if let Some(layout) = self.layout(s, wide, f, r.2, r.3) {
                self.rt.DrawTextLayout(pt((r.0, r.1)), &layout, &self.brush, opts);
                return;
            }
        }
        self.rt.DrawText(wide, f, &d2r(r), &self.brush, opts, DWRITE_MEASURING_MODE_NATURAL);
    }

    /// align : 0 gauche, 1 centre, 2 droite.
    pub unsafe fn text(&self, s: &str, f: &IDWriteTextFormat, r: Rect, color: D2D1_COLOR_F, align: u8) {
        if s.is_empty() {
            return;
        }
        let _ = f.SetTextAlignment([DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_TRAILING][align as usize]);
        self.paint(color);
        let wide: Vec<u16> = s.encode_utf16().collect();
        // Coupé à gauche et à droite seulement : les polices japonaises, chinoises ou cyrilliques de
        // secours sont plus hautes que Segoe UI, leurs accents et jambages ne doivent pas être rognés.
        self.rt.PushAxisAlignedClip(&d2r((r.0, r.1 - 8.0, r.2, r.3 + 16.0)), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        self.draw_wide(s, &wide, f, r);
        self.rt.PopAxisAlignedClip();
    }

    pub unsafe fn text_width(&self, s: &str, f: &IDWriteTextFormat) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let wide: Vec<u16> = s.encode_utf16().collect();
        let Some(layout) = self.layout(s, &wide, f, 8192.0, 64.0) else { return 0.0 };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if layout.GetMetrics(&mut metrics).is_ok() { metrics.widthIncludingTrailingWhitespace } else { 0.0 }
    }

    pub fn lyric_format(&self, text: &str) -> &IDWriteTextFormat {
        if text.chars().any(|c| matches!(c as u32,
            0x3040..=0x30ff | 0x31f0..=0x31ff | 0xff66..=0xff9d)) {
            &self.lyric_cjk
        } else if text.chars().any(|c| matches!(c as u32, 0xac00..=0xd7af | 0x1100..=0x11ff | 0x3130..=0x318f)) {
            &self.lyric_korean
        } else if text.chars().any(|c| matches!(c as u32,
            0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af)) {
            // Han-only lyrics are ambiguous without language metadata; Yu Gothic
            // remains readable and the OS can fall back if it is not installed.
            &self.lyric_cjk
        } else if text.chars().any(|c| matches!(c as u32, 0x0400..=0x052f | 0x2de0..=0x2dff | 0xa640..=0xa69f)) {
            &self.lyric_cyrillic
        } else {
            &self.lyric
        }
    }

    pub unsafe fn scrolling_text(&self, s: &str, f: &IDWriteTextFormat, r: Rect, color: D2D1_COLOR_F, offset: f32, text_width: f32) {
        if s.is_empty() {
            return;
        }
        self.rt.PushAxisAlignedClip(&d2r((r.0, r.1 - 8.0, r.2, r.3 + 16.0)), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        // A long line fades out at the edge it scrolls past instead of being cut through a letter.
        let fade_left = (-offset).clamp(0.0, 18.0);
        let fade_right = if text_width + offset > r.2 + 0.5 { 18.0 } else { 0.0 };
        let layer = if (fade_left > 0.0 || fade_right > 0.0) && r.2 > 60.0 { self.fade_layer(r, fade_left, fade_right) } else { None };
        let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
        self.paint(color);
        let wide: Vec<u16> = s.encode_utf16().collect();
        // Boîte assez large pour tout le texte : jamais de « … » pendant le défilement.
        self.draw_wide(s, &wide, f, (r.0 + offset, r.1, text_width.max(r.2) + 24.0, r.3));
        if layer.is_some() {
            self.rt.PopLayer();
        }
        self.rt.PopAxisAlignedClip();
    }

    /// Pushes a layer whose content fades to transparent over `left` and `right` px at the sides of `r`.
    unsafe fn fade_layer(&self, r: Rect, left: f32, right: f32) -> Option<ID2D1Layer> {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: rgba(0, if left > 0.0 { 0.0 } else { 1.0 }) },
            D2D1_GRADIENT_STOP { position: left / r.2, color: rgba(0, 1.0) },
            D2D1_GRADIENT_STOP { position: 1.0 - right / r.2, color: rgba(0, 1.0) },
            D2D1_GRADIENT_STOP { position: 1.0, color: rgba(0, if right > 0.0 { 0.0 } else { 1.0 }) },
        ];
        let collection = self.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt((r.0, 0.0)), endPoint: pt((r.0 + r.2, 0.0)) };
        let brush: ID2D1Brush = self.rt.CreateLinearGradientBrush(&props, None, &collection).ok()?.cast().ok()?;
        let layer = self.rt.CreateLayer(None).ok()?;
        let params = D2D1_LAYER_PARAMETERS {
            contentBounds: d2r((r.0, r.1 - 8.0, r.2, r.3 + 16.0)),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: IDENTITY,
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(Some(brush)),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        self.rt.PushLayer(&params, &layer);
        ManuallyDrop::into_inner(params.opacityBrush);
        Some(layer)
    }

    unsafe fn source(&self, bytes: &[u8]) -> Result<IWICFormatConverter> {
        let stream = self.wic.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let dec = self.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
        let conv = self.wic.CreateFormatConverter()?;
        conv.Initialize(&dec.GetFrame(0)?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        Ok(conv)
    }

    /// Pochette et couleur d'accent tirée de ses pixels les plus vifs.
    pub unsafe fn decode(&self, bytes: &[u8]) -> Result<(ID2D1Bitmap, u32)> {
        let conv = self.source(bytes)?;
        let bitmap = self.rt.CreateBitmapFromWicBitmap(&conv, None)?;
        let small = self.wic.CreateBitmapScaler()?;
        small.Initialize(&conv, 16, 16, WICBitmapInterpolationModeFant)?;
        let mut px = [0u8; 16 * 16 * 4];
        small.CopyPixels(std::ptr::null(), 64, &mut px)?;
        let mut sum = [0.0f32; 4];
        for p in px.chunks_exact(4) {
            let (max, min) = (p[..3].iter().max().copied().unwrap_or(0), p[..3].iter().min().copied().unwrap_or(0));
            let weight = ((max - min) as f32).powi(2) + 1.0;
            for i in 0..3 {
                sum[i] += p[i] as f32 * weight;
            }
            sum[3] += weight;
        }
        let bgr = [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]];
        let boost = 235.0 / bgr.iter().fold(1.0f32, |m, v| m.max(*v));
        let c = |v: f32| (v * boost).min(255.0) as u32;
        Ok((bitmap, c(bgr[2]) << 16 | c(bgr[1]) << 8 | c(bgr[0])))
    }

    /// Cover art for the player: a sharp copy at most 512 px wide or tall (downscaled with WIC's Fant filter, so a
    /// 1280 × 720 video thumbnail does not shimmer at 64 px), its accent colour, and the part of it that is the
    /// picture (in DIPs of the bitmap): black letterbox or pillarbox bars of video thumbnails are left out.
    pub unsafe fn decode_cover(&self, bytes: &[u8]) -> Result<(ID2D1Bitmap, u32, Rect)> {
        let conv = self.source(bytes)?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 {
            return Err(E_FAIL.into());
        }
        let (_, accent) = self.decode(bytes)?;
        let longest = w.max(h);
        let bitmap = if longest > 512 {
            let k = 512.0 / longest as f32;
            let scaler = self.wic.CreateBitmapScaler()?;
            scaler.Initialize(&conv, ((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1), WICBitmapInterpolationModeFant)?;
            self.rt.CreateBitmapFromWicBitmap(&scaler, None)?
        } else {
            self.rt.CreateBitmapFromWicBitmap(&conv, None)?
        };
        // Bars are looked for on a small copy (about 96 px on its longest side).
        let k = 96.0 / longest as f32;
        let (sw, sh) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
        let small = self.wic.CreateBitmapScaler()?;
        small.Initialize(&conv, sw, sh, WICBitmapInterpolationModeFant)?;
        let mut px = vec![0u8; (sw * sh * 4) as usize];
        small.CopyPixels(std::ptr::null(), sw * 4, &mut px)?;
        let (l, t, rw, rh) = content_box(&px, sw as usize, sh as usize);
        let size = bitmap.GetSize();
        let (fx, fy) = (size.width / sw as f32, size.height / sh as f32);
        Ok((bitmap, accent, (l as f32 * fx, t as f32 * fy, rw as f32 * fx, rh as f32 * fy)))
    }

    /// Draws `crop` (a part of the bitmap, in its DIPs) into `r` without stretching it: it fills the frame and
    /// the overflow on one axis is cut evenly on both sides, like a photo in a frame.
    pub unsafe fn image_fill(&self, b: &ID2D1Bitmap, crop: Rect, r: Rect, radius: f32) {
        if r.2 <= 0.0 || r.3 <= 0.0 || crop.2 <= 0.0 || crop.3 <= 0.0 {
            return;
        }
        let Ok(brush) = self.rt.CreateBitmapBrush(b, None, None) else { return };
        let frame = r.2 / r.3;
        let src = if crop.2 / crop.3 > frame {
            let w = crop.3 * frame;
            (crop.0 + (crop.2 - w) / 2.0, crop.1, w, crop.3)
        } else {
            let h = crop.2 / frame;
            (crop.0, crop.1 + (crop.3 - h) / 2.0, crop.2, h)
        };
        let (sx, sy) = (r.2 / src.2, r.3 / src.3);
        brush.SetTransform(&Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: r.0 - src.0 * sx, M32: r.1 - src.1 * sy });
        brush.SetOpacity(self.alpha.get());
        // On the GPU, high-quality cubic sampling keeps edges smooth when the art is drawn much smaller.
        if let Ok(b1) = brush.cast::<ID2D1BitmapBrush1>() {
            b1.SetInterpolationMode1(D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
        }
        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: d2r(r), radiusX: radius, radiusY: radius }, &brush);
    }

    pub unsafe fn image(&self, b: &ID2D1Bitmap, r: Rect, radius: f32) {
        let Ok(brush) = self.rt.CreateBitmapBrush(b, None, None) else { return };
        let s = b.GetSize();
        brush.SetTransform(&Matrix3x2 { M11: r.2 / s.width, M12: 0.0, M21: 0.0, M22: r.3 / s.height, M31: r.0, M32: r.1 });
        brush.SetOpacity(self.alpha.get());
        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: d2r(r), radiusX: radius, radiusY: radius }, &brush);
    }

    /// Bitmap from premultiplied BGRA pixels (the camera mirror).
    pub unsafe fn bitmap_bgra(&self, w: u32, h: u32, px: &[u8]) -> Result<ID2D1Bitmap> {
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        self.rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const core::ffi::c_void), w * 4, &props)
    }

    /// Halo elliptique qui s'estompe jusqu'à la transparence (ambiance teintée par la pochette).
    pub unsafe fn glow(&self, cx: f32, cy: f32, rx: f32, ry: f32, color: u32, alpha: f32) {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: rgba(color, alpha) },
            D2D1_GRADIENT_STOP { position: 0.55, color: rgba(color, alpha * 0.38) },
            D2D1_GRADIENT_STOP { position: 1.0, color: rgba(color, 0.0) },
        ];
        let Ok(collection) = self.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: pt((cx, cy)), gradientOriginOffset: pt((0.0, 0.0)), radiusX: rx, radiusY: ry };
        let Ok(brush) = self.rt.CreateRadialGradientBrush(&props, None, &collection) else { return };
        brush.SetOpacity(self.alpha.get());
        self.rt.FillRectangle(&d2r((cx - rx, cy - ry, rx * 2.0, ry * 2.0)), &brush);
    }

    pub unsafe fn unclip(&self) {
        self.rt.PopAxisAlignedClip();
    }

    pub unsafe fn clip(&self, r: Rect) {
        self.rt.PushAxisAlignedClip(&d2r(r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }

    /// Ends the frame and shows it. On the GPU, waits for the next screen refresh when one frame is already queued.
    pub unsafe fn finish(&self, hwnd: HWND) {
        if let Err(error) = self.rt.EndDraw(None, None) {
            if error.code() == D2DERR_RECREATE_TARGET {
                self.lost.set(true);
            }
            return;
        }
        let (w, h) = self.size;
        match &self.backend {
            Backend::Cpu(cpu) => {
                let _ = GdiFlush();
                if self.capture.get() {
                    *self.captured.borrow_mut() = std::slice::from_raw_parts(cpu.bits as *const u8, (w * h * 4) as usize).to_vec();
                }
                let size = SIZE { cx: w, cy: h };
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                let _ = UpdateLayeredWindow(hwnd, None, None, Some(&size), cpu.dc, Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            }
            Backend::Gpu(gpu) => {
                if self.capture.get() {
                    if let Some(pixels) = gpu.read_back(self.size, self.dpi) {
                        *self.captured.borrow_mut() = pixels;
                    }
                }
                let result = gpu.swap.Present(1, DXGI_PRESENT(0));
                if result == DXGI_ERROR_DEVICE_REMOVED || result == DXGI_ERROR_DEVICE_RESET {
                    self.lost.set(true);
                }
            }
            Backend::Lost => {}
        }
    }
}

impl Gpu {
    /// Points Direct2D at the swap chain's back buffer.
    unsafe fn bind(&mut self, dpi: f32) -> Result<()> {
        let surface: IDXGISurface = self.swap.GetBuffer(0)?;
        let props = bitmap_props(dpi, D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW);
        let target = self.ctx.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
        self.ctx.SetTarget(&target);
        self.ctx.SetDpi(dpi, dpi);
        self.target = Some(target);
        Ok(())
    }

    unsafe fn layer_bitmap(&self, (w, h): (i32, i32), dpi: f32) -> Result<ID2D1Bitmap1> {
        let size = D2D_SIZE_U { width: w.max(1) as u32, height: h.max(1) as u32 };
        self.ctx.CreateBitmap(size, None, 0, &bitmap_props(dpi, D2D1_BITMAP_OPTIONS_TARGET))
    }

    /// Copies the back buffer to memory (snapshots only).
    unsafe fn read_back(&self, (w, h): (i32, i32), dpi: f32) -> Option<Vec<u8>> {
        let target = self.target.as_ref()?;
        let size = D2D_SIZE_U { width: w as u32, height: h as u32 };
        let copy = self.ctx.CreateBitmap(size, None, 0, &bitmap_props(dpi, D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)).ok()?;
        copy.CopyFromBitmap(None, target, None).ok()?;
        let mapped = copy.Map(D2D1_MAP_OPTIONS_READ).ok()?;
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for row in 0..h as usize {
            out.extend_from_slice(std::slice::from_raw_parts(mapped.bits.add(row * mapped.pitch as usize), w as usize * 4));
        }
        let _ = copy.Unmap();
        Some(out)
    }
}

fn bitmap_props(dpi: f32, options: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: dpi,
        dpiY: dpi,
        bitmapOptions: options,
        colorContext: ManuallyDrop::new(None),
    }
}

unsafe fn dib(dc: HDC, w: i32, h: i32) -> Result<(HBITMAP, *mut core::ffi::c_void)> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
    Ok((bitmap, bits))
}

impl Drop for Renderer {
    fn drop(&mut self) {
        if let Backend::Cpu(cpu) = &self.backend {
            unsafe {
                let _ = SelectObject(cpu.dc, cpu.original_bitmap);
                let _ = DeleteObject(cpu.bitmap);
                let _ = DeleteDC(cpu.dc);
            }
        }
    }
}

/// Part of a picture (BGRA pixels, `w` × `h`) that is not black letterbox or pillarbox bars: (left, top, width, height).
/// Only video thumbnails are trimmed: square pictures (album covers) are kept whole even when their edges are dark,
/// the bars must be about the same on both sides, and what remains must have a video shape (16:9, 4:3 or 9:16).
pub fn content_box(px: &[u8], w: usize, h: usize) -> (usize, usize, usize, usize) {
    let whole = (0, 0, w, h);
    if w < 8 || h < 8 || px.len() < w * h * 4 || (w as f32 / h as f32 - 1.0).abs() < 0.03 {
        return whole;
    }
    let dark = |x: usize, y: usize| {
        let p = &px[(y * w + x) * 4..][..3];
        p[0].max(p[1]).max(p[2]) <= 26
    };
    // A row (or column) is a bar when at least 97 % of it is near black.
    let row = |y: usize| (0..w).filter(|&x| dark(x, y)).count() * 100 >= w * 97;
    let col = |x: usize| (0..h).filter(|&y| dark(x, y)).count() * 100 >= h * 97;
    let (mut top, mut bottom, mut left, mut right) = (0, 0, 0, 0);
    while top < h * 35 / 100 && row(top) { top += 1; }
    while bottom < h * 35 / 100 && row(h - 1 - bottom) { bottom += 1; }
    while left < w * 35 / 100 && col(left) { left += 1; }
    while right < w * 35 / 100 && col(w - 1 - right) { right += 1; }
    let even = |a: usize, b: usize, n: usize| a.abs_diff(b) <= 1 + n / 50;
    if !even(top, bottom, h) { (top, bottom) = (0, 0); }
    if !even(left, right, w) { (left, right) = (0, 0); }
    // Bars thinner than 3 % are just a dark edge.
    if top + bottom < h * 3 / 100 { (top, bottom) = (0, 0); }
    if left + right < w * 3 / 100 { (left, right) = (0, 0); }
    let (cw, ch) = (w - left - right, h - top - bottom);
    if (cw, ch) == (w, h) || cw == 0 || ch == 0 {
        return whole;
    }
    let shape = cw as f32 / ch as f32;
    let video = [16.0 / 9.0, 4.0 / 3.0, 9.0 / 16.0, 3.0 / 4.0].iter().any(|v| (shape / v - 1.0).abs() < 0.07);
    if video { (left, top, cw, ch) } else { whole }
}

#[cfg(test)]
mod tests {
    use super::content_box;

    /// BGRA picture `w` × `h`, black outside the rectangle (x, y, cw, ch), light grey inside.
    fn picture(w: usize, h: usize, inner: (usize, usize, usize, usize)) -> Vec<u8> {
        let mut px = vec![0u8; w * h * 4];
        for y in inner.1..inner.1 + inner.3 {
            for x in inner.0..inner.0 + inner.2 {
                px[(y * w + x) * 4..][..4].copy_from_slice(&[180, 170, 160, 255]);
            }
        }
        px
    }

    #[test]
    fn trims_video_bars_but_not_album_covers() {
        // YouTube "hqdefault": 4:3 with a 16:9 picture between black bars.
        assert_eq!(content_box(&picture(96, 72, (0, 9, 96, 54)), 96, 72), (0, 9, 96, 54));
        // A Shorts frame shown in a 16:9 thumbnail: black bars on the sides, 9:16 picture.
        assert_eq!(content_box(&picture(96, 54, (33, 0, 30, 54)), 96, 54), (33, 0, 30, 54));
        // A square album cover with a black band at the top and bottom stays whole.
        assert_eq!(content_box(&picture(96, 96, (0, 20, 96, 56)), 96, 96), (0, 0, 96, 96));
        // Uneven dark margins are part of the picture.
        assert_eq!(content_box(&picture(96, 54, (0, 0, 96, 40)), 96, 54), (0, 0, 96, 54));
        // A plain 16:9 thumbnail is kept as it is.
        assert_eq!(content_box(&picture(96, 54, (0, 0, 96, 54)), 96, 54), (0, 0, 96, 54));
    }
}