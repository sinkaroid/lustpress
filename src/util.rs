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
    // SAFETY: `malloc_trim(0)` is a thread-safe glibc FFI call taking a valid integer pad parameter.
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Compile a static CSS selector into `Option<Selector>` without panicking at runtime.
pub fn static_selector(selector_str: &'static str) -> Option<scraper::Selector> {
    scraper::Selector::parse(selector_str).ok()
}

/// Compile a static regex pattern into `Option<Regex>` without panicking at runtime.
pub fn static_regex(pattern: &'static str) -> Option<regex::Regex> {
    regex::Regex::new(pattern).ok()
}

/// Return the first matching element for an optional compiled selector.
#[inline]
pub fn select_first<'a>(
    doc: &'a scraper::Html,
    sel: &Option<scraper::Selector>,
) -> Option<scraper::ElementRef<'a>> {
    sel.as_ref().and_then(|s| doc.select(s).next())
}

/// Iterate matching elements for an optional compiled selector without panicking.
#[inline]
pub fn select_all<'a>(
    doc: &'a scraper::Html,
    sel: &'a Option<scraper::Selector>,
) -> impl Iterator<Item = scraper::ElementRef<'a>> {
    sel.iter().flat_map(|s| doc.select(s))
}

/// Return the first matching child element for an optional compiled selector.
#[inline]
pub fn elem_first<'a>(
    el: &scraper::ElementRef<'a>,
    sel: &Option<scraper::Selector>,
) -> Option<scraper::ElementRef<'a>> {
    sel.as_ref().and_then(|s| el.select(s).next())
}

/// Iterate matching child elements for an optional compiled selector.
#[inline]
pub fn elem_all<'a>(
    el: &'a scraper::ElementRef<'a>,
    sel: &'a Option<scraper::Selector>,
) -> impl Iterator<Item = scraper::ElementRef<'a>> {
    sel.iter().flat_map(|s| el.select(s))
}

/// Picks a pseudo-random element from a non-empty slice without unchecked indexing.
#[inline]
pub fn pick_random_item<T>(items: &[T]) -> Option<&T> {
    if items.is_empty() {
        return None;
    }
    let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % items.len();
    items.get(idx)
}

/// Removes and returns a pseudo-random owned item from a `Vec` in O(1) without cloning.
#[inline]
pub fn take_random_item<T>(mut items: Vec<T>) -> Option<T> {
    if items.is_empty() {
        return None;
    }
    let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % items.len();
    Some(items.swap_remove(idx))
}

/// Extract a capture group string from an optional compiled regex without panicking.
#[inline]
pub fn capture_group<'a>(
    re: &Option<regex::Regex>,
    text: &'a str,
    group: usize,
) -> Option<&'a str> {
    re.as_ref()
        .and_then(|r| r.captures(text))
        .and_then(|c| c.get(group))
        .map(|m| m.as_str())
}

/// Masks any embedded password in a URL before logging.
pub fn sanitize_url_credentials(raw_url: &str, fallback: &str) -> String {
    if let Ok(mut parsed) = url::Url::parse(raw_url) {
        if parsed.password().is_some() && parsed.set_password(Some("*****")).is_err() {
            return fallback.to_string();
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
        html.get(from..abs)
            .and_then(|s| s.rfind('<'))
            .map_or(abs, |lt| from + lt)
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

/// Safely slices `html` between `start` and `end`, clamping to UTF-8 boundaries.
#[inline]
pub(crate) fn slice_utf8_clamped(html: &str, start: usize, end: usize) -> &str {
    let s = html.floor_char_boundary(start.min(html.len()));
    let e = html.ceil_char_boundary(end.min(html.len())).max(s);
    html.get(s..e).unwrap_or("")
}

/// Slices a compact `<head>` sub-window starting at the earliest metadata tag marker
/// (skipping leading `<style>`/`<script>` tags before canonical/OpenGraph metadata) up to `</head>`.
pub(crate) fn slice_head_meta<'a>(html: &'a str, meta_markers: &[&str]) -> Option<&'a str> {
    let head_end = html.find("</head>").map(|p| p + 7)?;
    let head_slice = html.get(..head_end)?;
    let head_start = find_earliest_tag_marker(head_slice, 0, meta_markers)
        .or_else(|| head_slice.find("<head"))
        .unwrap_or(0);
    html.get(head_start..head_end)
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
    html.get(start..end)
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
    html.get(start..end).unwrap_or(html)
}

/// Slices an HTML string just before footer containers (`<footer`, `id="footer"`, or `id="footer_wrapper"`)
/// to avoid building DOM AST nodes for trailing site chrome and scripts.
pub(crate) fn slice_before_footer(html: &str) -> &str {
    let end_pos = html
        .find("<footer")
        .or_else(|| html.find("id=\"footer\""))
        .or_else(|| html.find("id=\"footer_wrapper\""))
        .unwrap_or(html.len());
    html.get(..end_pos).unwrap_or(html)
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

        // Premature tail marker fallback: returns full slice from start when tail ends early
        let premature =
            "<div class=\"cards\"><div class=\"pagination\">top</div><a class=\"card\">A</a></div>";
        let fallback_slice = slice_list_window(
            premature,
            &["class=\"cards\""],
            &["class=\"pagination\"", "<footer"],
        );
        assert!(!fallback_slice.contains("class=\"card\""));

        // UTF-8 multi-byte boundary safety
        let multibyte = "<script>let a='ééé';</script>";
        let clamped = slice_utf8_clamped(multibyte, 16, 19);
        assert!(multibyte.contains(clamped));
    }
}
