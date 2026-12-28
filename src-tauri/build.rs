fn main() {
    desktop();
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

fn desktop() {
    match std::env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => {
            println!("cargo:rerun-if-changed=src/desktop/mac.m");
            cc::Build::new()
                .file("src/desktop/mac.m")
                .flag("-fobjc-arc")
                .flag("-fblocks")
                .compile("umi_desktop_native");
            println!("cargo:rustc-link-lib=framework=Carbon");
            println!("cargo:rustc-link-lib=framework=UserNotifications");
        }
        "windows" => {
            println!("cargo:rerun-if-changed=src/desktop/windows.cpp");
            cc::Build::new()
                .cpp(true)
                // WinRT uses the standard coroutine headers on current MSVC.
                .std("c++20")
                .flag("/Zc:__cplusplus")
                .flag("/EHsc")
                .flag("/utf-8")
                .file("src/desktop/windows.cpp")
                .compile("umi_desktop_native");
            println!("cargo:rustc-link-lib=windowsapp");
            println!("cargo:rustc-link-lib=comctl32");
        }
        _ => {}
    }
}
