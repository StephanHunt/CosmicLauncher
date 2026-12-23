fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/cosmiclauncher.ico");
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "CosmicLauncher");
        res.set("FileDescription", "Native Rust hub for Cosmic apps");
        res.set("OriginalFilename", "cosmiclauncher.exe");
        let ico = std::path::Path::new("assets/cosmiclauncher.ico");
        if ico.exists() {
            res.set_icon("assets/cosmiclauncher.ico");
        }
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows resources: {err}");
        }
    }
}
