//! Porte de `Print`, `SetPaper` e `OnPrintPage`, mais a janela de visualizacao
//! (no lugar do `PrintPreviewDialog`).

use crate::gdip::{self, wide, Bitmap, Brush, Graphics, WHITE};
use crate::page_input;
use crate::render::render_page;
use crate::ui::{self, label_texts, page_count_now, page_input_parts};
use crate::w32::*;
use std::cell::RefCell;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Printing::*;
use windows::Win32::Storage::Xps::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const DMPAPER_LETTER: i16 = 1;
const DMPAPER_A4: i16 = 9;

/// `Print(testGrid, previewOnly)`.
pub fn print(test_grid: bool, preview_only: bool) {
    let u = ui::ui();
    if !test_grid && label_texts().is_empty() {
        let msg = if checked(u.rb_list) { "Importe uma planilha (ou marque alguma linha) primeiro." } else { "Escreva o texto da etiqueta primeiro." };
        msgbox(u.main, msg, "Nada para imprimir", MB_OK | MB_ICONINFORMATION);
        return;
    }
    if preview_only {
        show_preview(u.main, test_grid);
        return;
    }
    let Some((device, devmode)) = print_dialog(u.main) else { return };
    if let Err(e) = print_to(&device, Some(devmode), None, test_grid) {
        msgbox(u.main, &format!("Erro ao imprimir:\n{e}"), "Imprimir", MB_OK | MB_ICONERROR);
    }
}

/// Dialogo de impressao (o `PrintDialog` com `UseEXDialog`): devolve impressora e DEVMODE.
fn print_dialog(owner: HWND) -> Option<(String, Vec<u8>)> {
    let mut pd = PRINTDLGEXW {
        lStructSize: std::mem::size_of::<PRINTDLGEXW>() as u32,
        hwndOwner: owner,
        Flags: PD_NOPAGENUMS | PD_NOSELECTION | PD_NOCURRENTPAGE | PD_USEDEVMODECOPIESANDCOLLATE,
        nStartPage: u32::MAX, // START_PAGE_GENERAL
        ..Default::default()
    };
    // SAFETY: estrutura valida; as memorias devolvidas sao lidas e liberadas aqui.
    unsafe {
        if PrintDlgExW(&mut pd).is_err() || pd.dwResultAction != PD_RESULT_PRINT {
            free(pd.hDevMode);
            free(pd.hDevNames);
            return None;
        }
        let dm = global_bytes(pd.hDevMode);
        let names = GlobalLock(pd.hDevNames) as *const u16;
        let mut device = String::new();
        if !names.is_null() {
            let off = *names.add(1) as usize; // wDeviceOffset
            let p = names.add(off);
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            device = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            let _ = GlobalUnlock(pd.hDevNames);
        }
        free(pd.hDevMode);
        free(pd.hDevNames);
        Some((device, dm))
    }
}

unsafe fn free(h: HGLOBAL) {
    if !h.is_invalid() {
        let _ = GlobalFree(h);
    }
}

unsafe fn global_bytes(h: HGLOBAL) -> Vec<u8> {
    if h.is_invalid() {
        return vec![];
    }
    let p = GlobalLock(h) as *const u8;
    let n = GlobalSize(h);
    let v = if p.is_null() { vec![] } else { std::slice::from_raw_parts(p, n).to_vec() };
    let _ = GlobalUnlock(h);
    v
}

/// DEVMODE padrao da impressora (`PrinterSettings` recem-criado).
fn default_devmode(device: &str) -> Vec<u8> {
    let name = wide(device);
    let mut hp = HANDLE::default();
    // SAFETY: abre e fecha a impressora; o buffer tem o tamanho que o driver pediu.
    unsafe {
        if OpenPrinterW(PCWSTR(name.as_ptr()), &mut hp, None).is_err() {
            return vec![];
        }
        let n = DocumentPropertiesW(HWND::default(), hp, PCWSTR(name.as_ptr()), None, None, 0);
        let mut buf = vec![0u8; n.max(0) as usize];
        if n > 0 {
            DocumentPropertiesW(HWND::default(), hp, PCWSTR(name.as_ptr()), Some(buf.as_mut_ptr() as *mut DEVMODEW), None, DM_OUT_BUFFER.0);
        }
        let _ = ClosePrinter(hp);
        buf
    }
}

