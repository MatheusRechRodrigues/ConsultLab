//! Porte da `MainForm`: a janela principal em Win32, com o mesmo leiaute (pixels do C#),
//! os mesmos eventos e a mesma ordem de efeitos (`loading`, `RefreshAll`, ...).

use crate::gdip::{self, argb, wide, Brush, Graphics};
use crate::grid;
use crate::render::render_page;
use crate::w32::*;
use etiquetas_core::config::{self, points_label, FontSpec, Settings, DEFAULT_TEMPLATE};
use etiquetas_core::dec::Dec;
use etiquetas_core::dotnet::{eq_ordinal_ic, trim};
use etiquetas_core::fill::{field_names, fill};
use etiquetas_core::model::{page_count, SheetModel};
use etiquetas_core::parser;
use etiquetas_core::table::{self, Cell, Table, PRINT_COL};
use std::cell::{Cell as StdCell, OnceCell, RefCell};
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::DefSubclassProc;
use windows::Win32::UI::WindowsAndMessaging::*;

// ---------------------------------------------------------------- ids
const ID_MODEL: i32 = 101;
const ID_PAPER: i32 = 102;
const ID_NUM0: i32 = 110; // 110.. caixas numericas (ver NUM_KEYS)
const ID_RB_LIST: i32 = 130;
const ID_RB_FIXED: i32 = 131;
const ID_IMPORT: i32 = 132;
const ID_PASTE: i32 = 133;
const ID_SHEET: i32 = 134;
const ID_TEMPLATE: i32 = 140;
const ID_FIELDS: i32 = 141;
const ID_FIELD: i32 = 142;
const ID_FONT: i32 = 143;
const ID_ALIGN: i32 = 145;
const ID_BOLD: i32 = 146;
const ID_VCENTER: i32 = 147;
const ID_BORDERS: i32 = 150;
const ID_TEST: i32 = 151;
const ID_PREVIEW_BTN: i32 = 152;
const ID_PRINT: i32 = 153;
const ID_PAGE_PREV: i32 = 160;
const ID_PAGE_NEXT: i32 = 161;
const ID_ALL: i32 = 170;
const ID_NONE: i32 = 171;
const ID_CAT: i32 = 172;
const ID_SEARCH: i32 = 173;
const ID_GRID: i32 = 174;

/// Ordem das caixas numericas (id = ID_NUM0 + posicao).
const NUM_KEYS: [&str; 13] = ["h", "w", "top", "left", "gapy", "gapx", "rows", "cols", "copies", "pad", "start", "offx", "offy"];

#[derive(Clone, Copy, Default)]
pub struct Num {
    pub edit: HWND,
    pub ud: HWND,
}

#[derive(Clone, Copy, Default)]
pub struct Ui {
    pub main: HWND,
    pub left: HWND,
    pub model: HWND,
    pub paper: HWND,
    pub nums: [Num; 13],
    pub rb_list: HWND,
    pub rb_fixed: HWND,
    pub sheet: HWND,
    pub lbl_file: HWND,
    pub template: HWND,
    pub fields: HWND,
    pub lbl_font: HWND,
    pub align: HWND,
    pub bold: HWND,
    pub vcenter: HWND,
    pub borders: HWND,
    pub lbl_page: HWND,
    pub lbl_count: HWND,
    pub preview: HWND,
    pub cat: HWND,
    pub search: HWND,
    pub grid: HWND,
    pub bar: [HWND; 4],
    pub grid_bar: [HWND; 6],
}

pub struct State {
    pub s: Settings,
    pub start_max: Dec,
    pub table: Option<Table>,
    pub view: Vec<usize>,
    pub filter_cat: Option<String>,
    pub filter_q: String,
    pub sort: Option<(usize, bool)>,
    pub current_file: Option<String>,
    pub preview_page: i32,
    pub preview_scale: f32,
    pub preview_origin: (f32, f32),
    pub split: f32,
    pub split_px: i32,
    pub left_scroll: i32,
    pub dsep: char,
    pub gsep: char,
    pub gray: Vec<HWND>,
}

thread_local! {
    pub static UI: OnceCell<Ui> = const { OnceCell::new() };
    pub static ST: RefCell<Option<State>> = const { RefCell::new(None) };
    pub static LOADING: StdCell<bool> = const { StdCell::new(false) };
    static FONTS: OnceCell<(HFONT, HFONT, HFONT, HFONT)> = const { OnceCell::new() };
    static SPLIT_DRAG: StdCell<Option<i32>> = const { StdCell::new(None) };
    static GRID_FILLING: StdCell<bool> = const { StdCell::new(false) };
}

pub fn ui() -> Ui {
    UI.with(|u| u.get().copied().unwrap_or_default())
}
fn loading() -> bool {
    LOADING.with(|l| l.get())
}
fn set_loading(v: bool) {
    LOADING.with(|l| l.set(v));
}
pub fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    ST.with_borrow_mut(|s| f(s.as_mut().expect("estado criado em create_main")))
}

pub fn appdata() -> PathBuf {
    if let Some(a) = std::env::var_os("APPDATA") {
        return PathBuf::from(a);
    }
    use windows::Win32::UI::Shell::{FOLDERID_RoamingAppData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    // SAFETY: a string devolvida e copiada; o vazamento de um PWSTR por execucao nao importa.
    unsafe {
        SHGetKnownFolderPath(&FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, None)
            .map(|p| PathBuf::from(p.to_string().unwrap_or_default()))
            .unwrap_or_default()
    }
}

fn num_val(s: &Settings, k: &str) -> Dec {
    match k {
        "h" => s.h,
        "w" => s.w,
        "top" => s.top,
        "left" => s.left,
        "gapy" => s.gap_y,
        "gapx" => s.gap_x,
        "rows" => s.rows,
        "cols" => s.cols,
        "copies" => s.copies,
        "pad" => s.pad,
        "start" => s.start,
        "offx" => s.off_x,
        _ => s.off_y,
    }
}
fn num_set_field(s: &mut Settings, k: &str, v: Dec) {
    match k {
        "h" => s.h = v,
        "w" => s.w = v,
        "top" => s.top = v,
        "left" => s.left = v,
        "gapy" => s.gap_y = v,
        "gapx" => s.gap_x = v,
        "rows" => s.rows = v,
        "cols" => s.cols = v,
        "copies" => s.copies = v,
        "pad" => s.pad = v,
        "start" => s.start = v,
        "offx" => s.off_x = v,
        _ => s.off_y = v,
    }
}

/// Texto que a caixa numerica mostra (`ToString("F" + casas, CurrentCulture)`).
fn num_text(k: &str, v: Dec, dsep: char) -> String {
    v.to_n(config::limits(k).decimals, dsep, '\u{0}').replace('\u{0}', "")
}

fn show_num(k: usize) {
    let (v, dsep) = with(|st| (num_val(&st.s, NUM_KEYS[k]), st.dsep));
    set_text(ui().nums[k].edit, &num_text(NUM_KEYS[k], v, dsep));
}

/// `n.Value = v` (com o limite da caixa) e o `ValueChanged` do C#.
fn set_num(k: usize, v: Dec, fire: bool) {
    let key = NUM_KEYS[k];
    let lim = config::limits(key);
    let changed = with(|st| {
        let max = if key == "start" { st.start_max } else { lim.max };
        let v = v.clamp_to(lim.min, max);
        let old = num_val(&st.s, key);
        num_set_field(&mut st.s, key, v);
        old != v || old.to_invariant() != v.to_invariant()
    });
    show_num(k);
    if changed && fire && !loading() {
        refresh_all();
    }
}

/// Le o texto digitado (como `ValidateEditText`): invalido volta ao valor anterior.
fn validate_num(k: usize) {
    let txt = get_text(ui().nums[k].edit);
    let (dsep, gsep) = with(|st| (st.dsep, st.gsep));
    match Dec::parse(&txt, dsep, gsep) {
        Some(v) => set_num(k, v, true),
        None => show_num(k),
    }
}

// ---------------------------------------------------------------- criacao

fn fonts() -> (HFONT, HFONT, HFONT, HFONT) {
    FONTS.with(|f| {
        *f.get_or_init(|| (font("Segoe UI", 9.0, false), font("Segoe UI", 9.0, true), font("Segoe UI", 10.0, true), font("Consolas", 9.5, false)))
    })
}

fn ctl(parent: HWND, class: &str, text: &str, style: WINDOW_STYLE, x: i32, y: i32, w: i32, h: i32, id: i32) -> HWND {
    let h = create(WINDOW_EX_STYLE(0), class, text, WS_CHILD | WS_VISIBLE | style, x, y, w, h, parent, id);
    set_font(h, fonts().0);
    h
}

fn label(parent: HWND, text: &str, x: i32, y: i32, w: i32, h: i32, gray: bool, gl: &mut Vec<HWND>) -> HWND {
    let l = ctl(parent, "STATIC", text, WINDOW_STYLE(0x80 /* SS_NOPREFIX */), x, y, w, h, 0);
    if gray {
        gl.push(l);
    }
    l
}

fn button(parent: HWND, text: &str, x: i32, y: i32, w: i32, h: i32, id: i32) -> HWND {
    ctl(parent, "BUTTON", text, WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32), x, y, w, h, id)
}

