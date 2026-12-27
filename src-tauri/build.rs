fn main() {
    println!("cargo:rerun-if-changed=../runtime");
    println!("cargo:rerun-if-changed=../package-lock.json");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("pi.js");
    let status = std::process::Command::new("node")
        .arg("../runtime/build.mjs")
        .arg(out)
        .status()
        .expect("Node.js is required at build time");
    assert!(status.success(), "Run npm ci before compiling UMI");
    tauri_build::build()
}