/// `SetPaper`: A4 (ou Carta) da propria impressora; senao, papel do tamanho da folha.
fn set_paper(device: &str, dm: &mut [u8], page_w: f32, page_h: f32) {
    if dm.len() < std::mem::size_of::<DEVMODEW>() {
        return;
    }
    let want = if page_h > 290.0 { DMPAPER_A4 } else { DMPAPER_LETTER };
    let name = wide(device);
    // SAFETY: consulta da lista de papeis do driver.
    let papers: Vec<u16> = unsafe {
        let n = DeviceCapabilitiesW(PCWSTR(name.as_ptr()), PCWSTR::null(), DC_PAPERS, PWSTR::null(), None);
        if n > 0 {
            let mut v = vec![0u16; n as usize];
            DeviceCapabilitiesW(PCWSTR(name.as_ptr()), PCWSTR::null(), DC_PAPERS, PWSTR(v.as_mut_ptr()), None);
            v
        } else {
            vec![]
        }
    };
    // SAFETY: o buffer tem pelo menos um DEVMODEW (conferido acima).
    let d = unsafe { &mut *(dm.as_mut_ptr() as *mut DEVMODEW) };
    // SAFETY: campos de impressora da uniao do DEVMODE.
    unsafe {
        let p = &mut d.Anonymous1.Anonymous1;
        if papers.contains(&(want as u16)) {
            p.dmPaperSize = want;
            d.dmFields |= DM_PAPERSIZE;
        } else {
            p.dmPaperSize = 0;
            // tamanho em centesimos de polegada, como o PaperSize do C#, gravado em decimos de mm
            let w100 = (page_w as f64 / 25.4 * 100.0).round();
            let h100 = (page_h as f64 / 25.4 * 100.0).round();
            p.dmPaperWidth = (w100 * 0.254 * 10.0).round() as i16;
            p.dmPaperLength = (h100 * 0.254 * 10.0).round() as i16;
            d.dmFields |= DM_PAPERSIZE | DM_PAPERWIDTH | DM_PAPERLENGTH;
        }
        p.dmOrientation = DMORIENT_PORTRAIT as i16;
        d.dmFields |= DM_ORIENTATION;
    }
}

/// Imprime todas as paginas (ou so a grade) em `device`. `output` grava em arquivo
/// (usado no teste com o "Microsoft Print to PDF").
pub fn print_to(device: &str, devmode: Option<Vec<u8>>, output: Option<&str>, test_grid: bool) -> Result<(), String> {
    let m = ui::current_model();
    let mut dm = match devmode {
        Some(d) if !d.is_empty() => d,
        _ => default_devmode(device),
    };
    set_paper(device, &mut dm, m.page_w, m.page_h);
    let name = wide(device);
    let doc_name = wide(if test_grid { "Etiquetas - teste" } else { "Etiquetas" });
    let out = output.map(wide);
    // SAFETY: DC de impressora criado e apagado aqui; o DEVMODE vive ate o fim da funcao.
    unsafe {
        let dmp = if dm.len() >= std::mem::size_of::<DEVMODEW>() { Some(dm.as_ptr() as *const DEVMODEW) } else { None };
        let hdc = CreateDCW(PCWSTR::null(), PCWSTR(name.as_ptr()), PCWSTR::null(), dmp);
        if hdc.is_invalid() {
            return Err(format!("Configurações da impressora inválidas: {device}"));
        }
        let di = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(doc_name.as_ptr()),
            lpszOutput: out.as_ref().map_or(PCWSTR::null(), |o| PCWSTR(o.as_ptr())),
            ..Default::default()
        };
        if StartDocW(hdc, &di) <= 0 {
            let _ = DeleteDC(hdc);
            return Err("O manipulador especificado não é válido.".into());
        }
        // HardMarginX/Y do C#: inteiro em centesimos de polegada
        let dpi_x = GetDeviceCaps(hdc, LOGPIXELSX);
        let dpi_y = GetDeviceCaps(hdc, LOGPIXELSY);
        let hm_x = (GetDeviceCaps(hdc, PHYSICALOFFSETX) * 100 / dpi_x.max(1)) as f32;
        let hm_y = (GetDeviceCaps(hdc, PHYSICALOFFSETY) * 100 / dpi_y.max(1)) as f32;
        let parts = page_input_parts();
        let mut page = 0;
        loop {
            StartPage(hdc);
            {
                let g = Graphics::from_hdc(hdc);
                g.set_page_unit_mm();
                g.translate(-hm_x * 0.254, -hm_y * 0.254);
                render_page(&g, &page_input!(parts), page, false, test_grid);
            }
            EndPage(hdc);
            page += 1;
            if test_grid || page >= page_count_now() {
                break;
            }
        }
        EndDoc(hdc);
        let _ = DeleteDC(hdc);
    }
    Ok(())
}

