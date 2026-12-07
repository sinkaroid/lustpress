# Anti-Slop Rust Engineering & Compiler Lint Discipline

> *"In TypeScript, `any` and `@ts-ignore` are escape hatches around type safety. In Rust, slop hides in borrow-checker shortcuts, runtime `panic!()` bypasses, unchecked indexing, `.clone()` spam, and dynamic `serde_json::Value` erasures."*

Even when teams adopt `#![deny(clippy::unwrap_used, clippy::expect_used)]`, autonomous AI agents routinely slip back into **Rust slop** — patterns that technically pass `cargo check` while reintroducing runtime panics, unnecessary heap allocations, borrow-checker bypasses, or erased type contracts.

This reference guide is an equal foundational pillar alongside [`real_world_testing_and_dom_fixtures.md`](./real_world_testing_and_dom_fixtures.md). Where Real-World Testing prevents hallucinated unit tests, **Anti-Slop Engineering locks runtime safety, ownership discipline, and schema precision directly at the compiler boundary.**

---

## 1. TypeScript Slop vs. Rust Slop Diagnostic Matrix

| Engineering Dimension | TypeScript "Slop" | Rust "Slop" | Production Failure Mode |
| --- | --- | --- | --- |
| **Type Escape Hatch** | `any`, `as any`, `@ts-ignore` | `serde_json::Value`, `serde_json::json!()`, `Box<dyn Any>`, `HashMap<String, String>` everywhere | Moves schema bugs from compile time to production deserialization errors (`500` / invalid API payloads) + extra tree heap churn. |
| **Error / Null Shortcut** | `!.`, empty `catch {}`, `|| ""` | `.unwrap()`, `.expect()`, `match ... { Err => panic!(...) }`, `let _ = critical_io();` | Panics abort `tokio` worker threads or trigger `panic = "abort"` crashes; swallowed errors mask broken writes and upstream failures. |
| **Bounds / String Shortcut** | Unchecked `arr[i]`, `.slice(a, b)` | `vec[idx]`, `cap[1]`, `&html[start..end]` on dynamic input | Out-of-bounds panic on empty slices or UTF-8 boundary panic mid-multi-byte character. |
| **Ownership Bypass** | N/A (GC hides copies) | `.clone()` inside hot loops, `.clone()` on owned struct fields, `bytes.clone()` before cache writes | Defeats zero-copy design, multiplies allocator churn, and bloats transient RSS. |
| **Escape Hatch Abuse** | `eval`, untyped casts | `unsafe { ... }` as a borrow-checker crutch or missing `// SAFETY:` invariants | Undefined behavior, memory corruption, and un-auditable FFI calls. |
| **Over-Engineering / Copy-Paste** | Deep generic abstractions + copy-pasted handlers | Layered `'a, 'b`, `impl Into<String>` everywhere, or 100+ line duplicated provider functions | Slow compilation, unreadable signatures, and inconsistent bug fixes across sibling modules. |
| **Verification Slop** | Testing mocked success / cached responses only | Smoke-testing cached endpoints or repeating fixed IDs while skipping uncached `/random` + new IDs | Misses both real heap/RSS bloat under fresh allocations and rare upstream schema variants (e.g., sparse PHP maps). |

---

## 2. Crate-Root Compiler Enforcement (Non-Negotiable Lock)

Markdown instructions alone are routinely bypassed under time pressure. Enforce Anti-Slop invariants directly in `src/lib.rs`, `src/main.rs`, and auxiliary binaries (`src/bin/*.rs`):

```rust
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::undocumented_unsafe_blocks,
        clippy::indexing_slicing,
        clippy::string_slice
    )
)]
```

### Why `cfg_attr(not(test), deny(...))` Instead of Bare `#![deny(...)]`?
1. **Zero `#[allow(...)]` Boilerplate Spam**: Without `not(test)`, agents scatter `#[allow(clippy::unwrap_used, clippy::expect_used)]` across 10+ `#[cfg(test)]` modules. Crate-root gating enforces strict zero-panic rules across every line of shipping runtime code while keeping `cargo test` assertions clean.
2. **Closes the `panic!()` Cheat Loophole**: Blocking only `unwrap_used` and `expect_used` pushes agents to write `match Regex::new(...) { Ok(r) => r, Err(e) => panic!("{e}") }` — functionally identical to `.expect()`. Denying `clippy::panic` eliminates the workaround.
3. **Eliminates Silent Bounds, UTF-8 Slice & FFI Traps**: `clippy::indexing_slicing` catches `slice[i]` on slices/arrays/`Vec`, while `clippy::string_slice` closes `&s[a..b]` UTF-8 byte-boundary panics (which `indexing_slicing` alone does not lint), and `clippy::undocumented_unsafe_blocks` rejects uncommented `unsafe` blocks in `cargo clippy --all-targets -- -D warnings`.

