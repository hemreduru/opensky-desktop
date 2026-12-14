fn main() {
    #[cfg(target_os = "macos")]
    {
        let source = "src/platform/mac.swift";
        println!("cargo:rerun-if-changed={source}");
        let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        // Cargo supports both build/<crate>-<hash>/out and build/<crate>/<hash>/out.
        let profile = dir
            .ancestors()
            .find(|p| p.file_name().is_some_and(|s| s == "build"))
            .and_then(std::path::Path::parent)
            .expect("Cargo build directory");
        let target = profile.join("opensky-access");
        let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
            "aarch64" => "arm64",
            "x86_64" => "x86_64",
            _ => panic!("unsupported macOS architecture"),
        };
        let status = std::process::Command::new("xcrun")
            .args([
                "swiftc",
                "-parse-as-library",
                "-swift-version",
                "5",
                "-O",
                "-target",
            ])
            .arg(format!("{arch}-apple-macosx14.0"))
            .args([source, "-o"])
            .arg(target)
            .status()
            .expect("Xcode command line tools required");
        assert!(
            status.success(),
            "Could not build the macOS accessibility adapter"
        );
    }
}
