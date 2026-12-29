use http_body_util::Full;
use hyper::body::Bytes;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{HeaderMap, Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde::Serialize;
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use tokio::net::TcpListener;

#[derive(Serialize)]
struct ClientInfo<'a> {
    ip: IpAddr,
    user_agent: &'a str,
    headers: BTreeMap<&'a str, &'a str>,
}

const HTML_TEMPLATE: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>WhoAmI - Your Connection Info</title>
    <style>
        * {
            margin: 0;
            padding: 0;
            box-sizing: border-box;
        }
        body {
            font-family: 'Segoe UI', Tahoma, Geneva, Verdana, sans-serif;
            background: black;
            min-height: 100vh;
            display: flex;
            justify-content: center;
            align-items: center;
            padding: 20px;
        }
        .container {
            background: white;
            border-radius: 12px;
            box-shadow: 0 20px 60px rgba(0,0,0,0.3);
            max-width: 800px;
            width: 100%;
            padding: 40px;
        }
        h1 {
            color: #333;
            margin-bottom: 10px;
            font-size: 2.5em;
        }
        .subtitle {
            color: #666;
            margin-bottom: 30px;
            font-size: 1.1em;
        }
        .info-card {
            background: #f8f9fa;
            border-left: 4px solid #667eea;
            padding: 20px;
            margin-bottom: 20px;
            border-radius: 4px;
        }
        .info-label {
            color: #667eea;
            font-weight: bold;
            font-size: 0.9em;
            text-transform: uppercase;
            letter-spacing: 1px;
            margin-bottom: 8px;
        }
        .info-value {
            color: #333;
            font-size: 1.2em;
            word-break: break-all;
            font-family: 'Courier New', monospace;
        }
        .headers-section {
            margin-top: 30px;
        }
        .headers-title {
            color: #333;
            font-size: 1.5em;
            margin-bottom: 15px;
            padding-bottom: 10px;
            border-bottom: 2px solid #667eea;
        }
        .header-item {
            background: white;
            padding: 12px;
            margin-bottom: 8px;
            border-radius: 4px;
            border: 1px solid #e0e0e0;
            font-family: 'Courier New', monospace;
            font-size: 0.9em;
        }
        .header-name {
            color: #667eea;
            font-weight: bold;
        }
        .header-value {
            color: #333;
            margin-left: 10px;
        }
        .footer {
            margin-top: 30px;
            padding-top: 20px;
            border-top: 1px solid #e0e0e0;
            text-align: center;
            color: #999;
            font-size: 0.9em;
        }
        .api-links {
            display: flex;
            gap: 10px;
            margin-top: 20px;
            flex-wrap: wrap;
        }
        .api-link {
            background: #667eea;
            color: white;
            padding: 10px 20px;
            border-radius: 6px;
            text-decoration: none;
            font-weight: 500;
            transition: background 0.3s;
        }
        .api-link:hover {
            background: #764ba2;
        }
    </style>
</head>
<body>
    <div class="container">
        <h1>🔍 WhoAmI</h1>
        <p class="subtitle">Your connection information</p>

        <div class="info-card">
            <div class="info-label">IP Address</div>
            <div class="info-value">{IP_ADDRESS}</div>
        </div>

        <div class="info-card">
            <div class="info-label">User Agent</div>
            <div class="info-value">{USER_AGENT}</div>
        </div>

        <div class="headers-section">
            <h2 class="headers-title">Request Headers</h2>
            {HEADERS}
        </div>

        <div class="api-links">
            <a href="/json" class="api-link">JSON API</a>
            <a href="/text" class="api-link">Plain Text</a>
        </div>

        <div class="footer">
            Powered by Rust + Hyper | Ultra-lightweight HTTP service
        </div>
    </div>
</body>
</html>"#;

fn client_ip(headers: &HeaderMap, peer: IpAddr) -> IpAddr {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .and_then(|v| v.trim().parse().ok())
        .or_else(|| headers.get("x-real-ip")?.to_str().ok()?.trim().parse().ok())
        .unwrap_or(peer)
}

