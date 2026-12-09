use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;

fn port() -> u16 {
    std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8000)
}
fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var("DATA_DIR").unwrap_or_else(|_| "/data".to_string()))
}
fn static_dir() -> PathBuf {
    PathBuf::from(std::env::var("STATIC_DIR").unwrap_or_else(|_| "/app/static".to_string()))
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

fn serve_file(stream: &mut TcpStream, path: &Path, ctype: &str) {
    match fs::read(path) {
        Ok(body) => respond(stream, "200 OK", ctype, &body, ""),
        Err(_) => respond(stream, "404 Not Found", "text/plain; charset=utf-8", b"not found", ""),
    }
}

fn data_js() -> Vec<u8> {
    let p = data_dir().join("statement.json");
    match fs::read(&p) {
        Ok(json) => {
            let mut out = b"window.STATEMENT = ".to_vec();
            out.extend_from_slice(&json);
            out.extend_from_slice(b";\n");
            out
        }
        Err(_) => b"window.STATEMENT = {\"generated\":\"\",\"source\":\"no data uploaded\",\"dateRange\":[\"\",\"\"],\"totals\":{\"in\":0,\"out\":0,\"net\":0},\"transactions\":[]};\n".to_vec(),
    }
}

fn handle(mut stream: TcpStream) {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok();
    let mut buf = [0u8; 4096];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let mut it = req.split_whitespace();
    let method = it.next().unwrap_or("");
    let path = it.next().unwrap_or("/");
    if method != "GET" && method != "HEAD" {
        respond(&mut stream, "405 Method Not Allowed", "text/plain; charset=utf-8", b"method not allowed", "");
        return;
    }
    match path {
        "/health" => respond(&mut stream, "200 OK", "text/plain; charset=utf-8", b"ok\n", ""),
        "/data.js" => respond(&mut stream, "200 OK", "application/javascript; charset=utf-8", &data_js(), ""),
        "/statement.json" => serve_file(&mut stream, &data_dir().join("statement.json"), "application/json; charset=utf-8"),
        "/" | "/index.html" | "/app.html" => serve_file(&mut stream, &static_dir().join("app.html"), "text/html; charset=utf-8"),
        _ => respond(&mut stream, "404 Not Found", "text/plain; charset=utf-8", b"not found", ""),
    }
}

fn main() {
    let p = port();
    let listener = TcpListener::bind(("0.0.0.0", p)).expect("bind");
    eprintln!("statement-server listening on 0.0.0.0:{p}");
    for stream in listener.incoming() {
        match stream {
            Ok(s) => { thread::spawn(move || handle(s)); }
            Err(e) => eprintln!("accept error: {e}"),
        }
    }
}
