//! Porte do `PasteForm`: cola texto livre, separa os campos e mostra para conferir.
//! Janela modal (como `ShowDialog`): a principal fica desativada enquanto ela esta aberta.

use crate::grid;
use crate::w32::*;
use etiquetas_core::parser::{self, AddressRecord};
use etiquetas_core::table::{Cell, Table};
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const HELP: &str = "Cole aqui os endereços. Aceita:\r\n\
• Nome da empresa numa linha e o endereço na linha de baixo (como vem do Google Maps)\r\n\
• Um endereço por linha\r\n\
• Linhas copiadas do Excel (nome e endereço em colunas)\r\n\
• A lista .md da pesquisa (os títulos ## viram Categoria)\r\n\
Linhas de nota, avaliações e horário são ignoradas; o telefone é guardado.";

const ID_TXT: i32 = 201;
const ID_CLIP: i32 = 202;
const ID_GRID: i32 = 203;
const ID_APPEND: i32 = 204;
const ID_OK: i32 = 205;
const ID_CANCEL: i32 = 206;
const TIMER: usize = 1;

struct Paste {
    win: HWND,
    owner: HWND,
    hint: HWND,
    txt: HWND,
    clip: HWND,
    info: HWND,
    grid: HWND,
    append: HWND,
    ok: HWND,
    cancel: HWND,
    split: i32,
    result: Option<Table>,
    done: Option<bool>,
}

thread_local! {
    static P: RefCell<Option<Paste>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Paste) -> R) -> Option<R> {
    P.with_borrow_mut(|p| p.as_mut().map(f))
}

/// `ShowDialog`: devolve (tabela, adicionar) quando o usuario clica "Usar estas etiquetas".
pub fn show_dialog(owner: HWND, can_append: bool) -> Option<(Table, bool)> {
    register("CE_Paste", Some(proc_), None);
    let f = font("Segoe UI", 9.0, false);
    let fb = font("Segoe UI", 9.5, true);
    let fc = font("Consolas", 9.5, false);
    let mut r = RECT::default();
    // SAFETY: retangulo da janela dona para centralizar (CenterParent).
    unsafe {
        let _ = GetWindowRect(owner, &mut r);
    }
    let (w, h) = (1250, 760);
    let x = r.left + ((r.right - r.left) - w) / 2;
    let y = r.top + ((r.bottom - r.top) - h) / 2;
    let win = create(WINDOW_EX_STYLE(0), "CE_Paste", "Colar endereços", WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_CLIPCHILDREN, x, y, w, h, owner, 0);
    let c = |class: &str, text: &str, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE, id: i32, fnt: HFONT| {
        let hw = create(ex, class, text, WS_CHILD | WS_VISIBLE | style, 0, 0, 10, 10, win, id);
        set_font(hw, fnt);
        hw
    };
    let hint = c("STATIC", HELP, WINDOW_STYLE(0x80 /* SS_NOPREFIX */), WINDOW_EX_STYLE(0), 0, f);
    let txt = c(
        "EDIT",
        "",
        WS_TABSTOP | WS_VSCROLL | WS_HSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_NOHIDESEL) as u32),
        WS_EX_CLIENTEDGE,
        ID_TXT,
        fc,
    );
    send(txt, EM_SETLIMITTEXT, 0, 0);
    let clip = c("BUTTON", "Colar da área de transferência", WS_TABSTOP, WINDOW_EX_STYLE(0), ID_CLIP, f);
    let info = c("STATIC", "Confira e corrija a separação aqui antes de usar (dá para editar as células).", WINDOW_STYLE(0x80 /* SS_NOPREFIX */), WINDOW_EX_STYLE(0), 0, f);
    let grid = grid::new_list(win, ID_GRID, false);
    set_font(grid, f);
    let append = c("BUTTON", "Adicionar à lista que já está aberta (em vez de substituir)", WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32), WINDOW_EX_STYLE(0), ID_APPEND, f);
    enable(append, can_append);
    let ok = c("BUTTON", "Usar estas etiquetas", WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), ID_OK, fb);
    let cancel = c("BUTTON", "Cancelar", WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), ID_CANCEL, f);
    P.with_borrow_mut(|p| {
        *p = Some(Paste { win, owner, hint, txt, clip, info, grid, append, ok, cancel, split: 430, result: None, done: None })
    });
    layout();
    enable(owner, false);
    // SAFETY: laco modal padrao (como ShowDialog); termina quando `done` e preenchido.
    unsafe {
        let _ = ShowWindow(win, SW_SHOW);
        focus(txt);
        let mut msg = MSG::default();
        while with(|p| p.done.is_none()).unwrap_or(false) && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_ESCAPE.0 as usize && msg.hwnd != HWND::default() {
                close(false);
                continue;
            }
            if IsDialogMessageW(win, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        enable(owner, true);
        let _ = DestroyWindow(win);
        let _ = SetForegroundWindow(owner);
    }
    let res = P.with_borrow_mut(|p| p.take());
    let p = res?;
    let append_on = p.done == Some(true) && last_append();
    if p.done == Some(true) {
        p.result.map(|t| (t, append_on))
    } else {
        None
    }
}

