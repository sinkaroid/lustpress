# Hot-Path String Optimization & Zero-Cost Helpers

In dynamic languages (JavaScript / Python), developers habitually call regex replacements (`str.replace(/\s+/g, ' ')`), date libraries (Moment/Dayjs), or dynamic validators (Zod/Joi) inside request loops. In Rust, applying dynamic regex or heavy parsing in hot paths introduces significant CPU overhead and micro-allocations.

---

## 1. Zero-Regex Whitespace Squeezing (Single-Pass Iterator)

In high-volume HTML scraping, collapsing newlines and multiple spaces into a single space is executed on every parsed tag.

Instead of running a regex engine, this single-pass character iterator performs zero regex compilation and minimal allocations:

```rust
pub fn squeeze_whitespace(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut last_was_space = false;

    for c in value.chars() {
        if c.is_whitespace() {
            if !last_was_space {
                result.push(' ');
                last_was_space = true;
            }
        } else {
            result.push(c);
            last_was_space = false;
        }
    }

    result.trim().to_string()
}
```

---

## 2. Integer Arithmetic Over Heavy Date/Time Crates

In media metadata processing, converting duration in seconds into `"{m}min, {s}sec"` format is called on hundreds of items per search request.

Instead of creating DateTime objects or calling heavy formatting libraries, use native CPU integer division and modulo:

```rust
#[inline]
pub fn second_to_minute(seconds: u64) -> String {
    let m = seconds / 60;
    let s = seconds % 60;
    format!("{m}min, {s}sec")
}
```

---

## 3. Safe URL Query Encoding (`form_urlencoded`)

In legacy JavaScript, query spacers and URL replacements (`val.replace(/ /g, '+')`) easily introduce injection vulnerabilities or malformed URLs.

Use `form_urlencoded::byte_serialize` from the `url` crate for zero-cost, standard-compliant query encoding:

```rust
use url::form_urlencoded;

#[inline]
pub fn encode_query(val: &str) -> String {
    form_urlencoded::byte_serialize(val.as_bytes()).collect()
}
```

---

## 4. Static Regex Compilation with `LazyLock<Regex>`

When regular expressions are strictly required (such as mathematical challenge token extraction), **NEVER** construct `Regex::new(...)` inside function bodies.

Always compile regex patterns once into static memory using compile-time `lazy_regex!` or fallible `LazyLock<Option<Regex>>` verified in `#[cfg(test)]` (never `.unwrap()` or `Err => panic!()` in runtime code):

```rust
use regex::Regex;
use std::sync::LazyLock;

fn static_regex(pattern: &'static str) -> Option<Regex> {
    Regex::new(pattern).ok()
}

static RE_CHALLENGE_P: LazyLock<Option<Regex>> =
    LazyLock::new(|| static_regex(r"var\s+p\s*=\s*(-?\d+)"));
static RE_CHALLENGE_S: LazyLock<Option<Regex>> =
    LazyLock::new(|| static_regex(r"var\s+s\s*=\s*(-?\d+)"));
static RE_IFELSE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    static_regex(r"if\(\(s>>(\d+)\)&1\)\{p([+-])=(\d+)\*(\d+);\}else\{p([+-])=(\d+)\*(\d+);\}")
});
```

---

## 5. Zero-Dependency Inline Query & ID Validation (Avoiding `validator` Bloat)

Avoid pulling in `validator` + `validator_derive` just for simple query parameter checks—it adds macro compile overhead and triggers `proc-macro-error2` future-incompatibility warnings in modern Rust toolchains. Instead, write small, zero-allocation inline validators that match real upstream ID formats without breaking valid slugs (for example, allowing single `.` in IDs like `video.abc123/slug` while rejecting path traversal `..`, `./`, `/.`, leading/trailing `.`, and query/fragment injection characters):

```rust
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
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '/' | '.'))
}
```

---

## Trade-Offs: Pros, Cons & When to Skip

| Technique / Pattern | Pros | Cons / Regression Risk | When to Use vs Skip |
| :--- | :--- | :--- | :--- |
| **Single-Pass Helpers & `LazyLock<Regex>`** | Removes dynamic regex compilation and date-crate bloat from hot loops | Hand-rolled string scans need thorough edge-case unit tests (UTF-8, whitespace) | Use everywhere in parsers & formatters; keep `Regex` only when pattern logic truly needs it |
| **Inline Zero-Dep Validators (vs `validator` Crate)** | Zero macro bloat, avoids `proc-macro-error2` future-incompat warnings | Must carefully match real provider ID formats (e.g. single `.` in `video.id/slug`) | Always prefer inline helpers for query/ID validation; audit both REST and GraphQL callers |
