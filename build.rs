fn main() {
    println!("cargo:rerun-if-changed=windows.manifest");
    println!("cargo:rerun-if-env-changed=GITHUB_RUN_NUMBER");
    let build=std::env::var("GITHUB_RUN_NUMBER").ok().and_then(|s|s.parse::<u64>().ok()).unwrap_or(0);
    println!("cargo:rustc-env=SLOTHBOOT_BUILD_NUMBER={build}");
    #[cfg(windows)]
    {
        winresource::WindowsResource::new()
            .set_manifest_file("windows.manifest")
            .compile()
            .expect("Failed to embed Windows administrator manifest");
    }
}
