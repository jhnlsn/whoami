use super::*;
use http_body_util::BodyExt;

async fn get(path: &str) -> (StatusCode, HeaderMap, String) {
    let request = Request::get(path)
        .header("User-Agent", "<test> & {HEADERS}")
        .header("Authorization", "private-value")
        .header("Proxy-Authorization", "private-value")
        .header("Cookie", "id=private-value")
        .header("X-Api-Key", "private-value")
        .header("X-Auth-Token", "private-value")
        .header("X-Example", "visible")
        .body(())
        .unwrap();
    let response = handle_request(request, "127.0.0.1:5000".parse().unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    let body = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        String::from_utf8(body.to_vec()).unwrap(),
    )
}

#[test]
fn forwarded_addresses_must_be_valid_ips() {
    let peer = IpAddr::from([127, 0, 0, 1]);
    let mut headers = HeaderMap::new();
    headers.insert("x-forwarded-for", "bogus, 192.0.2.1".parse().unwrap());
    headers.insert("x-real-ip", "invalid".parse().unwrap());
    assert_eq!(client_ip(&headers, peer), peer);
    headers.insert("x-real-ip", "192.0.2.2".parse().unwrap());
    assert_eq!(client_ip(&headers, peer).to_string(), "192.0.2.2");
    headers.insert("x-forwarded-for", "2001:db8::1, 192.0.2.1".parse().unwrap());
    assert_eq!(client_ip(&headers, peer).to_string(), "2001:db8::1");
}

#[tokio::test]
async fn simple_json_only_exposes_ip() {
    for path in [
        "/json",
        "/api?notfull=true",
        "/json?full=10",
        "/json?x=full=1",
    ] {
        let (status, headers, body) = get(path).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["access-control-allow-origin"], "*");
        assert_eq!(body, r#"{"ip":"127.0.0.1"}"#);
    }
}

#[tokio::test]
async fn details_omit_credentials_and_restrict_cors() {
    for path in ["/", "/text", "/api?full=1", "/json?a=b&full=true"] {
        let (status, headers, body) = get(path).await;
        assert_eq!(status, StatusCode::OK);
        assert!(!headers.contains_key("access-control-allow-origin"));
        assert!(body.contains("visible"));
        assert!(!body.contains("private-value"));
        if path == "/" {
            assert!(body.contains("&lt;test&gt; &amp; {HEADERS}"));
            assert!(!body.contains("<test>"));
        } else if path != "/text" {
            let json: serde_json::Value = serde_json::from_str(&body).unwrap();
            assert_eq!(json["headers"]["x-example"], "visible");
            assert_eq!(json["user_agent"], "<test> & {HEADERS}");
        }
    }
}

#[tokio::test]
async fn security_headers_apply_to_all_routes() {
    for path in [
        "/",
        "/api",
        "/json?full=true",
        "/text",
        "/health",
        "/missing",
    ] {
        let (status, headers, body) = get(path).await;
        assert_eq!(headers["cache-control"], "no-store");
        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert_eq!(headers["referrer-policy"], "no-referrer");
        assert_eq!(headers["x-frame-options"], "DENY");
        assert!(
            headers["content-security-policy"]
                .to_str()
                .unwrap()
                .contains("default-src 'none'")
        );
        if path == "/missing" {
            assert_eq!(status, StatusCode::NOT_FOUND);
        } else if path == "/health" {
            assert_eq!(status, StatusCode::OK);
            assert_eq!(body, "OK");
        }
    }
}
