# Lustpress — Agent Operating Guide

This document defines the engineering standards, architecture, and verification workflow for **Lustpress**.

---

## 1. Project Overview & Architecture

- **Project**: `lustpress` — Rust REST + GraphQL API (`Axum 0.8` + `async-graphql 7`) wrapping 8 video scraper/API backends.
- **Language / Edition**: Rust `1.96.0+` (`2024` Edition).
- **Runtime & Allocator**: Tokio multi-thread runtime + standard system allocator. Runtime and allocator limits (`TOKIO_WORKER_THREADS`, `DISABLE_THP`, `MALLOC_TRIM`, `CACHE_COMPRESS`, and glibc `MALLOC_*`) are **opt-in** and default to native OS/runtime behavior when unset.
- **Memory Management Strategy**: Byte-bounded Moka in-memory fallback (`CACHE_MAX_BYTES`, default `16 MiB`) or remote Redis (`REDIS_URL`), parsed-JSON response caching (`v2:*` via `FetchService::fetch_parsed`) dropping raw `axum::body::Bytes` before cache writes, immediate `scraper::Html` AST drop after extraction, and offloaded Gzip/trimming when opt-in flags are enabled.
- **Core Dependencies**: `axum` 0.8, `tower` / `tower-http`, `reqwest` 0.13 (`rustls` TLS + HTTP/HTTPS/SOCKS5 proxy via `PROXY_URL`), `scraper` 0.29, `deadpool-redis` 0.23, `moka` 0.12, `flate2` (opt-in `CACHE_COMPRESS`), `async-graphql` 7.

---

## 2. Engineering Rules

1. **Zero-Panic, Checked Slicing & Lint Discipline**:
   - `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::undocumented_unsafe_blocks, clippy::indexing_slicing, clippy::string_slice, clippy::clone_on_ref_ptr))]` is enforced in `src/lib.rs`, `src/main.rs`, and `src/bin/*.rs` (keeping `#[cfg(test)]` free of repetitive `#[allow(...)]`). Propagate errors via `Result<T, AppError>` or safe fallbacks.
   - Do **not** work around `unwrap_used`/`expect_used` by writing `match ... { Ok(v) => v, Err(e) => panic!(...) }` in runtime code. For new static regexes/CSS selectors or fallible init, use `Option`/`Result` helpers (`static_selector`, `static_regex`, verified `is_some()` in unit tests) or compile-time-checked definitions.
   - **Checked Indexing & Safe Slicing**: Never use unchecked vector/slice indexing (`vec[i]`, `&s[start..end]`) on dynamic or parsed input (`clippy::indexing_slicing`, `clippy::string_slice`); prefer `.get(i)`, `.get(start..end)`, `.first()`, `.split_once()`, `.starts_with()`, or `slice_utf8_clamped`.
   - Keep `is_valid_id` consistent across REST and GraphQL handlers for slug-based providers (`pornhub`, `xnxx`, `redtube`, `xvideos`, `xhamster`, `youporn`): allow single `.` (needed by `xvideos` IDs such as `video.xxx/slug`) while blocking `..`, `./`, `/.`, leading/trailing `.`, and query-injection characters. (`eporner` uses `clean_eporner_id`; `txxx` enforces numeric `u64`.)
2. **Idiomatic Ownership, Async Safety & Typed Schemas (Anti-Slop)**:
   - **Borrow Before `.clone()`**: Pass `&T` / `&str` references or consume owned collections with `into_iter()`/`take_random_item` in loops and parsers; write `Arc::clone(&x)` for shared handles (`clippy::clone_on_ref_ptr`).
   - **Strict `unsafe` + `// SAFETY:`**: Reserve `unsafe` strictly for unavoidable OS/C FFI (`libc::prctl`, `libc::malloc_trim`), never as a borrow-checker shortcut, and place an explicit `// SAFETY:` comment above every `unsafe` block stating its invariants (`clippy::undocumented_unsafe_blocks`).
   - **Async Reactor Isolation**: Never hold `std::sync::Mutex` / `std::sync::RwLock` guards across `.await` points, and never run blocking OS/FFI, filesystem, or heavy synchronous CPU/compression work directly on Tokio worker threads (`tokio::task::spawn_blocking` only).
   - **Typed Structs Over `serde_json::Value`**: Model known upstream/downstream schemas with explicit structs and custom `serde` helpers or `#[serde(untagged)]` enums (e.g., `deserialize_opt_string_seq_or_map` for PHP sparse maps vs arrays) rather than returning raw `serde_json::Value` / `serde_json::json!()` for fixed contracts.
   - **Minimal Lifetimes, DRY Helpers & Shallow Functions**: Keep `'a` lifetimes minimal and purpose-built (zero-copy HTML window slices and RAII guards such as `InFlightGuard<'a>`); avoid `impl Into<String>` bloat. Extract shared helpers (`slice_*`, `fetch_parsed`, shared Serde visitors) instead of duplicating logic across the 8 `src/providers/*` modules, and keep functions concise with shallow nesting and early returns.
   - **No Silent Error Swallowing**: Never ignore IO, network, or parse errors with `let _ =` or `.ok()` unless intentionally optional (document why); propagate `Result<T, AppError>` and log via `tracing` (with credentials sanitized) instead of ad-hoc `eprintln!`.
