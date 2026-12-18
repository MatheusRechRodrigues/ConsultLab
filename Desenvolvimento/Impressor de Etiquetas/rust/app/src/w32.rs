//! Atalhos para controles Win32 (o que o WinForms fazia por nos).

use crate::gdip::wide;
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn hinst() -> HINSTANCE {
    // SAFETY: modulo do proprio processo.
    unsafe { GetModuleHandleW(None).map(|h| HINSTANCE(h.0)).unwrap_or_default() }
}

pub fn register(class: &str, proc_: WNDPROC, bg: Option<HBRUSH>) {
    let name = wide(class);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
        lpfnWndProc: proc_,
        hInstance: hinst(),
        // SAFETY: cursor do sistema.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        hbrBackground: bg.unwrap_or(HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _)),
        lpszClassName: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    // SAFETY: estrutura valida; o nome e copiado pelo sistema.
    unsafe {
        RegisterClassExW(&wc);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn create(ex: WINDOW_EX_STYLE, class: &str, text: &str, style: WINDOW_STYLE, x: i32, y: i32, w: i32, h: i32, parent: HWND, id: i32) -> HWND {
    let c = wide(class);
    let t = wide(text);
    // SAFETY: textos terminados em zero; o id vai no lugar do menu (filhos).
    unsafe {
        CreateWindowExW(
            ex,
            PCWSTR(c.as_ptr()),
            PCWSTR(t.as_ptr()),
            style,
            x,
            y,
            w,
            h,
            parent,
            HMENU(id as isize as *mut _),
            hinst(),
            None,
        )
        .unwrap_or_default()
    }
}

pub fn send(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    // SAFETY: mensagem para janela nossa ou controle comum.
    unsafe { SendMessageW(h, msg, WPARAM(w), LPARAM(l)).0 }
}

pub fn set_font(h: HWND, f: HFONT) {
    send(h, WM_SETFONT, f.0 as usize, 1);
}

/// Fonte GDI como a do WinForms (`new Font(nome, pt)`), 96 dpi.
pub fn font(name: &str, pt: f32, bold: bool) -> HFONT {
    let mut lf = LOGFONTW {
        lfHeight: -((pt * 96.0 / 72.0).round() as i32),
        lfWeight: if bold { 700 } else { 400 },
        lfCharSet: DEFAULT_CHARSET,
        lfQuality: CLEARTYPE_QUALITY,
        ..Default::default()
    };
    for (i, c) in name.encode_utf16().take(31).enumerate() {
        lf.lfFaceName[i] = c;
    }
    // SAFETY: estrutura valida.
    unsafe { CreateFontIndirectW(&lf) }
}

pub fn get_text(h: HWND) -> String {
    // SAFETY: buffer do tamanho informado pelo controle.
    unsafe {
        let n = GetWindowTextLengthW(h);
        let mut buf = vec![0u16; n as usize + 1];
        let k = GetWindowTextW(h, &mut buf);
        String::from_utf16_lossy(&buf[..k as usize])
    }
}

pub fn set_text(h: HWND, s: &str) {
    let w = wide(s);
    // SAFETY: texto terminado em zero.
    unsafe {
        let _ = SetWindowTextW(h, PCWSTR(w.as_ptr()));
    }
}

pub fn enable(h: HWND, on: bool) {
    // SAFETY: janela valida.
    unsafe {
        let _ = EnableWindow(h, on);
    }
}

pub fn show(h: HWND, on: bool) {
    // SAFETY: janela valida.
    unsafe {
        let _ = ShowWindow(h, if on { SW_SHOW } else { SW_HIDE });
    }
}

pub fn is_visible(h: HWND) -> bool {
    // SAFETY: janela valida.
    unsafe { IsWindowVisible(h).as_bool() }
}

pub fn checked(h: HWND) -> bool {
    send(h, BM_GETCHECK, 0, 0) == BST_CHECKED.0 as isize
}

pub fn set_checked(h: HWND, on: bool) {
    send(h, BM_SETCHECK, if on { BST_CHECKED.0 } else { BST_UNCHECKED.0 } as usize, 0);
}

pub fn combo_clear(h: HWND) {
    send(h, CB_RESETCONTENT, 0, 0);
}

pub fn combo_add(h: HWND, s: &str) {
    let w = wide(s);
    send(h, CB_ADDSTRING, 0, w.as_ptr() as isize);
}

pub fn combo_sel(h: HWND) -> i32 {
    send(h, CB_GETCURSEL, 0, 0) as i32
}

pub fn combo_set_sel(h: HWND, i: i32) {
    send(h, CB_SETCURSEL, i as usize, 0);
}

pub fn combo_count(h: HWND) -> i32 {
    send(h, CB_GETCOUNT, 0, 0) as i32
}

pub fn combo_text(h: HWND, i: i32) -> String {
    let n = send(h, CB_GETLBTEXTLEN, i as usize, 0);
    if n < 0 {
        return String::new();
    }
    let mut buf = vec![0u16; n as usize + 1];
    send(h, CB_GETLBTEXT, i as usize, buf.as_mut_ptr() as isize);
    String::from_utf16_lossy(&buf[..n as usize])
}

pub fn invalidate(h: HWND) {
    // SAFETY: janela valida.
    unsafe {
        let _ = InvalidateRect(h, None, false);
    }
}

pub fn move_win(h: HWND, x: i32, y: i32, w: i32, hh: i32) {
    // SAFETY: janela valida.
    unsafe {
        let _ = MoveWindow(h, x, y, w, hh, true);
    }
}

pub fn client(h: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    // SAFETY: janela valida.
    unsafe {
        let _ = GetClientRect(h, &mut r);
    }
    (r.right - r.left, r.bottom - r.top)
}

pub fn focus(h: HWND) {
    // SAFETY: janela valida.
    unsafe {
        let _ = SetFocus(h);
    }
}

pub const MB_INFO: MESSAGEBOX_STYLE = MB_ICONINFORMATION;

pub fn msgbox(owner: HWND, text: &str, caption: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let t = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
    let c = wide(caption);
    // SAFETY: textos terminados em zero.
    unsafe { MessageBoxW(owner, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), style) }
}

/// Separadores decimal e de milhar da cultura do usuario (o `CurrentCulture` do C#).
pub fn culture_seps() -> (char, char) {
    use windows::Win32::Globalization::*;
    let get = |what: u32, def: char| {
        let mut buf = [0u16; 8];
        // SAFETY: buffer local.
        let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), what, Some(&mut buf)) };
        if n > 1 {
            char::from_u32(buf[0] as u32).unwrap_or(def)
        } else {
            def
        }
    };
    (get(LOCALE_SDECIMAL, ','), get(LOCALE_STHOUSAND, '.'))
}

/// Subclasse de um controle (para Enter/Esc e perda de foco).
pub fn subclass(h: HWND, proc_: windows::Win32::UI::Shell::SUBCLASSPROC, id: usize) {
    // SAFETY: proc estatica do programa.
    unsafe {
        let _ = windows::Win32::UI::Shell::SetWindowSubclass(h, proc_, id, 0);
    }
}

pub fn key_down(vk: VIRTUAL_KEY) -> bool {
    // SAFETY: leitura do estado do teclado.
    unsafe { GetKeyState(vk.0 as i32) < 0 }
}

/// Texto da area de transferencia, se houver.
pub fn clipboard_text(owner: HWND) -> Option<String> {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    const CF_UNICODETEXT: u32 = 13;
    // SAFETY: abre, copia e fecha a area de transferencia; o ponteiro so e lido com ela travada.
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
            return None;
        }
        OpenClipboard(owner).ok()?;
        let mut out = None;
        if let Ok(h) = GetClipboardData(CF_UNICODETEXT) {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if !p.is_null() {
                let mut n = 0;
                while *p.add(n) != 0 {
                    n += 1;
                }
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
                let _ = GlobalUnlock(g);
            }
        }
        let _ = CloseClipboard();
        out
    }
}
