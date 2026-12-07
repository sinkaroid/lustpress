# Linux Memory Allocator Tuning & Low-Level Libc ABI Hardening
1. Why native glibc and Tokio defaults must be preserved out-of-the-box (opt-in deploy-time tuning only).
2. Opt-in runtime environment tuning (`MALLOC_ARENA_MAX`, `MALLOC_MMAP_THRESHOLD_`, `MALLOC_TRIM_THRESHOLD_`, `MALLOC_TOP_PAD_`, `TOKIO_WORKER_THREADS`, `MALLOC_TRIM`) & throughput vs RSS trade-offs.
3. How to avoid the **`libc.so` / GLIBC version mismatch** disaster in Docker multi-stage builds.
4. Why `malloc_trim` fails on Alpine (musl vs glibc target environments) and why per-request/reactor-thread `malloc_trim` causes regressions.

---

## 1. The Low-Level Docker `libc.so` Trap

When a Rust binary links to C libraries (such as `libc`, `libssl`, `libcrypto`), the compiled binary dynamically references specific symbol versions from `/lib/x86_64-linux-gnu/libc.so.6`.

### Why Builds Break:
1. **GLIBC Version Mismatch**:
   If your `builder` image uses a newer Debian/Ubuntu release than your `runtime` image (for example, building on Debian Trixie with `GLIBC_2.38` and running on Debian Bookworm with `GLIBC_2.36`), the container crashes on start:
   ```text
   /app/binary: /lib/x86_64-linux-gnu/libc.so.6: version 'GLIBC_2.38' not found
   ```
2. **The Alpine / Musl Trap (`malloc_trim` is GNU-only)**:
   `libc::malloc_trim(0)` is a **GNU glibc-specific extension**. It does NOT exist in `musl` libc on Alpine. If you attempt to run on Alpine or compile with `musl`, linking will fail or crash.
3. **Missing CA Certificates & SSL Dynamic Libraries**:
   Without `ca-certificates` and the matching runtime OpenSSL package (e.g. `libssl3` on Debian Bookworm), TLS requests via `reqwest` fail immediately with certificate verification errors or missing `libssl.so.3`.

---

## 2. Multi-Dimensional Decision Gate: Assess Context & Ask First!

Before recommending or setting any allocator/Tokio environment variables, evaluate **all relevant dimensions** with the user (do not rely on a single "busy vs idle" rule):

1. **Repository Scope & Blast Radius (Public OSS vs Private Internal)**:
   - For **public OSS repos, published Docker images (`ghcr.io`), or crates (`crates.io`)**: **NEVER** hardcode `MALLOC_ARENA_MAX=2`, `MALLOC_MMAP_THRESHOLD_`, `MALLOC_TRIM_THRESHOLD_`, `MALLOC_TOP_PAD_`, `TOKIO_WORKER_THREADS=2`, or default `malloc_trim` into `Dockerfile` or `main.rs`. Downstream users run on unpredictable hardware; public artifacts must preserve safe native defaults and expose tuning strictly as documented opt-in (`docker run -e`).
2. **Hardware, Cgroup & Co-Tenancy**:
   - Dedicated 8 vCPU / 16 GB server (even if low traffic) → keep native Tokio & glibc defaults; clamping `TOKIO_WORKER_THREADS=2` or forcing `mmap` syscalls wastes hardware capacity.
   - Tight container/VPS (e.g. `1–2 vCPU`, `256–512 MB` RAM, or sharing host RAM with Redis/Postgres) → inspect whether CFS CPU quota or memory ceiling warrants opt-in tuning.
3. **SLA Priority & Traffic Shape**:
   - Latency-sensitive / high-QPS (`p99` priority) → avoid low `MALLOC_MMAP_THRESHOLD_` (`mmap`/`munmap` + TLB churn) and avoid per-request `malloc_trim`; consider `tikv-jemallocator` if RSS fragments.
   - Private / low-QPS / tight-RSS container → opt-in deploy-time `MALLOC_ARENA_MAX=2`, `MALLOC_MMAP_THRESHOLD_=131072`, `MALLOC_TRIM_THRESHOLD_=131072`, `MALLOC_TOP_PAD_=65536` (and optionally `TOKIO_WORKER_THREADS` matching vCPU + `MALLOC_TRIM=true` via `spawn_blocking`).

