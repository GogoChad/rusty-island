//! Rendu Direct2D dans une image 32 bits, poussée vers une fenêtre transparente.
use windows::core::*;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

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
    pub rt: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    pub small: IDWriteTextFormat,
    pub body: IDWriteTextFormat,
    pub big: IDWriteTextFormat,
    dc: HDC,
    size: (i32, i32),
    wic: IWICImagingFactory,
    factory: ID2D1Factory,
    writer: IDWriteFactory,
    /// Opacité appliquée à tout ce qui est dessiné (fondus).
    pub alpha: std::cell::Cell<f32>,
}

impl Renderer {
    pub unsafe fn new(w: i32, h: i32, dpi: f32) -> Result<Self> {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let rt = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: dpi,
            dpiY: dpi,
            ..Default::default()
        })?;
        let dc = CreateCompatibleDC(None);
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
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        SelectObject(dc, bmp);
        rt.BindDC(dc, &RECT { left: 0, top: 0, right: w, bottom: h })?;
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush = rt.CreateSolidColorBrush(&rgba(0xffffff, 1.0), None)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let font = |size: f32, weight: DWRITE_FONT_WEIGHT| -> Result<IDWriteTextFormat> {
            let f = dw.CreateTextFormat(w!("Segoe UI Variable Display"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("fr-FR"))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(f)
        };
        Ok(Self {
            small: font(12.0, DWRITE_FONT_WEIGHT_NORMAL)?,
            body: font(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            big: font(30.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            writer: dw,
            wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
            rt,
            factory,
            alpha: std::cell::Cell::new(1.0),
            brush,
            dc,
            size: (w, h),
        })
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

    unsafe fn path(&self, start: (f32, f32), build: impl FnOnce(&ID2D1GeometrySink), color: D2D1_COLOR_F) {
        let Ok(g) = self.factory.CreatePathGeometry() else { return };
        let Ok(s) = g.Open() else { return };
        s.BeginFigure(pt(start), D2D1_FIGURE_BEGIN_FILLED);
        build(&s);
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        if s.Close().is_ok() {
            self.paint(color);
            self.rt.FillGeometry(&g, &self.brush, None::<&ID2D1Brush>);
        }
    }

    /// Encoche collée au bord haut : épaules concaves, coins bas à courbure douce.
    pub unsafe fn notch(&self, cx: f32, w: f32, h: f32, color: D2D1_COLOR_F) {
        let ear = (h * 0.5).min(14.0);
        let rad = (h - ear).clamp(0.0, 32.0);
        let (e, b) = (ear * 0.38, rad * 0.38);
        let (l, r) = (cx - w / 2.0, cx + w / 2.0);
        let curve = |s: &ID2D1GeometrySink, a, c, d| s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(a), point2: pt(c), point3: pt(d) });
        self.path((l - ear, 0.0), |s| {
            curve(s, (l - e, 0.0), (l, e), (l, ear));
            s.AddLine(pt((l, h - rad)));
            curve(s, (l, h - b), (l + b, h), (l + rad, h));
            s.AddLine(pt((r - rad, h)));
            curve(s, (r - b, h), (r, h - b), (r, h - rad));
            s.AddLine(pt((r, ear)));
            curve(s, (r, e), (r + e, 0.0), (r + ear, 0.0));
        }, color);
    }

    pub unsafe fn triangle(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: D2D1_COLOR_F) {
        self.path(a, |s| {
            s.AddLine(pt(b));
            s.AddLine(pt(c));
        }, color);
    }

    /// align : 0 gauche, 1 centre, 2 droite.
    pub unsafe fn text(&self, s: &str, f: &IDWriteTextFormat, r: Rect, color: D2D1_COLOR_F, align: u8) {
        let _ = f.SetTextAlignment([DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_TRAILING][align as usize]);
        self.paint(color);
        let wide: Vec<u16> = s.encode_utf16().collect();
        // NO_SNAP : le texte glisse au sous-pixel, sans saccades.
        let opts = D2D1_DRAW_TEXT_OPTIONS(D2D1_DRAW_TEXT_OPTIONS_CLIP.0 | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP.0);
        self.rt.DrawText(&wide, f, &d2r(r), &self.brush, opts, DWRITE_MEASURING_MODE_NATURAL);
    }

    pub unsafe fn text_width(&self, s: &str, f: &IDWriteTextFormat) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let wide: Vec<u16> = s.encode_utf16().collect();
        let Ok(layout) = self.writer.CreateTextLayout(&wide, f, 8192.0, 64.0) else { return 0.0 };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if layout.GetMetrics(&mut metrics).is_ok() { metrics.widthIncludingTrailingWhitespace } else { 0.0 }
    }

    pub unsafe fn scrolling_text(&self, s: &str, f: &IDWriteTextFormat, r: Rect, color: D2D1_COLOR_F, offset: f32, text_width: f32) {
        self.rt.PushAxisAlignedClip(&d2r(r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
        self.paint(color);
        let wide: Vec<u16> = s.encode_utf16().collect();
        let layout = d2r((r.0 + offset, r.1, text_width.max(r.2) + 8.0, r.3));
        let opts = D2D1_DRAW_TEXT_OPTIONS(D2D1_DRAW_TEXT_OPTIONS_NO_SNAP.0);
        self.rt.DrawText(&wide, f, &layout, &self.brush, opts, DWRITE_MEASURING_MODE_NATURAL);
        self.rt.PopAxisAlignedClip();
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

    pub unsafe fn image(&self, b: &ID2D1Bitmap, r: Rect, radius: f32) {
        let Ok(brush) = self.rt.CreateBitmapBrush(b, None, None) else { return };
        let s = b.GetSize();
        brush.SetTransform(&Matrix3x2 { M11: r.2 / s.width, M12: 0.0, M21: 0.0, M22: r.3 / s.height, M31: r.0, M32: r.1 });
        brush.SetOpacity(self.alpha.get());
        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: d2r(r), radiusX: radius, radiusY: radius }, &brush);
    }

    pub unsafe fn clip(&self, r: Rect) {
        self.rt.PushAxisAlignedClip(&d2r(r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }

    pub unsafe fn present(&self, hwnd: HWND) {
        let size = SIZE { cx: self.size.0, cy: self.size.1 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(hwnd, None, None, Some(&size), self.dc, Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
    }
}
