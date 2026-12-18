//! Porte de `DrawLabelText`, `RenderPage`, `DrawRounded` e `RenderToPng` (desenho em mm).

use crate::gdip::{argb, Bitmap, Brush, Family, Font, Format, Graphics, Pen, BLACK, WHITE};
use etiquetas_core::config::{FontSpec, BOLD};
use etiquetas_core::model::{RectF, SheetModel};

/// Tudo o que `RenderPage` le dos controles.
pub struct PageInput<'a> {
    pub model: SheetModel,
    pub texts: &'a [String],
    /// `nStart.Value - 1`
    pub skip: i32,
    pub off_x: f32,
    pub off_y: f32,
    pub pad: f32,
    pub align: i32,
    pub bold_first: bool,
    pub vcenter: bool,
    pub borders: bool,
    pub font: &'a FontSpec,
}

/// `MmFont`: pontos -> mm, unidade de mundo.
fn mm_font(fam: &Family, pt: f32, style: i32) -> Font {
    Font::world(fam, pt * 25.4 / 72.0, style)
}

/// `DrawLabelText`.
fn draw_label_text(g: &Graphics, p: &PageInput, fam: &Family, slot: RectF, text: &str) {
    if text.is_empty() {
        return;
    }
    let pad = p.pad;
    let bx = slot.x + pad;
    let by = slot.y + pad;
    let bw = (slot.w - 2.0 * pad).max(1.0);
    let bh = (slot.h - 2.0 * pad).max(1.0);
    let lines: Vec<&str> = text.split('\n').collect();
    let sf = Format::label(p.align);
    let mut pt = p.font.size_in_points();
    let mut heights = vec![0f32; lines.len()];
    loop {
        let reg = mm_font(fam, pt, p.font.style);
        let bold = mm_font(fam, pt, p.font.style | BOLD);
        let mut total = 0f32;
        for (i, l) in lines.iter().enumerate() {
            let f = if i == 0 && p.bold_first { &bold } else { &reg };
            let (_, h) = g.measure(l, f, bw, 10000.0, &sf);
            heights[i] = h.max(f.height(g));
            total += heights[i];
        }
        if total <= bh || pt <= 5.0 {
            let mut y = if p.vcenter { by + ((bh - total) / 2.0).max(0.0) } else { by };
            let old = g.get_clip();
            g.set_clip_rect_intersect(slot.x, slot.y, slot.w, slot.h);
            let black = Brush::solid(BLACK);
            for (i, l) in lines.iter().enumerate() {
                let f = if i == 0 && p.bold_first { &bold } else { &reg };
                g.draw_string(l, f, &black, bx, y, bw, heights[i] + 0.5, Some(&sf));
                y += heights[i];
            }
            g.set_clip_region(&old);
            break;
        }
        pt -= 0.5;
    }
}

/// `RenderPage(g, page, screen, testGrid)`.
pub fn render_page(g: &Graphics, p: &PageInput, page: i32, screen: bool, test_grid: bool) {
    let m = &p.model;
    g.set_smoothing_antialias();
    if screen {
        g.fill_rect(&Brush::solid(WHITE), 0.0, 0.0, m.page_w, m.page_h);
    }
    let state = g.save();
    g.translate(p.off_x, p.off_y);
    let pen = Pen::new(argb(255, 150, 160, 175), if screen { 0.3 } else { 0.2 });
    let skip_brush = Brush::hatch_backward(argb(255, 205, 205, 205), WHITE);
    let num_font = mm_font(&Family::generic_sans(), 7.0, 0);
    let thin = Pen::new(BLACK, 0.2);
    let black = Brush::solid(BLACK);
    let fam = crate::gdip::family_of(p.font);
    for i in 0..m.per_page() {
        let s = m.slot(i);
        let global = page * m.per_page() + i;
        let idx = global - p.skip;
        if test_grid {
            g.draw_rect(&thin, s.x, s.y, s.w, s.h);
            g.draw_line(&thin, s.x + s.w / 2.0 - 3.0, s.y + s.h / 2.0, s.x + s.w / 2.0 + 3.0, s.y + s.h / 2.0);
            g.draw_line(&thin, s.x + s.w / 2.0, s.y + s.h / 2.0 - 3.0, s.x + s.w / 2.0, s.y + s.h / 2.0 + 3.0);
            g.draw_string(&(i + 1).to_string(), &num_font, &black, s.x + 1.5, s.y + 1.5, 0.0, 0.0, None);
            continue;
        }
        if screen {
            if global < p.skip {
                g.fill_rect(&skip_brush, s.x, s.y, s.w, s.h);
            }
            if p.borders {
                g.draw_rounded(&pen, s.x, s.y, s.w, s.h, 2.5);
            }
        }
        if idx >= 0 && (idx as usize) < p.texts.len() {
            draw_label_text(g, p, &fam, s, &p.texts[idx as usize]);
        }
    }
    g.restore(state);
}

/// `RenderToPng`: 6 px por mm, um PNG por pagina (`prefixo1.png`, ...).
pub fn render_to_png(p: &PageInput, pages: i32, prefix: &str, grid: bool) {
    let px_per_mm = 6f32;
    for pg in 0..pages {
        let bmp = Bitmap::new((p.model.page_w * px_per_mm) as i32, (p.model.page_h * px_per_mm) as i32);
        {
            let g = Graphics::from_bitmap(&bmp);
            g.clear(WHITE);
            g.scale(px_per_mm, px_per_mm);
            render_page(&g, p, pg, !grid, grid);
        }
        bmp.save_png(&format!("{prefix}{}.png", pg + 1));
    }
}