fn combo(parent: HWND, x: i32, y: i32, w: i32, id: i32) -> HWND {
    ctl(parent, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32), x, y, w, 300, id)
}

fn check(parent: HWND, text: &str, x: i32, y: i32, w: i32, id: i32) -> HWND {
    ctl(parent, "BUTTON", text, WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32), x, y, w, 24, id)
}

/// `Num(parent, label, x, y, min, max, decimals, labelW)`: rotulo + caixa numerica.
fn num(parent: HWND, k: usize, text: &str, gx: i32, gy: i32, x: i32, y: i32, label_w: i32, gl: &mut Vec<HWND>) -> Num {
    label(parent, text, gx + x, gy + y + 3, label_w, 20, false, gl);
    let edit = create(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        gx + x + label_w,
        gy + y,
        70 - 17,
        23,
        parent,
        ID_NUM0 + k as i32,
    );
    set_font(edit, fonts().0);
    let ud = create(
        WINDOW_EX_STYLE(0),
        "msctls_updown32",
        "",
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE((UDS_ALIGNRIGHT | UDS_ARROWKEYS | UDS_NOTHOUSANDS) as u32),
        0,
        0,
        0,
        0,
        parent,
        ID_NUM0 + 20 + k as i32,
    );
    send(ud, UDM_SETBUDDY, edit.0 as usize, 0);
    send(ud, UDM_SETRANGE32, 0, 100);
    send(ud, UDM_SETPOS32, 0, 50);
    subclass(edit, Some(num_edit_proc), k);
    Num { edit, ud }
}

