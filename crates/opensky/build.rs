fn main() {
    #[cfg(target_os = "macos")]
    {
        let source = "src/platform/mac.swift";
        println!("cargo:rerun-if-changed={source}");
        let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let target = dir.ancestors().nth(3).unwrap().join("opensky-access");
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