| Scenario | Recommended Action | Why |
| :--- | :--- | :--- |
| **Public OSS / Published Image / Multi-Core Server / Latency-First** | Keep `TOKIO_WORKER_THREADS`, `MALLOC_*`, and `MALLOC_TRIM` **unset** by default. Document as opt-in only. | Protects downstream users from silent throughput/latency regressions; avoids arena lock contention and kernel syscall overhead. |
| **Private / Tight-RSS Container (`≤512 MB` or shared host) + Low/Moderate QPS** | Suggest opt-in deploy-time env (`docker run -e` / K8s):<br>`MALLOC_ARENA_MAX=2`<br>`MALLOC_MMAP_THRESHOLD_=131072`<br>`MALLOC_TRIM_THRESHOLD_=131072`<br>`MALLOC_TOP_PAD_=65536`<br>*(Optional: `TOKIO_WORKER_THREADS` = vCPU, `MALLOC_TRIM=true` via `spawn_blocking`)* | Immediate `munmap` and bounded arenas prevent OOMKilled on small RAM budgets while low QPS keeps syscall overhead negligible. |
| **High-Concurrency Service with Confirmed Glibc Arena Bloat** | Evaluate `tikv-jemallocator` (`dirty_decay_ms:1000,background_thread:true`) rather than throttling glibc with `MALLOC_MMAP_THRESHOLD_`. | Reclaims memory asynchronously without forcing `mmap` syscalls on every >128KB allocation. |

---

## 3. Hardened Production Dockerfile (Bulletproof Glibc ABI)

To guarantee 100% binary-ABI compatibility and zero `libc.so` errors without imposing throughput regressions by default:
- Pin the **exact same Debian codename** for both Builder and Runtime (e.g. `bookworm` and `bookworm-slim`).
- Install `ca-certificates` and `libssl3` in the runtime layer.
- Keep `Dockerfile` free of hardcoded `TOKIO_WORKER_THREADS` and `MALLOC_*` overrides so Tokio (`available_parallelism()`) and glibc keep native throughput defaults when deployed normally.
- Pass memory-containment variables at deploy time (`docker run -e ...` or K8s manifest) only when running under strict RSS budgets.

```dockerfile
# ========================================================
# STAGE 1: Builder (Exact Debian Bookworm glibc 2.36)
# ========================================================
FROM rust:1.96-slim-bookworm AS builder

# Install build dependencies for C-extensions & OpenSSL
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /usr/src/app
COPY . .

# Build stripped release binary
RUN cargo build --release

# ========================================================
# STAGE 2: Runtime (Identical Debian Bookworm glibc 2.36)
# ========================================================
FROM debian:bookworm-slim

# Install runtime dependencies: matching libssl and root CA certs
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /usr/src/app/target/release/app_binary /app/app_binary

# Keep native runtime/allocator defaults in Dockerfile; tune via `docker run -e` when needed:
ENV PORT=3000

# --------------------------------------------------------
# OPTIONAL DEPLOY-TIME TUNING (Pass via `docker run -e` ONLY for private/low-traffic/tight-RSS workloads!)
# Do NOT enable on heavy-traffic public APIs unless profiling confirms RSS bloat.
# --------------------------------------------------------
# -e MALLOC_ARENA_MAX=2
# -e MALLOC_MMAP_THRESHOLD_=131072
# -e MALLOC_TRIM_THRESHOLD_=131072
# -e MALLOC_TOP_PAD_=65536
# -e TOKIO_WORKER_THREADS=2
# -e MALLOC_TRIM=true               (Opt-in background spawn_blocking malloc_trim(0))

EXPOSE 3000

# Run binary
CMD ["/app/app_binary"]
```

---

## 4. Deep Dive: Opt-In Deploy-Time Environment Knobs (Conditional by Traffic)

Hardcoding `TOKIO_WORKER_THREADS=2` or aggressive `MALLOC_*` variables in `Dockerfile` or `main.rs` degrades multi-core throughput, causes allocator lock contention, and forces repeated `mmap`/`munmap` syscalls and page faults on HTML/JSON buffers. **Keep all of these unset by default** so native Tokio (`available_parallelism()`) and glibc behavior apply on busy APIs, and **only suggest them** when the user confirms a private, low-traffic, or strict-RSS deployment.

