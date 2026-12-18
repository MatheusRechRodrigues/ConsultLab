//! Porte de `SheetModel`: medidas da folha (mm, em `float` como no C#).

#[derive(Clone, Debug, PartialEq)]
pub struct SheetModel {
    pub name: String,
    pub page_w: f32,
    pub page_h: f32,
    pub top: f32,
    pub left: f32,
    pub w: f32,
    pub h: f32,
    pub gap_x: f32,
    pub gap_y: f32,
    pub cols: i32,
    pub rows: i32,
}

/// `RectangleF` em mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    /// `RectangleF.Contains(x, y)`.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.x <= x && x < self.x + self.w && self.y <= y && y < self.y + self.h
    }
}

pub const CUSTOM: &str = "Personalizado";

impl SheetModel {
    #[expect(clippy::too_many_arguments, reason = "mesmo construtor do C#")]
    pub fn new(name: &str, pw: f32, ph: f32, top: f32, left: f32, w: f32, h: f32, gx: f32, gy: f32, cols: i32, rows: i32) -> SheetModel {
        SheetModel { name: name.into(), page_w: pw, page_h: ph, top, left, w, h, gap_x: gx, gap_y: gy, cols, rows }
    }

    pub fn per_page(&self) -> i32 {
        self.cols.wrapping_mul(self.rows)
    }

    /// `Slot(index)`.
    pub fn slot(&self, index: i32) -> RectF {
        let r = index / self.cols;
        let c = index % self.cols;
        RectF {
            x: self.left + c as f32 * (self.w + self.gap_x),
            y: self.top + r as f32 * (self.h + self.gap_y),
            w: self.w,
            h: self.h,
        }
    }

    /// `Presets()`.
    pub fn presets() -> Vec<SheetModel> {
        vec![
            SheetModel::new("CA4363 / A4363 - 38,1 x 99,0 mm (14 por folha)", 210.0, 297.0, 15.15, 4.7, 99.0, 38.1, 2.6, 0.0, 2, 7),
            SheetModel::new("CA4360 / A4360 - 38,1 x 63,5 mm (21 por folha)", 210.0, 297.0, 15.15, 7.25, 63.5, 38.1, 2.5, 0.0, 3, 7),
            SheetModel::new("CA4361 / A4361 - 46,6 x 63,5 mm (18 por folha)", 210.0, 297.0, 8.7, 7.25, 63.5, 46.6, 2.5, 0.0, 3, 6),
            SheetModel::new("CA4362 / A4362 - 33,9 x 99,0 mm (16 por folha)", 210.0, 297.0, 12.9, 4.7, 99.0, 33.9, 2.6, 0.0, 2, 8),
            SheetModel::new("CA4365 / A4365 - 67,7 x 99,0 mm (8 por folha)", 210.0, 297.0, 13.1, 4.7, 99.0, 67.7, 2.6, 0.0, 2, 4),
            SheetModel::new("A4 inteira - 297 x 210 mm (1 por folha)", 210.0, 297.0, 0.0, 0.0, 210.0, 297.0, 0.0, 0.0, 1, 1),
        ]
    }
}

/// `PageCount()`: `Math.Max(1, (total + PerPage - 1) / PerPage)`.
pub fn page_count(start: i32, labels: usize, per_page: i32) -> i32 {
    let total = start - 1 + labels as i32;
    std::cmp::max(1, (total + per_page - 1) / per_page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ca4363() {
        let m = &SheetModel::presets()[0];
        assert_eq!(m.per_page(), 14);
        let s = m.slot(3);
        assert_eq!((s.x, s.y), (4.7 + 101.6, 15.15 + 38.1));
        assert_eq!(page_count(1, 15, 14), 2);
        assert_eq!(page_count(1, 0, 14), 1);
    }
}