---

## 3. True Zero-Panic Static Initialization (`Option<Regex>` / `Option<Selector>` or `lazy-regex`)

When static `LazyLock` patterns are initialized at startup, **never** wrap `Regex::new` or `Selector::parse` in `Err(e) => panic!(...)`.

### Anti-Pattern (Bypassing `unwrap_used` with `panic!()`)
```rust
// ❌ ANTI-SLOP VIOLATION: Fails `deny(clippy::panic)` and repeats across modules
static RE_DURATION: LazyLock<Regex> = LazyLock::new(|| {
    match Regex::new(r#"duration":(\d+)"#) {
        Ok(r) => r,
        Err(e) => panic!("Invalid regex: {e}"),
    }
});
```

### Production Pattern: Centralized Fallible Helpers + Unit Test Verification
```rust
use scraper::{ElementRef, Html, Selector};
use std::sync::LazyLock;

pub fn static_selector(selector_str: &'static str) -> Option<Selector> {
    Selector::parse(selector_str).ok()
}

pub fn static_regex(pattern: &'static str) -> Option<regex::Regex> {
    regex::Regex::new(pattern).ok()
}

#[inline]
pub fn select_first<'a>(doc: &'a Html, sel: &Option<Selector>) -> Option<ElementRef<'a>> {
    sel.as_ref().and_then(|s| doc.select(s).next())
}

#[inline]
pub fn select_all<'a>(
    doc: &'a Html,
    sel: &'a Option<Selector>,
) -> impl Iterator<Item = ElementRef<'a>> {
    sel.iter().flat_map(|s| doc.select(s))
}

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

static SEL_TITLE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.info h1"));
static RE_DURATION: LazyLock<Option<regex::Regex>> =
    LazyLock::new(|| static_regex(r#"duration":(\d+)"#));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_static_patterns_compile() {
        assert!(SEL_TITLE.is_some());
        assert!(RE_DURATION.is_some());
    }
}
```

- If you already use the `lazy-regex` crate (`lazy_regex!(r#"..."#)`), regex syntax errors fail directly at **compile time** during `cargo build` with zero runtime overhead.
- If `scraper` is used (which currently parses CSS selectors at runtime), `Option<Selector>` + centralized `select_first`/`select_all` + `assert!(SEL_*.is_some())` in `#[cfg(test)]` guarantees **0 `panic!()` in runtime code** while catching selector typos in CI tests.

---

## 4. Checked Indexing & UTF-8 Boundary-Safe Slicing

Never index arrays/slices (`items[idx]`, `data[0]`, `cap[1]`) or slice strings (`&html[start..end]`) on dynamic network/DOM data.

```rust
// ❌ ANTI-SLOP VIOLATION: Panics on out-of-bounds or mid-UTF-8 byte boundaries
if data.len() >= 2 && data[0] == 0x1f && data[1] == 0x8b { /* ... */ }
let idx = random_seed % items.len();
let picked = items[idx].clone();
let snippet = &html[start..end];

// ✅ PRODUCTION ANTI-SLOP PATTERN: Bounds-checked & UTF-8 boundary clamped
if data.starts_with(&[0x1f, 0x8b]) { /* ... */ }

/// Safe UTF-8 boundary clamping for pre-parse HTML windows (Rust 1.91+ MSRV / floor_char_boundary).
#[inline]
pub(crate) fn slice_utf8_clamped(html: &str, start: usize, end: usize) -> &str {
    let s = html.floor_char_boundary(start.min(html.len()));
    let e = html.ceil_char_boundary(end.min(html.len())).max(s);
    html.get(s..e).unwrap_or("")
}

/// Borrow a pseudo-random slice item without unchecked indexing.
#[inline]
pub fn pick_random_item<T>(items: &[T]) -> Option<&T> {
    if items.is_empty() {
        return None;
    }
    let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % items.len();
    items.get(idx)
}

/// Remove and move an owned item in O(1) without cloning.
#[inline]
pub fn take_random_item<T>(mut items: Vec<T>) -> Option<T> {
    if items.is_empty() {
        return None;
    }
    let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % items.len();
    Some(items.swap_remove(idx))
}
```

Prefer `.split_once(needle)` over `.find(needle)` + `&line[..idx]` + `&line[idx + needle.len()..]`. It eliminates slice arithmetic and compiles cleanly under `clippy::indexing_slicing` and `clippy::string_slice`.

---

## 5. Borrow & Move Discipline (Eliminating `.clone()` Spam)

Treat `.clone()` on non-ref-counted data in parsers, caches, or loops as a design smell:

1. **Move Owned Struct Fields Instead of Cloning**:
   ```rust
   // ❌ Clones strings out of an owned parsed API struct
   let title = video.title.clone().unwrap_or_else(|| "None".to_string());
   let duration = video.length_sec.map(second_to_minute).or_else(|| video.length_min.clone());

   // ✅ Consume owned fields by value cleanly
   let title = video.title.unwrap_or_else(|| "None".to_string());
   let duration = video.length_sec.map(second_to_minute).or(video.length_min);
   ```
2. **Use `Bytes` & Borrowed Cache Writes (`&[u8]`)**:
   - Accept `value: &[u8]` in `CacheService::set(&self, key: &str, value: &[u8])` and keep raw HTTP responses in `bytes::Bytes` (`clone()` on `Bytes` increments an atomic reference count with zero buffer copy).
   - Better yet: cache **parsed response structs / compact JSON (`v2:*`, ~3–15 KB)** rather than caching 1–2 MB raw HTML blobs so subsequent hits skip both raw HTML allocation and `Html::parse_document` completely.
3. **Make Ref-Count Clones Explicit (`Arc::clone`)**:
   - Consider enabling `clippy::clone_on_ref_ptr` so shared handles must be written `Arc::clone(&state)` — visually separating O(1) pointer increments from heap clones.

---

## 6. Confined `unsafe` & Mandatory `// SAFETY:` Invariants

- Confine `unsafe` strictly to unavoidable OS/C FFI (`libc::malloc_trim`, `libc::prctl`, `memmap2`, `io_uring`) or audited SIMD primitives — **never** use `unsafe` to silence the borrow checker.
- Every `unsafe` block **must** carry an immediately preceding `// SAFETY:` comment explaining why every precondition holds:
  ```rust
  #[cfg(all(target_os = "linux", target_env = "gnu"))]
  // SAFETY: `malloc_trim(0)` is a thread-safe glibc FFI call taking a valid pad argument.
  unsafe {
      libc::malloc_trim(0);
  }
  ```
- Audit third-party crate `unsafe` usage in security-sensitive services with `cargo geiger`.

---

## 7. Typed Schemas Over `serde_json::Value` & Dynamic Erasure

Never return `serde_json::Value` or `serde_json::json!({...})` for API routes or upstream responses whose structure is known.

### Handling Messy Real-World Upstream JSON Without `serde_json::Value`

Upstream APIs (especially PHP/legacy endpoints) often mix `"123"` vs `123` or return `{}` / `{"0": "tagA"}` vs `["tagA"]`. Model those quirks with small reusable typed adapters instead of falling back to untyped trees:

```rust
use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Typed scalar for API fields that inconsistently alternate between JSON strings and numbers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum StringOrNum {
    Str(String),
    U64(u64),
    I64(i64),
    F64(f64),
}

impl StringOrNum {
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Self::U64(n) => Some(*n),
            Self::I64(n) => u64::try_from(*n).ok(),
            Self::Str(s) => s.trim().parse::<u64>().ok(),
            Self::F64(_) => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::F64(n) => Some(*n),
            Self::U64(n) => Some(*n as f64),
            Self::I64(n) => Some(*n as f64),
            Self::Str(s) => s.trim().parse::<f64>().ok(),
        }
    }
}

impl fmt::Display for StringOrNum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Str(s) => f.write_str(s),
            Self::U64(n) => write!(f, "{n}"),
            Self::I64(n) => write!(f, "{n}"),
            Self::F64(n) => write!(f, "{n}"),
        }
    }
}

/// Deserializes optional fields that arrive as either JSON arrays (`[...]`) or sparse index maps (`{"0": "..."}`).
pub fn deserialize_opt_string_seq_or_map<'de, D>(
    deserializer: D,
) -> Result<Option<Vec<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    struct SeqOrMapVisitor;

    impl<'de> Visitor<'de> for SeqOrMapVisitor {
        type Value = Option<Vec<String>>;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("null, a sequence of strings, or a map of strings")
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_some<D2>(self, deserializer: D2) -> Result<Self::Value, D2::Error>
        where
            D2: Deserializer<'de>,
        {
            deserializer.deserialize_any(self)
        }

        fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
            while let Some(val) = seq.next_element::<String>()? {
                items.push(val);
            }
            Ok(Some(items))
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut items = Vec::with_capacity(map.size_hint().unwrap_or(0));
            while let Some((_, val)) = map.next_entry::<IgnoredAny, String>()? {
                items.push(val);
            }
            Ok(Some(items))
        }
    }

    deserializer.deserialize_option(SeqOrMapVisitor)
}
```

