use url::form_urlencoded;

/// Safe URL query encoding (replaces legacy vulnerable spacer)
pub fn encode_query(val: &str) -> String {
    form_urlencoded::byte_serialize(val.as_bytes()).collect()
}

/// Converts seconds to "{m}min, {s}sec" format matching Pornhub legacy output
pub fn second_to_minute(seconds: u64) -> String {
    let m = seconds / 60;
    let s = seconds % 60;
    format!("{}min, {}sec", m, s)
}

/// Format current date in "MM/DD/YYYY, hh:mm:ss AM/PM" to match JS toLocaleString()
pub fn format_locale_date() -> String {
    let now = chrono::Local::now();
    now.format("%m/%d/%Y, %I:%M:%S %p").to_string()
}

/// Release unused glibc allocator heap pages back to the Linux kernel
#[inline]
pub fn trim_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Helper to compile static CSS selectors at startup without `.unwrap()` at call sites
pub fn static_selector(selector_str: &'static str) -> scraper::Selector {
    match scraper::Selector::parse(selector_str) {
        Ok(s) => s,
        Err(err) => panic!("Invalid static CSS selector '{selector_str}': {err:?}"),
    }
}

/// Masks any embedded password in a URL before logging.
pub fn sanitize_url_credentials(raw_url: &str, fallback: &str) -> String {
    if let Ok(mut parsed) = url::Url::parse(raw_url) {
        if parsed.password().is_some() {
            let _ = parsed.set_password(Some("*****"));
        }
        parsed.to_string()
    } else {
        fallback.to_string()
    }
}

/// Slices an HTML string just before footer containers (`<footer`, `id="footer"`, or `id="footer_wrapper"`)
/// to avoid building DOM AST nodes for trailing site chrome and scripts.
pub(crate) fn slice_before_footer(html: &str) -> &str {
    let end_pos = html
        .find("<footer")
        .or_else(|| html.find("id=\"footer\""))
        .or_else(|| html.find("id=\"footer_wrapper\""))
        .unwrap_or(html.len());
    &html[..end_pos]
}

/// Validates that an ID query is safe against URL query injection / path traversal (PRD J6)
pub fn is_valid_id(id: &str) -> bool {
    let clean = id.trim();
    if clean.is_empty() || clean.len() > 256 {
        return false;
    }
    if clean.starts_with('.')
        || clean.ends_with('.')
        || clean.contains("..")
        || clean.contains("./")
        || clean.contains("/.")
        || clean.contains('&')
        || clean.contains('?')
        || clean.contains('#')
        || clean.contains('\\')
        || clean.contains(' ')
    {
        return false;
    }
    clean
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '/' || c == '.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_id() {
        assert!(is_valid_id("ph12345"));
        assert!(is_valid_id("video-12345"));
        assert!(is_valid_id("12345/sample_title-slug"));
        assert!(is_valid_id("video.ooiihap0e4f/makima_office"));
        assert!(is_valid_id("/video.ooiihap0e4f/makima_office"));
        assert!(!is_valid_id(""));
        assert!(!is_valid_id("ph123&evil=1"));
        assert!(!is_valid_id("ph123#fragment"));
        assert!(!is_valid_id("../etc/passwd"));
        assert!(!is_valid_id("./video-123"));
        assert!(!is_valid_id("foo/.hidden"));
        assert!(!is_valid_id(".hidden"));
        assert!(!is_valid_id("trailing."));
        assert!(!is_valid_id("id with spaces"));
    }

    #[test]
    fn test_encode_query() {
        assert_eq!(encode_query("hello world"), "hello+world");
        assert_eq!(encode_query("tag & category#1"), "tag+%26+category%231");
    }

    #[test]
    fn test_sanitize_url_credentials() {
        assert_eq!(
            sanitize_url_credentials("http://user:secret@203.0.113.10:8080", "[redacted]"),
            "http://user:*****@203.0.113.10:8080/"
        );
        assert_eq!(
            sanitize_url_credentials("socks5h://203.0.113.10:1080", "[redacted]"),
            "socks5h://203.0.113.10:1080"
        );
        assert_eq!(
            sanitize_url_credentials("not a url", "proxy://[redacted]"),
            "proxy://[redacted]"
        );
    }

    #[test]
    fn test_second_to_minute() {
        assert_eq!(second_to_minute(125), "2min, 5sec");
        assert_eq!(second_to_minute(60), "1min, 0sec");
    }
}