fn group(parent: HWND, title: &str, y: i32, h: i32) -> (i32, i32) {
    let g = ctl(parent, "BUTTON", title, WINDOW_STYLE(BS_GROUPBOX as u32), 8, y, 352, h, 0);
    // a moldura fica atras dos controles
    // SAFETY: janela nossa.
    unsafe {
        let _ = SetWindowPos(g, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    }
    (8, y)
}

const LEFT_W: i32 = 380;
const LEFT_CONTENT_H: i32 = 656 + 210 + 10;

pub fn create_main() -> HWND {
    register("CE_Main", Some(main_proc), None);
    register("CE_Left", Some(left_proc), None);
    register("CE_Preview", Some(preview_proc), Some(HBRUSH::default()));
    let (dsep, gsep) = culture_seps();
    ST.with_borrow_mut(|s| {
        *s = Some(State {
            s: Settings::default(),
            start_max: Dec::from_int(400),
            table: None,
            view: vec![],
            filter_cat: None,
            filter_q: String::new(),
            sort: None,
            current_file: None,
            preview_page: 0,
            preview_scale: 0.0,
            preview_origin: (0.0, 0.0),
            split: 0.62,
            split_px: -1,
            left_scroll: 0,
            dsep,
            gsep,
            gray: vec![],
        })
    });
    // SAFETY: area de trabalho para centralizar.
    let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let main = create(
        WINDOW_EX_STYLE(0),
        "CE_Main",
        "Consult Etiquetas",
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        (sw - 1280) / 2,
        (sh - 860) / 2,
        1280,
        860,
        HWND::default(),
        0,
    );
    let (_, ch) = client(main);
    let left = create(WS_EX_CONTROLPARENT, "CE_Left", "", WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_CLIPCHILDREN, 0, 0, LEFT_W, ch, main, 0);
    let mut gl = Vec::new();
    let mut u = Ui { main, left, ..Default::default() };
    let p = left;

    // 1. Folha
    let (gx, gy) = group(p, "1. Folha de etiquetas", 6, 210);
    u.model = combo(p, gx + 10, gy + 22, 330, ID_MODEL);
    for m in SheetModel::presets() {
        combo_add(u.model, &m.name);
    }
    combo_add(u.model, etiquetas_core::model::CUSTOM);
    let spec: [(usize, &str, i32, i32, i32); 8] = [
        (0, "Altura (mm)", 10, 54, 95),
        (1, "Largura (mm)", 180, 54, 90),
        (2, "Margem sup.", 10, 84, 95),
        (3, "Margem esq.", 180, 84, 90),
        (4, "Espaço vert.", 10, 114, 95),
        (5, "Espaço horiz.", 180, 114, 90),
        (6, "Linhas", 10, 144, 95),
        (7, "Colunas", 180, 144, 90),
    ];
    for (k, t, x, y, lw) in spec {
        u.nums[k] = num(p, k, t, gx, gy, x, y, lw, &mut gl);
    }
    label(p, "Papel", gx + 10, gy + 177, 95, 20, false, &mut gl);
    u.paper = combo(p, gx + 105, gy + 174, 120, ID_PAPER);
    combo_add(u.paper, "A4 (210 x 297)");
    combo_add(u.paper, "Carta (216 x 279)");

    // 2. Dados
    let (gx, gy) = group(p, "2. O que imprimir", 222, 160);
    u.rb_list = ctl(p, "BUTTON", "Lista de uma planilha (uma etiqueta por linha)", WS_TABSTOP | WS_GROUP | WINDOW_STYLE(BS_AUTORADIOBUTTON as u32), gx + 10, gy + 20, 330, 24, ID_RB_LIST);
    u.rb_fixed = ctl(p, "BUTTON", "Texto fixo (mesma etiqueta repetida)", WINDOW_STYLE(BS_AUTORADIOBUTTON as u32), gx + 10, gy + 42, 330, 24, ID_RB_FIXED);
    set_checked(u.rb_list, true);
    button(p, "Importar arquivo...", gx + 10, gy + 68, 160, 28, ID_IMPORT);
    let bp = button(p, "Colar endereços...", gx + 176, gy + 68, 164, 28, ID_PASTE);
    set_font(bp, fonts().1);
    u.sheet = combo(p, gx + 220, gy + 100, 120, ID_SHEET);
    show(u.sheet, false);
    u.lbl_file = label(p, "Nenhuma lista carregada", gx + 10, gy + 104, 205, 20, true, &mut gl);
    u.nums[8] = num(p, 8, "Cópias de cada", gx, gy, 10, 128, 95, &mut gl);

    // 3. Texto
    let (gx, gy) = group(p, "3. Texto da etiqueta", 388, 262);
    label(p, "Use {Coluna} para puxar o valor da planilha. Linhas vazias somem.", gx + 10, gy + 18, 335, 30, true, &mut gl);
    u.template = create(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL) as u32),
        gx + 10,
        gy + 48,
        330,
        100,
        p,
        ID_TEMPLATE,
    );
    set_font(u.template, fonts().3);
    u.fields = combo(p, gx + 10, gy + 154, 200, ID_FIELDS);
    button(p, "Inserir campo", gx + 218, gy + 153, 122, 25, ID_FIELD);
    button(p, "Fonte...", gx + 10, gy + 185, 80, 25, ID_FONT);
    u.lbl_font = label(p, "", gx + 96, gy + 190, 140, 20, false, &mut gl);
    u.align = combo(p, gx + 240, gy + 186, 100, ID_ALIGN);
    for a in ["Esquerda", "Centro", "Direita"] {
        combo_add(u.align, a);
    }
    u.bold = check(p, "1ª linha em negrito", gx + 10, gy + 216, 140, ID_BOLD);
    u.vcenter = check(p, "Centralizar na altura", gx + 160, gy + 216, 180, ID_VCENTER);
    u.nums[9] = num(p, 9, "Margem interna", gx, gy, 10, 236, 95, &mut gl);

    // 4. Impressao
    let (gx, gy) = group(p, "4. Impressão", 656, 210);
    u.nums[10] = num(p, 10, "Começar na etiq.", gx, gy, 10, 22, 105, &mut gl);
    label(p, "(pula as já usadas)", gx + 190, gy + 25, 150, 20, true, &mut gl);
    u.nums[11] = num(p, 11, "Ajuste horiz.", gx, gy, 10, 52, 105, &mut gl);
    u.nums[12] = num(p, 12, "Ajuste vert.", gx, gy, 190, 52, 80, &mut gl);
    label(p, "Ajuste em mm: + empurra para direita / para baixo.", gx + 10, gy + 80, 335, 20, true, &mut gl);
    u.borders = check(p, "Mostrar contorno das etiquetas na tela", gx + 10, gy + 100, 330, ID_BORDERS);
    set_checked(u.borders, true);
    button(p, "Imprimir página de teste (grade)", gx + 10, gy + 126, 330, 26, ID_TEST);
    button(p, "Visualizar", gx + 10, gy + 158, 120, 32, ID_PREVIEW_BTN);
    let bpr = button(p, "Imprimir", gx + 140, gy + 158, 200, 32, ID_PRINT);
    set_font(bpr, fonts().2);

    // Direita: barra da previa, previa, barra da grade, grade
    u.bar = [
        button(main, "<", 0, 0, 32, 26, ID_PAGE_PREV),
        button(main, ">", 0, 0, 32, 26, ID_PAGE_NEXT),
        label(main, "", 0, 0, 160, 20, false, &mut gl),
        label(main, "", 0, 0, 500, 20, true, &mut gl),
    ];
    u.lbl_page = u.bar[2];
    u.lbl_count = u.bar[3];
    u.preview = create(WINDOW_EX_STYLE(0), "CE_Preview", "", WS_CHILD | WS_VISIBLE, 0, 0, 10, 10, main, 0);
    let all = button(main, "Marcar todas", 0, 0, 110, 26, ID_ALL);
    let none = button(main, "Desmarcar todas", 0, 0, 120, 26, ID_NONE);
    let lcat = label(main, "Categoria:", 0, 0, 64, 20, false, &mut gl);
    u.cat = combo(main, 0, 0, 230, ID_CAT);
    let lsearch = label(main, "Buscar:", 0, 0, 50, 20, false, &mut gl);
    u.search = create(WS_EX_CLIENTEDGE, "EDIT", "", WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32), 0, 0, 180, 23, main, ID_SEARCH);
    set_font(u.search, fonts().0);
    let lhint = label(main, "Só imprime as linhas marcadas e visíveis no filtro.", 0, 0, 360, 20, true, &mut gl);
    u.grid_bar = [all, none, lcat, u.cat, lsearch, lhint];
    u.grid = grid::new_list(main, ID_GRID, true);
    set_font(u.grid, fonts().0);

    with(|st| st.gray = gl);
    UI.with(|c| {
        let _ = c.set(u);
    });
    let left_h = client(left).1;
    update_left_scroll(left_h);
    layout();
    load_settings();
    refresh_all();
    main
}

// ---------------------------------------------------------------- leiaute

fn layout() {
    let u = ui();
    let (cw, ch) = client(u.main);
    move_win(u.left, 0, 0, LEFT_W, ch);
    let x0 = LEFT_W;
    let w = (cw - x0).max(0);
    let dist = with(|st| {
        if st.split_px < 0 {
            st.split_px = (ch as f32 * st.split) as i32;
        }
        st.split_px = st.split_px.clamp(25, (ch - 4 - 25).max(25));
        st.split_px
    });
    // painel de cima
    move_win(u.bar[0], x0 + 8, 4, 32, 26);
    move_win(u.bar[1], x0 + 44, 4, 32, 26);
    move_win(u.bar[2], x0 + 84, 9, 160, 20);
    move_win(u.bar[3], x0 + 250, 9, 500, 20);
    move_win(u.preview, x0, 34, w, (dist - 34).max(0));
    // painel de baixo
    let y2 = dist + 4;
    let gb = u.grid_bar;
    move_win(gb[0], x0 + 8, y2 + 3, 110, 26);
    move_win(gb[1], x0 + 122, y2 + 3, 120, 26);
    move_win(gb[2], x0 + 254, y2 + 8, 64, 20);
    move_win(gb[3], x0 + 318, y2 + 4, 230, 300);
    move_win(gb[4], x0 + 558, y2 + 8, 50, 20);
    move_win(u.search, x0 + 608, y2 + 5, 180, 23);
    move_win(gb[5], x0 + 798, y2 + 8, 360, 20);
    move_win(u.grid, x0, y2 + 32, w, (ch - y2 - 32).max(0));
}

