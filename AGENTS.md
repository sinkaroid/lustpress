# Lustpress — Agent Operating Guide

This document defines the engineering standards, architecture, and verification workflow for **Lustpress**.

---

## 1. Project Overview & Architecture

- **Project**: `lustpress` — Rust REST + GraphQL API (`Axum 0.8` + `async-graphql 7`) wrapping 8 video scraper/API backends.
- **Language / Edition**: Rust `1.96.0+` (`2024` Edition).
- **Runtime & Allocator**: Tokio multi-thread runtime + standard system allocator. Runtime and allocator limits (`TOKIO_WORKER_THREADS`, `DISABLE_THP`, `MALLOC_TRIM`, `CACHE_COMPRESS`, and glibc `MALLOC_*`) are **opt-in** and default to native OS/runtime behavior when unset.
- **Memory Management Strategy**: Byte-bounded Moka in-memory fallback (`CACHE_MAX_BYTES`, default `16 MiB`) or remote Redis (`REDIS_URL`), immediate `scraper::Html` AST drop after extraction, and offloaded Gzip/trimming when opt-in flags are enabled.
- **Core Dependencies**: `axum` 0.8, `tower` / `tower-http`, `reqwest` 0.13 (`rustls` TLS + HTTP/HTTPS/SOCKS5 proxy via `PROXY_URL`), `scraper` 0.29, `deadpool-redis` 0.23, `moka` 0.12, `flate2` (opt-in `CACHE_COMPRESS`), `async-graphql` 7.

---

## 2. Engineering Rules

1. **Zero-Panic & Validation Parity**:
   - `#![deny(clippy::unwrap_used, clippy::expect_used)]` is enforced in `src/lib.rs` and `src/main.rs` (only `#[cfg(test)]` modules may `#[allow(...)]`); propagate errors via `Result<T, AppError>` or safe fallbacks.
   - Keep `is_valid_id` consistent across REST and GraphQL handlers for slug-based providers (`pornhub`, `xnxx`, `redtube`, `xvideos`, `xhamster`, `youporn`): allow single `.` (needed by `xvideos` IDs such as `video.xxx/slug`) while blocking `..`, `./`, `/.`, leading/trailing `.`, and query-injection characters. (`eporner` uses `clean_eporner_id`; `txxx` enforces numeric `u64`.)
2. **Opt-In Runtime & Allocator Tuning (No Forced Defaults)**:
   - Keep Tokio worker threads, glibc allocator settings, and Linux THP at native defaults in `Dockerfile` and `src/main.rs` unless explicitly configured via env vars (`TOKIO_WORKER_THREADS`, `DISABLE_THP`, `MALLOC_TRIM`, `MALLOC_*`).
   - **Never** call `crate::util::trim_memory()` in HTTP middleware or per-request hot paths. Periodic `malloc_trim(0)` only runs when `MALLOC_TRIM=true` and must be offloaded via `tokio::task::spawn_blocking`.
3. **Zero-Copy Scans & Guarded DOM Pruning**:
   - Use byte-window scans (`bytes.windows(...)`) for raw payload checks (e.g. `leastFactor` detection in `src/fetch.rs`) and slice `&html_str[..end_pos]` before building `scraper::Html` ASTs, dropping `Html` before any `.await`.
   - In search parsers, fall back to parsing full HTML **only** when `items.is_empty() && end_pos < html_str.len()` so unpruned responses are never double-parsed.
4. **Bounded Cache, Non-Blocking Compression & Upstream Proxy**:
   - Use remote Redis (`PoolConfig::new(16)`) when `REDIS_URL` is set, or byte-weighted Moka (`CACHE_MAX_BYTES`, default `16 MiB`) in memory.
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
│   ├── fetch.rs               # Upstream HTTP fetch, PH challenge solver & byte-window scan
│   ├── metrics.rs             # Prometheus metrics, opt-in spawn_blocking trim, RAII InFlightGuard
│   ├── model.rs               # Shared REST & GraphQL response structs
│   ├── util.rs                # trim_memory(), sanitize_url_credentials(), encode_query(), is_valid_id()
│   ├── cache/mod.rs           # Redis Pool (16 conns) & byte-weighted Moka (+ opt-in Gzip)
│   ├── error.rs               # AppError, SafeQuery, JSON 404 fallback
│   ├── graphql/mod.rs         # Optional async-graphql schema (/graphql via LUSTPRESS_GRAPHQL)
│   ├── routes/                # Router setup, status (/), Swagger UI (/docs) & OpenAPI (/docs/json)
│   └── providers/             # Scraper/API modules (pornhub, redtube, xvideos, xnxx, xhamster, youporn, eporner, txxx)
├── resources/swagger.json     # OpenAPI 3.0.3 spec served at /docs/json
├── Dockerfile                 # Multi-stage build, non-root user (native runtime defaults)
└── AGENTS.md                  # This file
```
