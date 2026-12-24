//! Self-update from GitHub Releases.
//!
//! Every release carries `LazyPhi.exe` and a small `latest.json`
//! (`{"version", "sha256", "size"}`, written by the release workflow). The app
//! reads that file, downloads the exe, checks size and SHA-256, swaps the
//! running exe for it and restarts. Windows does not allow overwriting a
//! running exe but does allow renaming it, so no helper program is needed.
//!
//! HTTP goes through WinHTTP: no extra dependency, and it uses the proxy that
//! is configured in Windows.

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

/// (`LAZYPHI_RELEASES` at build time points a test build to another server.)
pub const RELEASES: &str = match option_env!("LAZYPHI_RELEASES") {
    Some(url) => url,
    None => "https://github.com/Phoenix15049/lazyphi/releases",
};
const MAX_SIZE: usize = 200 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub sha256: String,
    pub size: usize,
}

fn parse_version(v: &str) -> Option<[u64; 3]> {
    let mut out = [0; 3];
    let mut n = 0;
    for part in v.trim().trim_start_matches('v').split('.') {
        *out.get_mut(n)? = part.parse().ok()?;
        n += 1;
    }
    (n == 3).then_some(out)
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((parse_version(candidate), parse_version(current)), (Some(a), Some(b)) if a > b)
}

/// The newest release if it is newer than `current`.
pub fn check(base: &str, current: &str) -> Result<Option<Release>, String> {
    let body = match http_get(&format!("{base}/latest/download/latest.json"), 64 * 1024, &mut |_| {}) {
        Err(HttpError::Status(404)) => return Ok(None), // release without update info
        r => r.map_err(|e| e.to_string())?,
    };
    let r: Release = serde_json::from_slice(&body).map_err(|_| "The update information could not be read.".to_string())?;
    Ok(is_newer(&r.version, current).then_some(r))
}

/// Download and verify the exe of a release. `progress` gets the bytes so far.
pub fn download(base: &str, r: &Release, progress: &mut dyn FnMut(usize)) -> Result<Vec<u8>, String> {
    if parse_version(&r.version).is_none() || r.size == 0 || r.size > MAX_SIZE {
        return Err("The update information is not valid.".into());
    }
    let url = format!("{base}/download/v{}/LazyPhi.exe", r.version.trim_start_matches('v'));
    let data = http_get(&url, r.size, progress).map_err(|e| e.to_string())?;
    if data.len() != r.size || !data.starts_with(b"MZ") || !sha256_hex(&data).eq_ignore_ascii_case(&r.sha256) {
        return Err("The download is damaged or incomplete. Nothing was changed.".into());
    }
    Ok(data)
}

fn with_suffix(exe: &Path, suffix: &str) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

/// Put `data` in place of `exe` (which may be running). On any error the old
/// file is left, or put back, where it was.
pub fn replace_exe(exe: &Path, data: &[u8]) -> Result<(), String> {
    let (new, old) = (with_suffix(exe, ".new"), with_suffix(exe, ".old"));
    let fail = |e: std::io::Error| {
        let _ = std::fs::remove_file(&new);
        format!("Could not replace {}: {e}", exe.display())
    };
    std::fs::write(&new, data).map_err(fail)?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(fail)?;
    if let Err(e) = std::fs::rename(&new, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(fail(e));
    }
    Ok(())
}

/// Undo `replace_exe` (the new version could not be started).
pub fn restore_exe(exe: &Path) {
    let old = with_suffix(exe, ".old");
    if old.exists() && std::fs::remove_file(exe).is_ok() {
        let _ = std::fs::rename(old, exe);
    }
}

/// Remove what a previous update left behind.
pub fn clean_up(exe: &Path) {
    for s in [".old", ".new"] {
        let _ = std::fs::remove_file(with_suffix(exe, s));
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    out.iter().map(|b| format!("{b:02x}")).collect()
}

// -------------------------------------------------------------------- http

#[derive(Debug)]
enum HttpError {
    Status(u32),
    Network(u32),
    TooLarge,
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            HttpError::Status(s) => write!(f, "GitHub answered with error {s}. Try again later."),
            HttpError::Network(12002) => write!(f, "GitHub did not answer in time. Check your internet connection."),
            HttpError::Network(12007 | 12029) => write!(f, "GitHub could not be reached. Check your internet connection."),
            HttpError::Network(e) => write!(f, "The connection to GitHub failed (error {e})."),
            HttpError::TooLarge => write!(f, "The download is larger than expected."),
        }
    }
}