fn update_left_scroll(h: i32) {
    let u = ui();
    let si = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_RANGE | SIF_PAGE,
        nMin: 0,
        nMax: LEFT_CONTENT_H - 1,
        nPage: h.max(0) as u32,
        ..Default::default()
    };
    // SAFETY: janela nossa.
    unsafe {
        SetScrollInfo(u.left, SB_VERT, &si, true);
    }
    let max = (LEFT_CONTENT_H - h).max(0);
    let cur = with(|st| st.left_scroll);
    if cur > max {
        scroll_left_to(max);
    }
}

fn scroll_left_to(pos: i32) {
    let u = ui();
    let (_, h) = client(u.left);
    let pos = pos.clamp(0, (LEFT_CONTENT_H - h).max(0));
    let old = with(|st| std::mem::replace(&mut st.left_scroll, pos));
    if old == pos {
        return;
    }
    // SAFETY: rola os filhos do painel nosso.
    unsafe {
        ScrollWindowEx(u.left, 0, old - pos, None, None, None, None, SW_SCROLLCHILDREN | SW_INVALIDATE | SW_ERASE);
        let si = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_POS, nPos: pos, ..Default::default() };
        SetScrollInfo(u.left, SB_VERT, &si, true);
    }
}

// ---------------------------------------------------------------- modelo e dados

pub fn current_model() -> SheetModel {
    with(|st| st.s.current_model())
}

fn on_model_changed() {
    let u = ui();
    let idx = combo_sel(u.model);
    let presets = SheetModel::presets();
    let m = if idx >= 0 { presets.get(idx as usize).cloned() } else { None };
    let custom = m.is_none();
    for k in 0..8 {
        enable(u.nums[k].edit, custom);
        enable(u.nums[k].ud, custom);
    }
    enable(u.paper, custom);
    with(|st| st.s.model = idx);
    if let Some(m) = m {
        let old = loading();
        set_loading(true);
        with(|st| st.s.apply_preset(&m));
        for k in 0..8 {
            show_num(k);
        }
        let paper = with(|st| st.s.paper);
        combo_set_sel(u.paper, paper);
        set_loading(old);
    }
    if !loading() {
        refresh_all();
    }
}

/// `LabelTexts()`.
pub fn label_texts() -> Vec<String> {
    let template = get_text(ui().template);
    with(|st| {
        let copies = st.s.copies.to_i32().max(0) as usize;
        let mut list = Vec::new();
        if st.s.fixed || st.table.is_none() {
            if st.s.fixed {
                let t = fill(&template, None);
                for _ in 0..copies {
                    list.push(t.clone());
                }
            }
            return list;
        }
        let Some(t) = st.table.as_ref() else { return list };
        for &r in &st.view {
            if !t.is_checked(r) {
                continue;
            }
            let txt = fill(&template, Some((t, r)));
            for _ in 0..copies {
                list.push(txt.clone());
            }
        }
        list
    })
}

pub fn page_count_now() -> i32 {
    let m = current_model();
    let start = with(|st| st.s.start.to_i32());
    page_count(start, label_texts().len(), m.per_page())
}

pub fn refresh_all() {
    if loading() {
        return;
    }
    let u = ui();
    let m = current_model();
    let per = Dec::from_int(m.per_page() as i64);
    let over = with(|st| st.s.start > per);
    if over {
        set_loading(true);
        with(|st| st.s.start = per);
        show_num(10);
        set_loading(false);
    }
    with(|st| st.start_max = per);
    let pages = page_count_now();
    let n = label_texts().len();
    let (page, font, dsep) = with(|st| {
        if st.preview_page >= pages {
            st.preview_page = pages - 1;
        }
        (st.preview_page, st.s.font.clone(), st.dsep)
    });
    set_text(u.lbl_page, &format!("Página {} de {}", page + 1, pages));
    set_text(u.lbl_count, &format!("{} etiqueta(s), {} por folha, {} folha(s)", n, m.per_page(), pages));
    set_text(u.lbl_font, &format!("{} {} pt", font.name, points_label(font.size_in_points(), dsep)));
    invalidate(u.preview);
}

// ---------------------------------------------------------------- arquivo

fn import_file() {
    let u = ui();
    let filter = wide("Listas (*.xlsx;*.csv;*.txt;*.md)\0*.xlsx;*.csv;*.txt;*.md\0Todos os arquivos\0*.*\0");
    let title = wide("Escolha a lista de endereços (Excel, CSV ou texto)");
    let mut buf = vec![0u16; 4096];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: u.main,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: windows::core::PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_EXPLORER,
        ..Default::default()
    };
    // SAFETY: estrutura e buffers validos durante a chamada.
    if !unsafe { GetOpenFileNameW(&mut ofn) }.as_bool() {
        return;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
    let path = String::from_utf16_lossy(&buf[..n]);
    open_table_file(&path, None);
}

pub fn open_table_file(path: &str, sheet: Option<String>) {
    let u = ui();
    set_loading(true);
    combo_clear(u.sheet);
    show(u.sheet, false);
    let mut sheet = sheet;
    if path.to_lowercase().ends_with(".xlsx") {
        let names = std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| table::xlsx_sheet_names(&b));
        match names {
            Ok(names) => {
                for n in &names {
                    combo_add(u.sheet, n);
                }
                show(u.sheet, names.len() > 1);
                if sheet.as_ref().is_none_or(|s| !names.contains(s)) {
                    sheet = names.first().cloned();
                }
                let idx = sheet.as_ref().and_then(|s| names.iter().position(|n| n == s)).map_or(-1, |i| i as i32);
                combo_set_sel(u.sheet, idx);
            }
            Err(e) => {
                set_loading(false);
                msgbox(
                    u.main,
                    &format!("Não consegui abrir o arquivo:\n{e}\n\nSe a planilha estiver aberta no Excel, feche e tente de novo. Arquivos .xls antigos: salve como .xlsx ou .csv."),
                    "Importar",
                    MB_OK | MB_ICONWARNING,
                );
                return;
            }
        }
    }
    set_loading(false);
    load_table(path, sheet.as_deref());
}

fn load_table(path: &str, sheet: Option<&str>) {
    let u = ui();
    let p = std::path::Path::new(path);
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    let res: Result<Table, String> = std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| {
        if ext == ".xlsx" {
            table::read_xlsx_bytes(&b, sheet)
        } else if ext == ".md" || (ext == ".txt" && !table::looks_delimited(&b)) {
            let (recs, _) = parser::parse(&table::decode_text(&b));
            Ok(Table::from_records(&recs))
        } else {
            Ok(table::read_csv_bytes(&b))
        }
    });
    match res {
        Ok(t) => {
            with(|st| st.current_file = Some(path.to_string()));
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            set_table(t, &name);
        }
        Err(e) => {
            msgbox(u.main, &format!("Não consegui ler a planilha:\n{e}"), "Importar", MB_OK | MB_ICONWARNING);
        }
    }
}

