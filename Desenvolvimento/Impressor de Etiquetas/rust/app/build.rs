// Embute o manifesto (controles com estilo visual, como Application.EnableVisualStyles).
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=app.manifest");
    let out = std::env::var("OUT_DIR").unwrap_or_default();
    let obj = format!("{out}/app_res.o");
    let ok = Command::new("windres")
        .args(["app.rc", "-O", "coff", "-o", &obj])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        println!("cargo:rustc-link-arg-bins={obj}");
    } else {
        println!("cargo:warning=windres nao encontrado: o .exe sai sem manifesto (controles sem estilo visual)");
    }
}