// ---------------------------------------------------------------- visualizar

struct Preview {
    win: HWND,
    test_grid: bool,
    page: i32,
    pages: i32,
    zoom: i32, // 0 = automatico, senao porcentagem
    lbl: HWND,
    zoom_cb: HWND,
    paper_mm: (f32, f32),
}

thread_local! {
    static PV: RefCell<Option<Preview>> = const { RefCell::new(None) };
}

const PV_PRINT: i32 = 301;
const PV_ZOOM: i32 = 302;
const PV_PREV: i32 = 303;
const PV_NEXT: i32 = 304;
const PV_CLOSE: i32 = 305;
const TOOL_H: i32 = 34;

/// Tamanho do papel em mm como o `PaperSize` A4/Carta do C# (centesimos de polegada).
fn paper_mm(page_h: f32) -> (f32, f32) {
    if page_h > 290.0 {
        (827.0 * 0.254, 1169.0 * 0.254)
    } else {
        (850.0 * 0.254, 1100.0 * 0.254)
    }
}

fn show_preview(owner: HWND, test_grid: bool) {
    register("CE_PrintPreview", Some(pv_proc), Some(HBRUSH(GetStockObjectBrush(GRAY_BRUSH))));
    let f = font("Segoe UI", 9.0, false);
    let m = ui::current_model();
    let pages = if test_grid { 1 } else { page_count_now() };
    let win = create(WINDOW_EX_STYLE(0), "CE_PrintPreview", "Visualizar impressão", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 900, 1000, owner, 0);
    let mk = |class: &str, text: &str, style: WINDOW_STYLE, x: i32, w: i32, id: i32| {
        let h = create(WINDOW_EX_STYLE(0), class, text, WS_CHILD | WS_VISIBLE | style, x, 4, w, if class == "COMBOBOX" { 200 } else { 26 }, win, id);
        set_font(h, f);
        h
    };
    mk("BUTTON", "Imprimir...", WS_TABSTOP, 6, 90, PV_PRINT);
    let zoom_cb = mk("COMBOBOX", "", WS_TABSTOP | WINDOW_STYLE(CBS_DROPDOWNLIST as u32), 102, 110, PV_ZOOM);
    for z in ["Automático", "50%", "75%", "100%", "150%", "200%"] {
        combo_add(zoom_cb, z);
    }
    combo_set_sel(zoom_cb, 0);
    mk("BUTTON", "<", WS_TABSTOP, 222, 32, PV_PREV);
    mk("BUTTON", ">", WS_TABSTOP, 258, 32, PV_NEXT);
    let lbl = mk("STATIC", "", WINDOW_STYLE(0), 300, 160, 0);
    mk("BUTTON", "Fechar", WS_TABSTOP, 470, 80, PV_CLOSE);
    PV.with_borrow_mut(|p| {
        *p = Some(Preview { win, test_grid, page: 0, pages, zoom: 0, lbl, zoom_cb, paper_mm: paper_mm(m.page_h) })
    });
    update_label();
    enable(owner, false);
    // SAFETY: laco modal (ShowDialog) ate a janela sumir.
    unsafe {
        let _ = ShowWindow(win, SW_SHOW);
        let mut msg = MSG::default();
        while IsWindow(win).as_bool() && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if IsDialogMessageW(win, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        enable(owner, true);
        let _ = SetForegroundWindow(owner);
    }
    PV.with_borrow_mut(|p| *p = None);
}

#[allow(non_snake_case)]
fn GetStockObjectBrush(o: GET_STOCK_OBJECT_FLAGS) -> *mut core::ffi::c_void {
    // SAFETY: objeto de estoque do GDI.
    unsafe { GetStockObject(o).0 }
}

fn update_label() {
    PV.with_borrow(|p| {
        if let Some(p) = p {
            set_text(p.lbl, &format!("Página {} de {}", p.page + 1, p.pages));
            invalidate(p.win);
        }
    });
}

fn pv_paint(h: HWND) {
    let Some((page, test_grid, zoom, (pw, ph))) = PV.with_borrow(|p| p.as_ref().map(|p| (p.page, p.test_grid, p.zoom, p.paper_mm))) else { return };
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: pintura em buffer na memoria, copiado para a janela.
    unsafe {
        let hdc = BeginPaint(h, &mut ps);
        let (w, hh) = client(h);
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, w.max(1), hh.max(1));
        let old = SelectObject(mem, bmp);
        {
            let g = Graphics::from_hdc(mem);
            g.clear(gdip::argb(255, 171, 171, 171));
            g.fill_rect(&Brush::solid(gdip::argb(255, 240, 240, 240)), 0.0, 0.0, w as f32, TOOL_H as f32);
            let area_h = (hh - TOOL_H) as f32;
            // px por mm na tela (96 dpi = 3,78 px/mm); automatico cabe na janela
            let s = if zoom == 0 { ((w as f32 - 20.0) / pw).min((area_h - 20.0) / ph) } else { 96.0 / 25.4 * zoom as f32 / 100.0 };
            if s > 0.0 {
                let pxw = (pw * s) as i32;
                let pxh = (ph * s) as i32;
                let ox = ((w - pxw) / 2).max(10);
                let oy = TOOL_H + ((area_h as i32 - pxh) / 2).max(10);
                let page_bmp = Bitmap::new(pxw.max(1), pxh.max(1));
                {
                    let pg = Graphics::from_bitmap(&page_bmp);
                    pg.clear(WHITE);
                    pg.scale(s, s);
                    let parts = page_input_parts();
                    render_page(&pg, &page_input!(parts), page, false, test_grid);
                }
                g.fill_rect(&Brush::solid(gdip::argb(255, 0, 0, 0)), (ox + 3) as f32, (oy + 3) as f32, pxw as f32, pxh as f32);
                windows::Win32::Graphics::GdiPlus::GdipDrawImageRectI(g.0, page_bmp.0 as *mut _, ox, oy, pxw, pxh);
            }
        }
        let _ = BitBlt(hdc, 0, TOOL_H, w, hh - TOOL_H, mem, 0, TOOL_H, SRCCOPY);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        let _ = EndPaint(h, &ps);
    }
}