fn recompute_view(st: &mut State) {
    let Some(t) = st.table.as_ref() else {
        st.view.clear();
        return;
    };
    let mut v = t.filter(st.filter_cat.as_deref(), &st.filter_q);
    if let Some((c, asc)) = st.sort {
        let keys: Vec<String> = (0..t.rows.len()).map(|r| t.cell_text(r, c)).collect();
        v.sort_by(|&a, &b| {
            let o = culture_cmp(&keys[a], &keys[b]);
            if asc {
                o
            } else {
                o.reverse()
            }
        });
    }
    st.view = v;
}

/// Comparacao de texto do `DataView` (cultura, sem caixa, largura e kana).
fn culture_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use windows::Win32::Globalization::*;
    let wa: Vec<u16> = a.encode_utf16().collect();
    let wb: Vec<u16> = b.encode_utf16().collect();
    // SAFETY: fatias validas.
    let r = unsafe { CompareStringEx(PCWSTR::null(), NORM_IGNORECASE | NORM_IGNOREKANATYPE | NORM_IGNOREWIDTH, &wa, &wb, None, None, LPARAM(0)) };
    match r.0 {
        1 => std::cmp::Ordering::Less,
        3 => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    }
}

fn fill_grid() {
    let u = ui();
    // copia antes: preencher a lista gera avisos (LVN_ITEMCHANGED) que leem o estado
    let (t, view) = with(|st| (st.table.clone().unwrap_or_default(), st.view.clone()));
    GRID_FILLING.with(|g| g.set(true));
    grid::fill(u.grid, &t, &view, true);
    GRID_FILLING.with(|g| g.set(false));
}

pub fn set_table(t: Table, source: &str) {
    let u = ui();
    let cats = t.categories();
    let nrows = t.rows.len();
    let cols: Vec<String> = t.columns.iter().filter(|c| c.name != PRINT_COL).map(|c| c.name.clone()).collect();
    with(|st| {
        st.table = Some(t);
        st.filter_cat = None;
        st.filter_q.clear();
        st.sort = None;
        recompute_view(st);
    });
    set_loading(true);
    set_text(u.search, "");
    combo_clear(u.cat);
    combo_add(u.cat, "(todas)");
    for c in &cats {
        combo_add(u.cat, c);
    }
    combo_set_sel(u.cat, 0);
    enable(u.cat, combo_count(u.cat) > 1);
    set_loading(false);
    fill_grid();
    combo_clear(u.fields);
    for c in &cols {
        combo_add(u.fields, c);
    }
    if !cols.is_empty() {
        combo_set_sel(u.fields, 0);
    }
    set_text(u.lbl_file, &format!("{source} - {nrows} linhas"));
    set_checked(u.rb_list, true);
    set_checked(u.rb_fixed, false);
    with(|st| {
        st.s.fixed = false;
        st.preview_page = 0;
    });
    refresh_all();
    check_template_fields();
    refresh_all();
}

/// Se o texto usa campos que a lista nao tem, oferece o texto padrao de endereco.
fn check_template_fields() {
    let u = ui();
    let template = get_text(u.template);
    let (missing, has_default) = with(|st| {
        let Some(t) = st.table.as_ref() else { return (vec![], false) };
        let mut missing: Vec<String> = Vec::new();
        for f in field_names(&template) {
            let f = trim(&f).to_string();
            if !t.columns.iter().any(|c| eq_ordinal_ic(&c.name, &f)) && !missing.contains(&f) {
                missing.push(f);
            }
        }
        let has_default = field_names(DEFAULT_TEMPLATE).iter().all(|f| t.has_column(f));
        (missing, has_default)
    });
    if missing.is_empty() {
        return;
    }
    if has_default
        && msgbox(
            u.main,
            &format!(
                "O texto da etiqueta usa campos que esta lista não tem: {{{}}}.\n\nUsar o texto padrão de endereço (Empresa, Rua, Número, Bairro, Cidade/UF, CEP)?",
                missing.join("}, {")
            ),
            "Texto da etiqueta",
            MB_YESNO | MB_ICONQUESTION,
        ) == IDYES
    {
        set_text(u.template, &DEFAULT_TEMPLATE.replace('\n', "\r\n"));
    }
}

fn apply_filter() {
    if loading() || with(|st| st.table.is_none()) {
        return;
    }
    let u = ui();
    let sel = combo_sel(u.cat);
    let cat = if sel > 0 { Some(combo_text(u.cat, sel)) } else { None };
    let q = get_text(u.search);
    with(|st| {
        let has_cat = st.table.as_ref().is_some_and(|t| t.has_column("Categoria"));
        st.filter_cat = if has_cat { cat } else { None };
        st.filter_q = q;
        recompute_view(st);
        st.preview_page = 0;
    });
    fill_grid();
    refresh_all();
}

fn paste_addresses() {
    let u = ui();
    let can_append = with(|st| st.table.as_ref().is_some_and(|t| t.has_column("Endereço original")));
    let Some((t, append)) = crate::paste::show_dialog(u.main, can_append) else { return };
    let merged = with(|st| match (&st.table, append) {
        (Some(cur), true) if cur.has_column("Endereço original") => cur.merged_with(&t),
        _ => t,
    });
    with(|st| st.current_file = None);
    set_table(merged, "Endereços colados");
}

fn set_all_checked(v: bool) {
    let has = with(|st| {
        let view = st.view.clone();
        match st.table.as_mut() {
            Some(t) => {
                for r in view {
                    t.set_checked(r, v);
                }
                true
            }
            None => false,
        }
    });
    if !has {
        return;
    }
    let lv = ui().grid;
    GRID_FILLING.with(|g| g.set(true));
    for i in 0..grid::count(lv) {
        grid::set_check(lv, i, v);
    }
    GRID_FILLING.with(|g| g.set(false));
    refresh_all();
}

fn insert_field() {
    let u = ui();
    let sel = combo_sel(u.fields);
    if sel < 0 {
        return;
    }
    let tag = format!("{{{}}}", combo_text(u.fields, sel));
    let mut start = 0u32;
    send(u.template, EM_GETSEL, &mut start as *mut u32 as usize, 0);
    let text: Vec<u16> = get_text(u.template).encode_utf16().collect();
    let pos = (start as usize).min(text.len());
    let tag16: Vec<u16> = tag.encode_utf16().collect();
    let mut new = text[..pos].to_vec();
    new.extend_from_slice(&tag16);
    new.extend_from_slice(&text[pos..]);
    set_text(u.template, &String::from_utf16_lossy(&new));
    let p = pos + tag16.len();
    send(u.template, EM_SETSEL, p, p as isize);
    focus(u.template);
}

