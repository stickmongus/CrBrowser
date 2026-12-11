use crate::storage::{is_windows_reserved_name, now_millis};
use serde::Serialize;
use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::os::windows::fs::MetadataExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_OUTPUT_BYTES: usize = 64 * 1024;
const MAX_CONCURRENT_RUNS: usize = 4;

static ACTIVE_RUNS: AtomicUsize = AtomicUsize::new(0);
static WORKDIR_SEQ: AtomicU64 = AtomicU64::new(1);

struct JobGuard(HANDLE);
impl Drop for JobGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

fn create_kill_on_close_job() -> Option<JobGuard> {
    unsafe {
        let h = CreateJobObjectW(None, None).ok()?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            h,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
        .is_err()
        {
            let _ = CloseHandle(h);
            return None;
        }
        Some(JobGuard(h))
    }
}

fn is_windows_store_python_stub(path: &Path) -> bool {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    lower.contains("\\microsoft\\windowsapps\\python")
}

/// Resolves an executable from `PATH` without searching CWD or spawning `where.exe`.
fn resolve_in_path(bin: &str, skip_store_python_stub: bool) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let has_ext = Path::new(bin).extension().is_some();
    let exts: &[&str] = if has_ext {
        &[""]
    } else {
        &[".exe", ".cmd", ".bat"]
    };
    for dir in std::env::split_paths(&path_var) {
        for ext in exts {
            let candidate = dir.join(format!("{bin}{ext}"));
            if candidate.is_file() {
                if skip_store_python_stub && is_windows_store_python_stub(&candidate) {
                    continue;
                }
                return Some(candidate);
            }
        }
    }
    None
}

/// Decodes a byte buffer capped at `MAX_OUTPUT_BYTES` without leaving a trailing broken UTF-8
/// codepoint (e.g. a split 3-byte Korean character).
fn decode_utf8_capped(buf: &[u8], truncated: bool) -> String {
    let mut end = buf.len();
    if truncated && end > 0 {
        // Walk back up to 3 bytes if the slice ends in the middle of a multi-byte UTF-8 sequence
        let check_from = end.saturating_sub(4);
        if let Err(e) = std::str::from_utf8(&buf[check_from..end]) {
            if e.error_len().is_none() {
                end = check_from + e.valid_up_to();
            }
        }
    }
    String::from_utf8_lossy(&buf[..end]).to_string()
}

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

    let job = create_kill_on_close_job();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("프로세스 실행 실패: {e}"))?;

    if let Some(ref j) = job {
        unsafe {
            let child_handle = HANDLE(child.as_raw_handle());
            let _ = AssignProcessToJobObject(j.0, child_handle);
        }
    }

    let t_in = if let Some(data) = stdin_data {
        child.stdin.take().map(|mut stdin_pipe| {
            let owned = data.as_bytes().to_vec();
            std::thread::spawn(move || {
                let _ = stdin_pipe.write_all(&owned);
                let _ = stdin_pipe.flush();
            })
        })
    } else {
        None
    };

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
        let mut s = decode_utf8_capped(&buf, truncated);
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
        let mut s = decode_utf8_capped(&buf, truncated);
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
                    let _ = child.kill();
                    let _ = child.wait();
                    break -1;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                drop(job);
                if let Some(t) = t_in {
                    let _ = t.join();
                }
                let _ = t_out.join();
                let _ = t_err.join();
                return Err(format!("실행 상태 확인 오류: {e}"));
            }
        }
    };

    // Closing the Job Object atomically terminates any lingering grandchild processes holding pipes
    drop(job);

    if let Some(t) = t_in {
        let _ = t.join();
    }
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

fn create_unique_work_dir() -> Result<PathBuf, std::io::Error> {
    let base = std::env::temp_dir();
    let pid = std::process::id();
    for _ in 0..32 {
        let seq = WORKDIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("crbrowser_code_{pid}_{}_{seq}", now_millis()));
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "고유 작업 디렉터리 생성 실패",
    ))
}

