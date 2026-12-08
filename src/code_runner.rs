use crate::storage::now_millis;
use serde::Serialize;
use std::fs;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_OUTPUT_BYTES: usize = 64 * 1024;

#[derive(Debug, Serialize)]
pub struct CodeRunOutcome {
    pub tab_id: u64,
    pub filename: String,
    pub runner: String,
    pub ok: bool,
    pub exit_code: i32,
    pub elapsed_ms: u64,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Serialize)]
pub struct ScannedFile {
    pub name: String,
    pub path: String,
    pub content: String,
}

fn command_exists(bin: &str) -> bool {
    Command::new("where.exe")
        .arg(bin)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn run_with_timeout(
    mut cmd: Command,
    timeout: Duration,
    stdin_data: Option<&str>,
) -> Result<(i32, String, String, bool), String> {
    cmd.creation_flags(CREATE_NO_WINDOW)
        .stdin(if stdin_data.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("프로세스 실행 실패: {e}"))?;

    if let Some(data) = stdin_data {
        if let Some(mut stdin_pipe) = child.stdin.take() {
            let owned = data.as_bytes().to_vec();
            std::thread::spawn(move || {
                let _ = stdin_pipe.write_all(&owned);
                let _ = stdin_pipe.flush();
                // Dropping stdin_pipe closes the pipe cleanly so EOF is delivered!
            });
        }
    }

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let t_out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut truncated = false;
        if let Some(ref mut r) = stdout_pipe {
            let mut chunk = [0u8; 4096];
            while let Ok(n) = r.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if buf.len() < MAX_OUTPUT_BYTES {
                    let take = (MAX_OUTPUT_BYTES - buf.len()).min(n);
                    buf.extend_from_slice(&chunk[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
        }
        let mut s = String::from_utf8_lossy(&buf).to_string();
        if truncated {
            s.push_str("\n[CrBrowser] 출력이 64KB를 초과하여 일부 생략되었습니다.");
        }
        s
    });
    let t_err = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut truncated = false;
        if let Some(ref mut r) = stderr_pipe {
            let mut chunk = [0u8; 4096];
            while let Ok(n) = r.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if buf.len() < MAX_OUTPUT_BYTES {
                    let take = (MAX_OUTPUT_BYTES - buf.len()).min(n);
                    buf.extend_from_slice(&chunk[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
        }
        let mut s = String::from_utf8_lossy(&buf).to_string();
        if truncated {
            s.push_str("\n[CrBrowser] 오류 출력이 64KB를 초과하여 일부 생략되었습니다.");
        }
        s
    });

    let start = Instant::now();
    let mut timed_out = false;
    let exit_code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().unwrap_or(-1),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    let pid = child.id();
                    let _ = Command::new("taskkill.exe")
                        .args(["/F", "/T", "/PID", &pid.to_string()])
                        .creation_flags(CREATE_NO_WINDOW)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    let _ = child.kill();
                    let _ = child.wait();
                    break -1;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(format!("실행 상태 확인 오류: {e}")),
        }
    };

    let stdout = t_out.join().unwrap_or_default();
    let mut stderr = t_err.join().unwrap_or_default();
    if timed_out {
        if !stderr.is_empty() && !stderr.ends_with('\n') {
            stderr.push('\n');
        }
        stderr.push_str(&format!(
            "[CrBrowser] 실행 시간 초과 ({}초) — 프로세스를 종료했습니다.",
            timeout.as_secs()
        ));
    }
    Ok((exit_code, stdout, stderr, timed_out))
}

fn execute_source(
    filename: &str,
    code: &str,
    local_path: Option<&str>,
    stdin_input: &str,
) -> CodeRunOutcome {
    let start = Instant::now();
    let stdin_opt = if stdin_input.is_empty() {
        None
    } else {
        Some(stdin_input)
    };
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let work_dir = std::env::temp_dir().join(format!(
        "crbrowser_code_{}_{}",
        std::process::id(),
        now_millis()
    ));
    if let Err(e) = fs::create_dir_all(&work_dir) {
        return CodeRunOutcome {
            tab_id: 0,
            filename: filename.to_string(),
            runner: ext.to_uppercase(),
            ok: false,
            exit_code: -1,
            elapsed_ms: start.elapsed().as_millis() as u64,
            stdout: String::new(),
            stderr: format!("임시 디렉토리 생성 실패: {e}"),
        };
    }

    let safe_base = Path::new(filename)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("main.txt");
    let src_path = work_dir.join(safe_base);
    let _ = fs::write(&src_path, code.as_bytes());
    let run_cwd: PathBuf = local_path
        .and_then(|p| Path::new(p).parent())
        .filter(|p| p.is_dir())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| work_dir.clone());

    let outcome = match ext.as_str() {
        "rs" => {
            if !command_exists("rustc") {
                Err((
                    "Rust (rustc)".to_string(),
                    "rustc 컴파일러를 찾을 수 없습니다. Rust(rustup.rs)를 설치한 뒤 다시 시도해 주세요.".to_string(),
                ))
            } else {
                let exe = work_dir.join("prog.exe");
                let mut compile = Command::new("rustc");
                compile.arg(&src_path).arg("-o").arg(&exe).current_dir(&work_dir);
                match run_with_timeout(compile, Duration::from_secs(20), None) {
                    Ok((0, _, c_err, false)) => {
                        let mut run = Command::new(&exe);
                        run.current_dir(&run_cwd);
                        match run_with_timeout(run, Duration::from_secs(12), stdin_opt) {
                            Ok((ec, out, mut err, to)) => {
                                if !c_err.trim().is_empty() {
                                    err = format!("{c_err}\n{err}");
                                }
                                Ok(("Rust (rustc)".to_string(), ec == 0 && !to, ec, out, err))
                            }
                            Err(e) => Err(("Rust (rustc)".to_string(), e)),
                        }
                    }
                    Ok((ec, out, err, _)) => Ok((
                        "Rust (rustc 컴파일)".to_string(),
                        false,
                        ec,
                        out,
                        err,
                    )),
                    Err(e) => Err(("Rust (rustc)".to_string(), e)),
                }
            }
        }
        "c" => {
            let compiler = if command_exists("gcc") {
                Some("gcc")
            } else if command_exists("clang") {
                Some("clang")
            } else {
                None
            };
            if let Some(cc) = compiler {
                let exe = work_dir.join("prog.exe");
                let mut compile = Command::new(cc);
                compile
                    .arg(&src_path)
                    .arg("-O2")
                    .arg("-o")
                    .arg(&exe)
                    .current_dir(&work_dir);
                match run_with_timeout(compile, Duration::from_secs(20), None) {
                    Ok((0, _, c_err, false)) => {
                        let mut run = Command::new(&exe);
                        run.current_dir(&run_cwd);
                        match run_with_timeout(run, Duration::from_secs(12), stdin_opt) {
                            Ok((ec, out, mut err, to)) => {
                                if !c_err.trim().is_empty() {
                                    err = format!("{c_err}\n{err}");
                                }
                                Ok((format!("C ({cc})"), ec == 0 && !to, ec, out, err))
                            }
                            Err(e) => Err((format!("C ({cc})"), e)),
                        }
                    }
                    Ok((ec, out, err, _)) => {
                        Ok((format!("C ({cc} 컴파일)"), false, ec, out, err))
                    }
                    Err(e) => Err((format!("C ({cc})"), e)),
                }
            } else {
                Err((
                    "C (gcc/clang)".to_string(),
                    "C 컴파일러(gcc 또는 clang)를 찾을 수 없습니다. MSYS2/MinGW 또는 LLVM을 설치해 주세요.".to_string(),
                ))
            }
        }
        "cpp" | "cc" | "cxx" => {
            let compiler = if command_exists("g++") {
                Some("g++")
            } else if command_exists("clang++") {
                Some("clang++")
            } else {
                None
            };
            if let Some(cc) = compiler {
                let exe = work_dir.join("prog.exe");
                let mut compile = Command::new(cc);
                compile
                    .arg(&src_path)
                    .arg("-std=c++17")
                    .arg("-O2")
                    .arg("-o")
                    .arg(&exe)
                    .current_dir(&work_dir);
                match run_with_timeout(compile, Duration::from_secs(20), None) {
                    Ok((0, _, c_err, false)) => {
                        let mut run = Command::new(&exe);
                        run.current_dir(&run_cwd);
                        match run_with_timeout(run, Duration::from_secs(12), stdin_opt) {
                            Ok((ec, out, mut err, to)) => {
                                if !c_err.trim().is_empty() {
                                    err = format!("{c_err}\n{err}");
                                }
                                Ok((format!("C++ ({cc})"), ec == 0 && !to, ec, out, err))
                            }
                            Err(e) => Err((format!("C++ ({cc})"), e)),
                        }
                    }
                    Ok((ec, out, err, _)) => {
                        Ok((format!("C++ ({cc} 컴파일)"), false, ec, out, err))
                    }
                    Err(e) => Err((format!("C++ ({cc})"), e)),
                }
            } else {
                Err((
                    "C++ (g++/clang++)".to_string(),
                    "C++ 컴파일러(g++ 또는 clang++)를 찾을 수 없습니다.".to_string(),
                ))
            }
        }
        "py" => {
            let (bin, extra): (Option<&str>, Option<&str>) = if command_exists("python") {
                (Some("python"), None)
            } else if command_exists("py") {
                (Some("py"), Some("-3"))
            } else {
                (None, None)
            };
            if let Some(py) = bin {
                let mut run = Command::new(py);
                if let Some(arg) = extra {
                    run.arg(arg);
                }
                run.arg("-u")
                    .arg(&src_path)
                    .env("PYTHONIOENCODING", "utf-8")
                    .env("PYTHONUTF8", "1")
                    .current_dir(&run_cwd);
                match run_with_timeout(run, Duration::from_secs(12), stdin_opt) {
                    Ok((ec, out, err, to)) => {
                        Ok(("Python".to_string(), ec == 0 && !to, ec, out, err))
                    }
                    Err(e) => Err(("Python".to_string(), e)),
                }
            } else {
                Err((
                    "Python".to_string(),
                    "Python 인터프리터(python 또는 py)를 찾을 수 없습니다.".to_string(),
                ))
            }
        }
        "js" | "mjs" | "cjs" => {
            if !command_exists("node") {
                Err((
                    "Node.js".to_string(),
                    "Node.js(node)를 찾을 수 없습니다. HTML/JS 미리보기 버튼을 사용해 주세요."
                        .to_string(),
                ))
            } else {
                let mut run = Command::new("node");
                run.arg(&src_path).current_dir(&run_cwd);
                match run_with_timeout(run, Duration::from_secs(12), stdin_opt) {
                    Ok((ec, out, err, to)) => {
                        Ok(("Node.js".to_string(), ec == 0 && !to, ec, out, err))
                    }
                    Err(e) => Err(("Node.js".to_string(), e)),
                }
            }
        }
        _ => Err((
            ext.to_uppercase(),
            format!(
                "'.{ext}' 파일은 로컬 실행을 지원하지 않습니다. (.rs, .c, .cpp, .py, .js 지원)"
            ),
        )),
    };

    let _ = fs::remove_dir_all(&work_dir);
    let elapsed_ms = start.elapsed().as_millis() as u64;

    match outcome {
        Ok((runner, ok, exit_code, stdout, stderr)) => CodeRunOutcome {
            tab_id: 0,
            filename: filename.to_string(),
            runner,
            ok,
            exit_code,
            elapsed_ms,
            stdout,
            stderr,
        },
        Err((runner, msg)) => CodeRunOutcome {
            tab_id: 0,
            filename: filename.to_string(),
            runner,
            ok: false,
            exit_code: -1,
            elapsed_ms,
            stdout: String::new(),
            stderr: msg,
        },
    }
}