fn choose_font() {
    let u = ui();
    let cur = with(|st| st.s.font.clone());
    let mut lf = LOGFONTW {
        lfHeight: -((cur.size_in_points() * 96.0 / 72.0).round() as i32),
        lfWeight: if cur.style & config::BOLD != 0 { 700 } else { 400 },
        lfItalic: (cur.style & config::ITALIC != 0) as u8,
        lfCharSet: DEFAULT_CHARSET,
        ..Default::default()
    };
    for (i, c) in cur.name.encode_utf16().take(31).enumerate() {
        lf.lfFaceName[i] = c;
    }
    let mut cf = CHOOSEFONTW {
        lStructSize: std::mem::size_of::<CHOOSEFONTW>() as u32,
        hwndOwner: u.main,
        lpLogFont: &mut lf,
        Flags: CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT,
        ..Default::default()
    };
    // SAFETY: estruturas validas durante a chamada.
    if !unsafe { ChooseFontW(&mut cf) }.as_bool() {
        return;
    }
    let n = lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32);
    let mut style = 0;
    if lf.lfWeight >= 700 {
        style |= config::BOLD;
    }
    if lf.lfItalic != 0 {
        style |= config::ITALIC;
    }
    let f = FontSpec { name: String::from_utf16_lossy(&lf.lfFaceName[..n]), size: lf.lfHeight.unsigned_abs() as f32 * 72.0 / 96.0, style, unit: config::Unit::Point };
    let f = gdip::resolve_font(&f).unwrap_or(f);
    with(|st| st.s.font = f);
    refresh_all();
}

// ---------------------------------------------------------------- previa

/// Dados para `RenderPage` a partir do estado atual.
pub fn page_input_parts() -> (SheetModel, Vec<String>, i32, f32, f32, f32, i32, bool, bool, bool, FontSpec) {
    let texts = label_texts();
    with(|st| {
        let s = &st.s;
        (
            s.current_model(),
            texts,
            s.start.to_i32() - 1,
            s.off_x.to_f32(),
            s.off_y.to_f32(),
            s.pad.to_f32(),
            s.align,
            s.bold_first,
            s.vcenter,
            s.borders,
            s.font.clone(),
        )
    })
}

#[macro_export]
macro_rules! page_input {
    ($parts:expr) => {{
        let p = &$parts;
        $crate::render::PageInput {
            model: p.0.clone(),
            texts: &p.1,
            skip: p.2,
            off_x: p.3,
            off_y: p.4,
            pad: p.5,
            align: p.6,
            bold_first: p.7,
            vcenter: p.8,
            borders: p.9,
            font: &p.10,
        }
    }};
}

fn paint_preview(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: pintura em buffer na memoria, copiado para a tela no fim (DoubleBuffered).
    unsafe {
        let hdc = BeginPaint(hwnd, &mut ps);
        let (w, h) = client(hwnd);
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, w.max(1), h.max(1));
        let old = SelectObject(mem, bmp);
        {
            let g = Graphics::from_hdc(mem);
            g.clear(argb(255, 225, 228, 232));
            let parts = page_input_parts();
            let m = &parts.0;
            let margin = 16f32;
            let sc = ((w as f32 - 2.0 * margin) / m.page_w).min((h as f32 - 2.0 * margin) / m.page_h);
            if sc > 0.0 {
                let ox = (w as f32 - m.page_w * sc) / 2.0;
                let oy = (h as f32 - m.page_h * sc) / 2.0;
                let page = with(|st| {
                    st.preview_scale = sc;
                    st.preview_origin = (ox, oy);
                    st.preview_page
                });
                g.fill_rect(&Brush::solid(argb(60, 0, 0, 0)), ox + 3.0, oy + 3.0, m.page_w * sc, m.page_h * sc);
                g.translate(ox, oy);
                g.scale(sc, sc);
                render_page(&g, &page_input!(parts), page, true, false);
            }
        }
        let _ = BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn preview_click(x: i32, y: i32) {
    let (sc, (ox, oy), page, offx, offy) = with(|st| (st.preview_scale, st.preview_origin, st.preview_page, st.s.off_x.to_f32(), st.s.off_y.to_f32()));
    if sc <= 0.0 || page != 0 {
        return;
    }
    let m = current_model();
    let px = (x as f32 - ox) / sc - offx;
    let py = (y as f32 - oy) / sc - offy;
    for i in 0..m.per_page() {
        if m.slot(i).contains(px, py) {
            set_num(10, Dec::from_int(i as i64 + 1), true);
            return;
        }
    }
}

extern "system" fn preview_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint_preview(h);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            invalidate(h);
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
            preview_click((l.0 & 0xFFFF) as i16 as i32, ((l.0 >> 16) & 0xFFFF) as i16 as i32);
            LRESULT(0)
        }
        // SAFETY: tratamento padrao.
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}

// ---------------------------------------------------------------- configuracao

fn load_settings() {
    let u = ui();
    set_loading(true);
    let c = config::load(&appdata());
    let (s, file) = Settings::load(&c, gdip::resolve_font);
    combo_set_sel(u.paper, 0);
    combo_set_sel(u.model, s.model);
    with(|st| st.s = s.clone());
    on_model_changed();
    set_loading(true);
    for k in 0..NUM_KEYS.len() {
        show_num(k);
    }
    combo_set_sel(u.paper, s.paper);
    set_text(u.template, &s.template);
    combo_set_sel(u.align, s.align);
    set_checked(u.bold, s.bold_first);
    set_checked(u.vcenter, s.vcenter);
    set_checked(u.rb_fixed, s.fixed);
    set_checked(u.rb_list, !s.fixed);
    set_loading(false);
    if let Some((f, sheet)) = file {
        if std::path::Path::new(&f).is_file() {
            open_table_file(&f, sheet);
            if config::get(&c, "fixed") == Some("1") {
                set_checked(u.rb_fixed, true);
                set_checked(u.rb_list, false);
                with(|st| st.s.fixed = true);
                refresh_all();
            }
        }
    }
}

pub fn save_settings() {
    let u = ui();
    let dir = config::app_dir(&appdata());
    let lines = with(|st| match (&st.current_file, &st.table) {
        (None, Some(t)) if !t.rows.is_empty() => Some(t.pasted_csv_lines()),
        _ => None,
    });
    if let Some(lines) = lines {
        let path = dir.join("lista-colada.csv");
        if table::write_lines_bom(&path, &lines).is_ok() {
            with(|st| st.current_file = Some(path.to_string_lossy().into_owned()));
        }
    }
    let sheet_sel = combo_sel(u.sheet);
    let sheet = (sheet_sel >= 0).then(|| combo_text(u.sheet, sheet_sel));
    let template = get_text(u.template);
    let c = with(|st| {
        st.s.template = template;
        st.s.save(st.current_file.as_deref(), sheet.as_deref())
    });
    config::save(&appdata(), &c);
}

// ---------------------------------------------------------------- mensagens

