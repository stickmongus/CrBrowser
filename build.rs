use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/cbrowser.ico");
    println!("cargo:rerun-if-changed=assets/cbrowser.manifest");
    println!("cargo:rerun-if-changed=assets/WebView2Loader.dll");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Compile Windows resource file (icon + PerMonitorV2 DPI manifest) using windres
    let rc_path = manifest_dir.join("assets").join("app.rc");
    let res_obj = out_dir.join("cbrowser_res.o");
    let status = Command::new("windres")
        .arg(&rc_path)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&res_obj)
        .current_dir(manifest_dir.join("assets"))
        .status();

    if let Ok(s) = status {
        if s.success() {
            println!("cargo:rustc-link-arg={}", res_obj.display());
        }
    }

    // Copy WebView2Loader.dll next to the compiled executable in target/{profile}
    let dll_src = manifest_dir.join("assets").join("WebView2Loader.dll");
    if dll_src.exists() {
        let mut cur = out_dir.as_path();
        while let Some(parent) = cur.parent() {
            if cur.file_name().and_then(|s| s.to_str()) == Some("build") {
                let dll_dst = parent.join("WebView2Loader.dll");
                let _ = fs::copy(&dll_src, &dll_dst);
                break;
            }
            cur = parent;
        }
    }
}