pub fn spawn_run_code(
    hwnd: HWND,
    msg_id: u32,
    tab_id: u64,
    filename: String,
    code: String,
    local_path: Option<String>,
    stdin_input: String,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let mut outcome =
            execute_source(&filename, &code, local_path.as_deref(), &stdin_input);
        outcome.tab_id = tab_id;
        let ptr = Box::into_raw(Box::new(outcome));
        unsafe {
            if PostMessageW(
                HWND(hwnd_raw as *mut std::ffi::c_void),
                msg_id,
                WPARAM(0),
                LPARAM(ptr as isize),
            )
            .is_err()
            {
                drop(Box::from_raw(ptr));
            }
        }
    });
}

/// Safely creates an empty file inside an already-opened local folder (rejects `..` traversal).
pub fn create_file_in_folder(folder: &str, rel_name: &str) -> Result<PathBuf, String> {
    let clean = rel_name.trim().replace('\\', "/");
    if clean.is_empty()
        || clean.starts_with('/')
        || clean.contains(':')
        || clean.split('/').any(|p| p == ".." || p.is_empty())
    {
        return Err("올바르지 않은 파일 이름입니다".to_string());
    }
    let root = Path::new(folder);
    if !root.is_dir() {
        return Err("열린 폴더를 찾을 수 없습니다".to_string());
    }
    let target = root.join(&clean);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if !target.exists() {
        fs::write(&target, b"").map_err(|e| e.to_string())?;
    }
    Ok(target)
}