fn on_command(id: i32, code: u32, ctl_h: HWND) {
    let u = ui();
    match id {
        ID_MODEL if code == CBN_SELCHANGE => on_model_changed(),
        ID_PAPER if code == CBN_SELCHANGE => {
            with(|st| st.s.paper = combo_sel(u.paper));
            if !loading() {
                refresh_all();
            }
        }
        ID_RB_LIST | ID_RB_FIXED if code == BN_CLICKED => {
            let fixed = checked(u.rb_fixed);
            let changed = with(|st| std::mem::replace(&mut st.s.fixed, fixed) != fixed);
            if changed && !loading() {
                refresh_all();
            }
        }
        ID_IMPORT if code == BN_CLICKED => import_file(),
        ID_PASTE if code == BN_CLICKED => paste_addresses(),
        ID_SHEET if code == CBN_SELCHANGE => {
            let file = with(|st| st.current_file.clone());
            if !loading() {
                if let Some(f) = file {
                    let sel = combo_sel(u.sheet);
                    load_table(&f, (sel >= 0).then(|| combo_text(u.sheet, sel)).as_deref());
                }
            }
        }
        ID_TEMPLATE if code == EN_CHANGE => {
            if !loading() {
                refresh_all();
            }
        }
        ID_FIELD if code == BN_CLICKED => insert_field(),
        ID_FONT if code == BN_CLICKED => choose_font(),
        ID_ALIGN if code == CBN_SELCHANGE => {
            with(|st| st.s.align = combo_sel(u.align));
            if !loading() {
                refresh_all();
            }
        }
        ID_BOLD if code == BN_CLICKED => {
            with(|st| st.s.bold_first = checked(u.bold));
            if !loading() {
                refresh_all();
            }
        }
        ID_VCENTER if code == BN_CLICKED => {
            with(|st| st.s.vcenter = checked(u.vcenter));
            if !loading() {
                refresh_all();
            }
        }
        ID_BORDERS if code == BN_CLICKED => {
            with(|st| st.s.borders = checked(u.borders));
            invalidate(u.preview);
        }
        ID_TEST if code == BN_CLICKED => crate::print::print(true, false),
        ID_PREVIEW_BTN if code == BN_CLICKED => crate::print::print(false, true),
        ID_PRINT if code == BN_CLICKED => crate::print::print(false, false),
        ID_PAGE_PREV if code == BN_CLICKED => {
            let moved = with(|st| {
                if st.preview_page > 0 {
                    st.preview_page -= 1;
                    true
                } else {
                    false
                }
            });
            if moved {
                refresh_all();
            }
        }
        ID_PAGE_NEXT if code == BN_CLICKED => {
            let pages = page_count_now();
            let moved = with(|st| {
                if st.preview_page < pages - 1 {
                    st.preview_page += 1;
                    true
                } else {
                    false
                }
            });
            if moved {
                refresh_all();
            }
        }
        ID_ALL if code == BN_CLICKED => set_all_checked(true),
        ID_NONE if code == BN_CLICKED => set_all_checked(false),
        ID_CAT if code == CBN_SELCHANGE => apply_filter(),
        ID_SEARCH if code == EN_CHANGE => apply_filter(),
        _ if (ID_NUM0..ID_NUM0 + 13).contains(&id) && code == EN_KILLFOCUS => validate_num((id - ID_NUM0) as usize),
        _ => {
            let _ = ctl_h;
        }
    }
}

fn on_notify(l: LPARAM) -> Option<LRESULT> {
    // SAFETY: o sistema manda um NMHDR valido (e a estrutura maior conforme o codigo).
    let hdr = unsafe { &*(l.0 as *const NMHDR) };
    let u = ui();
    let id = hdr.idFrom as i32;
    if (ID_NUM0 + 20..ID_NUM0 + 33).contains(&id) && hdr.code == UDN_DELTAPOS {
        // SAFETY: UDN_DELTAPOS traz NMUPDOWN.
        let nm = unsafe { &*(l.0 as *const NMUPDOWN) };
        let k = (id - ID_NUM0 - 20) as usize;
        validate_num(k);
        let inc = if config::limits(NUM_KEYS[k]).decimals > 0 { Dec::lit(1, 1) } else { Dec::from_int(1) };
        let cur = with(|st| num_val(&st.s, NUM_KEYS[k]));
        let v = if nm.iDelta > 0 { cur.add(inc) } else { cur.add(inc.neg()) };
        set_num(k, v, true);
        return Some(LRESULT(1));
    }
    if id == ID_GRID {
        match hdr.code {
            LVN_ITEMCHANGED => {
                // SAFETY: LVN_ITEMCHANGED traz NMLISTVIEW.
                let nm = unsafe { &*(l.0 as *const NMLISTVIEW) };
                if (nm.uChanged.0 & LVIF_STATE.0) != 0 && ((nm.uNewState ^ nm.uOldState) & LVIS_STATEIMAGEMASK.0) != 0 && !GRID_FILLING.with(|g| g.get()) {
                    let on = grid::get_check(u.grid, nm.iItem);
                    let row = grid::row_of(u.grid, nm.iItem);
                    with(|st| {
                        if let Some(t) = st.table.as_mut() {
                            t.set_checked(row, on);
                        }
                    });
                    refresh_all();
                }
            }
            NM_DBLCLK => {
                // SAFETY: NM_DBLCLK de ListView traz NMITEMACTIVATE.
                let nm = unsafe { &*(l.0 as *const NMITEMACTIVATE) };
                if let Some((item, sub)) = grid::hit(u.grid, nm.ptAction.x, nm.ptAction.y) {
                    if sub > 0 {
                        start_edit(item, sub);
                    }
                }
            }
            LVN_KEYDOWN => {
                // SAFETY: LVN_KEYDOWN traz NMLVKEYDOWN.
                let nm = unsafe { &*(l.0 as *const NMLVKEYDOWN) };
                if nm.wVKey == VK_DELETE.0 {
                    delete_selected_rows();
                } else if nm.wVKey == VK_F2.0 {
                    let item = send(u.grid, LVM_GETNEXTITEM, usize::MAX, LVNI_FOCUSED as isize) as i32;
                    if item >= 0 {
                        start_edit(item, 1);
                    }
                }
            }
            LVN_COLUMNCLICK => {
                // SAFETY: LVN_COLUMNCLICK traz NMLISTVIEW.
                let nm = unsafe { &*(l.0 as *const NMLISTVIEW) };
                if nm.iSubItem > 0 {
                    with(|st| {
                        if let Some(t) = st.table.as_ref() {
                            let c = grid::column_map(t, true)[nm.iSubItem as usize];
                            st.sort = match st.sort {
                                Some((cc, asc)) if cc == c => Some((c, !asc)),
                                _ => Some((c, true)),
                            };
                            recompute_view(st);
                        }
                    });
                    fill_grid();
                    refresh_all();
                }
            }
            _ => {}
        }
    }
    None
}

fn start_edit(item: i32, sub: i32) {
    let lv = ui().grid;
    let row = grid::row_of(lv, item);
    let (col, text) = with(|st| {
        let t = st.table.as_ref()?;
        let c = grid::column_map(t, true)[sub as usize];
        Some((c, t.cell_text(row, c)))
    })
    .unzip();
    let (Some(col), Some(text)) = (col, text) else { return };
    grid::begin_edit(
        lv,
        item,
        sub,
        &text,
        Box::new(move |lv, item, sub, new| {
            with(|st| {
                if let Some(t) = st.table.as_mut() {
                    // o DataGridView grava DBNull quando a celula fica vazia
                    t.rows[row][col] = if new.is_empty() { Cell::Null } else { Cell::Str(new.clone()) };
                }
            });
            grid::update_cell(lv, item, sub, &new);
            refresh_all();
        }),
    );
}

