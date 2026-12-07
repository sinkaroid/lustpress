# Real-World Testing & DOM Fixtures: Eliminating Synthetic Mock Anti-Patterns

> *"A unit test that passes green against an invented, synthetic DOM fixture proves nothing, validates nothing, and protects no one. It breeds false confidence while leaving production ingestion pipelines vulnerable to silent failures and layout drifts."*

When optimizing data ingestion pipelines, HTML scrapers, and DOM tree parsers for optimal memory efficiency, the primary optimization is pre-parse string slicing (`&html[..end_pos]`), which eliminates 80%–90% of heap AST allocations.

However, unit testing these boundaries frequently falls victim to the **Disconnected Placeholder Anti-Pattern**: engineers and autonomous AI agents construct trivial, synthetic HTML snippets that bear zero structural resemblance to real production targets.

This reference guide establishes the mandatory engineering standards for **Real-World Testing**, the curation of production DOM fixtures, dual-assertion invariants, and zero-downgrade adaptive fallbacks in Rust.

---

## 1. The Disconnected Placeholder Anti-Pattern

The root flaw in naive parser testing is the generation of synthetic, idealized HTML snippets:

```rust
// ❌ ANTI-PATTERN: DISCONNECTED SYNTHETIC MOCK (DO NOT REPLICATE)
#[test]
fn test_naive_pruning_boundary() {
    let mock_html = r#"
    <html><body>
        <div class="main-content"><div class="item">Card 1</div><div class="item">Card 2</div></div>
        <div class="pagination"><a>1</a><a>2</a></div>
        <footer>Heavy footer with tracker scripts and links</footer>
    </body></html>
    "#;

    let pruned = prune_search_html(mock_html);
    assert!(pruned.contains("Card 1"));
    assert!(!pruned.contains("Heavy footer"));
}
```

### Technical Autopsy: Why Synthetic Fixtures Fail in Production

1. **Zero Real-World Selector Coverage**:
   Production websites never use generic structures like `.main-content` or `.item`. Target platforms employ deep nesting, framework-generated class signatures, or vendor-specific naming conventions. Testing against generic placeholders leaves 100% of the compiled CSS selector AST (`static SEL: LazyLock<Selector>`) unexercised against realistic token streams.

2. **False-Positive Green Tests**:
   The test passes with `100% Ok` in CI. However, because the test verifies the agent's own hallucinated markup rather than target layout topography, breaking structural changes or invalid selectors in production code pass silently into production.

3. **Masking Preceding Sibling Layout Boundaries**:
   *Production Case Study:* Web targets frequently place massive dynamic blocks (recommendation carousels, related media grids, nested comment feeds) **prior** to the semantic `<footer>`. In production parsers, slicing strictly at `<footer>` fails to prune thousands of DOM nodes because the heaviest bloat sits inside preceding sibling containers (e.g. `<div id="related">`). Synthetic mocks omit these preceding sibling blocks, completely masking severe memory leaks and buffer over-allocations.

4. **Blindness to Modern Frontend Hydration Architectures**:
   - Modern web architectures migrate away from static JSON blocks (such as `<script id="__NEXT_DATA__">`) to **React Server Components (RSC)** streaming payloads (`self.__next_f.push(...)`) or **Laravel Inertia.js** root attributes (`<div id="app" data-page="...">`).
   - Synthetic mocks validate stale legacy assumptions, creating pipelines that fail on live production deployments.

5. **Defeatist Engineering (The Revert Trap)**:
   When questioned about edge-case safety in pre-parse string slicing, developers frequently propose abandoning the optimization entirely and reverting to full DOM parsing. Reversion is an engineering failure. The correct architectural response is **Zero-Downgrade Adaptive Fallback**.

---

## 2. The Real-World Fixture Protocol

All unit and integration tests for HTML scrapers, DOM pruners, and streaming text decoders **MUST** execute against realistic production DOM fixtures.

### Fixture Curation Guidelines

1. **Capture Live Topography Without Repo Bloat or Secret Leaks**:
   Inspect live production markup during test authoring (e.g. via curl or temporary scratch script), then distill it into **compact, trimmed real DOM snippets inline inside `#[cfg(test)]`**—avoid committing bloated raw `.html` files into `tests/fixtures/` unless the user explicitly asks for external offline fixture files.
   > [!CAUTION]
   > **Zero Sensitive Data Leak Rule**: Never commit real private API domains, internal hostnames, real proxy IPs/credentials, or `.env` values in tests, fixtures, or documentation. Always sanitize any host/IP in captured snippets with `example.com` or RFC 5737 test IPs (`203.0.113.0/24`).