fn display_headers(headers: &HeaderMap) -> BTreeMap<&str, &str> {
    headers
        .iter()
        .filter_map(|(name, value)| {
            let key = name.as_str();
            if value.is_sensitive()
                || matches!(
                    key,
                    "cookie"
                        | "set-cookie"
                        | "authorization"
                        | "proxy-authorization"
                        | "cf-access-jwt-assertion"
                        | "cf-access-client-secret"
                )
                || key.ends_with("-token")
                || key.ends_with("-api-key")
                || key == "api-key"
            {
                return None;
            }
            Some((key, value.to_str().ok()?))
        })
        .collect()
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

impl ClientInfo<'_> {
    fn html(&self) -> String {
        // Split first so header text cannot introduce another template slot.
        let (prefix, suffix) = HTML_TEMPLATE.split_once("{HEADERS}").unwrap();
        let mut html = prefix
            .replace("{IP_ADDRESS}", &self.ip.to_string())
            .replace("{USER_AGENT}", &html_escape(self.user_agent));
        for (name, value) in &self.headers {
            html.push_str(&format!(
                r#"<div class="header-item"><span class="header-name">{}</span><span class="header-value">{}</span></div>"#,
                html_escape(name), html_escape(value)
            ));
        }
        html.push_str(suffix);
        html
    }

    fn text(&self) -> String {
        let mut text = format!(
            "Client IP: {}\nUser-Agent: {}\n\nRequest Headers:\n",
            self.ip, self.user_agent
        );
        for (name, value) in &self.headers {
            text.push_str(&format!("  {name}: {value}\n"));
        }
        text
    }
}

async fn handle_request<B>(
    req: Request<B>,
    peer_addr: SocketAddr,
) -> Result<Response<Full<Bytes>>, Infallible> {
    let ip = client_ip(req.headers(), peer_addr.ip());
    let user_agent = req
        .headers()
        .get("user-agent")
        .and_then(|ua| ua.to_str().ok())
        .unwrap_or("Unknown");
    let details = || ClientInfo {
        ip,
        user_agent,
        headers: display_headers(req.headers()),
    };
    let mut response = Response::builder()
        .header("cache-control", "no-store")
        .header("x-content-type-options", "nosniff")
        .header("referrer-policy", "no-referrer")
        .header("x-frame-options", "DENY")
        .header("content-security-policy", "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'");

    let (content_type, body) = match (req.method(), req.uri().path()) {
        (&Method::GET, "/") => ("text/html; charset=utf-8", Bytes::from(details().html())),
        (&Method::GET, "/json" | "/api") => {
            let full = req
                .uri()
                .query()
                .unwrap_or("")
                .split('&')
                .any(|pair| matches!(pair, "full=true" | "full=1"));
            let json = if full {
                serde_json::to_vec(&details()).unwrap()
            } else {
                response = response.header("access-control-allow-origin", "*");
                serde_json::to_vec(&serde_json::json!({"ip": ip})).unwrap()
            };
            ("application/json", Bytes::from(json))
        }
        (&Method::GET, "/text") => ("text/plain; charset=utf-8", Bytes::from(details().text())),
        (&Method::GET, "/health") => ("text/plain", Bytes::from_static(b"OK")),
        _ => {
            response = response.status(StatusCode::NOT_FOUND);
            ("text/plain", Bytes::from_static(b"404 Not Found"))
        }
    };
    let response = response
        .header("content-type", content_type)
        .body(Full::new(body))
        .unwrap();

    // Omit query strings, which can contain credentials.
    println!(
        r#"{} - - [{}] "{} {} HTTP/1.1" {} - {:?}"#,
        ip,
        jiff::ZonedDateTime::now().strftime("%d/%b/%Y:%H:%M:%S %z"),
        req.method(),
        req.uri().path(),
        response.status().as_u16(),
        user_agent
    );
    Ok(response)
}

// Get port from environment variable or use default
fn get_port() -> u16 {
    std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = get_port();
    let host = std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".into());
    let addr = SocketAddr::new(host.parse()?, port);

    let listener = TcpListener::bind(addr).await?;
    println!("🚀 WhoAmI server listening on http://{}", addr);
    println!("📍 Endpoints:");
    println!("   GET /              - HTML page");
    println!("   GET /json          - JSON API (IP only)");
    println!("   GET /json?full=true - JSON API (full details)");
    println!("   GET /api           - JSON API (alias)");
    println!("   GET /text          - Plain text");
    println!("   GET /health        - Health check");

    loop {
        let (stream, peer_addr) = listener.accept().await?;
        let io = TokioIo::new(stream);

        tokio::spawn(async move {
            if let Err(err) = http1::Builder::new()
                .timer(TokioTimer::new())
                .header_read_timeout(std::time::Duration::from_secs(15))
                .serve_connection(io, service_fn(move |req| handle_request(req, peer_addr)))
                .await
            {
                eprintln!("Error serving connection: {:?}", err);
            }
        });
    }
}

#[cfg(test)]
mod tests;