fn sanitize_source_filename(filename: &str, ext: &str) -> String {
    let raw = Path::new(filename)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let valid = !raw.is_empty()
        && raw != "."
        && raw != ".."
        && !raw.ends_with('.')
        && !raw.ends_with(' ')
        && !raw
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
        && !is_windows_reserved_name(raw);
    if valid {
        raw.to_string()
    } else if !ext.is_empty() {
        format!("main.{ext}")
    } else {
        "main.txt".to_string()
    }
}

fn remove_dir_retry(dir: &Path) {
    for attempt in 0..3 {
        if fs::remove_dir_all(dir).is_ok() || !dir.exists() {
            return;
        }
        if attempt < 2 {
            std::thread::sleep(Duration::from_millis(80));
        }
    }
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

    // Check supported extension BEFORE touching disk
    if !matches!(
        ext.as_str(),
        "rs" | "c" | "cpp" | "cc" | "cxx" | "py" | "js" | "mjs" | "cjs"
    ) {
        return CodeRunOutcome {
            tab_id: 0,
            filename: filename.to_string(),
            runner: ext.to_uppercase(),
            ok: false,
            exit_code: -1,
            elapsed_ms: start.elapsed().as_millis() as u64,
            stdout: String::new(),
            stderr: format!(
                "'.{ext}' 파일은 로컬 실행을 지원하지 않습니다. (.rs, .c, .cpp, .py, .js 지원)"
            ),
        };
    }

    let work_dir = match create_unique_work_dir() {
        Ok(d) => d,
        Err(e) => {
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
    };

    let safe_base = sanitize_source_filename(filename, &ext);
    let src_path = work_dir.join(safe_base);
    if let Err(e) = fs::write(&src_path, code.as_bytes()) {
        remove_dir_retry(&work_dir);
        return CodeRunOutcome {
            tab_id: 0,
            filename: filename.to_string(),
            runner: ext.to_uppercase(),
            ok: false,
            exit_code: -1,
            elapsed_ms: start.elapsed().as_millis() as u64,
            stdout: String::new(),
            stderr: format!("소스 파일 쓰기 실패: {e}"),
        };
    }
    let run_cwd: PathBuf = local_path
        .and_then(|p| Path::new(p).parent())
        .filter(|p| p.is_dir())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| work_dir.clone());

    let outcome = match ext.as_str() {
        "rs" => {
            if let Some(rustc) = resolve_in_path("rustc", false) {
                let exe = work_dir.join("prog.exe");
                let mut compile = Command::new(rustc);
                compile
                    .arg("--edition=2021")
                    .arg(&src_path)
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
            } else {
                Err((
                    "Rust (rustc)".to_string(),
                    "rustc 컴파일러를 찾을 수 없습니다. Rust(rustup.rs)를 설치한 뒤 다시 시도해 주세요.".to_string(),
                ))
            }
        }
        "c" => {
            let compiler = resolve_in_path("gcc", false)
                .map(|p| ("gcc", p))
                .or_else(|| resolve_in_path("clang", false).map(|p| ("clang", p)));
            if let Some((cc_name, cc_path)) = compiler {
                let exe = work_dir.join("prog.exe");
                let mut compile = Command::new(cc_path);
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
                                Ok((format!("C ({cc_name})"), ec == 0 && !to, ec, out, err))
                            }
                            Err(e) => Err((format!("C ({cc_name})"), e)),
                        }
                    }
                    Ok((ec, out, err, _)) => {
                        Ok((format!("C ({cc_name} 컴파일)"), false, ec, out, err))
                    }
                    Err(e) => Err((format!("C ({cc_name})"), e)),
                }
            } else {
                Err((
                    "C (gcc/clang)".to_string(),
                    "C 컴파일러(gcc 또는 clang)를 찾을 수 없습니다. MSYS2/MinGW 또는 LLVM을 설치해 주세요.".to_string(),
                ))
            }
        }
        "cpp" | "cc" | "cxx" => {
            let compiler = resolve_in_path("g++", false)
                .map(|p| ("g++", p))
                .or_else(|| resolve_in_path("clang++", false).map(|p| ("clang++", p)));
            if let Some((cc_name, cc_path)) = compiler {
                let exe = work_dir.join("prog.exe");
                let mut compile = Command::new(cc_path);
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
                                Ok((format!("C++ ({cc_name})"), ec == 0 && !to, ec, out, err))
                            }
                            Err(e) => Err((format!("C++ ({cc_name})"), e)),
                        }
                    }
                    Ok((ec, out, err, _)) => {
                        Ok((format!("C++ ({cc_name} 컴파일)"), false, ec, out, err))
                    }
                    Err(e) => Err((format!("C++ ({cc_name})"), e)),
                }
            } else {
                Err((
                    "C++ (g++/clang++)".to_string(),
                    "C++ 컴파일러(g++ 또는 clang++)를 찾을 수 없습니다.".to_string(),
                ))
            }
        }
        "py" => {
            // Skip Windows 11 Microsoft Store python.exe stub so `py -3` fallback works reliably
            let py_cmd = resolve_in_path("python", true)
                .map(|p| (p, None))
                .or_else(|| resolve_in_path("python3", true).map(|p| (p, None)))
                .or_else(|| resolve_in_path("py", false).map(|p| (p, Some("-3"))));
            if let Some((py_path, extra)) = py_cmd {
                let mut run = Command::new(py_path);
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
            if let Some(node_path) = resolve_in_path("node", false) {
                let mut run = Command::new(node_path);
                run.arg(&src_path).current_dir(&run_cwd);
                match run_with_timeout(run, Duration::from_secs(12), stdin_opt) {
                    Ok((ec, out, err, to)) => {
                        Ok(("Node.js".to_string(), ec == 0 && !to, ec, out, err))
                    }
                    Err(e) => Err(("Node.js".to_string(), e)),
                }
            } else {
                Err((
                    "Node.js".to_string(),
                    "Node.js(node)를 찾을 수 없습니다. HTML/JS 미리보기 버튼을 사용해 주세요."
                        .to_string(),
                ))
            }
        }
        _ => unreachable!(),
    };

    remove_dir_retry(&work_dir);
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
    _msg_id: u32,
    tab_id: u64,
    filename: String,
    code: String,
    local_path: Option<String>,
    stdin_input: String,
) {
    let prev = ACTIVE_RUNS.fetch_add(1, Ordering::AcqRel);
    if prev >= MAX_CONCURRENT_RUNS {
        ACTIVE_RUNS.fetch_sub(1, Ordering::AcqRel);
        crate::window::post_async_event(
            hwnd,
            crate::window::AppAsyncEvent::CodeRun(CodeRunOutcome {
                tab_id,
                filename,
                runner: "Limiter".to_string(),
                ok: false,
                exit_code: -1,
                elapsed_ms: 0,
                stdout: String::new(),
                stderr: "동시 실행 가능한 코드 작업 수(4개)를 초과했습니다. 잠시 후 다시 시도해 주세요.".to_string(),
            }),
        );
        return;
    }

    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        struct RunCounterGuard;
        impl Drop for RunCounterGuard {
            fn drop(&mut self) {
                ACTIVE_RUNS.fetch_sub(1, Ordering::AcqRel);
            }
        }
        let _guard = RunCounterGuard;
        let mut outcome =
            execute_source(&filename, &code, local_path.as_deref(), &stdin_input);
        outcome.tab_id = tab_id;
        crate::window::post_async_event(
            HWND(hwnd_raw as *mut std::ffi::c_void),
            crate::window::AppAsyncEvent::CodeRun(outcome),
        );
    });
}

