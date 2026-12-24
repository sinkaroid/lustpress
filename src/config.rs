use std::env;
use std::fmt;
use std::net::SocketAddr;

#[derive(Clone)]
pub struct Config {
    pub port: u16,
    pub lustpress_graphql: bool,
    pub lustpress_auth: Option<String>,
    pub redis_url: Option<String>,
    pub expire_cache_hours: u64,
    pub user_agent: String,
    pub cache_max_capacity: u64,
    pub cache_max_bytes: u64,
    pub upstream_connect_timeout_secs: u64,
    pub upstream_timeout_secs: u64,
    pub rate_limit_enabled: bool,
    pub trusted_proxy_header: Option<String>,
    pub log_level: String,
    pub log_client_info: bool,
    pub enable_debug_log: bool,
    pub malloc_trim: bool,
    pub cache_compress: bool,
    pub proxy_url: Option<String>,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("port", &self.port)
            .field("lustpress_graphql", &self.lustpress_graphql)
            .field(
                "lustpress_auth",
                &self.lustpress_auth.as_ref().map(|_| "***"),
            )
            .field("redis_url", &self.redis_url)
            .field("expire_cache_hours", &self.expire_cache_hours)
            .field("user_agent", &self.user_agent)
            .field("cache_max_capacity", &self.cache_max_capacity)
            .field("cache_max_bytes", &self.cache_max_bytes)
            .field(
                "upstream_connect_timeout_secs",
                &self.upstream_connect_timeout_secs,
            )
            .field("upstream_timeout_secs", &self.upstream_timeout_secs)
            .field("rate_limit_enabled", &self.rate_limit_enabled)
            .field("trusted_proxy_header", &self.trusted_proxy_header)
            .field("log_level", &self.log_level)
            .field("log_client_info", &self.log_client_info)
            .field("enable_debug_log", &self.enable_debug_log)
            .field("malloc_trim", &self.malloc_trim)
            .field("cache_compress", &self.cache_compress)
            .field("proxy_url", &self.proxy_url)
            .finish()
    }
}

