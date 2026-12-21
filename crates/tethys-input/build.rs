//! Ícone do TETHYS e o manifesto (DPI por monitor). O pedido de administrador não fica no
//! manifesto: o app abre o overlay com "runas", e o overlay aberto à mão se reabre elevado
//! (`win::elevate`). Assim o executável dos testes roda sem pedir nada.

fn main() {
    println!("cargo:rerun-if-changed=../tethys-app/assets/icon/tethys.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../tethys-app/assets/icon/tethys.ico");
    res.set("FileDescription", "TETHYS — gravador de botões");
    res.set("ProductName", "TETHYS");
    res.set_manifest(
        r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>"#,
    );
    if let Err(e) = res.compile() {
        println!("cargo:warning=recursos do exe não gravados: {e}");
    }
}
