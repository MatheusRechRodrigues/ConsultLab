//! A tabela na tela (no lugar do `DataGridView`): ListView nativo em modo relatorio,
//! com caixa de marcar na coluna Imprimir, edicao por duplo clique e celulas amarelas
//! pintadas a mao (janela Colar enderecos).

use crate::gdip::wide;
use crate::w32::*;
use etiquetas_core::table::{Table, PRINT_COL};
use windows::core::PWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::DefSubclassProc;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn new_list(parent: HWND, id: i32, checkbox: bool) -> HWND {
    let lv = create(
        WS_EX_CLIENTEDGE,
        "SysListView32",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(LVS_REPORT | LVS_SHOWSELALWAYS),
        0,
        0,
        10,
        10,
        parent,
        id,
    );
    let mut ex = LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES | LVS_EX_DOUBLEBUFFER;
    if checkbox {
        ex |= LVS_EX_CHECKBOXES;
    }
    send(lv, LVM_SETEXTENDEDLISTVIEWSTYLE, ex as usize, ex as isize);
    lv
}

/// Colunas mostradas -> indice da coluna na tabela.
pub fn column_map(t: &Table, checkbox: bool) -> Vec<usize> {
    let mut m = Vec::new();
    if checkbox {
        if let Some(i) = t.column_index(PRINT_COL) {
            m.push(i);
        }
    }
    m.extend((0..t.columns.len()).filter(|&i| t.columns[i].name != PRINT_COL));
    m
}

fn set_item_text(lv: HWND, item: i32, sub: i32, text: &str) {
    let mut w = wide(text);
    let it = LVITEMW { iSubItem: sub, pszText: PWSTR(w.as_mut_ptr()), ..Default::default() };
    send(lv, LVM_SETITEMTEXTW, item as usize, &it as *const _ as isize);
}

pub fn set_check(lv: HWND, item: i32, on: bool) {
    let it = LVITEMW {
        stateMask: LVIS_STATEIMAGEMASK,
        state: LIST_VIEW_ITEM_STATE_FLAGS(((if on { 2 } else { 1 }) as u32) << 12),
        ..Default::default()
    };
    send(lv, LVM_SETITEMSTATE, item as usize, &it as *const _ as isize);
}

pub fn get_check(lv: HWND, item: i32) -> bool {
    let st = send(lv, LVM_GETITEMSTATE, item as usize, LVIS_STATEIMAGEMASK.0 as isize) as u32;
    (st >> 12) == 2
}

/// Linha da tabela guardada no item.
pub fn row_of(lv: HWND, item: i32) -> usize {
    let mut it = LVITEMW { mask: LVIF_PARAM, iItem: item, ..Default::default() };
    send(lv, LVM_GETITEMW, 0, &mut it as *mut _ as isize);
    it.lParam.0 as usize
}

pub fn count(lv: HWND) -> i32 {
    send(lv, LVM_GETITEMCOUNT, 0, 0) as i32
}

/// Remonta colunas e linhas (as linhas de `view`, nessa ordem).
pub fn fill(lv: HWND, t: &Table, view: &[usize], checkbox: bool) {
    send(lv, WM_SETREDRAW, 0, 0);
    send(lv, LVM_DELETEALLITEMS, 0, 0);
    while send(lv, LVM_DELETECOLUMN, 0, 0) != 0 {}
    let map = column_map(t, checkbox);
    for (k, &c) in map.iter().enumerate() {
        let mut name = wide(&t.columns[c].name);
        let col = LVCOLUMNW {
            mask: LVCF_TEXT | LVCF_WIDTH | LVCF_SUBITEM,
            cx: 60,
            pszText: PWSTR(name.as_mut_ptr()),
            iSubItem: k as i32,
            ..Default::default()
        };
        send(lv, LVM_INSERTCOLUMNW, k, &col as *const _ as isize);
    }
    for (n, &r) in view.iter().enumerate() {
        let first = if checkbox { String::new() } else { map.first().map(|&c| t.cell_text(r, c)).unwrap_or_default() };
        let mut w = wide(&first);
        let it = LVITEMW {
            mask: LVIF_TEXT | LVIF_PARAM,
            iItem: n as i32,
            pszText: PWSTR(w.as_mut_ptr()),
            lParam: LPARAM(r as isize),
            ..Default::default()
        };
        send(lv, LVM_INSERTITEMW, 0, &it as *const _ as isize);
        for (k, &c) in map.iter().enumerate().skip(1) {
            set_item_text(lv, n as i32, k as i32, &t.cell_text(r, c));
        }
        if checkbox {
            set_check(lv, n as i32, t.is_checked(r));
        }
    }
    for k in 0..map.len() {
        if checkbox && k == 0 {
            send(lv, LVM_SETCOLUMNWIDTH, 0, 60);
        } else {
            send(lv, LVM_SETCOLUMNWIDTH, k, LVSCW_AUTOSIZE_USEHEADER as isize);
        }
    }
    send(lv, WM_SETREDRAW, 1, 0);
    invalidate(lv);
}