3. **Opt-In Runtime & Allocator Tuning (No Forced Defaults)**:
   - Keep Tokio worker threads, glibc allocator settings, and Linux THP at native defaults in `Dockerfile` and `src/main.rs` unless explicitly configured via env vars (`TOKIO_WORKER_THREADS`, `DISABLE_THP`, `MALLOC_TRIM`, `MALLOC_*`).
   - **Never** call `crate::util::trim_memory()` in HTTP middleware or per-request hot paths. Periodic `malloc_trim(0)` only runs when `MALLOC_TRIM=true` and must be offloaded via `tokio::task::spawn_blocking`.
4. **Zero-Copy Scans & Guarded DOM Pruning**:
   - Use byte-window scans (`bytes.windows(...)`) and shared window helpers (`slice_head_meta`, `slice_tag_window`, `slice_list_window`) to isolate minimal HTML slices (`&html_str[..]`) before building `scraper::Html` ASTs, dropping `Html` before any `.await`.
   - In search parsers, fall back to parsing full HTML **only** when `items.is_empty()` and the pruned slice is strictly shorter than `html_str.len()` so unpruned responses are never double-parsed.
5. **Bounded Cache, Non-Blocking Compression & Upstream Proxy**:
   - Use remote Redis (`PoolConfig::new(4)`) when `REDIS_URL` is set, or byte-weighted Moka (`CACHE_MAX_BYTES`, default `16 MiB`) in memory.
   - Cache parsed response JSON (`v2:*` via `FetchService::fetch_parsed`, skipping `/random` endpoints) rather than full raw HTML whenever possible, dropping `raw_bytes` immediately after parsing.
   - Cache Gzip compression (`CACHE_COMPRESS`, default `false`) is opt-in on writes; `CacheService::get` transparently decompresses legacy Gzip payloads (`0x1f, 0x8b`), offloading payloads `> 16 KiB` via `tokio::task::spawn_blocking`.
   - `PROXY_URL` (optional) accepts `http://`, `https://`, `socks5://`, or `socks5h://` and routes all `reqwest::Client` upstream requests (including `ipwho.is` in `GET /`).
   - Always redact `REDIS_URL` and `PROXY_URL` passwords with `crate::util::sanitize_url_credentials` before logging.
   - On PornHub challenge retries in `src/fetch.rs`, verify `retry_res.status().is_success()` before reading/caching the response body.

---

## 3. Optional Reference: `rust-shapeshift`

The `.agents/skills/rust-shapeshift/` skill and `rust-shapeshift` MCP tools (`inspect_struct_layout`, `calculate_hardware_budget`, `explain_recipe`) are available as advisory references for Rust memory layout and async safety.

> Note: `AGENTS.md` overrides `rust-shapeshift`'s aggressive container defaults—do **not** re-add `ENV MALLOC_ARENA_MAX=2`, `TOKIO_WORKER_THREADS=2`, `MALLOC_MMAP_THRESHOLD_`, or per-request `malloc_trim` to `Dockerfile` or request middleware.

---

## 4. Standard Verification Workflow

Before reporting completion or committing changes, run:

```bash
# 1. Check formatting
cargo fmt --check

# 2. Run strict Clippy with zero warnings
cargo clippy --all-targets -- -D warnings

# 3. Execute locked unit tests
cargo test --locked

# 4. Verify locked release build
cargo build --release --locked
```

> Also verify uncached endpoints (`/random` + fresh distinct IDs) in live smoke checks alongside unit tests before claiming steady-state RSS numbers or upstream schema stability.

---

## 5. Directory Structure Quick Reference

```text
lustpress/
├── .cargo/config.toml         # Cargo aliases (dev, prod, lint, fmt-check, test-*)
├── .env.schema                # Documented env defaults & opt-in tuning/proxy examples
├── .agents/skills/            # Optional reference skills (rust-shapeshift)
├── src/
│   ├── lib.rs                 # Library root & panic-denial Clippy lints
│   ├── main.rs                # Entrypoint, opt-in THP/worker tuning, cache maintenance loop
│   ├── config.rs              # Env parsing, PROXY_URL validation, opt-in flags & defaults
│   ├── state.rs               # AppState, CacheService, proxy-aware reqwest client, geo-IP cache
│   ├── fetch.rs               # Upstream HTTP fetch, v2:* JSON cache (Bytes), PH challenge solver
│   ├── metrics.rs             # Prometheus metrics, opt-in spawn_blocking trim, RAII InFlightGuard
│   ├── model.rs               # Shared REST & GraphQL response structs
│   ├── util.rs                # trim_memory(), sanitize_url_credentials(), encode_query(), is_valid_id(), slice_*
│   ├── cache/mod.rs           # Redis Pool (4 conns) & byte-weighted Moka (+ opt-in Gzip)
│   ├── error.rs               # AppError, SafeQuery, JSON 404 fallback
│   ├── graphql/mod.rs         # Optional async-graphql schema (/graphql via LUSTPRESS_GRAPHQL)
│   ├── routes/                # Router setup, status (/), Swagger UI (/docs) & OpenAPI (/docs/json)
│   └── providers/             # Scraper/API modules (pornhub, redtube, xvideos, xnxx, xhamster, youporn, eporner, txxx)
├── resources/swagger.json     # OpenAPI 3.0.3 spec served at /docs/json
├── Dockerfile                 # Multi-stage build, non-root user (native runtime defaults)
└── AGENTS.md                  # This file
```
