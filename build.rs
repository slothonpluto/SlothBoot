fn main() {
    println!("cargo:rerun-if-changed=windows.manifest");
    #[cfg(windows)]
    {
        winresource::WindowsResource::new()
            .set_manifest_file("windows.manifest")
            .compile()
            .expect("Failed to embed Windows administrator manifest");
    }
}
