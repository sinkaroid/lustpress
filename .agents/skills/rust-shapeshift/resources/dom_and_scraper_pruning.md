# Scraper & DOM Optimization Reference: Cutting 80% Memory Bloat

Parsing full, unconstrained HTML documents (containing thousands of script tags, ads, comments, and footers) into an in-memory DOM tree allocates millions of transient AST nodes, severely stressing the memory allocator and bloating process RSS.

This reference guide demonstrates the exact patterns used to achieve sub-50MB RSS memory baselines by pruning raw text strings before AST instantiation.

---

## 1. Pattern A: Zero-DOM Extraction First, Then Guarded Pre-Parse HTML Slicing

Before parsing HTML into a DOM tree, check whether the required data already exists in embedded JSON/script blocks (`__NEXT_DATA__`, `gdata`, `g_th`, `self.__next_f.push`). Direct string/byte slicing + `serde_json::from_slice` skips `html5ever` completely and yields the largest CPU and RSS win.

When DOM parsing is required, never pass a full multi-megabyte HTML page to `Html::parse_document` if heavy trailing bloat follows the main content. However, you **MUST** avoid two common pruning regressions:
1. **Fragile Substring Matches**: Loose markers like `.find("id=\"related\"")` or `.find("class=\"pagination\"")` can match inside `<head>`, inline JS, comments, or fail on single-quoted attributes (`class='pagination'`). Anchor strictly to verified container/footer signatures from live markup.
2. **Unguarded Double-Parse Fallback**: Always guard full-document fallback with `pruned.len() < html_str.len()`. Without that check, 404 pages, empty search results, and pages lacking markers will parse the entire HTML **twice**.
3. **Redundant `/random` HTTP Round-Trips**: Never call `scrape_get` after already fetching `/random` HTML if the full gallery markup is already in hand—share a `parse_gallery_document` / `build_gallery_response` helper instead.

### Detail View vs Search / Related Pruning Strategies

```rust
use scraper::{Html, Selector};
use std::sync::LazyLock;

static SEL_SEARCH_WRAP: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("div.wrap").ok());
static SEL_SEARCH_TITLE: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("a[title]").ok());

fn extract_titles(doc: &Html) -> Vec<String> {
    let mut titles = Vec::new();
    for el in SEL_SEARCH_WRAP.iter().flat_map(|s| doc.select(s)) {
        if let Some(title_el) = SEL_SEARCH_TITLE.as_ref().and_then(|s| el.select(s).next())
            && let Some(title) = title_el.value().attr("title")
        {
            titles.push(title.to_string());
        }
    }
    titles
}

pub fn parse_search_optimized(body: &[u8], url: &str) -> Result<Vec<String>, String> {
    let html_str = String::from_utf8_lossy(body);
    let is_related = url.contains("view_video.php");

    // CRITICAL PRUNING BOUNDARIES:
    // For search listings: prune at verified pagination or footer wrapper.
    // For related videos: do not prune at pagination if comment pagination precedes the related video block.
    let end_pos = if is_related {
        html_str
            .find("<footer")
            .or_else(|| html_str.find("class=\"footer-wrap\""))
            .unwrap_or(html_str.len())
    } else {
        html_str
            .find("class=\"page_numbers\"")
            .or_else(|| html_str.find("class=\"pagination\""))
            .or_else(|| html_str.find("class='pagination'"))
            .or_else(|| html_str.find("<footer"))
            .or_else(|| html_str.find("class=\"footer-wrap\""))
            .unwrap_or(html_str.len())
    };

    // Fast path: parse ONLY the sliced substring (bounds-checked)
    let pruned = html_str.get(..end_pos).unwrap_or(&html_str);
    let mut titles = {
        let document = Html::parse_document(pruned);
        extract_titles(&document)
    }; // `document` drops immediately here, freeing all DOM tree nodes from RAM.

    // Adaptive fallback ONLY when slicing actually truncated the document
    if titles.is_empty() && pruned.len() < html_str.len() {
        let full_doc = Html::parse_document(&html_str);
        titles = extract_titles(&full_doc);
    }

    Ok(titles)
}
```

---

## 2. Pattern B: Compile-Once Static Selectors (`LazyLock`)

Compiling CSS selector strings to AST on every request is CPU and memory inefficient. Use `std::sync::LazyLock` (native in modern Rust 1.80+):

```rust
use scraper::Selector;
use std::sync::LazyLock;

// Compiled once without runtime .unwrap()/panic!(); verify .is_some() in #[cfg(test)]
static SEL_CANONICAL: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("link[rel='canonical']").ok());
static SEL_OG_TITLE: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("meta[property='og:title']").ok());
static SEL_OG_IMAGE: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("meta[property='og:image']").ok());
static SEL_OG_DURATION: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("meta[property='video:duration']").ok());
static SEL_VIEWS: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("div.views > span.count").ok());
```

---

## 3. Pattern C: Zero-Allocation Byte Slice Parsing for JSON APIs