2. **Preserve Authentic Structural Hierarchies**:
   - Retain exact tag hierarchies, class names, and attribute namespaces (`data-*`, `rel`, `canonical`).
   - Preserve adjacent bloat structures (recommendation carousels, related items, script tags, trackers) to exercise boundary pruning edge cases.
   - Truncate repetitive repeating item rows (e.g., retain 2–3 cards rather than 50), while strictly preserving container boundaries and footer siblings.

---

## 3. Dual-Assertion Invariant Verification

Scraper and pruning unit tests must enforce symmetrical positive and negative verification invariants:

| Verification Stage | Target Invariant | Assertion Rule |
|---|---|---|
| **Positive Invariant** | Essential Domain Data | Assert that primary fields (Title, ID, Cover URL, Canonical Link, Metadata) **remain within the slice** AND are **successfully extracted** via production `LazyLock<Selector>` instances. |
| **Negative Invariant** | Unwanted Memory Bloat | Assert that heavy non-essential DOM nodes (Related carousels, tracker scripts, ads, footers) are **strictly severed outside the slice** (`!pruned.contains(...)`). |

### Canonical Real-World Test Blueprint

```rust
use scraper::{Html, Selector};
use std::sync::LazyLock;

// Canonical production selectors compiled once without .unwrap()/panic!(); assert .is_some() in #[cfg(test)]
static SEL_CONTAINER: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("div.gallery_right").ok());
static SEL_TITLE: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("div.info h1, h2.g_title").ok());
static SEL_THUMB: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("div.gallery_thumb img").ok());
static SEL_PAGES: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("span.i_text.pages").ok());
static SEL_TAGS: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("a.tag_btn").ok());

/// Pre-parse slice boundary eliminating 80%+ DOM AST allocations
pub fn prune_gallery_html(html: &str) -> &str {
    let end_pos = html
        .find("<div id=\"related\"")
        .or_else(|| html.find("id=\"related\""))
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .unwrap_or(html.len());
    &html[..end_pos]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_real_world_dom_dual_invariants() {
        // Realistic production DOM fixture preserving live structural hierarchies
        let production_fixture = r#"
        <!DOCTYPE html>
        <html lang="en">
        <head>
            <title>Sample Item Release - Target Platform</title>
            <link rel="canonical" href="https://target-platform.com/item/59026/">
        </head>
        <body>
            <div id="content_wrapper">
                <div class="gallery_right">
                    <div class="info">
                        <h1>Sample Production Item 59026</h1>
                    </div>
                    <div class="gallery_thumb">
                        <img src="//cdn.target-platform.com/covers/59026/cover.jpg" 
                             data-src="//cdn.target-platform.com/covers/59026/cover.jpg" 
                             alt="Cover Thumbnail" />
                    </div>
                    <span class="i_text pages">Pages: 42</span>
                    <div class="tag_list">
                        <a class="tag_btn" href="/tag/system/">System <span>1,200</span></a>
                        <a class="tag_btn" href="/tag/runtime/">Runtime <span>850</span></a>
                    </div>
                </div>
            </div>

            <!-- Heavy Bloat Boundary: Recommendation Carousel (thousands of AST nodes) -->
            <div id="related">
                <div class="related_card"><a href="/item/99001/">Related Item 1</a></div>
                <div class="related_card"><a href="/item/99002/">Related Item 2</a></div>
            </div>

            <footer id="footer">
                <div class="tracker_scripts">
                    <script src="https://telemetry.thirdparty.com/analytics.js"></script>
                </div>
            </footer>
        </body>
        </html>
        "#;

        // 1. Execute Memory-Bounded Text Slicing
        let pruned = prune_gallery_html(production_fixture);

        // 2. Negative Assertions: Verify bloat nodes are severed from memory
        assert!(!pruned.contains("Related Item 1"), "Recommendation carousel must be severed");
        assert!(!pruned.contains("telemetry.thirdparty.com"), "Trackers must be severed");
        assert!(!pruned.contains("id=\"footer\""), "Footer must be severed");

        // 3. Positive Assertions: Verify essential textual tokens persist
        assert!(pruned.contains("Sample Production Item 59026"));
        assert!(pruned.contains("//cdn.target-platform.com/covers/59026/cover.jpg"));
        assert!(pruned.contains("Pages: 42"));

        // 4. Selector Verification: Parse pruned slice into scoped AST
        let doc = Html::parse_document(pruned);

        let title = doc
            .select(&SEL_TITLE)
            .next()
            .map(|el| el.text().collect::<String>())
            .unwrap_or_default();
        assert_eq!(title.trim(), "Sample Production Item 59026");

        let cover_url = doc
            .select(&SEL_THUMB)
            .next()
            .and_then(|el| el.value().attr("src"))
            .unwrap_or_default();
        assert_eq!(cover_url, "//cdn.target-platform.com/covers/59026/cover.jpg");

        let tags: Vec<String> = doc
            .select(&SEL_TAGS)
            .map(|el| el.text().collect::<String>().trim().to_string())
            .collect();
        assert!(tags.iter().any(|t| t.contains("System")));
        assert!(tags.iter().any(|t| t.contains("Runtime")));
    }
}
```