/// Atualiza o texto de uma celula ja mostrada.
pub fn update_cell(lv: HWND, item: i32, sub: i32, text: &str) {
    set_item_text(lv, item, sub, text);
}

/// Qual celula esta sob o ponto (coordenadas do ListView).
pub fn hit(lv: HWND, x: i32, y: i32) -> Option<(i32, i32)> {
    let mut h = LVHITTESTINFO { pt: POINT { x, y }, ..Default::default() };
    send(lv, LVM_SUBITEMHITTEST, 0, &mut h as *mut _ as isize);
    (h.iItem >= 0).then_some((h.iItem, h.iSubItem))
}

pub fn cell_rect(lv: HWND, item: i32, sub: i32) -> RECT {
    let mut r = RECT { top: sub, left: LVIR_LABEL as i32, ..Default::default() };
    send(lv, LVM_GETSUBITEMRECT, item as usize, &mut r as *mut _ as isize);
    if sub == 0 {
        // a 1a coluna devolve a linha inteira: limita a largura da coluna
        let w = send(lv, LVM_GETCOLUMNWIDTH, 0, 0) as i32;
        r.right = r.left + w;
    }
    r
}

// ---------------------------------------------------------------- edicao de celula

/// Edicao em andamento: (listview, item, subitem). O dono recebe o texto em `commit`.
pub struct Editing {
    pub lv: HWND,
    pub item: i32,
    pub sub: i32,
    pub edit: HWND,
}

thread_local! {
    static EDIT: std::cell::RefCell<Option<Editing>> = const { std::cell::RefCell::new(None) };
    static ON_COMMIT: std::cell::RefCell<Option<Box<dyn Fn(HWND, i32, i32, String)>>> = const { std::cell::RefCell::new(None) };
}

/// Comeca a editar a celula com uma caixa de texto por cima dela.
pub fn begin_edit(lv: HWND, item: i32, sub: i32, text: &str, on_commit: Box<dyn Fn(HWND, i32, i32, String)>) {
    end_edit(false);
    let r = cell_rect(lv, item, sub);
    let e = create(
        WINDOW_EX_STYLE(0),
        "EDIT",
        text,
        WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        r.left,
        r.top,
        (r.right - r.left).max(60),
        r.bottom - r.top + 1,
        lv,
        9999,
    );
    set_font(e, HFONT_of(lv));
    send(e, EM_SETSEL, 0, -1);
    subclass(e, Some(edit_proc), 1);
    EDIT.with_borrow_mut(|x| *x = Some(Editing { lv, item, sub, edit: e }));
    ON_COMMIT.with_borrow_mut(|x| *x = Some(on_commit));
    focus(e);
}

#[allow(non_snake_case)]
fn HFONT_of(h: HWND) -> windows::Win32::Graphics::Gdi::HFONT {
    windows::Win32::Graphics::Gdi::HFONT(send(h, WM_GETFONT, 0, 0) as *mut _)
}

/// Termina a edicao (grava se `save`).
pub fn end_edit(save: bool) {
    let Some(ed) = EDIT.with_borrow_mut(|x| x.take()) else { return };
    let text = get_text(ed.edit);
    // SAFETY: a caixa de edicao e nossa.
    unsafe {
        let _ = DestroyWindow(ed.edit);
    }
    if save {
        let cb = ON_COMMIT.with_borrow_mut(|x| x.take());
        if let Some(cb) = cb {
            cb(ed.lv, ed.item, ed.sub, text);
        }
    }
}

extern "system" fn edit_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _id: usize, _d: usize) -> LRESULT {
    match msg {
        WM_GETDLGCODE => return LRESULT((DLGC_WANTALLKEYS) as isize),
        WM_KEYDOWN if w.0 == VK_RETURN.0 as usize => {
            end_edit(true);
            return LRESULT(0);
        }
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => {
            end_edit(false);
            return LRESULT(0);
        }
        WM_CHAR if w.0 == 13 || w.0 == 27 => return LRESULT(0),
        WM_KILLFOCUS => {
            // SAFETY: repassa e depois grava (a caixa ainda existe aqui).
            let r = unsafe { DefSubclassProc(h, msg, w, l) };
            end_edit(true);
            return r;
        }
        _ => {}
    }
    // SAFETY: repassa ao controle original.
    unsafe { DefSubclassProc(h, msg, w, l) }
}
