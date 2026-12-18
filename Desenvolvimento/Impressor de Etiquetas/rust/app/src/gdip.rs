//! Embrulho fino do GDI+ (a mesma biblioteca que o `System.Drawing` do C# usa por baixo).
//! Cada tipo libera o objeto nativo no `Drop`. Unidades: as do C# (mundo = mm ao desenhar).

use etiquetas_core::config::{FontSpec, Unit as FUnit};
use std::ptr::null_mut;
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::Graphics::GdiPlus::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Liga o GDI+ uma vez por processo.
pub fn startup() {
    let input = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
    let mut token = 0usize;
    // SAFETY: estruturas validas; o token fica ligado ate o fim do processo.
    unsafe {
        GdiplusStartup(&mut token, &input, null_mut());
    }
}

pub struct Graphics(pub *mut GpGraphics);
impl Drop for Graphics {
    fn drop(&mut self) {
        // SAFETY: ponteiro criado por GdipCreateFromHDC/GetImageGraphicsContext.
        unsafe {
            GdipDeleteGraphics(self.0);
        }
    }
}

pub struct Family(pub *mut GpFontFamily);
impl Drop for Family {
    fn drop(&mut self) {
        // SAFETY: familia criada por nos (clonada ou por nome).
        unsafe {
            GdipDeleteFontFamily(self.0);
        }
    }
}

pub struct Font(pub *mut GpFont);
impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: fonte criada por GdipCreateFont.
        unsafe {
            GdipDeleteFont(self.0);
        }
    }
}

pub struct Brush(pub *mut GpBrush);
impl Drop for Brush {
    fn drop(&mut self) {
        // SAFETY: pincel criado por nos.
        unsafe {
            GdipDeleteBrush(self.0);
        }
    }
}

pub struct Pen(pub *mut GpPen);
impl Drop for Pen {
    fn drop(&mut self) {
        // SAFETY: caneta criada por GdipCreatePen1.
        unsafe {
            GdipDeletePen(self.0);
        }
    }
}

pub struct Format(pub *mut GpStringFormat);
impl Drop for Format {
    fn drop(&mut self) {
        // SAFETY: formato clonado por nos.
        unsafe {
            GdipDeleteStringFormat(self.0);
        }
    }
}

pub struct Region(pub *mut GpRegion);
impl Drop for Region {
    fn drop(&mut self) {
        // SAFETY: regiao criada por GdipCreateRegion.
        unsafe {
            GdipDeleteRegion(self.0);
        }
    }
}

pub struct Bitmap(pub *mut GpBitmap);
impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: bitmap criado por GdipCreateBitmapFromScan0.
        unsafe {
            GdipDisposeImage(self.0 as *mut GpImage);
        }
    }
}

pub fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    (a as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | b as u32
}
pub const BLACK: u32 = 0xFF000000;
pub const WHITE: u32 = 0xFFFFFFFF;