fn is_ignored_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        ".git"
            | "node_modules"
            | "target"
            | "dist"
            | "build"
            | "bin"
            | "obj"
            | "__pycache__"
            | ".venv"
            | "venv"
            | ".vs"
            | ".idea"
            | ".next"
    )
}

fn is_supported_text_ext(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "html"
            | "htm"
            | "css"
            | "scss"
            | "js"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "jsx"
            | "json"
            | "rs"
            | "c"
            | "h"
            | "cpp"
            | "cc"
            | "cxx"
            | "hpp"
            | "py"
            | "md"
            | "txt"
            | "toml"
            | "yaml"
            | "yml"
            | "xml"
            | "sql"
            | "sh"
            | "bat"
            | "ps1"
            | "ini"
            | "cfg"
            | "iss"
            | "rc"
            | "svg"
    )
}

pub fn scan_project_folder(root: &Path, max_files: usize) -> Vec<ScannedFile> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if out.len() >= max_files {
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        children.sort();
        for p in children {
            if out.len() >= max_files {
                break;
            }
            if p.is_dir() {
                let dname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !is_ignored_dir(dname) && !dname.starts_with('.') {
                    stack.push(p);
                }
            } else if p.is_file() && is_supported_text_ext(&p) {
                if let Ok(meta) = fs::metadata(&p) {
                    if meta.len() > 256 * 1024 {
                        continue;
                    }
                }
                if let Ok(content) = fs::read_to_string(&p) {
                    let rel = p
                        .strip_prefix(root)
                        .unwrap_or(&p)
                        .to_string_lossy()
                        .replace('\\', "/");
                    out.push(ScannedFile {
                        name: rel,
                        path: p.to_string_lossy().to_string(),
                        content,
                    });
                }
            }
        }
    }
    out
}
