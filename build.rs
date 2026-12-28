fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    if std::path::Path::new("assets/icon.ico").exists() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico");
        r.set("FileDescription", "voidcalc");
        r.set("ProductName", "voidcalc");
        r.set("LegalCopyright", "Copyright (c) 2026 y0u553fcsx");
        r.compile().expect("embed the icon");
    }
}
