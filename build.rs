use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/cbrowser.ico");
    println!("cargo:rerun-if-changed=assets/cbrowser.manifest");
    println!("cargo:rerun-if-changed=assets/WebView2Loader.dll");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let assets_dir = manifest_dir.join("assets");

    // Derive numeric version components from Cargo.toml so PE VERSIONINFO stays in sync
    let pkg_ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let core_ver = pkg_ver.split(['-', '+']).next().unwrap_or("0.0.0");
    let mut nums = core_ver.split('.').map(|s| s.parse::<u16>().unwrap_or(0));
    let v_maj = nums.next().unwrap_or(0);
    let v_min = nums.next().unwrap_or(0);
    let v_pat = nums.next().unwrap_or(0);
    let ver_comma = format!("{v_maj},{v_min},{v_pat},0");
    let ver_dot = format!("{v_maj}.{v_min}.{v_pat}.0");

    let gen_manifest = out_dir.join("cbrowser.manifest");
    let manifest_template = fs::read_to_string(assets_dir.join("cbrowser.manifest"))
        .unwrap_or_default()
        .replace("__VERSION__", &ver_dot);
    if !manifest_template.is_empty() {
        let _ = fs::write(&gen_manifest, manifest_template);
    }

    let gen_rc = out_dir.join("app_generated.rc");
    let ico_escaped = assets_dir
        .join("cbrowser.ico")
        .to_string_lossy()
        .replace('\\', "\\\\");
    let manifest_escaped = gen_manifest.to_string_lossy().replace('\\', "\\\\");
    let rc_content = format!(
        r#"1 ICON "{ico_escaped}"
1 24 "{manifest_escaped}"

1 VERSIONINFO
FILEVERSION {ver_comma}
PRODUCTVERSION {ver_comma}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "CrBrowser"
      VALUE "FileDescription", "CrBrowser Web Browser"
      VALUE "FileVersion", "{ver_dot}"
      VALUE "InternalName", "CrBrowser"
      VALUE "OriginalFilename", "CrBrowser.exe"
      VALUE "ProductName", "CrBrowser"
      VALUE "ProductVersion", "{ver_dot}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );
    let _ = fs::write(&gen_rc, rc_content);

    // Compile Windows resource file (icon + PerMonitorV2 DPI manifest + VERSIONINFO)
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let res_obj = if target_env == "msvc" {
        out_dir.join("cbrowser_res.res")
    } else {
        out_dir.join("cbrowser_res.o")
    };

    let compiled = if target_env == "msvc" {
        Command::new("rc.exe")
            .arg("/nologo")
            .arg("/fo")
            .arg(&res_obj)
            .arg(&gen_rc)
            .status()
            .ok()
            .is_some_and(|s| s.success())
            || Command::new("windres")
                .arg(&gen_rc)
                .arg("-O")
                .arg("coff")
                .arg("-o")
                .arg(&res_obj)
                .status()
                .ok()
                .is_some_and(|s| s.success())
    } else {
        Command::new("windres")
            .arg(&gen_rc)
            .arg("-O")
            .arg("coff")
            .arg("-o")
            .arg(&res_obj)
            .status()
            .ok()
            .is_some_and(|s| s.success())
    };

    if compiled {
        // On MinGW-w64 toolchains whose gcc specs inject `default-manifest.o`, strip it so our
        // PerMonitorV2 DPI + versioned manifest links cleanly without `.rsrc merge failure`.
        if target_env == "gnu" {
            let gcc_bin = env::var("CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER")
                .unwrap_or_else(|_| "x86_64-w64-mingw32-gcc".to_string());
            if let Ok(out) = Command::new(&gcc_bin).arg("-dumpspecs").output() {
                if out.status.success() {
                    let specs = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
                    if let Some(pos) = specs.find("*endfile:\n") {
                        let rest = &specs[pos + "*endfile:\n".len()..];
                        let endfile_line = rest.lines().next().unwrap_or("");
                        if endfile_line.contains("default-manifest.o") {
                            let cleaned = endfile_line
                                .replace("%{!shared:%:if-exists(default-manifest.o%s)}", "")
                                .replace("%:if-exists(default-manifest.o%s)", "");
                            let spec_path = out_dir.join("no_default_manifest.spec");
                            let spec_body = format!("*endfile:\n{cleaned}\n");
                            if fs::write(&spec_path, spec_body).is_ok() {
                                println!(
                                    "cargo:rustc-link-arg-bins=-specs={}",
                                    spec_path.display()
                                );
                            }
                        }
                    }
                }
            }
        }
        println!("cargo:rustc-link-arg-bins={}", res_obj.display());
    } else {
        println!(
            "cargo:warning=Failed to compile Windows resources (windres/rc.exe); exe icon, manifest, and VERSIONINFO will be missing"
        );
    }

    // Copy WebView2Loader.dll next to the compiled executable in target/{profile}
    let dll_src = assets_dir.join("WebView2Loader.dll");
    if dll_src.exists() {
        let mut cur = out_dir.as_path();
        while let Some(parent) = cur.parent() {
            if cur.file_name().and_then(|s| s.to_str()) == Some("build") {
                let dll_dst = parent.join("WebView2Loader.dll");
                if let Err(e) = fs::copy(&dll_src, &dll_dst) {
                    println!(
                        "cargo:warning=Failed to copy WebView2Loader.dll to {}: {e}",
                        dll_dst.display()
                    );
                }
                break;
            }
            cur = parent;
        }
    } else {
        println!(
            "cargo:warning=assets/WebView2Loader.dll not found at {}",
            dll_src.display()
        );
    }
}
