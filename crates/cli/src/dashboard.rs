use crate::{
    browser_login::BrowserLogin, connections, doctor, verification::Verifications, workspace,
};
use std::{
    fs::File,
    io::{self, Read},
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

const HTML: &str = include_str!("../../../web/index.html");
const CSS: &str = include_str!("../../../web/style.css");
const JS: &str = include_str!("../../../web/app.js");

fn token() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
fn only_header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    let mut it = request
        .headers()
        .iter()
        .filter(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name));
    let first = it.next()?;
    if it.next().is_some() {
        return None;
    }
    Some(first.value.as_str())
}
fn equal_token(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes()
        .zip(b.bytes())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}
fn send(request: Request, status: u16, kind: &str, body: String) {
    let mut resp = Response::from_string(body).with_status_code(StatusCode(status));
    for (name,value) in [
        ("Content-Type",kind),("Cache-Control","no-store"),("X-Content-Type-Options","nosniff"),
        ("Referrer-Policy","no-referrer"),("X-Frame-Options","DENY"),
        ("Content-Security-Policy","default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"),
    ] {
        resp.add_header(Header::from_bytes(name.as_bytes(),value.as_bytes()).expect("constant header"));
    }
    let _ = request.respond(resp);
}
fn error(request: Request, status: u16) {
    send(
        request,
        status,
        "text/plain; charset=utf-8",
        format!("Request rejected ({status})"),
    );
}
pub fn run(port: u16, idle_seconds: u64) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let server = Server::http(("127.0.0.1", port))?;
    let addr = server
        .server_addr()
        .to_ip()
        .ok_or("Could not determine local address")?;
    let host = format!("127.0.0.1:{}", addr.port());
    let origin = format!("http://{host}");
    let secret = token()?;
    println!("Jarforge setup: {origin}/#{}", secret);
    println!("Local-only. Keep this temporary setup link private; Ctrl+C to stop.");
    println!("For a remote device use an authorized SSH forward of this same port: ssh -L {}:127.0.0.1:{} <user>@<device>",addr.port(),addr.port());
    let started = Instant::now();
    let mut activity = started;
    let mut last_refresh = started
        .checked_sub(Duration::from_secs(5))
        .unwrap_or(started);
    let idle = Duration::from_secs(idle_seconds);
    let mut inventory = doctor::snapshot_json();
    let mut login = BrowserLogin::default();
    let mut checks = Verifications::default();
    loop {
        login.tick();
        checks.tick();
        if activity.elapsed() >= idle || started.elapsed() >= Duration::from_secs(3600) {
            println!("Setup session expired.");
            break;
        }
        let Some(request) = server.recv_timeout(Duration::from_millis(250))? else {
            continue;
        };
        if only_header(&request, "Host") != Some(host.as_str()) {
            error(request, 403);
            continue;
        }
        // Reject untrusted Origin even on GET; cross-origin simple requests have no token.
        if request
            .headers()
            .iter()
            .any(|h| h.field.as_str().as_str().eq_ignore_ascii_case("Origin"))
            && only_header(&request, "Origin") != Some(origin.as_str())
        {
            error(request, 403);
            continue;
        }
        match (request.method(), request.url()) {
            (&Method::Get, "/") => send(request, 200, "text/html; charset=utf-8", HTML.into()),
            (&Method::Get, "/style.css") => {
                send(request, 200, "text/css; charset=utf-8", CSS.into())
            }
            (&Method::Get, "/app.js") => send(
                request,
                200,
                "application/javascript; charset=utf-8",
                JS.into(),
            ),
            (&Method::Get, "/api/login/github")
            | (&Method::Post, "/api/login/github/start")
            | (&Method::Post, "/api/login/github/cancel") => {
                if !only_header(&request, "X-Jarforge-Session")
                    .is_some_and(|t| equal_token(t, &secret))
                {
                    error(request, 401);
                    continue;
                }
                if request.method() == &Method::Post
                    && (only_header(&request, "Origin") != Some(origin.as_str())
                        || request.body_length().unwrap_or(1) != 0)
                {
                    error(request, 403);
                    continue;
                }
                activity = Instant::now();
                let result = match request.url() {
                    "/api/login/github/start" => login.start(),
                    "/api/login/github/cancel" => {
                        if login.cancel() {
                            Ok(())
                        } else {
                            Err("not-cancellable")
                        }
                    }
                    _ => Ok(()),
                };
                match result {
                    Ok(()) => send(
                        request,
                        200,
                        "application/json; charset=utf-8",
                        login.snapshot(),
                    ),
                    Err(reason) => send(
                        request,
                        409,
                        "application/json; charset=utf-8",
                        format!("{{\"error\":{}}}", doctor::json_string(reason)),
                    ),
                }
            }
            (method, url)
                if matches!(method, &Method::Get | &Method::Post)
                    && url.starts_with("/api/verify/") =>
            {
                let Some(provider) = url
                    .strip_prefix("/api/verify/")
                    .and_then(connections::Provider::parse)
                else {
                    error(request, 404);
                    continue;
                };
                if !only_header(&request, "X-Jarforge-Session")
                    .is_some_and(|t| equal_token(t, &secret))
                {
                    error(request, 401);
                    continue;
                }
                if request.method() == &Method::Post
                    && (only_header(&request, "Origin") != Some(origin.as_str())
                        || request.body_length().unwrap_or(1) != 0)
                {
                    error(request, 403);
                    continue;
                }
                activity = Instant::now();
                let result = if request.method() == &Method::Post {
                    checks.start(provider)
                } else {
                    Ok(())
                };
                match result {
                    Ok(()) => send(
                        request,
                        200,
                        "application/json; charset=utf-8",
                        checks.snapshot(provider).into(),
                    ),
                    Err(reason) => send(
                        request,
                        409,
                        "application/json; charset=utf-8",
                        format!("{{\"error\":{}}}", doctor::json_string(reason)),
                    ),
                }
            }
            (&Method::Get, "/api/status") | (&Method::Post, "/api/refresh") => {
                if !only_header(&request, "X-Jarforge-Session")
                    .is_some_and(|t| equal_token(t, &secret))
                {
                    error(request, 401);
                    continue;
                }
                if request.method() == &Method::Post {
                    if only_header(&request, "Origin") != Some(origin.as_str())
                        || request.body_length().unwrap_or(1) != 0
                    {
                        error(request, 403);
                        continue;
                    }
                    if last_refresh.elapsed() < Duration::from_secs(2) {
                        error(request, 429);
                        continue;
                    }
                    inventory = doctor::snapshot_json();
                    last_refresh = Instant::now();
                }
                activity = Instant::now();
                send(request,200,"application/json; charset=utf-8",format!("{{\"inventory\":{},\"connections\":{},\"connection_mode\":\"github-browser-preview\",\"workspaces\":{},\"github_login\":{},\"checks\":{}}}",inventory,connections::status_json(),workspace::snapshot_json(),login.snapshot(),checks.all()));
            }
            _ => error(request, 404),
        }
    }
    Ok(())
}
