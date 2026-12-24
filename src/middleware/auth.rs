use crate::state::AppState;
use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, HeaderValue, Method, Request, StatusCode, header},
    middleware::Next,
    response::Response,
};
use sha2::{Digest, Sha256};

enum AuthCandidate<'a> {
    Header(&'a str),
    Query(String),
}

fn constant_time_eq_digest(expected: &[u8; 32], candidate: &str) -> bool {
    let actual: [u8; 32] = Sha256::digest(candidate.as_bytes()).into();
    let mut diff = 0u8;
    for (a, b) in expected.iter().zip(actual.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn extract_bearer_token(headers: &HeaderMap) -> Option<&str> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?.trim();
    let (scheme, token) = raw.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let trimmed = token.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn extract_api_key_header(headers: &HeaderMap) -> Option<&str> {
    let trimmed = headers.get("x-api-key")?.to_str().ok()?.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn extract_query_auth(query: Option<&str>) -> Option<String> {
    let raw_query = query?;
    url::form_urlencoded::parse(raw_query.as_bytes())
        .find(|(key, _)| key == "lustpress_auth")
        .map(|(_, val)| val.trim().to_string())
        .filter(|val| !val.is_empty())
}

fn extract_auth_candidate<'a>(
    headers: &'a HeaderMap,
    query: Option<&str>,
) -> Option<AuthCandidate<'a>> {
    if let Some(token) = extract_bearer_token(headers) {
        return Some(AuthCandidate::Header(token));
    }
    if let Some(token) = extract_api_key_header(headers) {
        return Some(AuthCandidate::Header(token));
    }
    extract_query_auth(query).map(AuthCandidate::Query)
}

fn unauthorized_response() -> Response {
    let mut res = Response::new(Body::from(r#"{"success":false,"message":"Unauthorized"}"#));
    *res.status_mut() = StatusCode::UNAUTHORIZED;
    let headers = res.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=UTF-8"),
    );
    headers.insert(
        header::WWW_AUTHENTICATE,
        HeaderValue::from_static(r#"Bearer realm="lustpress""#),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    res
}

pub async fn auth_middleware(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let Some(expected_digest) = state.auth_key_digest else {
        return next.run(req).await;
    };

    if req.method() == Method::OPTIONS {
        return next.run(req).await;
    }

    let used_query_auth = match extract_auth_candidate(req.headers(), req.uri().query()) {
        Some(AuthCandidate::Header(token)) if constant_time_eq_digest(&expected_digest, token) => {
            false
        }
        Some(AuthCandidate::Query(token)) if constant_time_eq_digest(&expected_digest, &token) => {
            true
        }
        _ => return unauthorized_response(),
    };

    let mut res = next.run(req).await;
    if used_query_auth {
        res.headers_mut().insert(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        );
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::routes::create_router;
    use axum::body::to_bytes;
    use axum::http::Request as HttpRequest;
    use tower::ServiceExt;
    use tower_http::cors::CorsLayer;

    async fn build_test_app(auth_key: Option<&str>) -> axum::Router {
        let mut cfg = temp_env::with_var("LUSTPRESS_AUTH", auth_key, || {
            Config::from_env().expect("config from env")
        });
        cfg.redis_url = None;
        cfg.lustpress_graphql = true;
        let state = AppState::new(cfg).await.expect("app state");
        create_router(state).layer(CorsLayer::permissive())
    }

    async fn assert_unauthorized(res: Response, label: &str, failures: &mut Vec<String>) {
        if res.status() != StatusCode::UNAUTHORIZED {
            failures.push(format!("{label}: expected 401, got {}", res.status()));
            return;
        }
        let www_auth = res
            .headers()
            .get(header::WWW_AUTHENTICATE)
            .and_then(|v| v.to_str().ok());
        if www_auth != Some(r#"Bearer realm="lustpress""#) {
            failures.push(format!("{label}: bad WWW-Authenticate: {www_auth:?}"));
        }
        let rp = res
            .headers()
            .get(header::REFERRER_POLICY)
            .and_then(|v| v.to_str().ok());
        if rp != Some("no-referrer") {
            failures.push(format!("{label}: bad Referrer-Policy: {rp:?}"));
        }
        let body = to_bytes(res.into_body(), 4096)
            .await
            .expect("401 body bytes");
        if body.as_ref() != br#"{"success":false,"message":"Unauthorized"}"# {
            failures.push(format!(
                "{label}: bad body: {}",
                String::from_utf8_lossy(&body)
            ));
        }
    }

    #[tokio::test]
    async fn test_optional_lustpress_auth_real_routes() {
        let mut failures = Vec::new();

        // Mode 1: Auth disabled (default / unset)
        let no_auth_app = build_test_app(None).await;
        for path in ["/", "/metrics", "/docs", "/docs/json"] {
            let res = no_auth_app
                .clone()
                .oneshot(
                    HttpRequest::builder()
                        .uri(path)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            if res.status() != StatusCode::OK {
                failures.push(format!("noauth GET {path}: got {}", res.status()));
            }
        }
        let preflight_off = no_auth_app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method(Method::OPTIONS)
                    .uri("/graphql")
                    .header(header::ORIGIN, "https://sinkaroid.github.io")
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        if !matches!(
            preflight_off.status(),
            StatusCode::OK | StatusCode::NO_CONTENT
        ) || preflight_off
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none()
        {
            failures.push(format!(
                "noauth OPTIONS /graphql: status={} acao={:?}",
                preflight_off.status(),
                preflight_off
                    .headers()
                    .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            ));
        }
        let gql_off = no_auth_app
            .oneshot(
                HttpRequest::builder()
                    .method(Method::POST)
                    .uri("/graphql")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"query":"{ __typename }"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        if gql_off.status() != StatusCode::OK {
            failures.push(format!("noauth POST /graphql: got {}", gql_off.status()));
        }

        // Mode 2: Auth enabled (whitespace tested in config.rs)
        let secret = "test_secret_key";
        let auth_app = build_test_app(Some(secret)).await;

        for path in ["/", "/metrics", "/docs", "/docs/json"] {
            let res = auth_app
                .clone()
                .oneshot(
                    HttpRequest::builder()
                        .uri(path)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            if res.status() != StatusCode::OK {
                failures.push(format!("auth public GET {path}: got {}", res.status()));
            }
        }

        let preflight_on = auth_app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method(Method::OPTIONS)
                    .uri("/graphql")
                    .header(header::ORIGIN, "https://sinkaroid.github.io")
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        if !matches!(
            preflight_on.status(),
            StatusCode::OK | StatusCode::NO_CONTENT
        ) || preflight_on
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none()
        {
            failures.push(format!(
                "auth OPTIONS /graphql: status={} acao={:?}",
                preflight_on.status(),
                preflight_on
                    .headers()
                    .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            ));
        }

        // Missing credentials on real provider REST routes & GraphQL
        for path in [
            "/eporner/get?id=QA9SDiaykxh",
            "/pornhub/search?key=amateur",
            "/graphql?query=%7B__typename%7D",
        ] {
            let res = auth_app
                .clone()
                .oneshot(
                    HttpRequest::builder()
                        .uri(path)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_unauthorized(res, &format!("missing {path}"), &mut failures).await;
        }
        let gql_missing = auth_app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method(Method::POST)
                    .uri("/graphql")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"query":"{ __typename }"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_unauthorized(gql_missing, "missing POST /graphql", &mut failures).await;

        // Wrong credentials across all 3 transports
        let wrong_bearer = auth_app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .uri("/eporner/get?id=QA9SDiaykxh")
                    .header(header::AUTHORIZATION, "Bearer wrong_key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_unauthorized(wrong_bearer, "wrong bearer", &mut failures).await;

        let wrong_xapi = auth_app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .uri("/pornhub/search?key=amateur")
                    .header("x-api-key", "wrong_key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_unauthorized(wrong_xapi, "wrong X-API-Key", &mut failures).await;

        let wrong_query = auth_app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .uri("/graphql?query=%7B__typename%7D&lustpress_auth=wrong_key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_unauthorized(wrong_query, "wrong query", &mut failures).await;

        // No fallthrough: wrong Bearer header + valid query param => 401
        let no_fallthrough = auth_app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .uri(format!(
                        "/graphql?query=%7B__typename%7D&lustpress_auth={secret}"
                    ))
                    .header(header::AUTHORIZATION, "Bearer wrong_key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_unauthorized(
            no_fallthrough,
            "wrong bearer + valid query no fallthrough",
            &mut failures,
        )
        .await;

        // Wrong query param name (?key=...) must not authenticate
        let wrong_param = auth_app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .uri(format!("/pornhub/search?key={secret}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_unauthorized(wrong_param, "wrong param ?key=", &mut failures).await;

        // Valid credentials on GraphQL (zero upstream dependency, deterministic 200)
        let valid_bearer = auth_app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method(Method::POST)
                    .uri("/graphql")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, format!("bearer {secret}"))
                    .body(Body::from(r#"{"query":"{ __typename }"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        if valid_bearer.status() != StatusCode::OK {
            failures.push(format!(
                "valid bearer POST /graphql: got {}",
                valid_bearer.status()
            ));
        }

        let valid_xapi = auth_app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method(Method::POST)
                    .uri("/graphql")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("X-API-Key", secret)
                    .body(Body::from(r#"{"query":"{ __typename }"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        if valid_xapi.status() != StatusCode::OK {
            failures.push(format!(
                "valid X-API-Key POST /graphql: got {}",
                valid_xapi.status()
            ));
        }

        let valid_query = auth_app
            .oneshot(
                HttpRequest::builder()
                    .uri(format!(
                        "/graphql?query=%7B__typename%7D&lustpress_auth={secret}"
                    ))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        if valid_query.status() != StatusCode::OK {
            failures.push(format!(
                "valid query GET /graphql: got {}",
                valid_query.status()
            ));
        }
        if valid_query
            .headers()
            .get(header::REFERRER_POLICY)
            .and_then(|v| v.to_str().ok())
            != Some("no-referrer")
        {
            failures.push("valid query GET /graphql missing Referrer-Policy: no-referrer".into());
        }

        assert!(
            failures.is_empty(),
            "Auth integration failures:\n{}",
            failures.join("\n")
        );
    }
}