extern "system" fn pv_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            pv_paint(h);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            invalidate(h);
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (w.0 & 0xFFFF) as i32;
            let code = ((w.0 >> 16) & 0xFFFF) as u32;
            match id {
                PV_PREV if code == BN_CLICKED => {
                    PV.with_borrow_mut(|p| {
                        if let Some(p) = p.as_mut() {
                            p.page = (p.page - 1).max(0);
                        }
                    });
                    update_label();
                }
                PV_NEXT if code == BN_CLICKED => {
                    PV.with_borrow_mut(|p| {
                        if let Some(p) = p.as_mut() {
                            p.page = (p.page + 1).min(p.pages - 1);
                        }
                    });
                    update_label();
                }
                PV_ZOOM if code == CBN_SELCHANGE => {
                    PV.with_borrow_mut(|p| {
                        if let Some(p) = p.as_mut() {
                            p.zoom = [0, 50, 75, 100, 150, 200][combo_sel(p.zoom_cb).clamp(0, 5) as usize];
                        }
                    });
                    update_label();
                }
                PV_PRINT if code == BN_CLICKED => {
                    let test_grid = PV.with_borrow(|p| p.as_ref().is_some_and(|p| p.test_grid));
                    if let Some((device, dm)) = print_dialog(h) {
                        if let Err(e) = print_to(&device, Some(dm), None, test_grid) {
                            msgbox(h, &format!("Erro ao imprimir:\n{e}"), "Imprimir", MB_OK | MB_ICONERROR);
                        }
                    }
                }
                PV_CLOSE if code == BN_CLICKED => {
                    // SAFETY: fecha a nossa janela.
                    unsafe {
                        let _ = DestroyWindow(h);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_KEYDOWN if w.0 == 0x1B => {
            // SAFETY: Esc fecha.
            unsafe {
                let _ = DestroyWindow(h);
            }
            LRESULT(0)
        }
        // SAFETY: tratamento padrao.
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}