fn layout() {
    let Some((win, hint, txt, clip, info, grid, append, ok, cancel, split)) =
        with(|p| (p.win, p.hint, p.txt, p.clip, p.info, p.grid, p.append, p.ok, p.cancel, p.split))
    else {
        return;
    };
    let (w, h) = client(win);
    let bottom = 46;
    let top_h = h - bottom;
    // SplitContainer: painel 1 = texto, divisor 4 px, painel 2 = grade
    move_win(hint, 4, 4, split - 8, 92);
    move_win(clip, 0, top_h - 30, split, 30);
    move_win(txt, 0, 100, split, top_h - 100 - 30);
    move_win(info, split + 4 + 4, 6, w - split - 4 - 8, 20);
    move_win(grid, split + 4, 26, w - split - 4, top_h - 26);
    move_win(append, 10, top_h + 14, 420, 24);
    move_win(ok, w - 290, top_h + 8, 170, 30);
    move_win(cancel, w - 112, top_h + 8, 100, 30);
}

/// `DoParse`.
fn do_parse() {
    let Some((txt, grid, info)) = with(|p| (p.txt, p.grid, p.info)) else { return };
    let text = get_text(txt);
    let (recs, ignored): (Vec<AddressRecord>, i32) = parser::parse(&text);
    let t = Table::from_records(&recs);
    let view: Vec<usize> = (0..t.rows.len()).collect();
    grid::fill(grid, &t, &view, false);
    let incomplete = recs.iter().filter(|r| r.rua.is_empty() || r.cep.is_empty() || r.numero.is_empty()).count();
    let mut s = format!("{} endereço(s) reconhecido(s)", recs.len());
    if incomplete > 0 {
        s += &format!(" · {incomplete} com rua, número ou CEP faltando (em amarelo)");
    }
    if ignored > 0 {
        s += &format!(" · {ignored} trecho(s) sem endereço ignorado(s)");
    }
    s += ". Dá para editar as células.";
    set_text(info, &s);
    with(|p| p.result = Some(t));
}

fn close(ok: bool) {
    let checked_append = with(|p| checked(p.append)).unwrap_or(false);
    with(|p| p.done = Some(ok));
    APPEND.with(|a| a.set(checked_append));
}

