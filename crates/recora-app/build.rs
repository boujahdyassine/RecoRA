fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_manifest_file("assets/recora.manifest");
        res.set("ProductName", "RecoRA");
        res.set("FileDescription", "RecoRA — Native Rust Screen Recorder & Video Editor");
        res.set("LegalCopyright", "AGPL-3.0 — Rebuilt from Recordly");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows resource manifest: {err}");
        }
    }
}
