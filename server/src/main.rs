use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}
fn port() -> u16 {
    std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8000)
}
fn data_dir() -> PathBuf {
    PathBuf::from(env_or("DATA_DIR", "/data"))
}
fn static_dir() -> PathBuf {
    PathBuf::from(env_or("STATIC_DIR", "/app/static"))
}
fn passcode() -> &'static str {
    static P: OnceLock<String> = OnceLock::new();
    P.get_or_init(|| env_or("PASSCODE", ""))
}
fn sessions() -> &'static Mutex<HashSet<String>> {
    static S: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashSet::new()))
}

const COOKIE: &str = "stmt_session";

const LOGIN_PAGE: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Statement — locked</title>
<style>
  :root{--bg:#0b0d12;--panel:#12161e;--line:#242c39;--text:#e9eef5;--muted:#8894a3;--accent:#5b9adf;--out:#e0635f}
  @media (prefers-color-scheme:light){:root{--bg:#f6f7f9;--panel:#fff;--line:#dfe3e9;--text:#1b2430;--muted:#6b7684;--accent:#2f6fd0;--out:#c0392b}}
  *{box-sizing:border-box}
  body{margin:0;min-height:100vh;display:grid;place-items:center;background:var(--bg);color:var(--text);
       font:14px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Helvetica,Arial,sans-serif}
  form{background:var(--panel);border:1px solid var(--line);border-radius:14px;padding:26px 24px;width:min(360px,92vw)}
  h1{font-size:15px;margin:0 0 4px;font-weight:650}
  p{color:var(--muted);font-size:12px;margin:0 0 18px}
  .otp{display:flex;gap:8px}
  .otp input{flex:1 1 0;min-width:0;height:58px;text-align:center;font:600 20px/1 ui-monospace,SFMono-Regular,Menlo,monospace;
             border-radius:10px;border:1px solid var(--line);background:transparent;color:var(--text);padding:0;
             -webkit-text-security:disc}
  .otp input:focus{outline:2px solid var(--accent);outline-offset:1px;border-color:transparent}
  .otp input:not(:placeholder-shown){border-color:var(--accent)}
  button{margin-top:16px;width:100%;padding:11px;border-radius:9px;border:1px solid transparent;background:var(--accent);color:#fff;
         font:inherit;font-weight:600;cursor:pointer;transition:background .15s,color .15s,border-color .15s}
  button:disabled{background:transparent;border-color:var(--line);color:var(--muted);cursor:default}
  .err{color:var(--out);font-size:12px;margin-top:12px}
</style></head><body>
<form id="f" method="post" action="/login" autocomplete="off">
  <h1>Statement explorer</h1>
  <p>Enter the 6-digit passcode.</p>
  <div class="otp" id="otp">
    <input type="password" inputmode="numeric" pattern="[0-9]*" maxlength="1" placeholder=" " aria-label="Digit 1" autofocus>
    <input type="password" inputmode="numeric" pattern="[0-9]*" maxlength="1" placeholder=" " aria-label="Digit 2">
    <input type="password" inputmode="numeric" pattern="[0-9]*" maxlength="1" placeholder=" " aria-label="Digit 3">
    <input type="password" inputmode="numeric" pattern="[0-9]*" maxlength="1" placeholder=" " aria-label="Digit 4">
    <input type="password" inputmode="numeric" pattern="[0-9]*" maxlength="1" placeholder=" " aria-label="Digit 5">
    <input type="password" inputmode="numeric" pattern="[0-9]*" maxlength="1" placeholder=" " aria-label="Digit 6">
  </div>
  <input type="hidden" name="passcode" id="passcode">
  <!--ERR-->
  <button id="go" type="submit" disabled>Unlock</button>
</form>
<script>
  var form = document.getElementById('f');
  var hidden = document.getElementById('passcode');
  var go = document.getElementById('go');
  var boxes = Array.prototype.slice.call(document.querySelectorAll('.otp input'));

  function value(){ return boxes.map(function(b){ return b.value; }).join(''); }
  function sync(){
    hidden.value = value();
    var len = hidden.value.length;
    go.disabled = len !== 6;
    if (len === 6) form.requestSubmit();
  }

  boxes.forEach(function(b, i){
    b.addEventListener('input', function(){
      b.value = b.value.replace(/\D/g, '').slice(-1);
      if (b.value && i < boxes.length - 1) boxes[i + 1].focus();
      sync();
    });
    b.addEventListener('keydown', function(e){
      if (e.key === 'Backspace' && !b.value && i > 0){
        e.preventDefault();
        boxes[i - 1].value = '';
        boxes[i - 1].focus();
        sync();
      } else if (e.key === 'ArrowLeft' && i > 0){ e.preventDefault(); boxes[i - 1].focus(); }
      else if (e.key === 'ArrowRight' && i < boxes.length - 1){ e.preventDefault(); boxes[i + 1].focus(); }
    });
    b.addEventListener('paste', function(e){
      var d = (e.clipboardData || window.clipboardData).getData('text') || '';
      d = d.replace(/\D/g, '');
      if (!d) return;
      e.preventDefault();
      d.slice(0, 6).split('').forEach(function(c, j){ if (boxes[j]) boxes[j].value = c; });
      boxes[Math.max(0, Math.min(d.length, 6) - 1)].focus();
      sync();
    });
  });

  form.addEventListener('submit', function(e){
    if (hidden.value.length !== 6) e.preventDefault();
  });
  window.addEventListener('load', function(){ boxes[0].focus(); });
</script>
</body></html>"#;

fn login_page(error: bool) -> String {
    LOGIN_PAGE.replace("<!--ERR-->", if error { "<div class=\"err\">Wrong passcode.</div>" } else { "" })
}

fn respond(stream: &mut TcpStream, status: &str, ctype: &str, body: &[u8], extra: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n{extra}\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn redirect(stream: &mut TcpStream, to: &str, extra: &str) {
    let body = b"redirecting";
    let head = format!(
        "HTTP/1.1 303 See Other\r\nLocation: {to}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{extra}\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn serve_file(stream: &mut TcpStream, path: &Path, ctype: &str) {
    match fs::read(path) {
        Ok(body) => respond(stream, "200 OK", ctype, &body, ""),
        Err(_) => respond(stream, "404 Not Found", "text/plain; charset=utf-8", b"not found", ""),
    }
}

fn data_js() -> Vec<u8> {
    match fs::read(data_dir().join("statement.json")) {
        Ok(json) => {
            let mut out = b"window.STATEMENT = ".to_vec();
            out.extend_from_slice(&json);
            out.extend_from_slice(b";\n");
            out
        }
        Err(_) => b"window.STATEMENT = {\"generated\":\"\",\"source\":\"no data uploaded\",\"dateRange\":[\"\",\"\"],\"totals\":{\"in\":0,\"out\":0,\"net\":0},\"transactions\":[]};\n".to_vec(),
    }
}

fn random_token() -> String {
    let mut b = [0u8; 16];
    if let Ok(mut f) = fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut b);
    }
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

fn eq_ct(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() { return false; }
    let mut d = 0u8;
    for i in 0..a.len() { d |= a[i] ^ b[i]; }
    d == 0
}

fn session_from(headers: &str) -> Option<String> {
    for line in headers.lines() {
        let low = line.to_ascii_lowercase();
        if let Some(rest) = low.strip_prefix("cookie:") {
            for part in rest.split(';') {
                let p = part.trim();
                if let Some(v) = p.strip_prefix(&format!("{}=", COOKIE)) {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

fn is_authed(headers: &str) -> bool {
    match session_from(headers) {
        Some(s) => sessions().lock().map(|g| g.contains(&s)).unwrap_or(false),
        None => false,
    }
}

fn urldecode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => { out.push(b' '); i += 1; }
            b'%' if i + 2 < b.len() => {
                let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => { out.push(v); i += 3; }
                    Err(_) => { out.push(b'%'); i += 1; }
                }
            }
            c => { out.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn handle(mut stream: TcpStream) {
    stream.set_read_timeout(Some(Duration::from_secs(8))).ok();
    let mut buf: Vec<u8> = Vec::with_capacity(2048);
    let mut chunk = [0u8; 2048];
    let mut header_end = None;
    while buf.len() < 16384 {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    header_end = Some(p + 4);
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let Some(hend) = header_end else { return };
    let head = String::from_utf8_lossy(&buf[..hend]).to_string();
    let mut req_line = head.lines().next().unwrap_or("").split_whitespace();
    let method = req_line.next().unwrap_or("").to_string();
    let path = req_line.next().unwrap_or("/").to_string();

    let locked = !passcode().is_empty();

    // public routes
    if path == "/health" {
        respond(&mut stream, "200 OK", "text/plain; charset=utf-8", b"ok\n", "");
        return;
    }
    if path == "/login" && method == "GET" {
        if is_authed(&head) { redirect(&mut stream, "/", ""); return; }
        let err = path.contains("e=1");
        respond(&mut stream, "200 OK", "text/html; charset=utf-8", login_page(err).as_bytes(), "");
        return;
    }
    if path == "/logout" {
        redirect(&mut stream, "/login", &format!("Set-Cookie: {COOKIE}=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax; Secure\r\n"));
        return;
    }
    if path == "/login" && method == "POST" {
        let clen = head.lines()
            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
            .unwrap_or(0)
            .min(1024);
        let mut body = buf[hend..].to_vec();
        while body.len() < clen {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => body.extend_from_slice(&chunk[..n]),
                Err(_) => break,
            }
        }
        let body = String::from_utf8_lossy(&body).to_string();
        let supplied = body.split('&')
            .find_map(|kv| kv.strip_prefix("passcode="))
            .map(urldecode)
            .unwrap_or_default();
        if locked && eq_ct(&supplied, passcode()) {
            let token = random_token();
            if let Ok(mut g) = sessions().lock() { g.insert(token.clone()); }
            let cookie = format!("Set-Cookie: {COOKIE}={token}; Path=/; Max-Age=604800; HttpOnly; SameSite=Lax; Secure\r\n");
            redirect(&mut stream, "/", &cookie);
        } else {
            thread::sleep(Duration::from_millis(600));
            redirect(&mut stream, "/login?e=1", "");
        }
        return;
    }

    if locked && !is_authed(&head) {
        redirect(&mut stream, "/login", "");
        return;
    }

    match path.as_str() {
        "/data.js" => respond(&mut stream, "200 OK", "application/javascript; charset=utf-8", &data_js(), ""),
        "/statement.json" => serve_file(&mut stream, &data_dir().join("statement.json"), "application/json; charset=utf-8"),
        "/" | "/index.html" | "/app.html" => serve_file(&mut stream, &static_dir().join("app.html"), "text/html; charset=utf-8"),
        _ => respond(&mut stream, "404 Not Found", "text/plain; charset=utf-8", b"not found", ""),
    }
}

fn main() {
    let p = port();
    let listener = TcpListener::bind(("0.0.0.0", p)).expect("bind");
    eprintln!("statement-server on 0.0.0.0:{p} (passcode {})", if passcode().is_empty() { "disabled" } else { "enabled" });
    for stream in listener.incoming() {
        match stream {
            Ok(s) => { thread::spawn(move || handle(s)); }
            Err(e) => eprintln!("accept error: {e}"),
        }
    }
}