thread_local! {
    static APPEND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Se o usuario marcou "Adicionar" na ultima janela.
pub fn last_append() -> bool {
    APPEND.with(|a| a.get())
}

fn yellow_draw(l: LPARAM) -> LRESULT {
    // SAFETY: NM_CUSTOMDRAW de ListView traz NMLVCUSTOMDRAW.
    let cd = unsafe { &mut *(l.0 as *mut NMLVCUSTOMDRAW) };
    match cd.nmcd.dwDrawStage {
        CDDS_PREPAINT => LRESULT(CDRF_NOTIFYITEMDRAW as isize),
        CDDS_ITEMPREPAINT => LRESULT(CDRF_NOTIFYSUBITEMDRAW as isize),
        s if s.0 == (CDDS_ITEMPREPAINT.0 | CDDS_SUBITEM.0) => {
            let row = cd.nmcd.dwItemSpec;
            let sub = cd.iSubItem as usize;
            let yellow = with(|p| {
                let t = p.result.as_ref()?;
                let col = grid::column_map(t, false).get(sub).copied()?;
                let name = t.columns[col].name.as_str();
                let marked = matches!(name, "Rua" | "Número" | "CEP" | "Empresa");
                Some(marked && t.cell_text(row, col).is_empty())
            })
            .flatten()
            .unwrap_or(false);
            cd.clrTextBk = if yellow { COLORREF(200 << 16 | 240 << 8 | 255) } else { COLORREF(0xFFFFFF) };
            LRESULT(CDRF_NEWFONT as isize)
        }
        _ => LRESULT(CDRF_DODEFAULT as isize),
    }
}

extern "system" fn proc_(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (w.0 & 0xFFFF) as i32;
            let code = ((w.0 >> 16) & 0xFFFF) as u32;
            match id {
                ID_TXT if code == EN_CHANGE => {
                    // espera 400 ms sem digitar (Timer de debounce)
                    // SAFETY: temporizador da nossa janela.
                    unsafe {
                        let _ = KillTimer(h, TIMER);
                        SetTimer(h, TIMER, 400, None);
                    }
                }
                ID_CLIP if code == BN_CLICKED => {
                    if let Some(t) = clipboard_text(h) {
                        if let Some(txt) = with(|p| p.txt) {
                            set_text(txt, &t);
                        }
                        do_parse();
                    }
                }
                ID_OK if code == BN_CLICKED => {
                    grid::end_edit(true);
                    let empty = with(|p| p.result.as_ref().is_none_or(|t| t.rows.is_empty())).unwrap_or(true);
                    if empty {
                        msgbox(h, "Nenhum endereço reconhecido ainda.", "Colar endereços", MB_OK);
                    } else {
                        close(true);
                    }
                }
                ID_CANCEL if code == BN_CLICKED => close(false),
                2 => close(false),
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER => {
            // SAFETY: temporizador da nossa janela.
            unsafe {
                let _ = KillTimer(h, TIMER);
            }
            do_parse();
            LRESULT(0)
        }
        WM_NOTIFY => {
            // SAFETY: NMHDR valido vindo do sistema.
            let hdr = unsafe { &*(l.0 as *const NMHDR) };
            if hdr.idFrom as i32 == ID_GRID {
                match hdr.code {
                    NM_CUSTOMDRAW => return yellow_draw(l),
                    NM_DBLCLK => {
                        // SAFETY: NMITEMACTIVATE de ListView.
                        let nm = unsafe { &*(l.0 as *const NMITEMACTIVATE) };
                        let grid_h = with(|p| p.grid).unwrap_or_default();
                        if let Some((item, sub)) = grid::hit(grid_h, nm.ptAction.x, nm.ptAction.y) {
                            let row = grid::row_of(grid_h, item);
                            let found = with(|p| {
                                let t = p.result.as_ref()?;
                                let c = grid::column_map(t, false).get(sub as usize).copied()?;
                                Some((c, t.cell_text(row, c)))
                            })
                            .flatten();
                            if let Some((col, text)) = found {
                                grid::begin_edit(
                                    grid_h,
                                    item,
                                    sub,
                                    &text,
                                    Box::new(move |lv, item, sub, new| {
                                        with(|p| {
                                            if let Some(t) = p.result.as_mut() {
                                                t.rows[row][col] = if new.is_empty() { Cell::Null } else { Cell::Str(new.clone()) };
                                            }
                                        });
                                        grid::update_cell(lv, item, sub, &new);
                                        invalidate(lv);
                                    }),
                                );
                            }
                        }
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            if crate::ui::is_edit(HWND(l.0 as *mut _)) {
                // SAFETY: tratamento padrao.
                return unsafe { DefWindowProcW(h, msg, w, l) };
            }
            let hdc = HDC(w.0 as *mut _);
            let is_hint = with(|p| p.hint.0 == l.0 as *mut _).unwrap_or(false);
            // SAFETY: hdc do controle durante a mensagem.
            unsafe {
                SetBkColor(hdc, COLORREF(GetSysColor(COLOR_BTNFACE)));
                if is_hint {
                    SetTextColor(hdc, COLORREF(0x696969));
                }
                LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize)
            }
        }
        WM_SIZE => {
            layout();
            LRESULT(0)
        }
        WM_CLOSE => {
            close(false);
            LRESULT(0)
        }
        // SAFETY: tratamento padrao.
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}
