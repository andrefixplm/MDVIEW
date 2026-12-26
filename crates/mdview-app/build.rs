//! Embute no `mdview.exe` o ícone do app (recurso padrão) e o ícone de documento `.md` (ID 2),
//! além dos metadados de versão. Só tem efeito no alvo Windows.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon/mdview.ico");
    println!("cargo:rerun-if-changed=../../assets/icon/mdview-doc.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../assets/icon/mdview.ico")
        .set_icon_with_id("../../assets/icon/mdview-doc.ico", "2")
        .set("FileDescription", "MDView by Andreunix: visualizador Markdown para Windows")
        .set("ProductName", "MDView by Andreunix")
        .set("OriginalFilename", "mdview.exe");
    res.compile().expect("falha ao embutir ícones e metadados no mdview.exe");
}