fn is_reparse_or_symlink(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            meta.file_type().is_symlink()
                || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0) != 0
        }
        Err(_) => false,
    }
}

/// Safely creates an empty file inside an already-opened local folder (rejects `..`, `.`,
/// symlinks/junctions, reserved Win32 names, and invalid NTFS characters).
pub fn create_file_in_folder(folder: &str, rel_name: &str) -> Result<PathBuf, String> {
    let clean = rel_name.trim().replace('\\', "/");
    if clean.is_empty() || clean.starts_with('/') || clean.ends_with('/') || clean.contains(':') {
        return Err("올바르지 않은 파일 이름입니다".to_string());
    }
    let parts: Vec<&str> = clean.split('/').collect();
    if parts.is_empty() || parts.len() > 16 {
        return Err("올바르지 않은 파일 경로입니다".to_string());
    }
    for p in &parts {
        if p.is_empty()
            || *p == "."
            || *p == ".."
            || p.ends_with('.')
            || p.ends_with(' ')
            || p.len() > 160
            || p.chars()
                .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
            || is_windows_reserved_name(p)
        {
            return Err("허용되지 않는 파일 또는 폴더 이름입니다".to_string());
        }
    }
    let root = Path::new(folder);
    if !root.is_dir() || is_reparse_or_symlink(root) {
        return Err("열린 폴더를 찾을 수 없습니다".to_string());
    }
    let canon_root = fs::canonicalize(root).map_err(|_| "폴더 경로 확인 실패".to_string())?;

    // Walk existing path prefix to ensure no symlink/junction escapes root
    let mut cur = canon_root.clone();
    for part in &parts[..parts.len() - 1] {
        cur = cur.join(part);
        if cur.exists() {
            if is_reparse_or_symlink(&cur) || !cur.is_dir() {
                return Err("심볼릭 링크 또는 잘못된 하위 경로입니다".to_string());
            }
        } else {
            fs::create_dir(&cur).map_err(|e| e.to_string())?;
        }
    }
    let canon_parent = fs::canonicalize(&cur).map_err(|e| e.to_string())?;
    if !canon_parent.starts_with(&canon_root) {
        return Err("허용된 폴더 범위를 벗어났습니다".to_string());
    }

    let target = canon_parent.join(parts[parts.len() - 1]);
    if target.exists() {
        if target.is_dir() || is_reparse_or_symlink(&target) {
            return Err("동일한 이름의 폴더 또는 링크가 이미 존재합니다".to_string());
        }
        return Ok(target);
    }
    fs::write(&target, b"").map_err(|e| e.to_string())?;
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
    const MAX_DIRS: usize = 400;
    const MAX_DEPTH: usize = 8;
    const MAX_FILE_BYTES: u64 = 256 * 1024;

    let mut out = Vec::new();
    let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();
    queue.push_back((root.to_path_buf(), 0));
    let mut dirs_visited = 0usize;

    while let Some((dir, depth)) = queue.pop_front() {
        if out.len() >= max_files || dirs_visited >= MAX_DIRS {
            break;
        }
        dirs_visited += 1;
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut children: Vec<_> = entries.flatten().collect();
        children.sort_by_key(|e| e.file_name());
        for ent in children {
            if out.len() >= max_files {
                break;
            }
            let p = ent.path();
            let Ok(ft) = ent.file_type() else {
                continue;
            };
            // Never traverse symlinks or Windows NTFS directory junctions (prevents cycles & escape)
            if ft.is_symlink() {
                continue;
            }
            let Ok(meta) = ent.metadata() else {
                continue;
            };
            if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0) != 0 {
                continue;
            }
            if ft.is_dir() {
                if depth < MAX_DEPTH {
                    let dname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    if !is_ignored_dir(dname) && !dname.starts_with('.') {
                        queue.push_back((p, depth + 1));
                    }
                }
            } else if ft.is_file() && is_supported_text_ext(&p) {
                if meta.len() > MAX_FILE_BYTES {
                    continue;
                }
                if let Ok(f) = fs::File::open(&p) {
                    let mut bytes = Vec::new();
                    if f.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes).is_ok()
                        && bytes.len() as u64 <= MAX_FILE_BYTES
                    {
                        if let Ok(content) = String::from_utf8(bytes) {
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
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_capped_does_not_split_korean() {
        let s = "한글테스트";
        let raw = s.as_bytes();
        // Cut right inside the 2nd 3-byte Hangul syllable (index 4 out of 15)
        let decoded = decode_utf8_capped(&raw[..4], true);
        assert_eq!(decoded, "한");
        assert!(!decoded.contains('\u{FFFD}'));
    }

    #[test]
    fn create_file_rejects_traversal_and_reserved() {
        let tmp = std::env::temp_dir().to_string_lossy().to_string();
        assert!(create_file_in_folder(&tmp, "../evil.txt").is_err());
        assert!(create_file_in_folder(&tmp, ".").is_err());
        assert!(create_file_in_folder(&tmp, "CON.txt").is_err());
        assert!(create_file_in_folder(&tmp, "a:b.txt").is_err());
    }
}
