//! Consult Etiquetas em Rust: mesma janela, mesmas regras e mesmo desenho do app C#.
#![windows_subsystem = "windows"]

mod gdip;
mod grid;
mod paste;
mod print;
mod render;
mod ui;
mod w32;

fn main() {
    // SAFETY: inicia COM (dialogos) e os controles comuns, como o WinForms.
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let icc = windows::Win32::UI::Controls::INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<windows::Win32::UI::Controls::INITCOMMONCONTROLSEX>() as u32,
            dwICC: windows::Win32::UI::Controls::ICC_WIN95_CLASSES | windows::Win32::UI::Controls::ICC_STANDARD_CLASSES,
        };
        let _ = windows::Win32::UI::Controls::InitCommonControlsEx(&icc);
    }
    gdip::startup();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let main = ui::create_main();
    // ConsultEtiquetas.exe --render planilha.xlsx saida_prefixo  |  --grid saida_prefixo
    if args.len() >= 2 && (args[0] == "--render" || args[0] == "--grid") {
        let grid = args[0] == "--grid";
        ui::render_to_png(if grid { None } else { Some(&args[1]) }, &args[args.len() - 1], grid);
        return;
    }
    // So para teste (nao existe no C#): imprime no "Microsoft Print to PDF" sem dialogo.
    // ConsultEtiquetas.exe --pdf-teste saida.pdf 0|1 [planilha]
    if args.len() >= 3 && args[0] == "--pdf-teste" {
        if let Some(f) = args.get(3) {
            ui::open_table_file(f, None);
        }
        let _ = print::print_to("Microsoft Print to PDF", None, Some(&args[1]), args[2] == "1");
        return;
    }
    ui::run(main);
}