fn delete_selected_rows() {
    let lv = ui().grid;
    let mut rows = Vec::new();
    let mut i = -1isize;
    loop {
        i = send(lv, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
        if i < 0 {
            break;
        }
        rows.push(grid::row_of(lv, i as i32));
    }
    if rows.is_empty() {
        return;
    }
    rows.sort_unstable();
    with(|st| {
        if let Some(t) = st.table.as_mut() {
            for &r in rows.iter().rev() {
                t.rows.remove(r);
            }
        }
        recompute_view(st);
    });
    fill_grid();
    refresh_all();
}

fn ctl_color(parent: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let hdc = HDC(w.0 as *mut _);
    let h = HWND(l.0 as *mut _);
    // caixas de texto desativadas tambem mandam WM_CTLCOLORSTATIC: essas ficam com o padrao
    if is_edit(h) {
        // SAFETY: tratamento padrao.
        return unsafe { DefWindowProcW(parent, msg, w, l) };
    }
    let gray = with(|st| st.gray.contains(&h));
    // SAFETY: hdc do controle durante WM_CTLCOLORSTATIC.
    unsafe {
        SetBkColor(hdc, COLORREF(GetSysColor(COLOR_BTNFACE)));
        if gray {
            SetTextColor(hdc, COLORREF(0x696969));
        }
        LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize)
    }
}

pub fn is_edit(h: HWND) -> bool {
    let mut buf = [0u16; 16];
    // SAFETY: buffer local.
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize]).eq_ignore_ascii_case("edit")
}

extern "system" fn left_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            on_command((w.0 & 0xFFFF) as i32, ((w.0 >> 16) & 0xFFFF) as u32, HWND(l.0 as *mut _));
            LRESULT(0)
        }
        WM_NOTIFY => on_notify(l).unwrap_or(LRESULT(0)),
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => ctl_color(h, msg, w, l),
        WM_SIZE => {
            update_left_scroll(((l.0 >> 16) & 0xFFFF) as i32);
            LRESULT(0)
        }
        WM_VSCROLL => {
            let cur = with(|st| st.left_scroll);
            let (_, hh) = client(h);
            let code = (w.0 & 0xFFFF) as i32;
            let pos = match SCROLLBAR_COMMAND(code) {
                SB_LINEUP => cur - 16,
                SB_LINEDOWN => cur + 16,
                SB_PAGEUP => cur - hh,
                SB_PAGEDOWN => cur + hh,
                SB_THUMBTRACK | SB_THUMBPOSITION => ((w.0 >> 16) & 0xFFFF) as i32,
                SB_TOP => 0,
                SB_BOTTOM => LEFT_CONTENT_H,
                _ => cur,
            };
            scroll_left_to(pos);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((w.0 >> 16) & 0xFFFF) as i16 as i32;
            let cur = with(|st| st.left_scroll);
            scroll_left_to(cur - delta / 120 * 48);
            LRESULT(0)
        }
        // SAFETY: tratamento padrao.
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}

extern "system" fn main_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            on_command((w.0 & 0xFFFF) as i32, ((w.0 >> 16) & 0xFFFF) as u32, HWND(l.0 as *mut _));
            LRESULT(0)
        }
        WM_NOTIFY => on_notify(l).unwrap_or(LRESULT(0)),
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => ctl_color(h, msg, w, l),
        WM_SIZE => {
            if UI.with(|u| u.get().is_some()) {
                let new_h = ((l.0 >> 16) & 0xFFFF) as i32;
                with(|st| {
                    if st.split_px >= 0 {
                        // SplitContainer sem painel fixo: o divisor acompanha a altura
                        st.split_px = (new_h as f32 * st.split) as i32;
                    }
                });
                layout();
            }
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            // SAFETY: o sistema manda MINMAXINFO valido.
            let mm = unsafe { &mut *(l.0 as *mut MINMAXINFO) };
            mm.ptMinTrackSize = POINT { x: 1000, y: 700 };
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if in_splitter() {
                // SAFETY: cursor do sistema.
                unsafe {
                    SetCursor(LoadCursorW(None, IDC_SIZENS).unwrap_or_default());
                }
                return LRESULT(1);
            }
            // SAFETY: tratamento padrao.
            unsafe { DefWindowProcW(h, msg, w, l) }
        }
        WM_LBUTTONDOWN => {
            let y = ((l.0 >> 16) & 0xFFFF) as i16 as i32;
            if in_splitter() {
                SPLIT_DRAG.with(|d| d.set(Some(y)));
                // SAFETY: captura do mouse na nossa janela.
                unsafe {
                    SetCapture(h);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if SPLIT_DRAG.with(|d| d.get()).is_some() {
                let y = ((l.0 >> 16) & 0xFFFF) as i16 as i32;
                let (_, ch) = client(h);
                with(|st| {
                    st.split_px = y;
                    st.split = y as f32 / ch.max(1) as f32;
                });
                layout();
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if SPLIT_DRAG.with(|d| d.take()).is_some() {
                // SAFETY: solta a captura.
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            save_settings();
            // SAFETY: fecha a janela nossa.
            unsafe {
                let _ = DestroyWindow(h);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: encerra o laco de mensagens.
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        // SAFETY: tratamento padrao.
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}

fn in_splitter() -> bool {
    let u = ui();
    let mut p = POINT::default();
    // SAFETY: posicao do mouse convertida para a janela principal.
    unsafe {
        let _ = GetCursorPos(&mut p);
        let _ = ScreenToClient(u.main, &mut p);
    }
    let dist = with(|st| st.split_px);
    p.x >= LEFT_W && p.y >= dist && p.y < dist + 4
}

extern "system" fn num_edit_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM, id: usize, _d: usize) -> LRESULT {
    if msg == WM_KEYDOWN && w.0 == VK_RETURN.0 as usize {
        validate_num(id);
        return LRESULT(0);
    }
    if msg == WM_CHAR && w.0 == 13 {
        return LRESULT(0);
    }
    if msg == WM_KEYDOWN && (w.0 == VK_UP.0 as usize || w.0 == VK_DOWN.0 as usize) {
        validate_num(id);
        let k = id;
        let inc = if config::limits(NUM_KEYS[k]).decimals > 0 { Dec::lit(1, 1) } else { Dec::from_int(1) };
        let cur = with(|st| num_val(&st.s, NUM_KEYS[k]));
        set_num(k, if w.0 == VK_UP.0 as usize { cur.add(inc) } else { cur.add(inc.neg()) }, true);
        return LRESULT(0);
    }
    // SAFETY: repassa ao controle original.
    unsafe { DefSubclassProc(h, msg, w, l) }
}

/// Laco de mensagens com navegacao por TAB.
pub fn run(main: HWND) {
    // SAFETY: laco padrao do Win32.
    unsafe {
        let _ = ShowWindow(main, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if IsDialogMessageW(main, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// `--render`/`--grid`: PNG das paginas sem mostrar a janela.
pub fn render_to_png(file: Option<&str>, prefix: &str, grid_mode: bool) {
    if let Some(f) = file {
        open_table_file(f, None);
    }
    let pages = if grid_mode { 1 } else { page_count_now() };
    let parts = page_input_parts();
    crate::render::render_to_png(&page_input!(parts), pages, prefix, grid_mode);
}

pub fn is_key_down(vk: VIRTUAL_KEY) -> bool {
    key_down(vk)
}
