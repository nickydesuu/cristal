#[path = "src/icon.rs"]
mod icon;

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=ui/index.html");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let ico = out.join("cristal.ico");
        std::fs::write(&ico, icon::icon_ico()).expect("no se pudo escribir el icono");
        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico.to_str().unwrap())
            .set("ProductName", "Cristal")
            .set("FileDescription", "Cristal · Calendario")
            .set("CompanyName", "Cristal")
            .set("LegalCopyright", "Cristal");
        if let Err(e) = res.compile() {
            println!("cargo:warning=No se pudo incrustar el icono del .exe: {e}");
        }
    }
}
