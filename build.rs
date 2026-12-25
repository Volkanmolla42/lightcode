fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "lightcode");
        res.set(
            "FileDescription",
            "Fast native Rust code review, search, and Git tool",
        );
        res.set("LegalCopyright", "Copyright (c) 2026 lightcode");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winres failed: {e}");
        }
    }
}