fn read_non_empty(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn parse_bool_env(val: &str) -> bool {
    matches!(val.trim().to_ascii_lowercase().as_str(), "true" | "1")
}

fn validate_proxy_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let parsed = url::Url::parse(trimmed)
        .map_err(|_| "Invalid PROXY_URL: must be a valid proxy URL".to_string())?;
    let scheme = parsed.scheme();
    if !matches!(scheme, "http" | "https" | "socks5" | "socks5h") {
        return Err(format!(
            "Invalid PROXY_URL scheme '{scheme}': expected http, https, socks5, or socks5h"
        ));
    }
    if parsed.host_str().is_none() {
        return Err("Invalid PROXY_URL: missing proxy host".to_string());
    }
    Ok(trimmed.to_string())
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let port = match env::var("PORT") {
            Ok(val) => val.trim().parse::<u16>().map_err(|_| {
                format!(
                    "Invalid PORT: '{}' must be a valid port number (1-65535)",
                    val
                )
            })?,
            Err(_) => 3000,
        };

        let lustpress_graphql = match env::var("LUSTPRESS_GRAPHQL") {
            Ok(val) => parse_bool_env(&val),
            Err(_) => false,
        };

        let lustpress_auth = read_non_empty("LUSTPRESS_AUTH");

        let redis_url = read_non_empty("REDIS_URL");

        let expire_cache_hours = match env::var("EXPIRE_CACHE") {
            Ok(val) => val.trim().parse::<u64>().map_err(|_| {
                format!("Invalid EXPIRE_CACHE: '{}' must be a positive integer", val)
            })?,
            Err(_) => 1,
        };

        let user_agent = env::var("USER_AGENT")
            .unwrap_or_else(|_| format!("lustpress/{}", env!("CARGO_PKG_VERSION")));

        let cache_max_bytes = match env::var("CACHE_MAX_BYTES") {
            Ok(val) => val
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("Invalid CACHE_MAX_BYTES: '{}' must be an integer", val))?,
            Err(_) => match env::var("CACHE_MAX_MB") {
                Ok(val) => {
                    let mb = val.trim().parse::<u64>().map_err(|_| {
                        format!("Invalid CACHE_MAX_MB: '{}' must be an integer", val)
                    })?;
                    mb * 1024 * 1024
                }
                Err(_) => 16 * 1024 * 1024, // Bounded to 16 MiB max byte-budget (PRD P1-2 / P1-4, Issue N2)
            },
        };

        let cache_max_capacity =
            match env::var("CACHE_MAX_ENTRIES").or_else(|_| env::var("CACHE_MAX_CAPACITY")) {
                Ok(val) => {
                    let parsed = val.trim().parse::<u64>().map_err(|_| {
                        format!("Invalid CACHE_MAX_ENTRIES: '{}' must be an integer", val)
                    })?;
                    parsed.min(5000)
                }
                Err(_) => 1000,
            };

        let upstream_connect_timeout_secs = match env::var("UPSTREAM_CONNECT_TIMEOUT_SECS") {
            Ok(val) => val
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("Invalid UPSTREAM_CONNECT_TIMEOUT_SECS: '{}'", val))?,
            Err(_) => 5,
        };

        let upstream_timeout_secs = match env::var("UPSTREAM_TIMEOUT_SECS") {
            Ok(val) => val
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("Invalid UPSTREAM_TIMEOUT_SECS: '{}'", val))?,
            Err(_) => 15,
        };

        let rate_limit_enabled = match env::var("RATE_LIMIT_ENABLED") {
            Ok(val) => val.trim().to_lowercase() == "true",
            Err(_) => false,
        };

        let trusted_proxy_header = read_non_empty("TRUSTED_PROXY_HEADER");

        let enable_debug_log = match env::var("ENABLE_DEBUG_LOG") {
            Ok(val) => val.trim().to_lowercase() == "true",
            Err(_) => false,
        };

        let log_level = if enable_debug_log {
            "debug".to_string()
        } else {
            env::var("LOG_LEVEL").unwrap_or_else(|_| "info".to_string())
        };

        let log_client_info = match env::var("LOG_CLIENT_INFO") {
            Ok(val) => parse_bool_env(&val),
            Err(_) => false,
        };

        let malloc_trim = match env::var("MALLOC_TRIM") {
            Ok(val) => parse_bool_env(&val),
            Err(_) => false,
        };

        let cache_compress = match env::var("CACHE_COMPRESS") {
            Ok(val) => parse_bool_env(&val),
            Err(_) => false,
        };

        let proxy_url = match env::var("PROXY_URL") {
            Ok(val) if !val.trim().is_empty() => Some(validate_proxy_url(&val)?),
            _ => None,
        };

        Ok(Self {
            port,
            lustpress_graphql,
            lustpress_auth,
            redis_url,
            expire_cache_hours,
            user_agent,
            cache_max_capacity,
            cache_max_bytes,
            upstream_connect_timeout_secs,
            upstream_timeout_secs,
            rate_limit_enabled,
            trusted_proxy_header,
            log_level,
            log_client_info,
            enable_debug_log,
            malloc_trim,
            cache_compress,
            proxy_url,
        })
    }

    pub fn bind_addr(&self) -> SocketAddr {
        SocketAddr::from(([0, 0, 0, 0], self.port))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        temp_env::with_vars(
            [
                ("PORT", None::<&str>),
                ("LUSTPRESS_GRAPHQL", None::<&str>),
                ("LUSTPRESS_AUTH", None::<&str>),
                ("ENABLE_DEBUG_LOG", None::<&str>),
                ("USER_AGENT", None::<&str>),
                ("MALLOC_TRIM", None::<&str>),
                ("CACHE_COMPRESS", None::<&str>),
                ("PROXY_URL", None::<&str>),
            ],
            || {
                let config = Config::from_env().unwrap();
                assert_eq!(config.port, 3000);
                assert!(!config.lustpress_graphql);
                assert!(config.lustpress_auth.is_none());
                assert!(!config.enable_debug_log);
                assert!(!config.malloc_trim);
                assert!(!config.cache_compress);
                assert!(config.proxy_url.is_none());
                assert_eq!(config.expire_cache_hours, 1);
                assert_eq!(config.cache_max_capacity, 1000);
                assert_eq!(config.cache_max_bytes, 16 * 1024 * 1024);
                let expected = format!("lustpress/{}", env!("CARGO_PKG_VERSION"));
                assert_eq!(config.user_agent, expected);
            },
        );
    }

    #[test]
    fn test_custom_user_agent() {
        temp_env::with_var("USER_AGENT", Some("lustpress-custom/1.0.0"), || {
            let config = Config::from_env().unwrap();
            assert_eq!(config.user_agent, "lustpress-custom/1.0.0");
        });
    }

    #[test]
    fn test_opt_in_tuning_flags() {
        temp_env::with_vars(
            [
                ("MALLOC_TRIM", Some("true")),
                ("CACHE_COMPRESS", Some("1")),
                ("LUSTPRESS_GRAPHQL", Some("1")),
            ],
            || {
                let config = Config::from_env().unwrap();
                assert!(config.malloc_trim);
                assert!(config.cache_compress);
                assert!(config.lustpress_graphql);
            },
        );
        assert!(parse_bool_env(" TRUE "));
        assert!(parse_bool_env("1"));
        assert!(!parse_bool_env("false"));
        assert!(!parse_bool_env("0"));
    }

    #[test]
    fn test_proxy_url_validation() {
        temp_env::with_var(
            "PROXY_URL",
            Some("http://user:pass@203.0.113.10:8080"),
            || {
                let config = Config::from_env().unwrap();
                assert_eq!(
                    config.proxy_url.as_deref(),
                    Some("http://user:pass@203.0.113.10:8080")
                );
            },
        );
        temp_env::with_var(
            "PROXY_URL",
            Some("socks5h://proxy.example.com:1080"),
            || {
                let config = Config::from_env().unwrap();
                assert_eq!(
                    config.proxy_url.as_deref(),
                    Some("socks5h://proxy.example.com:1080")
                );
            },
        );
        temp_env::with_var("PROXY_URL", Some("   "), || {
            let config = Config::from_env().unwrap();
            assert!(config.proxy_url.is_none());
        });
        temp_env::with_var("PROXY_URL", Some("ftp://invalid:21"), || {
            assert!(Config::from_env().is_err());
        });
        temp_env::with_var("PROXY_URL", Some("not-a-valid-url"), || {
            assert!(Config::from_env().is_err());
        });
    }

    #[test]
    fn test_lustpress_auth_parsing_and_debug_masking() {
        temp_env::with_var("LUSTPRESS_AUTH", Some("   "), || {
            let config = Config::from_env().unwrap();
            assert!(config.lustpress_auth.is_none());
            let dbg = format!("{config:?}");
            assert!(dbg.contains("lustpress_auth: None"));
        });

        let secret = "my_secret_lp_key";
        temp_env::with_var("LUSTPRESS_AUTH", Some(" my_secret_lp_key "), || {
            let config = Config::from_env().unwrap();
            assert_eq!(config.lustpress_auth.as_deref(), Some(secret));
            let dbg = format!("{config:?}");
            assert!(dbg.contains(r#"lustpress_auth: Some("***")"#));
            assert!(!dbg.contains(secret));
        });
    }
}