---

## 4. Zero-Downgrade Adaptive Self-Healing Fallback

To eliminate the risk of upstream website layout drift cutting off valid content without abandoning memory optimization, production architectures employ a **two-tier self-healing parser**:

```
                       Inbound Raw HTML Payload
                                  │
                                  ▼
                     ┌─────────────────────────┐
                     │ Fast Path: Text Pruning │  <- Slashes 80%-90% RSS Allocations
                     │   (&html[..end_pos])    │
                     └────────────┬────────────┘
                                  │
                                  ▼
                     ┌─────────────────────────┐
                     │  Html::parse_document   │
                     │   (Tuned Sub-AST Tree)  │
                     └────────────┬────────────┘
                                  │
                                  ▼
                       Domain Model Extracted?
                                 ╱ ╲
                                ╱   ╲
                            YES╱     ╲NO (Empty & String Was Sliced)
                              │       │
                              ▼       ▼
                      Return Data  ┌─────────────────────────┐
                                   │  Self-Healing Tier:     │  <- Zero Data Loss
                                   │ Re-Parse Full Document  │
                                   │  (Emit Metric Alert)    │
                                   └────────────┬────────────┘
                                                │
                                                ▼
                                      Return Extracted Data
```

### Self-Healing Pipeline Implementation

```rust
use scraper::{Html, Selector};
use std::sync::LazyLock;
use tracing::warn;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrapedPayload {
    pub title: String,
    pub cover_url: String,
    pub page_count: u32,
}

static SEL_TITLE: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("div.info h1, meta[property='og:title']").ok());
static SEL_COVER: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("div.gallery_thumb img, .cover img").ok());
static SEL_PAGES: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("span.i_text.pages").ok());

pub fn parse_gallery_adaptive(raw_html: &str) -> Option<ScrapedPayload> {
    // 1. FAST PATH: Slice HTML string cleanly (cuts 80%+ AST memory overhead)
    let end_pos = raw_html
        .find("<div id=\"related\"")
        .or_else(|| raw_html.find("<footer"))
        .or_else(|| raw_html.find("id=\"footer\""))
        .unwrap_or(raw_html.len());

    let pruned = raw_html.get(..end_pos).unwrap_or(raw_html);
    let fast_doc = Html::parse_document(pruned);
    let extracted = extract_domain_fields(&fast_doc);

    // 2. SELF-HEALING FALLBACK: If extraction yielded empty data but the payload was sliced,
    // automatically re-parse the full document to guarantee zero data loss.
    if extracted.is_none() && pruned.len() < raw_html.len() {
        warn!(
            pruned_bytes = pruned.len(),
            total_bytes = raw_html.len(),
            "Pruning boundary dropped valid data; executing self-healing full document parse"
        );
        let full_doc = Html::parse_document(raw_html);
        return extract_domain_fields(&full_doc);
    }

    extracted
}

fn extract_domain_fields(doc: &Html) -> Option<ScrapedPayload> {
    let title = doc
        .select(&SEL_TITLE)
        .next()?
        .text()
        .collect::<String>()
        .trim()
        .to_string();

    let cover_url = doc
        .select(&SEL_COVER)
        .next()
        .and_then(|el| el.value().attr("src").or_else(|| el.value().attr("data-src")))?
        .to_string();

    let page_count = doc
        .select(&SEL_PAGES)
        .next()
        .and_then(|el| {
            let txt = el.text().collect::<String>();
            txt.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
        })
        .unwrap_or(1);

    Some(ScrapedPayload {
        title,
        cover_url,
        page_count,
    })
}
```

