fn main() {
    println!("cargo:rerun-if-changed=../dist/MadNotch.exe");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../assets/icon.ico");
    r.set("ProductName", "MadNotch");
    r.set("FileDescription", "MadNotch Setup");
    // asInvoker: tanpa ini Windows menebak "Setup" butuh hak admin.
    r.set_manifest(r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness></windowsSettings></application><dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency><trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo></assembly>"#);
    r.compile().unwrap();
}
