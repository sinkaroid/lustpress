use crate::cache::CacheService;
use crate::config::Config;
use crate::fetch::FetchService;
use crate::util::sanitize_url_credentials;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::info;

#[derive(Serialize, Clone)]
pub struct GeoServerInfo {
    pub ip: String,
    pub country: String,
    pub region: String,
    pub city: String,
}

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub cache: Arc<CacheService>,
    pub fetch: Arc<FetchService>,
    pub auth_key_digest: Option<[u8; 32]>,
    geo_cache: Arc<RwLock<Option<(String, Instant, Duration)>>>,
}

fn base_client_builder(
    config: &Config,
    headers: reqwest::header::HeaderMap,
) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .default_headers(headers)
        .connect_timeout(Duration::from_secs(config.upstream_connect_timeout_secs))
        .timeout(Duration::from_secs(config.upstream_timeout_secs))
        .redirect(reqwest::redirect::Policy::limited(5))
        .pool_idle_timeout(Duration::from_secs(30))
        .tcp_keepalive(Duration::from_secs(60))
        .gzip(true)
        .deflate(true)
}

impl AppState {
    pub async fn new(config: Config) -> Result<Self, String> {
        let cache = CacheService::new(
            config.cache_max_bytes,
            config.expire_cache_hours,
            config.redis_url.as_deref(),
            config.cache_compress,
        )?;

        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::USER_AGENT,
            reqwest::header::HeaderValue::from_str(&config.user_agent)
                .map_err(|e| e.to_string())?,
        );

        let direct_client = base_client_builder(&config, headers.clone())
            .build()
            .map_err(|e| format!("Failed to initialize reqwest client: {e}"))?;

        let proxy_client = if let Some(ref proxy_url) = config.proxy_url {
            let proxy =
                reqwest::Proxy::all(proxy_url).map_err(|e| format!("Invalid PROXY_URL: {e}"))?;
            let client = base_client_builder(&config, headers)
                .proxy(proxy)
                .build()
                .map_err(|e| format!("Failed to initialize proxy reqwest client: {e}"))?;
            info!(
                "Upstream proxy enabled (direct HTTP fallback on failure): {}",
                sanitize_url_credentials(proxy_url, "proxy://[redacted]")
            );
            Some(client)
        } else {
            None
        };

        let fetch = FetchService::new(
            direct_client,
            proxy_client,
            cache.clone(),
            config.user_agent.clone(),
        );

        let auth_key_digest = config
            .lustpress_auth
            .as_deref()
            .map(|key| Sha256::digest(key.as_bytes()).into());
        if auth_key_digest.is_some() {
            info!("Incoming API auth enabled (LUSTPRESS_AUTH)");
        } else {
            info!("Incoming API auth disabled (default public access)");
        }

        Ok(Self {
            config: Arc::new(config),
            cache: Arc::new(cache),
            fetch: Arc::new(fetch),
            auth_key_digest,
            geo_cache: Arc::new(RwLock::new(None)),
        })
    }

    /// Cache-first Geo IP info (Fixes J1 and N3: 30 min success TTL, 30 sec failure TTL)
    pub async fn get_server_location(&self) -> String {
        #[derive(serde::Deserialize)]
        struct IpWhoResponse {
            city: Option<String>,
            country: Option<String>,
        }

        // 1. Fast read-lock check
        {
            let guard = self.geo_cache.read().await;
            if let Some((loc, ..)) = guard.as_ref().filter(|(_, t, ttl)| t.elapsed() < *ttl) {
                return loc.clone();
            }
        }

        // 2. Fetch outside of any locks to avoid blocking worker threads across .await
        let loc = match self
            .fetch
            .send_with_direct_fallback(|c| {
                c.get("https://ipwho.is/").timeout(Duration::from_secs(5))
            })
            .await
        {
            Ok(resp) => {
                if let Ok(info) = resp.json::<IpWhoResponse>().await {
                    let city = info.city.as_deref().unwrap_or("Unknown");
                    let country = info.country.as_deref().unwrap_or("Unknown");
                    format!("{city}, {country}")
                } else {
                    "Unknown, Unknown".to_string()
                }
            }
            Err(_) => "Unknown, Unknown".to_string(),
        };

        // Short negative TTL for failures (30s) vs success TTL (30 mins) (PRD N3)
        let is_failure = loc == "Unknown, Unknown";
        let ttl = if is_failure {
            Duration::from_secs(30)
        } else {
            Duration::from_secs(1800)
        };

        // 3. Acquire write lock only to store value (double-checked to prevent race overwrite)
        let mut guard = self.geo_cache.write().await;
        if let Some((existing_loc, _, _)) = guard
            .as_ref()
            .filter(|(_, t, existing_ttl)| t.elapsed() < *existing_ttl)
        {
            return existing_loc.clone();
        }

        *guard = Some((loc.clone(), Instant::now(), ttl));
        loc
    }
}