impl Graphics {
    pub fn from_hdc(hdc: HDC) -> Graphics {
        let mut g = null_mut();
        // SAFETY: hdc valido enquanto o Graphics existir (quem chama garante).
        unsafe {
            GdipCreateFromHDC(hdc, &mut g);
        }
        Graphics(g)
    }
    pub fn from_bitmap(b: &Bitmap) -> Graphics {
        let mut g = null_mut();
        // SAFETY: bitmap valido.
        unsafe {
            GdipGetImageGraphicsContext(b.0 as *mut GpImage, &mut g);
        }
        Graphics(g)
    }
    pub fn clear(&self, c: u32) {
        // SAFETY: graphics valido.
        unsafe {
            GdipGraphicsClear(self.0, c);
        }
    }
    pub fn set_smoothing_antialias(&self) {
        // SAFETY: graphics valido.
        unsafe {
            GdipSetSmoothingMode(self.0, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(self.0, TextRenderingHintAntiAliasGridFit);
        }
    }
    pub fn set_page_unit_mm(&self) {
        // SAFETY: graphics valido.
        unsafe {
            GdipSetPageUnit(self.0, UnitMillimeter);
        }
    }
    pub fn translate(&self, dx: f32, dy: f32) {
        // SAFETY: graphics valido.
        unsafe {
            GdipTranslateWorldTransform(self.0, dx, dy, MatrixOrderPrepend);
        }
    }
    pub fn scale(&self, sx: f32, sy: f32) {
        // SAFETY: graphics valido.
        unsafe {
            GdipScaleWorldTransform(self.0, sx, sy, MatrixOrderPrepend);
        }
    }
    pub fn save(&self) -> u32 {
        let mut s = 0;
        // SAFETY: graphics valido.
        unsafe {
            GdipSaveGraphics(self.0, &mut s);
        }
        s
    }
    pub fn restore(&self, s: u32) {
        // SAFETY: estado vindo de save().
        unsafe {
            GdipRestoreGraphics(self.0, s);
        }
    }
    pub fn fill_rect(&self, b: &Brush, x: f32, y: f32, w: f32, h: f32) {
        // SAFETY: objetos validos.
        unsafe {
            GdipFillRectangle(self.0, b.0, x, y, w, h);
        }
    }
    pub fn draw_rect(&self, p: &Pen, x: f32, y: f32, w: f32, h: f32) {
        // SAFETY: objetos validos.
        unsafe {
            GdipDrawRectangle(self.0, p.0, x, y, w, h);
        }
    }
    pub fn draw_line(&self, p: &Pen, x1: f32, y1: f32, x2: f32, y2: f32) {
        // SAFETY: objetos validos.
        unsafe {
            GdipDrawLine(self.0, p.0, x1, y1, x2, y2);
        }
    }
    /// `DrawPath` de um retangulo de cantos redondos (`DrawRounded`).
    pub fn draw_rounded(&self, p: &Pen, x: f32, y: f32, w: f32, h: f32, rad: f32) {
        let d = rad * 2.0;
        let (r, b) = (x + w, y + h);
        let mut path = null_mut();
        // SAFETY: caminho criado e apagado aqui.
        unsafe {
            GdipCreatePath(FillModeAlternate, &mut path);
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, r - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, r - d, b - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, b - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
            GdipDrawPath(self.0, p.0, path);
            GdipDeletePath(path);
        }
    }
    /// `MeasureString(text, font, new SizeF(w, h), sf)`.
    pub fn measure(&self, text: &str, f: &Font, w: f32, h: f32, sf: &Format) -> (f32, f32) {
        if text.is_empty() {
            return (0.0, 0.0);
        }
        let t: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF { X: 0.0, Y: 0.0, Width: w, Height: h };
        let mut bb = RectF::default();
        // SAFETY: buffers validos durante a chamada.
        unsafe {
            GdipMeasureString(self.0, PCWSTR(t.as_ptr()), t.len() as i32, f.0, &layout, sf.0, &mut bb, null_mut(), null_mut());
        }
        (bb.Width, bb.Height)
    }
    /// `DrawString(text, font, brush, RectangleF, sf)`; `sf` None = sem formato.
    pub fn draw_string(&self, text: &str, f: &Font, b: &Brush, x: f32, y: f32, w: f32, h: f32, sf: Option<&Format>) {
        if text.is_empty() {
            return;
        }
        let t: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF { X: x, Y: y, Width: w, Height: h };
        // SAFETY: buffers validos durante a chamada.
        unsafe {
            GdipDrawString(self.0, PCWSTR(t.as_ptr()), t.len() as i32, f.0, &layout, sf.map_or(null_mut(), |s| s.0), b.0);
        }
    }
    /// `g.Clip` (copia em coordenadas de mundo).
    pub fn get_clip(&self) -> Region {
        let mut r = null_mut();
        // SAFETY: regiao nova recebe o recorte atual.
        unsafe {
            GdipCreateRegion(&mut r);
            GdipGetClip(self.0, r);
        }
        Region(r)
    }
    pub fn set_clip_rect_intersect(&self, x: f32, y: f32, w: f32, h: f32) {
        // SAFETY: graphics valido.
        unsafe {
            GdipSetClipRect(self.0, x, y, w, h, CombineModeIntersect);
        }
    }
    pub fn set_clip_region(&self, r: &Region) {
        // SAFETY: objetos validos.
        unsafe {
            GdipSetClipRegion(self.0, r.0, CombineModeReplace);
        }
    }
}

impl Brush {
    pub fn solid(c: u32) -> Brush {
        let mut b = null_mut();
        // SAFETY: saida valida.
        unsafe {
            GdipCreateSolidFill(c, &mut b);
        }
        Brush(b as *mut GpBrush)
    }
    /// `HatchBrush(HatchStyle.BackwardDiagonal, fore, back)`.
    pub fn hatch_backward(fore: u32, back: u32) -> Brush {
        let mut b = null_mut();
        // SAFETY: saida valida.
        unsafe {
            GdipCreateHatchBrush(HatchStyleBackwardDiagonal, fore, back, &mut b);
        }
        Brush(b as *mut GpBrush)
    }
}

impl Pen {
    pub fn new(c: u32, width: f32) -> Pen {
        let mut p = null_mut();
        // SAFETY: saida valida.
        unsafe {
            GdipCreatePen1(c, width, UnitWorld, &mut p);
        }
        Pen(p)
    }
}

impl Format {
    /// `new StringFormat(StringFormat.GenericTypographic)` com alinhamento,
    /// `MeasureTrailingSpaces` e `Trimming = Word` (como `DrawLabelText`).
    pub fn label(align: i32) -> Format {
        let mut gt = null_mut();
        let mut f = null_mut();
        // SAFETY: o generico e do GDI+ (nao se apaga); o clone e nosso.
        unsafe {
            GdipStringFormatGetGenericTypographic(&mut gt);
            GdipCloneStringFormat(gt, &mut f);
            let a = match align {
                1 => StringAlignmentCenter,
                2 => StringAlignmentFar,
                _ => StringAlignmentNear,
            };
            GdipSetStringFormatAlign(f, a);
            let mut flags = 0;
            GdipGetStringFormatFlags(f, &mut flags);
            GdipSetStringFormatFlags(f, flags | StringFormatFlagsMeasureTrailingSpaces.0);
            GdipSetStringFormatTrimming(f, StringTrimmingWord);
        }
        Format(f)
    }
}

impl Family {
    pub fn from_name(name: &str) -> Option<Family> {
        let w = wide(name);
        let mut f = null_mut();
        // SAFETY: nome terminado em zero.
        let st = unsafe { GdipCreateFontFamilyFromName(PCWSTR(w.as_ptr()), null_mut(), &mut f) };
        (st == Ok && !f.is_null()).then_some(Family(f))
    }
    /// `FontFamily.GenericSansSerif`.
    pub fn generic_sans() -> Family {
        let mut f = null_mut();
        let mut c = null_mut();
        // SAFETY: clonamos a familia generica para poder apagar a nossa copia.
        unsafe {
            GdipGetGenericFontFamilySansSerif(&mut f);
            GdipCloneFontFamily(f, &mut c);
        }
        Family(c)
    }
    pub fn name(&self) -> String {
        let mut buf = [0u16; 32];
        // SAFETY: buffer de 32 (LF_FACESIZE) como a API pede.
        unsafe {
            GdipGetFamilyName(self.0, &mut buf, 0);
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(32);
        String::from_utf16_lossy(&buf[..n])
    }
    pub fn style_available(&self, style: i32) -> bool {
        let mut b = BOOL(0);
        // SAFETY: familia valida.
        unsafe {
            GdipIsStyleAvailable(self.0, style, &mut b);
        }
        b.as_bool()
    }
}

/// Nomes das familias instaladas (para o `FontNameConverter`).
pub fn installed_families() -> Vec<String> {
    let mut col = null_mut();
    let mut out = Vec::new();
    // SAFETY: colecao do sistema (nao se apaga); a lista e copiada para Rust.
    unsafe {
        GdipNewInstalledFontCollection(&mut col);
        let mut n = 0;
        GdipGetFontCollectionFamilyCount(col, &mut n);
        let mut fams = vec![null_mut(); n as usize];
        let mut found = 0;
        GdipGetFontCollectionFamilyList(col, &mut fams, &mut found);
        for f in fams.into_iter().take(found as usize) {
            let mut buf = [0u16; 32];
            GdipGetFamilyName(f, &mut buf, 0);
            let k = buf.iter().position(|&c| c == 0).unwrap_or(32);
            out.push(String::from_utf16_lossy(&buf[..k]));
        }
    }
    out
}

/// `FontNameConverter` + `new Font(nome, ...)`: devolve a fonte com o nome da familia
/// de verdade, ou `None` quando o C# lancaria erro (estilo inexistente).
pub fn resolve_font(f: &FontSpec) -> Option<FontSpec> {
    let fams = installed_families();
    let lower = f.name.to_lowercase();
    let mut name = fams.iter().find(|n| n.to_lowercase() == lower).cloned();
    if name.is_none() {
        name = fams.iter().filter(|n| n.to_lowercase().starts_with(&lower)).min_by_key(|n| n.len()).cloned();
    }
    let name = name.unwrap_or(lower);
    let fam = Family::from_name(&name).unwrap_or_else(Family::generic_sans);
    if !fam.style_available(f.style) {
        return None;
    }
    Some(FontSpec { name: fam.name(), ..f.clone() })
}

impl Font {
    /// `new Font(family, emSize, style, GraphicsUnit.World)`.
    pub fn world(fam: &Family, size: f32, style: i32) -> Font {
        let mut f = null_mut();
        // SAFETY: familia valida.
        unsafe {
            GdipCreateFont(fam.0, size, style, UnitWorld, &mut f);
        }
        Font(f)
    }
    pub fn height(&self, g: &Graphics) -> f32 {
        let mut h = 0.0;
        // SAFETY: objetos validos.
        unsafe {
            GdipGetFontHeight(self.0, g.0, &mut h);
        }
        h
    }
}

/// A familia de `baseFont` (ou a generica, como o C# faz quando o nome nao existe).
pub fn family_of(f: &FontSpec) -> Family {
    Family::from_name(&f.name).unwrap_or_else(Family::generic_sans)
}

pub fn unit_of(u: FUnit) -> Unit {
    match u {
        FUnit::World => UnitWorld,
        FUnit::Display => UnitDisplay,
        FUnit::Pixel => UnitPixel,
        FUnit::Point => UnitPoint,
        FUnit::Inch => UnitInch,
        FUnit::Document => UnitDocument,
        FUnit::Millimeter => UnitMillimeter,
    }
}

impl Bitmap {
    /// `new Bitmap(w, h)` (32 bpp ARGB).
    pub fn new(w: i32, h: i32) -> Bitmap {
        let mut b = null_mut();
        // SAFETY: o GDI+ aloca os pixels.
        unsafe {
            GdipCreateBitmapFromScan0(w, h, 0, 0x26200A /* PixelFormat32bppARGB */, None, &mut b);
        }
        Bitmap(b)
    }
    pub fn save_png(&self, path: &str) -> bool {
        let clsid = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        let w = wide(path);
        // SAFETY: caminho terminado em zero.
        unsafe { GdipSaveImageToFile(self.0 as *mut GpImage, PCWSTR(w.as_ptr()), &clsid, null_mut()) == Ok }
    }
}