### 1. `TOKIO_WORKER_THREADS`
- **What it does**: Manually defines the number of worker threads in Tokio's multi-threaded work-stealing scheduler (`tokio::runtime::Runtime`).
- **When to consider**: Container environments (Kubernetes, Docker with CFS CPU limits like `cpus: "1"` or `resources.limits.cpu: "1"`). By default, `std::thread::available_parallelism()` may inspect the host node's physical CPU cores (e.g. 64 or 128 cores), spawning dozens of idle worker threads inside a fractional-core container.
- **Trade-offs**:
  - **Pros (Memory & Latency)**: Prevents thread explosion, reduces OS thread stack allocation (~2MB per thread reserved virtual memory), and eliminates catastrophic context-switching contention under CFS CPU bandwidth limits.
  - **Cons (Throughput Ceiling)**: If the container CPU limit is increased dynamically or runs compute-bound Rayon tasks, hardcoding this value caps parallelism unless updated.
  - **Recommendation**: Set in Kubernetes deployment manifests or container environment to match allotted CPU cores (e.g. `2`). Keep unset for bare-metal or dedicated VM deployments where Tokio should scale across all available physical cores.

---

### 2. `MALLOC_MMAP_THRESHOLD_` *(Note the trailing underscore!)*
- **What it does**: Specifies the allocation size threshold (in bytes) above which glibc allocates memory directly via the `mmap()` syscall instead of sub-allocating from the heap arena (`brk`/`sbrk`). When memory allocated via `mmap()` is freed (`drop`), glibc immediately invokes `munmap()`, instantly returning the physical pages back to the Linux kernel.
- **The glibc Trap (Dynamic Thresholding)**: By default, glibc dynamically increases `mmap_threshold` up to **32MB** on 64-bit systems. When transient large allocations occur (e.g. Serde JSON parsing, scraper DOM trees, database bulk fetches), glibc stretches the threshold and retains large buffers inside arena heaps, leaving physical RSS elevated indefinitely.
- **The Syntax Trap**: Glibc environment variables for `mallopt` parameters **strictly require a trailing underscore** (`MALLOC_MMAP_THRESHOLD_`). Writing `MALLOC_MMAP_THRESHOLD=131072` (without underscore) is silently ignored by glibc.
- **Trade-offs**:
  - **Pros (RSS Containment)**: Any temporary buffer $\ge$ the threshold (e.g. `131072` / 128KB or `65536` / 64KB) is guaranteed to be returned to the OS kernel immediately upon deallocation. This stops the notorious "sawtooth" memory creep in microservices handling large request payloads.
  - **Cons (Throughput & CPU Syscalls)**: `mmap()` and `munmap()` are kernel syscalls requiring page table manipulation, kernel lock acquisition, and TLB invalidation. If a hot loop frequently allocates and frees buffers around this size threshold (e.g. 50,000 req/sec allocating 150KB buffers), CPU utilization will increase by 5%–15% and tail latency (p99) may degrade.
  - **Recommendation**: **Opt-In for Low-Traffic / Tight-RSS Only**. Suggest `131072` (or `65536`) when the user confirms a private/low-consume workload with tight RAM limits. For high-traffic, latency-sensitive services, **do not set this**—keep the glibc default.

---

### 3. `MALLOC_TRIM_THRESHOLD_` & `MALLOC_TOP_PAD_` *(Trailing underscores required)*
- **What they do**:
  - `MALLOC_TRIM_THRESHOLD_`: Controls the amount of contiguous free memory kept at the top of the heap before glibc automatically calls `sbrk()` negative to return pages to the OS. Default is typically 128KB or dynamically adjusted.
  - `MALLOC_TOP_PAD_`: Determines how much padding is added when expanding the heap via `sbrk`, and how much cushion is preserved when trimming.
- **Trade-offs**:
  - **Pros (Automated Trimming)**: Eagerly releases free memory from the heap top back to the operating system without having to implement periodic application-level `libc::malloc_trim(0)` loops in Rust code.
  - **Cons (Syscall Churn)**: Frequent expansion and contraction of the heap top triggers repeated `brk`/`sbrk` syscalls, introducing mild CPU overhead under fluctuating workloads.
  - **Recommendation**: **Opt-In for Low-Traffic / Tight-RSS Only**. Recommended values when the user opts into low-memory tuning: `MALLOC_TRIM_THRESHOLD_=131072` and `MALLOC_TOP_PAD_=65536`. For busy APIs, keep unset.

---

### 4. Trade-Off Comparison Matrix