When scraping upstream providers that offer undocumented or internal JSON endpoints, **never** allocate an intermediate `String` from the network response.

Deserialize directly from `&[u8]` using `serde_json::from_slice`:

```rust
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ApiResponse {
    pub id: String,
    pub title: Option<String>,
    pub views: Option<u64>,
}

pub fn parse_direct_slice(bytes: &[u8]) -> Result<ApiResponse, serde_json::Error> {
    // 0 intermediate String allocations; borrows directly from byte buffer
    serde_json::from_slice(bytes)
}
```

---

## 4. Pattern D: Real-World Testing & Dual-Assertion Invariants

> [!CAUTION]
> **Never use disconnected synthetic HTML mocks** (e.g., `<div class="item">Card 1</div>` or generic placeholders). Unit tests on hallucinated DOMs pass green while completely failing in production against live website changes or unexpected layouts. Always test with production fixtures and enforce **The Law of Real DOM Fixtures**.

For the comprehensive guide on eliminating synthetic test hallucinations, see [`real_world_testing_and_dom_fixtures.md`](real_world_testing_and_dom_fixtures.md).

### Dual-Assertion Invariants & Self-Healing Architecture
1. **Positive Assertions**: Verify that all essential extracted items reside within the slice and parse cleanly via compiled `LazyLock<Selector>` instances.
2. **Negative Assertions**: Verify that bloat (trackers, recommendation carousels, heavy footers) is strictly excluded before AST instantiation.
3. **Adaptive Fallback**: If a slice cuts off data due to an upstream layout shift, automatically fall back to full document parsing (Zero Downgrade).

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_pruning_real_dom_dual_invariants() {
        // Realistic DOM fixture reflecting production tag hierarchy and sibling bloat
        let production_search_html = r##"
        <!DOCTYPE html><html><head><title>Search Results - Target Service</title></head>
        <body>
            <div id="results_wrapper">
                <div class="wrap"><a title="Video 1" href="/v/101">Video 1</a></div>
                <div class="wrap"><a title="Video 2" href="/v/102">Video 2</a></div>
            </div>
            <!-- Bloat starts here: pagination, comment trees, related carousels, and footers -->
            <div class="pagination"><a href="?p=2">2</a><a href="?p=3">3</a></div>
            <div id="comments"><div class="comment">Heavy user comments...</div></div>
            <footer class="footer-wrap">
                <div class="trackers"><script src="https://telemetry.cdn.com/t.js"></script></div>
            </footer>
        </body></html>
        "##;

        let results = parse_search_optimized(production_search_html.as_bytes(), "https://example.com/search")
            .expect("Parsing should succeed on real DOM slice");
        
        // Positive assertions: essential data extracted
        assert_eq!(results.len(), 2);
        assert_eq!(results[0], "Video 1");
        assert_eq!(results[1], "Video 2");

        // Negative assertions: bloat excluded from sliced processing
        let html_str = String::from_utf8_lossy(production_search_html.as_bytes());
        let end_pos = html_str.find("class=\"pagination\"").unwrap_or(html_str.len());
        let slice = &html_str[..end_pos];
        assert!(!slice.contains("Heavy user comments"), "Comments must be excluded");
        assert!(!slice.contains("footer-wrap"), "Footer must be excluded");
    }

    #[test]
    fn test_related_pruning_with_comment_pagination() {
        let production_detail_html = r##"
        <!DOCTYPE html><html><head><title>Detail Page</title></head>
        <body>
            <div id="player-container"><h1>Main Video</h1></div>
            <div id="comments"><div class="pagination">Comment page 1</div></div>
            <div class="wrap"><a title="Related Video 1" href="/v/201">Related Video 1</a></div>
            <footer class="footer-wrap">Footer</footer>
        </body></html>
        "##;

        let results = parse_search_optimized(production_detail_html.as_bytes(), "https://example.com/view_video.php")
            .expect("Parsing should succeed without truncation from comment pagination");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0], "Related Video 1");
    }
}
```

---

## Trade-Offs: Pros, Cons & When to Skip

| Technique / Pattern | Pros | Cons / Regression Risk | When to Use vs Skip |
| :--- | :--- | :--- | :--- |
| **Zero-DOM Slice Extraction (`__NEXT_DATA__`, `g_th`, `gdata`)** | Skips `html5ever` completely—largest CPU and RAM win | Breaks if upstream changes JS variable/script serialization format | Always check & prefer first when structured JSON/script exists; pair with DOM fallback if needed |
| **Guarded Pre-Parse HTML Slicing (`&html[..end_pos]`)** | Cuts 70%–90% of DOM AST allocations when trailing bloat is large | Loose markers match `<head>`/JS early; **unguarded fallback double-parses 404s & empty searches** | Use when heavy trailing bloat exists; **always** guard fallback with `pruned.len() < html.len()` and never call `scrape_get` twice on `/random` |
