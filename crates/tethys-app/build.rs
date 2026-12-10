//! Grava o ícone (`assets/icon/tethys.ico`) e a versão dentro do `tethys.exe`, para o Explorer,
//! os atalhos e o Gerenciador de Tarefas mostrarem o ícone do app (dev e release).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/tethys.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon/tethys.ico");
    res.set("FileDescription", "TETHYS");
    res.set("ProductName", "TETHYS");
    if let Err(e) = res.compile() {
        // Sem o SDK do Windows (rc.exe) o app compila igual, só sem o ícone no .exe.
        println!("cargo:warning=ícone do exe não gravado: {e}");
    }
}