---

## 5. Modern Hydration Payload Extraction

Target platforms that migrate to modern frontend frameworks must be tested against realistic streaming or serialized state payloads.

### 5.1 Next.js App Router (React Server Component Streaming)

Modern Next.js platforms stream serialized component state via `self.__next_f.push`:

```rust
/// Extracts serialized JSON payloads from React Server Component streaming chunks
pub fn extract_next_rsc_payload(html: &str, target_key: &str) -> Option<String> {
    let mut search_idx = 0;
    while let Some(pos) = html[search_idx..].find("self.__next_f.push(") {
        let absolute_pos = search_idx + pos;
        let window = &html[absolute_pos..];
        if window.contains(target_key) {
            if let Some(start_quote) = window.find('"') {
                if let Some(end_quote) = window[start_quote + 1..].find("\"]") {
                    let escaped = &window[start_quote + 1..start_quote + 1 + end_quote];
                    return Some(escaped.replace("\\\"", "\"").replace("\\\\", "\\"));
                }
            }
        }
        search_idx = absolute_pos + 20;
    }
    None
}
```

### 5.2 Laravel Inertia.js Hydration Payloads

Applications built on Inertia.js pass full view-model state through HTML root attributes:

```rust
use scraper::{Html, Selector};
use std::sync::LazyLock;

static SEL_INERTIA: LazyLock<Option<Selector>> =
    LazyLock::new(|| Selector::parse("div#app[data-page]").ok());

pub fn extract_inertia_view_model(doc: &Html) -> Option<String> {
    SEL_INERTIA
        .as_ref()
        .and_then(|s| doc.select(s).next())
        .and_then(|el| el.value().attr("data-page"))
        .map(|raw| html_escape::decode_html_entities(raw).to_string())
}
```

---

## 6. Engineering Verification Checklist

Before completing any task touching HTML parsing, scraping, or string pruning, verify:

- [ ] **Zero Synthetic Mocks**: No test uses invented generic placeholders (`.main-content`, `.item`, `Card 1`).
- [ ] **Real-World Fixture Topography**: Test fixtures mirror the exact class names, tag hierarchies, and data attributes of production targets.
- [ ] **Dual-Assertion Invariants**: Every pruning test verifies that target data is within the slice AND bloat is cleanly excluded.
- [ ] **Static Selector Alignment**: Selectors tested in unit suites match the exact `static SEL: LazyLock<Selector>` instances used in runtime code.
- [ ] **Zero-Downgrade Fallback**: Text slicing fast paths are paired with adaptive full-document fallbacks guarded by `pruned.len() < raw_html.len()` to prevent double-parsing unmodified HTML.
- [ ] **No Repo Bloat & Zero Leaks**: Prefer compact trimmed real DOM snippets inline in `#[cfg(test)]` over giant `.html` dumps, and verify zero private domains/IPs/credentials leak into fixtures or tests.
- [ ] **Architectural Integrity**: Never propose reverting memory optimizations when edge cases appear; implement resilient self-healing tiers.

---

## Trade-Offs: Pros, Cons & When to Skip

| Technique / Pattern | Pros | Cons / Regression Risk | When to Use vs Skip |
| :--- | :--- | :--- | :--- |
| **Compact Inline Real DOM Snippets + Dual Assertions** | Tests real selectors & bloat boundaries with zero repo bloat and zero network flakiness | Must sanitize any private domain/IP/secret and update snippet if upstream layout radically changes | Default standard for parser/pruner unit tests; avoid giant `.html` dumps in git and never use `Card 1` placeholders |
| **Live-Fetch Integration Tests** | Always exercises current live upstream markup | Fails offline/CI under rate-limits, geo-blocks, or Cloudflare | Run optionally (`#[ignore]` or smoke test) alongside offline inline real-DOM unit tests |