struct Handle(*mut core::ffi::c_void);
impl Handle {
    fn new(h: *mut core::ffi::c_void) -> Result<Self, HttpError> {
        if h.is_null() {
            Err(net())
        } else {
            Ok(Handle(h))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn net() -> HttpError {
    HttpError::Network(unsafe { windows_sys::Win32::Foundation::GetLastError() })
}

fn http_get(url: &str, max: usize, progress: &mut dyn FnMut(usize)) -> Result<Vec<u8>, HttpError> {
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    // our own fixed addresses: https://host/path, http://host:port in tests
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(r) => (true, r),
        None => (false, url.trim_start_matches("http://")),
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().unwrap_or(80)),
        None => (host, if secure { 443 } else { 80 }),
    };
    let ok = |r: i32| if r == 0 { Err(net()) } else { Ok(()) };
    unsafe {
        let session = Handle::new(WinHttpOpen(w("LazyPhi").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        let conn = Handle::new(WinHttpConnect(session.0, w(host).as_ptr(), port, 0))?;
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 } | WINHTTP_FLAG_REFRESH;
        let path = w(&format!("/{path}"));
        let req = Handle::new(WinHttpOpenRequest(conn.0, w("GET").as_ptr(), path.as_ptr(), null(), null(), null(), flags))?;
        // redirects are followed by default, but never from https to http
        ok(WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0))?;
        ok(WinHttpReceiveResponse(req.0, null_mut()))?;
        let (mut status, mut len) = (0u32, 4u32);
        ok(WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status as *mut _ as _,
            &mut len,
            null_mut(),
        ))?;
        if status != 200 {
            return Err(HttpError::Status(status));
        }
        let mut out = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut n = 0u32;
            ok(WinHttpReadData(req.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n))?;
            if n == 0 {
                return Ok(out);
            }
            out.extend_from_slice(&buf[..n as usize]);
            if out.len() > max {
                return Err(HttpError::TooLarge);
            }
            progress(out.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// Tiny HTTP server: serves `files` until the test process ends.
    fn serve(files: Vec<(&'static str, Vec<u8>)>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        std::thread::spawn(move || {
            for mut c in l.incoming().flatten() {
                let mut buf = [0u8; 2048];
                let n = c.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.split(' ').nth(1).unwrap_or("").to_string();
                let hit = files.iter().find(|(p, _)| *p == path);
                let (code, body) = hit.map(|(_, b)| ("200 OK", b.clone())).unwrap_or(("404 Not Found", vec![]));
                let _ = write!(c, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = c.write_all(&body);
            }
        });
        base
    }

    fn info(v: &str, data: &[u8]) -> Vec<u8> {
        serde_json::to_vec(&Release { version: v.into(), sha256: sha256_hex(data), size: data.len() }).unwrap()
    }

    #[test]
    fn versions() {
        assert!(is_newer("2.10.0", "2.9.9") && is_newer("v2.1.0", "2.0.0"));
        assert!(!is_newer("2.1.0", "2.1.0") && !is_newer("2.0.9", "2.1.0") && !is_newer("garbage", "2.1.0"));
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn full_update() {
        let exe = b"MZ new version".repeat(20_000);
        let base = serve(vec![("/latest/download/latest.json", info("9.0.0", &exe)), ("/download/v9.0.0/LazyPhi.exe", exe.clone())]);
        assert!(check(&base, "9.0.0").unwrap().is_none());
        let r = check(&base, "2.1.0").unwrap().expect("update");
        let mut seen = 0;
        let data = download(&base, &r, &mut |n| seen = n).unwrap();
        assert_eq!(seen, exe.len());

        // swap a *running* program
        let dir = std::env::temp_dir().join(format!("lazyphi-upd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("App.exe");
        std::fs::copy(std::env::var("ComSpec").unwrap(), &target).unwrap();
        let original = std::fs::read(&target).unwrap();
        let mut child = std::process::Command::new(&target).args(["/c", "ping -n 30 127.0.0.1 >nul"]).spawn().unwrap();
        replace_exe(&target, &data).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), exe);
        restore_exe(&target);
        assert_eq!(std::fs::read(&target).unwrap(), original);
        replace_exe(&target, &data).unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        clean_up(&target);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bad_downloads_are_rejected() {
        let good = b"MZ good".to_vec();
        let base = serve(vec![
            ("/latest/download/latest.json", info("9.0.0", &good)),
            ("/download/v9.0.0/LazyPhi.exe", b"MZ evil".to_vec()),
        ]);
        let r = check(&base, "2.1.0").unwrap().unwrap();
        assert!(download(&base, &r, &mut |_| {}).unwrap_err().contains("damaged"));
        let missing = serve(vec![]);
        assert!(check(&missing, "2.1.0").unwrap().is_none());
        assert!(check("http://127.0.0.1:1", "2.1.0").is_err());
    }

    /// Real download from GitHub (redirects, TLS, proxy).
    #[test]
    #[ignore]
    fn github() {
        let r = Release {
            version: "2.0.0".into(),
            sha256: "070263bba0d5f163e05e8bdad9e97093b6f6cc9a5e54192b781964c527d9e709".into(),
            size: 5_668_352,
        };
        download(RELEASES, &r, &mut |_| {}).unwrap();
        assert!(check(RELEASES, "999.0.0").unwrap().is_none());
    }
}
