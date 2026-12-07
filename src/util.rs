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

/// Finds the earliest byte offset in `html[from..]` matching any marker in `markers`,
/// snapped back to its enclosing `<` tag start.
#[inline]
fn snap_tag_start(html: &str, from: usize, abs: usize, marker: &str) -> usize {
    if marker.starts_with('<') {
        abs
    } else {
        html[from..abs].rfind('<').map_or(abs, |lt| from + lt)
    }
}

/// Finds the earliest byte offset in `html[from..]` matching any marker in `markers`,
/// snapped back to its enclosing `<` tag start.
pub(crate) fn find_earliest_tag_marker(html: &str, from: usize, markers: &[&str]) -> Option<usize> {
    let slice = html.get(from..)?;
    markers
        .iter()
        .filter_map(|marker| {
            let rel = slice.find(marker)?;
            Some(snap_tag_start(html, from, from + rel, marker))
        })
        .min()
}

/// Finds the byte offset of the first matching marker in priority order within `html[from..]`,
/// snapped back to its enclosing `<` tag start.
pub(crate) fn find_first_prioritized_tag_marker(
    html: &str,
    from: usize,
    markers: &[&str],
) -> Option<usize> {
    let slice = html.get(from..)?;
    markers.iter().find_map(|marker| {
        let rel = slice.find(marker)?;
        Some(snap_tag_start(html, from, from + rel, marker))
    })
}

/// Slices a compact `<head>` sub-window starting at the earliest metadata tag marker
/// (skipping leading `<style>`/`<script>` tags before canonical/OpenGraph metadata) up to `</head>`.
pub(crate) fn slice_head_meta<'a>(html: &'a str, meta_markers: &[&str]) -> Option<&'a str> {
    let head_end = html.find("</head>").map(|p| p + 7)?;
    let head_slice = &html[..head_end];
    let head_start = find_earliest_tag_marker(head_slice, 0, meta_markers)
        .or_else(|| head_slice.find("<head"))
        .unwrap_or(0);
    Some(&html[head_start..head_end])
}

/// Slices a bounded HTML section starting at the earliest match of `start_markers`
/// and ending before the earliest match of `end_markers` occurring after `start`.
pub(crate) fn slice_tag_window<'a>(
    html: &'a str,
    start_markers: &[&str],
    end_markers: &[&str],
) -> Option<&'a str> {
    let start = find_earliest_tag_marker(html, 0, start_markers)?;
    let end = find_earliest_tag_marker(html, start, end_markers).unwrap_or(html.len());
    Some(&html[start..end])
}

/// Slices a video list HTML window from the first prioritized container/card start marker
/// up to the earliest pagination/footer end marker after `start`, falling back to `slice_before_footer`.
pub(crate) fn slice_list_window<'a>(
    html: &'a str,
    start_markers: &[&str],
    end_markers: &[&str],
) -> &'a str {
    let Some(start) = find_first_prioritized_tag_marker(html, 0, start_markers) else {
        return slice_before_footer(html);
    };
    let end = find_earliest_tag_marker(html, start, end_markers).unwrap_or(html.len());
    &html[start..end]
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
#[allow(clippy::unwrap_used, clippy::expect_used)]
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

    #[test]
    fn test_shared_slice_helpers() {
        let html = "<html><head><style>body{}</style><meta property=\"og:title\" content=\"Hi\"><link rel=\"canonical\" href=\"https://example.com/v\"></head><body><div class=\"pagination\">top</div><section class=\"cards\"><a class=\"card\" href=\"/1\">1</a></section><div class=\"pagination\">bottom</div><footer>end</footer></body></html>";

        let head = slice_head_meta(html, &["<link rel=\"canonical\"", "<meta property=\"og:"])
            .expect("head meta window");
        assert!(!head.contains("body{}"));
        assert!(head.contains("og:title"));
        assert!(head.contains("canonical"));

        let list = slice_list_window(
            html,
            &["class=\"cards\"", "class=\"card\""],
            &["class=\"pagination\"", "<footer"],
        );
        assert!(list.contains("class=\"card\""));
        assert!(!list.contains("top</div>"));
        assert!(!list.contains("bottom</div>"));
        assert!(!list.contains("<footer>"));

        let single_div = slice_tag_window(
            "<div class=\"date\" data-tooltip=\"2026-12-07\">today</div><footer>end</footer>",
            &["class=\"date\""],
            &["</div>"],
        )
        .expect("single div window");
        assert!(single_div.contains("2026-12-07"));
        assert!(!single_div.contains("<footer>"));
    }
}
