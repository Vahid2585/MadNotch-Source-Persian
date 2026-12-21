fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icon.ico");
    r.set("ProductName", "MadNotch");
    r.set("FileDescription", "MadNotch");
    r.compile().expect("ikon gagal ditanam");
}