| Environment Variable | Glibc / Tokio Default | Tuned Value | Primary Benefit (RSS / Stability) | Trade-Off / Risk (Throughput / CPU) | When to Use |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `MALLOC_ARENA_MAX` | `8 × CPU_CORES` | `2` | Eliminates multi-thread arena memory multiplication. | Lock contention across threads during concurrent small allocations (`html5ever`/`serde_json`). | **Opt-In** via `docker run -e` for RSS-constrained multi-threaded services. |
| `TOKIO_WORKER_THREADS` | `available_parallelism()` | `2`–`4` | Prevents thread explosion inside CFS-limited containers. | Hard-caps Tokio parallelism if container CPU quota is increased. | Containers with CPU limits (`requests.cpu` / `limits.cpu`). |
| `MALLOC_MMAP_THRESHOLD_` | Dynamic (up to 32MB) | `131072` (128KB) | Immediate kernel page release (`munmap`) for large buffers. | Kernel syscall overhead (`mmap`/`munmap`) & TLB shootdowns under high allocation churn. | Strict RSS ceilings (<100MB) or memory-leaking payload endpoints. |
| `MALLOC_TRIM_THRESHOLD_` | Dynamic / 128KB | `131072` (128KB) | Auto-trims top of heap without manual `malloc_trim(0)`. | More frequent `sbrk` kernel calls during rapid allocation bursts. | Private / low-traffic services needing fast memory reclamation. |
| `MALLOC_TOP_PAD_` | 0 or 128KB | `65536` (64KB) | Tighter heap expansion padding. | Slightly more frequent heap expansion calls. | Paired with `MALLOC_TRIM_THRESHOLD_`. |

---

## 5. Safe Opt-In & Offloaded Rust Code for `malloc_trim`

> [!CAUTION]
> **Never call `libc::malloc_trim(0)` synchronously on Tokio async worker threads or in per-request HTTP middleware!** Calling `malloc_trim(0)` acquires arena locks across the heap and forces kernel `madvise` page decommitment + re-faults on subsequent requests, severely degrading p99 latency under traffic. Always gate it behind an opt-in config flag (`MALLOC_TRIM=true`, default `false`) and execute it inside `tokio::task::spawn_blocking`.

Because `malloc_trim` is GNU glibc specific, protect it in your Rust source code so that it only compiles when targeting GNU Linux. This ensures your code doesn't break if someone builds on macOS, Windows, or an Alpine musl target:

### `Cargo.toml`
```toml
[target.'cfg(target_os = "linux")'.dependencies]
libc = "0.2"
```

### `src/util.rs` & Background Task
```rust
/// Release unused glibc allocator heap pages back to the Linux kernel.
/// Guarded with `target_env = "gnu"` so it compiles safely and won't panic on musl/macOS/Windows.
/// IMPORTANT: Only invoke inside `tokio::task::spawn_blocking` when opt-in `MALLOC_TRIM=true` is enabled.
#[inline]
pub fn trim_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: `libc::malloc_trim(0)` is thread-safe in glibc and takes a valid pad size.
    unsafe {
        libc::malloc_trim(0);
    }
}

// Inside background telemetry loop (ONLY when config.malloc_trim == true):
// if malloc_trim_enabled {
//     let _ = tokio::task::spawn_blocking(crate::util::trim_memory).await;
// }
```

---

## 6. Why Glibc (`x86_64-unknown-linux-gnu`) is the Primary Backend Target

Both production reference projects strictly target **`x86_64-unknown-linux-gnu`** (Debian Bookworm) rather than Alpine/musl:

1. **Musl Concurrency Performance Penalty**:
   - The default allocator in `musl` (`mallocng`) is optimized for minimal binary footprint, not high-concurrency throughput.
   - Under heavy Tokio multi-threaded traffic, musl suffers severe lock contention during simultaneous allocations/deallocations, often degrading throughput by 30%–50% compared to glibc.
   - Musl does **not** provide `malloc_trim`. Once memory is mapped, there is no low-level API to force unmapped page return.

2. **The Glibc Arena Tradeoff (And How It's Solved)**:
   - Glibc provides raw multi-threaded throughput, but introduces aggressive arena creation (`8 * CPU_CORES`), causing RSS phantom bloat.
   - Opt-in deployment containment recipe (only when strict RSS caps demand it):
     - `-e MALLOC_ARENA_MAX=2` via `docker run` / K8s env to limit arena fragmentation.
     - Opt-in `MALLOC_TRIM=true` calling `libc::malloc_trim(0)` offloaded via `tokio::task::spawn_blocking`.

3. **Strict Docker Base Image Pairing (Preventing `libc.so` Crashes)**:
   - Dynamic linking requires that the runner image glibc version is identical to the builder image.
   - NEVER mismatch codenames (e.g., building on Trixie/Sid and running on Bookworm).
   - Always pair identical stages:
     ```dockerfile
     FROM rust:1.96-slim-bookworm AS builder
     ...
     FROM debian:bookworm-slim
     ```