- Reserve `serde_json::Value` **strictly** for genuinely schema-less payloads (e.g., arbitrary user GraphQL `$variables` or JSON-RPC MCP tool arguments).
- In GraphQL gateways (`async-graphql`), expose typed response structs through `async_graphql::Json<MyTypedResponse>` to preserve exact JSON output parity without losing Rust compile-time field safety.

---

## 8. Minimal Lifetimes, Shallow DRY Helpers, Error Hygiene & Uncached Smoke Tests

1. **Minimal Lifetimes**: Restrict `'a` strictly to zero-copy borrows (`slice_head_meta<'a>`, `slice_tag_window<'a>`) and RAII guards (`InFlightGuard<'a>`). Do not introduce `impl Into<String>` or stacked `'a, 'b` generics where `&str` or `String` suffices.
2. **DRY Shared Helpers & Shallow Functions**: If helper logic repeats across >= 2 modules/providers (e.g., `fetch_parsed`, `slice_list_window`, `pick_random_item`, Serde visitors), extract one shared helper in `util.rs` or a core module. Keep handler/parser functions concise with early returns.
3. **No Silent Error Swallowing**: Never discard errors from file/network/cache I/O via `let _ = ...;` or ad-hoc `eprintln!("{e:?}")` in request paths; propagate `Result<T, AppError>` via `?` and log via `tracing` after masking credentials (`sanitize_url_credentials`). Reserve `let _ =` strictly for intentionally best-effort operations (e.g., URL credential redaction or detached `spawn_blocking` handles).
4. **Uncached Smoke-Test Discipline**: Never certify memory plateaus or schema stability by hitting cached endpoints alone. Always exercise **uncached `/random` + fresh distinct IDs** first (cache-miss burst) — cached hits hide both HTML AST allocator spikes and rare upstream payload quirks.

---

## 9. Anti-Slop Verification Checklist

Run before marking any Rust PR or refactor ready:
- [ ] Crate roots enforce `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::undocumented_unsafe_blocks, clippy::indexing_slicing, clippy::string_slice))]`.
- [ ] `cargo clippy --all-targets -- -D warnings` passes with zero warnings and zero runtime `#[allow(...)]` suppressions.
- [ ] Zero `panic!()` workarounds in runtime `LazyLock` / parser paths (`assert!(SEL_*.is_some())` / `lazy_regex!` verified in tests).
- [ ] Every `unsafe` block is FFI-justified and preceded by a `// SAFETY:` invariant comment.
- [ ] Known JSON contracts use typed structs / `StringOrNum` / Serde visitors instead of `serde_json::Value` or `json!()`.
- [ ] Uncached `/random` + fresh-ID smoke tests pass alongside unit tests before claiming steady-state RSS numbers.

---

## Trade-Offs: Pros, Cons & When to Skip

| Pattern | Pros | Cons | When to Skip |
| --- | --- | --- | --- |
| **Crate-Root 6-Lint `deny(...)`** (`unwrap_used`, `expect_used`, `panic`, `undocumented_unsafe_blocks`, `indexing_slicing`, `string_slice`) | Stops panic paths, unchecked slice/string slicing, and silent `unsafe` at compile time without cluttering `#[cfg(test)]` with `#[allow]` | Tight index-heavy algorithms (custom parsers/SIMD loops) require `.get()`, iterators, or `slice_utf8_clamped` | Keep everywhere in services/libraries; only locally `#[allow(clippy::indexing_slicing)]` with a documented bounds proof on a verified hot inner byte loop |
| **Fallible `Option<Regex>` / `Option<Selector>` + Tests vs `lazy-regex`** | Zero new crate dependencies and zero runtime `panic!()` paths | Slightly more verbose access (`select_first` / `capture_group`); pattern typos fail in `cargo test` unless `lazy_regex!` is used | Prefer `lazy_regex!` if compile-time regex checks are wanted and adding the crate is fine |
| **Typed Structs + `StringOrNum` + `SeqOrMapVisitor` vs `serde_json::Value`** | Eliminates dynamic JSON AST allocations, catches contract drift early, and handles inconsistent PHP maps safely | More boilerplate structs when upstream adds many nested fields | Keep `serde_json::Value` **only** for genuinely schemaless JSON (user GraphQL `$variables`, arbitrary webhook/RPC envelopes) |
| **`clippy::clone_on_ref_ptr` vs Blanket `clippy::pedantic`** | Forces explicit `Arc::clone(&x)` without drowning the team in style nitpicks | Requires updating `.clone()` calls on `Arc`/`Rc` handles | Enable `clone_on_ref_ptr` on concurrency-heavy crates; **skip** blanket `#![deny(clippy::pedantic)]` unless opted in selectively |
