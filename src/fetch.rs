use crate::cache::CacheService;
use crate::error::AppError;
use regex::Regex;
use reqwest::StatusCode;
use reqwest::header::{
    ACCEPT, ACCEPT_LANGUAGE, COOKIE, HeaderMap, HeaderValue, REFERER, USER_AGENT,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

const PROXY_COOLDOWN_SECS: u64 = 60;

pub const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

pub fn least_factor(n: i64) -> i64 {
    if n <= 1 {
        return 1;
    }
    if n % 2 == 0 {
        return 2;
    }
    if n % 3 == 0 {
        return 3;
    }
    if n % 5 == 0 {
        return 5;
    }
    let m = (n as f64).sqrt() as i64;
    let mut i = 7;
    while i <= m {
        if n % i == 0 {
            return i;
        }
        if n % (i + 4) == 0 {
            return i + 4;
        }
        if n % (i + 6) == 0 {
            return i + 6;
        }
        if n % (i + 10) == 0 {
            return i + 10;
        }
        if n % (i + 12) == 0 {
            return i + 12;
        }
        if n % (i + 16) == 0 {
            return i + 16;
        }
        if n % (i + 22) == 0 {
            return i + 22;
        }
        if n % (i + 24) == 0 {
            return i + 24;
        }
        i += 30;
    }
    n
}

use std::sync::LazyLock;

static RE_COMMENT: LazyLock<Regex> = LazyLock::new(|| match Regex::new(r"/\*[\s\S]*?\*/") {
    Ok(r) => r,
    Err(e) => panic!("Invalid regex: {e}"),
});
static RE_P: LazyLock<Regex> = LazyLock::new(|| match Regex::new(r"var p=(\d+);") {
    Ok(r) => r,
    Err(e) => panic!("Invalid regex: {e}"),
});
static RE_S: LazyLock<Regex> = LazyLock::new(|| match Regex::new(r"var s=(\d+);") {
    Ok(r) => r,
    Err(e) => panic!("Invalid regex: {e}"),
});
static RE_EXTRA: LazyLock<Regex> = LazyLock::new(|| {
    match Regex::new(r#"document\.cookie="KEY="\+n\+"\*"\+p/n\+":(?:\+s\+:|")(\d+):1"#) {
        Ok(r) => r,
        Err(e) => panic!("Invalid regex: {e}"),
    }
});
static RE_EXTRA2: LazyLock<Regex> = LazyLock::new(|| match Regex::new(r#":(\d+):1;path=/;"#) {
    Ok(r) => r,
    Err(e) => panic!("Invalid regex: {e}"),
});
static RE_GO: LazyLock<Regex> =
    LazyLock::new(
        || match Regex::new(r"function go\(\)\s*\{([\s\S]+?)n=leastFactor\(p\);") {
            Ok(r) => r,
            Err(e) => panic!("Invalid regex: {e}"),
        },
    );
static RE_IFELSE: LazyLock<Regex> = LazyLock::new(|| {
    match Regex::new(r"if\(\(s>>(\d+)\)&1\)p(\+|-)=(\d+)\*(\d+);elsep(\+|-)=(\d+)\*(\d+);") {
        Ok(r) => r,
        Err(e) => panic!("Invalid regex: {e}"),
    }
});
static RE_ADJ: LazyLock<Regex> = LazyLock::new(|| match Regex::new(r"p(\+|-)=(\d+);") {
    Ok(r) => r,
    Err(e) => panic!("Invalid regex: {e}"),
});

pub fn solve_ph_challenge(html: &str) -> Result<String, String> {
    // Only isolate the script tag containing leastFactor (~1-2 KB), avoid cloning the entire 2 MB HTML
    let target_block = if let Some(pos) = html.find("leastFactor") {
        let start = html[..pos]
            .rfind("<script")
            .unwrap_or(pos.saturating_sub(1000));
        let end = html[pos..]
            .find("</script>")
            .map(|p| pos + p + 9)
            .unwrap_or_else(|| (pos + 2000).min(html.len()));
        &html[start..end]
    } else {
        html
    };

    let clean = RE_COMMENT.replace_all(target_block, "");

    let p_cap = RE_P
        .captures(&clean)
        .ok_or("Challenge variable p not found")?;
    let s_cap = RE_S
        .captures(&clean)
        .ok_or("Challenge variable s not found")?;

    let mut p: i64 = p_cap[1]
        .parse()
        .map_err(|e: std::num::ParseIntError| e.to_string())?;
    if !(0..=100_000_000_000).contains(&p) {
        return Err(format!("Challenge parameter p={p} exceeds safety limit"));
    }
    let s: i64 = s_cap[1]
        .parse()
        .map_err(|e: std::num::ParseIntError| e.to_string())?;

    let extra = if let Some(cap) = RE_EXTRA.captures(&clean) {
        cap[1].to_string()
    } else {
        RE_EXTRA2
            .captures(&clean)
            .map(|c| c[1].to_string())
            .unwrap_or_else(|| "1".to_string())
    };

    if let Some(go_cap) = RE_GO.captures(&clean) {
        let body = go_cap[1].replace(|c: char| c.is_whitespace(), "");

        let mut body_without_ifs = body.clone();
        for cap in RE_IFELSE.captures_iter(&body) {
            let shift: u32 = cap[1].parse().unwrap_or(0);
            let cond = ((s >> shift) & 1) != 0;
            if cond {
                let sign = &cap[2];
                let v1: i64 = cap[3].parse().unwrap_or(0);
                let v2: i64 = cap[4].parse().unwrap_or(0);
                let val = v1 * v2;
                if sign == "+" {
                    p += val;
                } else {
                    p -= val;
                }
            } else {
                let sign = &cap[5];
                let v1: i64 = cap[6].parse().unwrap_or(0);
                let v2: i64 = cap[7].parse().unwrap_or(0);
                let val = v1 * v2;
                if sign == "+" {
                    p += val;
                } else {
                    p -= val;
                }
            }
            body_without_ifs = body_without_ifs.replace(&cap[0], "");
        }

        for cap in RE_ADJ.captures_iter(&body_without_ifs) {
            let sign = &cap[1];
            let val: i64 = cap[2].parse().unwrap_or(0);
            if sign == "+" {
                p += val;
            } else {
                p -= val;
            }
        }
    }

    let n = least_factor(p);
    if n == 0 {
        return Err("leastFactor produced 0".into());
    }
    Ok(format!("KEY={}*{}:{}:{}:1", n, p / n, s, extra))
}

/// Zero-allocation byte-window scan for PornHub's `leastFactor` JS challenge.
pub(crate) fn has_ph_challenge(bytes: &[u8]) -> bool {
    bytes.windows(11).any(|w| w == b"leastFactor")
}

#[derive(Clone)]
pub struct FetchService {
    client: reqwest::Client,
    proxy_client: Option<reqwest::Client>,
    proxy_cooldown_until: Arc<AtomicU64>,
    proxy_tripped: Arc<AtomicBool>,
    cache: CacheService,
    ph_cookies: Arc<RwLock<Option<(String, Instant)>>>,
    default_ua: String,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl FetchService {
    pub fn new(
        client: reqwest::Client,
        proxy_client: Option<reqwest::Client>,
        cache: CacheService,
        default_ua: String,
    ) -> Self {
        Self {
            client,
            proxy_client,
            proxy_cooldown_until: Arc::new(AtomicU64::new(0)),
            proxy_tripped: Arc::new(AtomicBool::new(false)),
            cache,
            ph_cookies: Arc::new(RwLock::new(None)),
            default_ua,
        }
    }

    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }

    /// Executes an upstream request through `PROXY_URL` when healthy, automatically falling back
    /// to direct `self.client` with a 60s circuit-breaker cooldown if the proxy fails or returns 407.
    pub async fn send_with_direct_fallback<F>(
        &self,
        build_req: F,
    ) -> Result<reqwest::Response, reqwest::Error>
    where
        F: Fn(&reqwest::Client) -> reqwest::RequestBuilder,
    {
        if let Some(resp) = self.try_send_via_proxy(&build_req).await {
            return Ok(resp);
        }
        build_req(&self.client).send().await
    }

    async fn try_send_via_proxy<F>(&self, build_req: &F) -> Option<reqwest::Response>
    where
        F: Fn(&reqwest::Client) -> reqwest::RequestBuilder,
    {
        let proxy_client = self.proxy_client.as_ref()?;
        let now = now_unix_secs();
        if now < self.proxy_cooldown_until.load(Ordering::Relaxed) {
            return None;
        }

        match build_req(proxy_client).send().await {
            Ok(resp) if resp.status() != StatusCode::PROXY_AUTHENTICATION_REQUIRED => {
                if self.proxy_tripped.swap(false, Ordering::Relaxed) {
                    self.proxy_cooldown_until.store(0, Ordering::Relaxed);
                    info!("Upstream proxy recovered; resuming proxied routing");
                }
                Some(resp)
            }
            Ok(_) => {
                self.trip_proxy_cooldown(now, "proxy returned 407 Proxy Authentication Required");
                None
            }
            Err(err) => {
                self.trip_proxy_cooldown(now, &err.to_string());
                None
            }
        }
    }

    fn trip_proxy_cooldown(&self, now_secs: u64, reason: &str) {
        self.proxy_cooldown_until.store(
            now_secs.saturating_add(PROXY_COOLDOWN_SECS),
            Ordering::Relaxed,
        );
        if !self.proxy_tripped.swap(true, Ordering::Relaxed) {
            warn!(
                "Upstream proxy unavailable ({reason}); falling back to direct HTTP for {PROXY_COOLDOWN_SECS}s"
            );
        }
    }

    #[cfg(test)]
    pub(crate) fn is_proxy_in_cooldown(&self) -> bool {
        self.proxy_tripped.load(Ordering::Relaxed)
            && now_unix_secs() < self.proxy_cooldown_until.load(Ordering::Relaxed)
    }

    pub async fn get_pornhub_cookies(&self) -> Result<String, AppError> {
        // Read lock check
        {
            let guard = self.ph_cookies.read().await;
            if let Some((cookies, _)) = guard
                .as_ref()
                .filter(|(_, t)| t.elapsed() < Duration::from_secs(3600))
            {
                return Ok(cookies.clone());
            }
        }

        // Write lock for single-flight bootstrap
        let mut guard = self.ph_cookies.write().await;
        if let Some((cookies, _)) = guard
            .as_ref()
            .filter(|(_, t)| t.elapsed() < Duration::from_secs(3600))
        {
            return Ok(cookies.clone());
        }

        info!("Bootstrapping PornHub cookies...");
        let base_url = "https://www.pornhub.com/";
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(BROWSER_UA));
        headers.insert(
            ACCEPT,
            HeaderValue::from_static(
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            ),
        );
        headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("en-US,en;q=0.9"));

        let res = self
            .send_with_direct_fallback(|c| c.get(base_url).headers(headers.clone()))
            .await
            .map_err(|e| AppError::Internal(format!("Failed to connect to PornHub: {e}")))?;

        let mut cookie_parts = Vec::new();
        for cookie_header in res.headers().get_all(reqwest::header::SET_COOKIE) {
            if let Some(part) = cookie_header
                .to_str()
                .ok()
                .and_then(|c| c.split(';').next())
            {
                cookie_parts.push(part.to_string());
            }
        }
        let initial_cookies = cookie_parts.join("; ");
        let mut text = String::new();
        let mut stream_res = res;
        while let Ok(Some(chunk)) = stream_res.chunk().await {
            if let Ok(s) = std::str::from_utf8(&chunk) {
                text.push_str(s);
            }
            if text.contains("leastFactor") && text.contains("</script>") {
                break;
            }
            if text.len() >= 65_536 {
                break;
            }
        }
        drop(stream_res);

        let final_cookies = if text.contains("leastFactor") {
            info!("Solving Pornhub Challenge at index...");
            let challenge_cookie = solve_ph_challenge(&text)
                .map_err(|e| AppError::Internal(format!("Failed to solve PH challenge: {e}")))?;
            format!("{}; {}; age_verified=1", initial_cookies, challenge_cookie)
        } else {
            if initial_cookies.is_empty() {
                "age_verified=1".to_string()
            } else {
                format!("{}; age_verified=1", initial_cookies)
            }
        };

        *guard = Some((final_cookies.clone(), Instant::now()));
        Ok(final_cookies)
    }

    /// Fetches raw upstream response bytes (bypassing cache) using zero-copy `Bytes`,
    /// automatically handling PornHub challenge detection and cookie re-authentication.
    pub async fn fetch_raw_uncached(&self, url: &str) -> Result<axum::body::Bytes, AppError> {
        let is_pornhub = url.contains("pornhub.com");
        let ph_cookies = if is_pornhub {
            Some(self.get_pornhub_cookies().await?)
        } else {
            None
        };

        debug!("[FETCH] {url}");
        let res = self
            .send_with_direct_fallback(|c| {
                let req = c.get(url);
                if let Some(ref cookies) = ph_cookies {
                    req.header(USER_AGENT, BROWSER_UA)
                        .header(COOKIE, cookies)
                        .header(REFERER, "https://www.pornhub.com/")
                        .header(
                            ACCEPT,
                            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
                        )
                        .header(ACCEPT_LANGUAGE, "en-US,en;q=0.9")
                } else {
                    req.header(USER_AGENT, &self.default_ua)
                }
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;

        if !res.status().is_success() {
            return Err(AppError::Upstream {
                status: res.status(),
                url: url.to_string(),
            });
        }

        let bytes = res
            .bytes()
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;

        // Check if Pornhub challenge appeared on target video page (zero-allocation byte window check)
        if is_pornhub && has_ph_challenge(&bytes) {
            info!("Pornhub challenge on target page. Re-authenticating...");
            {
                let mut guard = self.ph_cookies.write().await;
                *guard = None;
            }
            let new_cookies = self.get_pornhub_cookies().await?;
            let retry_res = self
                .send_with_direct_fallback(|c| {
                    c.get(url)
                        .header(USER_AGENT, BROWSER_UA)
                        .header(COOKIE, &new_cookies)
                        .header(REFERER, "https://www.pornhub.com/")
                })
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;

            if !retry_res.status().is_success() {
                return Err(AppError::Upstream {
                    status: retry_res.status(),
                    url: url.to_string(),
                });
            }

            return retry_res
                .bytes()
                .await
                .map_err(|e| AppError::Internal(e.to_string()));
        }

        Ok(bytes)
    }

    /// Cache-first parsed response helper storing serialized JSON (`v2:*`) instead of raw HTML,
    /// dropping the raw response buffer before serialization and cache writes.
    pub async fn fetch_parsed<T, F>(
        &self,
        cache_key: &str,
        url: &str,
        parse_fn: F,
    ) -> Result<T, AppError>
    where
        T: serde::Serialize + serde::de::DeserializeOwned,
        F: FnOnce(&[u8]) -> Result<T, AppError>,
    {
        let cacheable = !url.contains("/random") && !cache_key.contains("/random");
        if cacheable
            && let Some(cached) = self.cache.get(cache_key).await
            && let Ok(parsed) = serde_json::from_slice::<T>(&cached)
        {
            return Ok(parsed);
        }

        let raw_bytes = self.fetch_raw_uncached(url).await?;
        let parsed = parse_fn(&raw_bytes)?;
        drop(raw_bytes);

        if cacheable && let Ok(json_bytes) = serde_json::to_vec(&parsed) {
            self.cache.set(cache_key, &json_bytes).await;
        }

        Ok(parsed)
    }

    pub async fn fetch_body(&self, url: &str) -> Result<Vec<u8>, AppError> {
        if let Some(cached) = self.cache.get(url).await {
            return Ok(cached);
        }

        let bytes = self.fetch_raw_uncached(url).await?;
        self.cache.set(url, &bytes).await;
        Ok(bytes.to_vec())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn test_has_ph_challenge_byte_window_and_solver() {
        let normal_html = b"<html><head><title>Makima Gives Denji</title></head><body><div>normal</div></body></html>";
        assert!(!has_ph_challenge(normal_html));

        let challenge_html = r#"
        <html><script type="text/javascript">
        function leastFactor(n){return n;}
        function go(){
            var p=170003;
            var s=2;
            if((s>>1)&1)p+=2*3;else p-=1*1;
            p+=0;
            n=leastFactor(p);
            document.cookie="KEY="+n+"*"+p/n+":"+s+":16777216:1;path=/;";
        }
        </script></html>"#;
        assert!(has_ph_challenge(challenge_html.as_bytes()));
        let cookie = solve_ph_challenge(challenge_html).expect("Should solve challenge");
        assert!(cookie.starts_with("KEY="));
        assert!(cookie.ends_with(":2:16777216:1"));
    }

    #[tokio::test]
    async fn test_dead_proxy_407_trips_cooldown_and_falls_back_to_direct() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let target_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target_addr = target_listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = target_listener.accept().await {
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\ndirect-ok")
                    .await;
            }
        });

        let dead_proxy_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let dead_proxy_addr = dead_proxy_listener.local_addr().unwrap();
        let proxy_hits = Arc::new(AtomicU64::new(0));
        let hits_bg = Arc::clone(&proxy_hits);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = dead_proxy_listener.accept().await {
                hits_bg.fetch_add(1, Ordering::Relaxed);
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(
                        b"HTTP/1.1 407 Proxy Authentication Required\r\nContent-Length: 0\r\n\r\n",
                    )
                    .await;
            }
        });

        let direct = reqwest::Client::builder().build().unwrap();
        let proxy = reqwest::Client::builder()
            .proxy(reqwest::Proxy::all(format!("http://{dead_proxy_addr}")).unwrap())
            .build()
            .unwrap();
        let cache = CacheService::new(4096, 1, None, false).unwrap();
        let fetch = FetchService::new(direct, Some(proxy), cache, "test-ua".to_string());

        // 1. Proxy returns 407 -> trips 60s cooldown and falls back cleanly to direct 200 OK
        let resp1 = fetch
            .send_with_direct_fallback(|c| c.get(format!("http://{target_addr}/")))
            .await
            .unwrap();
        assert_eq!(resp1.status(), StatusCode::OK);
        assert_eq!(resp1.text().await.unwrap(), "direct-ok");
        assert!(fetch.is_proxy_in_cooldown());
        assert_eq!(proxy_hits.load(Ordering::Relaxed), 1);

        // 2. Subsequent request during cooldown skips proxy without hitting it again
        let resp2 = fetch
            .send_with_direct_fallback(|c| c.get(format!("http://{target_addr}/")))
            .await
            .unwrap();
        assert_eq!(resp2.text().await.unwrap(), "direct-ok");
        assert_eq!(proxy_hits.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn test_unreachable_proxy_fallback_and_recovery_after_cooldown() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let target_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target_addr = target_listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = target_listener.accept().await {
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\ndirect-ok")
                    .await;
            }
        });

        // Bind then drop immediately so connections to this port are refused
        let closed_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_addr = closed_listener.local_addr().unwrap();
        drop(closed_listener);

        let direct = reqwest::Client::builder().build().unwrap();
        let dead_proxy = reqwest::Client::builder()
            .proxy(reqwest::Proxy::all(format!("http://{closed_addr}")).unwrap())
            .build()
            .unwrap();
        let cache = CacheService::new(4096, 1, None, false).unwrap();
        let fetch = FetchService::new(
            direct.clone(),
            Some(dead_proxy),
            cache.clone(),
            "test-ua".to_string(),
        );

        let resp = fetch
            .send_with_direct_fallback(|c| c.get(format!("http://{target_addr}/")))
            .await
            .unwrap();
        assert_eq!(resp.text().await.unwrap(), "direct-ok");
        assert!(fetch.is_proxy_in_cooldown());

        // Recovery test with a healthy proxy and expired cooldown
        let live_proxy_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let live_proxy_addr = live_proxy_listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = live_proxy_listener.accept().await {
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nvia-proxy")
                    .await;
            }
        });

        let live_proxy = reqwest::Client::builder()
            .proxy(reqwest::Proxy::all(format!("http://{live_proxy_addr}")).unwrap())
            .build()
            .unwrap();
        let recovered_fetch =
            FetchService::new(direct, Some(live_proxy), cache, "test-ua".to_string());
        recovered_fetch.trip_proxy_cooldown(0, "simulated expired cooldown");
        assert!(!recovered_fetch.is_proxy_in_cooldown());

        let resp_rec = recovered_fetch
            .send_with_direct_fallback(|c| c.get(format!("http://{target_addr}/")))
            .await
            .unwrap();
        assert_eq!(resp_rec.text().await.unwrap(), "via-proxy");
        assert!(!recovered_fetch.is_proxy_in_cooldown());
    }

    #[tokio::test]
    async fn test_upstream_403_via_proxy_does_not_trip_cooldown() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let proxy_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_addr = proxy_listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = proxy_listener.accept().await {
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
                    .await;
            }
        });

        let direct = reqwest::Client::builder().build().unwrap();
        let proxy = reqwest::Client::builder()
            .proxy(reqwest::Proxy::all(format!("http://{proxy_addr}")).unwrap())
            .build()
            .unwrap();
        let cache = CacheService::new(4096, 1, None, false).unwrap();
        let fetch = FetchService::new(direct, Some(proxy), cache, "test-ua".to_string());

        let resp = fetch
            .send_with_direct_fallback(|c| c.get("http://example.com/"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        assert!(!fetch.is_proxy_in_cooldown());
    }

    #[tokio::test]
    async fn test_fetch_parsed_caches_json_isolates_keys_and_skips_random() {
        use std::sync::atomic::AtomicUsize;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct VideoOut {
            kind: String,
            raw: String,
        }

        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct ListOut {
            items: Vec<String>,
        }

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_bg = Arc::clone(&hits);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                hits_bg.fetch_add(1, Ordering::Relaxed);
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n<html>ok!>")
                    .await;
            }
        });

        let direct = reqwest::Client::builder().build().unwrap();
        let cache = CacheService::new(64 * 1024, 1, None, false).unwrap();
        let fetch = FetchService::new(direct, None, cache, "test-ua".to_string());

        let watch_url = format!("http://{addr}/watch/123");
        let video_key = format!("v2:video:{watch_url}");
        let list_key = format!("v2:list:{watch_url}");

        let parse_count = Arc::new(AtomicUsize::new(0));

        // 1. Cold fetch for VideoOut -> 1 HTTP + 1 parse
        let pc = Arc::clone(&parse_count);
        let v1: VideoOut = fetch
            .fetch_parsed(&video_key, &watch_url, move |b| {
                pc.fetch_add(1, Ordering::Relaxed);
                Ok(VideoOut {
                    kind: "video".to_string(),
                    raw: String::from_utf8_lossy(b).into_owned(),
                })
            })
            .await
            .unwrap();
        assert_eq!(v1.raw, "<html>ok!>");
        assert_eq!(hits.load(Ordering::Relaxed), 1);
        assert_eq!(parse_count.load(Ordering::Relaxed), 1);

        // 2. Warm cache hit for VideoOut -> 0 extra HTTP and 0 extra parse!
        let pc2 = Arc::clone(&parse_count);
        let v2: VideoOut = fetch
            .fetch_parsed(&video_key, &watch_url, move |_| {
                pc2.fetch_add(1, Ordering::Relaxed);
                Err(AppError::Internal("should not re-parse on hit".to_string()))
            })
            .await
            .unwrap();
        assert_eq!(v1, v2);
        assert_eq!(hits.load(Ordering::Relaxed), 1);
        assert_eq!(parse_count.load(Ordering::Relaxed), 1);

        // 3. Separate namespace v2:list on identical URL must NOT collide with v2:video
        let pc3 = Arc::clone(&parse_count);
        let l1: ListOut = fetch
            .fetch_parsed(&list_key, &watch_url, move |b| {
                pc3.fetch_add(1, Ordering::Relaxed);
                Ok(ListOut {
                    items: vec![String::from_utf8_lossy(b).into_owned()],
                })
            })
            .await
            .unwrap();
        assert_eq!(l1.items, vec!["<html>ok!>"]);
        assert_eq!(hits.load(Ordering::Relaxed), 2);
        assert_eq!(parse_count.load(Ordering::Relaxed), 2);

        // 4. /random URL never hits cache
        let random_url = format!("http://{addr}/random");
        let random_key = format!("v2:video:{random_url}");
        for expected in 3..=4 {
            let pcr = Arc::clone(&parse_count);
            let _: VideoOut = fetch
                .fetch_parsed(&random_key, &random_url, move |b| {
                    pcr.fetch_add(1, Ordering::Relaxed);
                    Ok(VideoOut {
                        kind: "random".to_string(),
                        raw: String::from_utf8_lossy(b).into_owned(),
                    })
                })
                .await
                .unwrap();
            assert_eq!(hits.load(Ordering::Relaxed), expected);
            assert_eq!(parse_count.load(Ordering::Relaxed), expected);
        }
    }
}
