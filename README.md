<div align="center">
<a href="http://localhost:3000/"><img width="500" src="resources/project/images/lustpress-node_1.webp" alt="lustpress"></a>

<h4 align="center">Unified REST + GraphQL API for PornHub and other R18 websites</h4>
<p align="center">
	<a href="https://github.com/sinkaroid/lustpress/actions/workflows/playground.yml"><img src="https://github.com/sinkaroid/lustpress/workflows/Playground/badge.svg"></a>
	<a href="https://codeclimate.com/github/sinkaroid/lustpress/maintainability"><img src="https://api.codeclimate.com/v1/badges/29a2be78f853f9e3a4a3/maintainability" /></a>
</p>

Lustpress was originally named Lust and Express (legacy name).
The motivation of this project is carry an actionable data related to pornhub and other r18 sites with gather, similar design pattern, endpoint bindings, and consistent structure in mind.

<a href="https://sinkaroid.github.io/lustpress">Playground</a> •
<a href="https://github.com/sinkaroid/lustpress/blob/master/CONTRIBUTING.md">Contributing</a> •
<a href="https://github.com/sinkaroid/lustpress/issues/new/choose">Report Issues</a>

</div>

---

<a href="http://localhost:3000/"><img align="right" src="resources/project/images/nun.webp" width="320"></a>

- [Lustpress](#)
  - [The problem](#the-problem)
  - [The solution](#the-solution)
  - [Features](#features)
    - [Running tests](#running-tests)
  - [Prerequisites](#prerequisites)
    - [Installation](#installation)
      - [Docker](#docker)
      - [Manual](#manual)
    - [Tests](#tests--quality-assurance)
  - [Playground](https://sinkaroid.github.io/lustpress)
    - [Routing](#playground)
    - [Status response](#status-response)
  - [Ph Challenge Solver](#pornhub-js-challenge-solver)
    - [Proxy Support](#proxy-support)
      - [Paid Residential](#paid-residential--isp-proxy-providers)
      - [Free / Zero-Budget](#free--zero-budget-alternatives)
  - [Pronunciation](#pronunciation)
  - [Discontinued playground](#frequently-asked-questions)
  - [Legal](#legal)
  - [Microservices](#microservices)

## The problem

Many developers consume r18 websites as a source of data when building web applications. However, most of these sites — such as pornhub, redtube, and others — do not provide official APIs or public resources that can be easily integrated into applications.

As a result, developers often need to implement their own scraping logic, build multiple abstractions, and manually maintain integrations for each site.

Lustpress aims to simplify this process by providing a unified interface for accessing data across multiple r18 sites. Instead of maintaining separate implementations, developers can rely on Lustpress to reduce complexity and development overhead.

The current state of the service is **free to use**, meaning anonymous usage is allowed by default. No authentication is required unless you enable optional `LUSTPRESS_AUTH` API key protection, and **CORS is enabled** to support browser-based applications.

## The solution

Don't make it long, make it short. All processed through single rest endpoint bindings
<a href="https://sinkaroid.github.io/lustpress"><img src="resources/project/images/coverage.webp" width="800"></a>

## Features

- Aggregates data from multiple sites.
- Provides a consistent and structured response format across all sources.
- Extracted objects are normalized and reassembled to support extensibility.
- Unified interface supporting **get**, **search**, and **random** methods.
- Optional **`LUSTPRESS_AUTH` API key** protection (`Authorization: Bearer`, `X-API-Key`, or `?lustpress_auth=`).
- Primarily based on pure scraping techniques (with limited exceptions where required).

## Running tests

Some tests may fail in CI environments because certain websites restrict or block automated requests originating from CI infrastructure and shared IP ranges, but trying to keep up

| Site       | Status                                                                                                                                                                  | Get   | Search | Random | Related |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- | ------ | ------ | ------- |
| `pornhub`  | [![Test Scraper](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml) | `Yes` | `Yes`  | `Yes`  | `Yes`   |
| `xnxx`     | [![Test Scraper](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml) | `Yes` | `Yes`  | `Yes`  | `Yes`   |
| `redtube`  | [![Test Scraper](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml) | `Yes` | `Yes`  | `Yes`  | `Yes`   |
| `xvideos`  | [![Test Scraper](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml) | `Yes` | `Yes`  | `Yes`  | `Yes`   |
| `xhamster` | [![Test Scraper](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml) | `Yes` | `Yes`  | `Yes`  | `Yes`   |
| `youporn`  | [![Test Scraper](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml) | `Yes` | `Yes`  | `Yes`  | `Yes`   |
| `eporner`  | [![Test Scraper](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml) | `Yes` | `Yes`  | `Yes`  | `Yes`   |
| `txxx`     | [![Test Scraper](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/lustpress/actions/workflows/test-scraper.yml) | `Yes` | `Yes`  | `Yes`  | `Yes`   |

## Prerequisites

<table>
	<td><b>NOTE:</b> Rust 1.96.0 or higher / or simply just use docker</td>
</table>

To handle several requests, You also need [Redis](https://redis.io/) for persistent caching:

- You can use `docker pull ghcr.io/sinkaroid/lustpress-redis:latest` for full control.
- If just small usage or experimenting, You can get [redis.io/try-free](https://redis.io/try-free/) for demo and free tier available on [Redis Labs](https://redislabs.com/).

## Installation

Rename `.env.schema` to `.env` and fill the value with your own

```bash
# optional: require API key on provider REST routes and /graphql (default unset/empty = no auth)
# accepted via `Authorization: Bearer <key>`, `X-API-Key: <key>`, or `?lustpress_auth=<key>` (headers recommended; URL query keys may be logged by reverse proxies/browser history)
# always public: '/', '/metrics', '/docs', and '/docs/json'
# LUSTPRESS_AUTH = "lustpress"

# Enable or disable the GraphQL endpoint (/graphql). Set to true to enable.
LUSTPRESS_GRAPHQL = true

# default port
PORT = 3000

# backend storage, default is redis, if not set it will consume memory storage
REDIS_URL = redis://default:somenicepassword@redis-666.c10.us-east-6-6.ec666.cloud.redislabs.com:1337

# ttl expire cache (in X hour)
EXPIRE_CACHE = 1

# you must identify your origin, if not set it will use default
USER_AGENT = "yourCustomApp/version Rust/1.98.0"

# optional: upstream proxy URL (http://, https://, socks5://, socks5h://)
PROXY_URL = http://some_nice_user:some_nice_password@proxy-666.example.com:45050

# debug log default is false
ENABLE_DEBUG_LOG = false
```

### Docker

    docker pull ghcr.io/sinkaroid/lustpress:latest
    docker run -p 3000:3000 -d ghcr.io/sinkaroid/lustpress:latest

### Docker or Podman

```bash
docker run -d \
  --name=lustpress \
  --restart unless-stopped \
  -p 3028:3000 \
  -e LUSTPRESS_GRAPHQL=true \
  -e REDIS_URL='redis://default:somenicepassword@redis-666.c10.us-east-6-6.ec666.cloud.redislabs.com:1337' \
  -e EXPIRE_CACHE='1' \
  -e USER_AGENT='lustpress/9.1.12 rustc/1.96.0' \
  -e ENABLE_DEBUG_LOG=false \
  ghcr.io/sinkaroid/lustpress:latest
```

> Optional upstream proxy: pass `-e PROXY_URL='http://user:pass@host:port'` (or `socks5h://...`) to route all upstream requests through a residential/ISP proxy.

#### With tuning (Adjust your demand)

> [!IMPORTANT]
>
> Optional low-memory tuning flags (omitted by default so Tokio, glibc, THP, and cache keep native defaults, and proxy see [.env.schema](./.env.schema))

```bash
docker run -d \
  --name=lustpress \
  --restart unless-stopped \
  -p 3028:3000 \
  -e LUSTPRESS_GRAPHQL=true \
  -e REDIS_URL='redis://default:somenicepassword@redis-666.c10.us-east-6-6.ec666.cloud.redislabs.com:1337' \
  -e EXPIRE_CACHE='1' \
  -e USER_AGENT='lustpress/9.1.12 rustc/1.96.0' \
  -e ENABLE_DEBUG_LOG=false \
  -e TOKIO_WORKER_THREADS='2' \
  -e MALLOC_ARENA_MAX='2' \
  -e MALLOC_MMAP_THRESHOLD_='131072' \
  -e MALLOC_TRIM_THRESHOLD_='131072' \
  -e MALLOC_TOP_PAD_='65536' \
  -e MALLOC_TRIM='true' \
  -e DISABLE_THP='true' \
  -e CACHE_COMPRESS='true' \
  -e PROXY_URL='http://some_nice_user:some_nice_password@proxy-666.example.com:45050' \
  ghcr.io/sinkaroid/lustpress:latest
```

### Manual

    git clone https://github.com/sinkaroid/lustpress.git

- Run development server (with optional watch)
  - `cargo dev` (or `cargo watch`)
- Compile release binary
  - `cargo build-release`
- Run production server
  - `cargo prod`

## Pornhub JS Challenge Solver

Pornhub serves a JavaScript challenge page to detect automated requests. Instead of relying on a headless browser (Playwright/Puppeteer), Lustpress solves this natively with zero external dependencies.

**How it works:**

- Fetch the index page and capture initial session cookies
- Detect the `leastFactor` math challenge in the response HTML
- Parse obfuscated variables (`p`, `s`) and conditional bitwise operations
- Compute the correct `KEY` cookie value
- Verify the solved cookie against the index
- Cache and reuse cookies for subsequent requests, auto-refresh on expiry

This approach runs in **< 1ms** compared to 5-10s with a headless browser, uses virtually no memory, and is fully **Docker-friendly** — no Chromium installation required.

The solver logic lives in [`src/fetch.rs`](src/fetch.rs). If Pornhub changes its obfuscation pattern, update the solver logic in that file.

### Authentication (Optional)

By default, leaving `LUSTPRESS_AUTH` unset, empty, or whitespace-only keeps every endpoint public (no authentication required).

When `LUSTPRESS_AUTH` is set, provider REST routes and `/graphql` require the key using the first matching transport (no fallthrough on an invalid header):

1. `Authorization: Bearer <key>` (recommended)
2. `X-API-Key: <key>`
3. `?lustpress_auth=<key>` (query auth adds `Referrer-Policy: no-referrer`; does not collide with `?key=` search queries)

Always public: `/`, `/metrics`, `/docs`, `/docs/json`, and `OPTIONS` CORS preflight. Missing or invalid credentials return `401 Unauthorized` with `{"success":false,"message":"Unauthorized"}`.

```bash
curl -H "Authorization: Bearer lustpress" "http://localhost:3000/pornhub/search?key=amateur"
curl -H "X-API-Key: lustpress" -X POST http://localhost:3000/graphql \
  -H "Content-Type: application/json" \
  -d '{"query":"{ __typename }"}'
```

### Proxy Support

> [!TIP]
>
> Upstream sites such as PornHub frequently block, rate-limit, or challenge datacenter and local ISP IPs. `PROXY_URL` is **optional** — omit it for direct connections, or set it to route all upstream traffic through a residential/ISP proxy without running a host-wide VPN.

- **Protocol-agnostic single URL**: Supports `http://`, `https://`, `socks5://`, and `socks5h://` (recommended when local ISP DNS blocks target domains, since `socks5h` resolves DNS on the proxy side).
- **Adaptive fallback to direct HTTP**: If `PROXY_URL` becomes unreachable, times out, or returns `407 Proxy Authentication Required`, requests automatically fall back to direct HTTP with a 60s cooldown and resume proxy routing once it recovers.
- **Flexible addressing & auth**: Works with IP addresses or hostnames, with or without `username:password@` credentials.
- **Credential masking**: Startup logs automatically redact embedded passwords (`http://user:*****@host:port`).
- **Built-in exit verification**: All scraper requests and the `GET /` location check (`ipwho.is`) route through the proxy, so `server` in `GET /` reflects the proxy's exit location.
- **Timeouts**: If a residential proxy has higher handshake latency, you can tune `UPSTREAM_CONNECT_TIMEOUT_SECS` (default `5`) and `UPSTREAM_TIMEOUT_SECS` (default `15`).

```env
# HTTP / HTTPS proxy
PROXY_URL = http://some_nice_user:some_nice_password@proxy-666.example.com:45050

# SOCKS5 with remote DNS resolution
PROXY_URL = socks5h://some_nice_user:some_nice_password@proxy-666.example.com:45050
```

#### Paid Residential / ISP Proxy Providers

For production stability against strict anti-bot targets (like PornHub), **Static Residential / ISP** proxies are recommended over standard datacenter plans because they carry clean ISP ASN reputation and a persistent IP:

- **Proxy-Cheap** (<https://proxy-cheap.com>) — Menu **Static Residential / ISP Proxies**; dedicated/premium ISP plans include unlimited bandwidth with 7-day and monthly options (supports HTTP and SOCKS5).
- **IPRoyal** (<https://iproyal.com>) — Menu **ISP Proxies**; supports 1-day or monthly dedicated ISP plans (100 GB allowance per 30-day cycle on standard ISP plans).
- **Webshare** (<https://www.webshare.io>) — Menu **Static Residential** (avoid Datacenter plans for strict sites); billed per IP/month with unmetered bandwidth.
- **Decodo** (<https://decodo.com>, formerly Smartproxy) — Menu **ISP Proxies**; dedicated static ISP IPs with US targeting.

#### Free / Zero-Budget Alternatives

If you just want to bypass local ISP blocks or test without paying for an ISP proxy, any local/free SOCKS5 or HTTP endpoint works with `PROXY_URL`:

- **Cloudflare WARP (Proxy Mode)** — Completely free and fast. Spin up a local SOCKS5 listener on `127.0.0.1:40000` without taking over host networking:
  ```bash
  warp-cli --accept-tos registration new
  warp-cli mode proxy
  warp-cli proxy port 40000
  warp-cli connect
  ```
  Then set `PROXY_URL = socks5h://127.0.0.1:40000`. _(Great for bypassing ISP censorship; note that WARP uses Cloudflare ASNs rather than residential IPs, so some strict targets may still challenge it.)_
- **Webshare Free Plan** (<https://www.webshare.io>) — Permanent free tier offering **10 shared datacenter proxies and 1 GB/month** (HTTP & SOCKS5, no credit card required). Good for light testing, though shared datacenter IPs face more blocks and 1 GB runs out quickly under heavy scraping.
- **Tor Local Proxy** — Free and open-source (`sudo apt install tor`, or run a Tor proxy container) exposing `127.0.0.1:9050`:
  ```env
  PROXY_URL = socks5h://127.0.0.1:9050
  ```
  _(Higher latency and exit nodes may occasionally trigger anti-bot challenges.)_
- **SSH Dynamic Tunnel (`ssh -D`)** — If you already have a free-tier VPS or remote machine in an unblocked region, forward a local SOCKS5 port with zero extra software:
  ```bash
  ssh -N -D 1080 user@your-remote-host
  ```
  Then set `PROXY_URL = socks5h://127.0.0.1:1080`.

## Tests & Quality Assurance

Run the following cargo alias commands to execute tests and static analysis:

```bash
# Run all unit tests transparently
cargo t

# Check types and borrow checker across all targets
cargo typecheck

# Lint with Clippy (strict best practices)
cargo lint

# Run tests for individual sources
cargo test-pornhub
cargo test-xnxx
cargo test-redtube
cargo test-xvideos
cargo test-xhamster
cargo test-youporn
cargo test-eporner
cargo test-txxx
cargo test-graphql
```

### Start the production server

`cargo prod`

### Running development server

`cargo dev`

> For full list of available aliases, check `.cargo/config.toml`.

## Playground

https://sinkaroid.github.io/lustpress

Both the hosted GitHub Pages playground and self-hosted `/docs` include a **Base URL + optional Auth Key** form bar (saved in `localStorage`) so you can target any self-hosted instance and send `Authorization: Bearer <key>` automatically on same-origin requests.

## Graphql

The GraphQL endpoint is experimental and gated behind the `LUSTPRESS_GRAPHQL=true` environment variable.

Start the server with GraphQL enabled:

```bash
# On Unix-like systems
LUSTPRESS_GRAPHQL=true cargo dev

# On Windows (PowerShell)
$env:LUSTPRESS_GRAPHQL="true"; cargo dev
```

Accessing endpoint: Send GET or POST requests to `http://localhost:3000/graphql`.

GraphiQL Playground: Open `http://localhost:3000/graphql` in your browser when running in development mode to use the interactive playground.

### Curl Examples

**POST Request:**

```bash
curl -X POST http://localhost:3000/graphql \
  -H "Content-Type: application/json" \
  -d "{\"query\": \"{ xnxx { get(id: \\\"video-1crugx78/chainsaw_man_hentai\\\") { success data { title } } } }\"}"
```

**GET Request:**

```bash
curl -G "http://localhost:3000/graphql" \
  --data-urlencode "query={ xnxx { get(id: \"video-1crugx78/chainsaw_man_hentai\") { success data { title } } } }"
```

**Raw POST (application/graphql):**

```bash
curl -X POST http://localhost:3000/graphql \
  -H "Content-Type: application/graphql" \
  -d "{ xnxx { search(key: \"makima\", page: \"1\") { data { title link } } } }"
```

### Example Queries

**Query Pornhub Video:**

```graphql
query {
  pornhub {
    get(id: "6484dd996d97a") {
      success
      data {
        title
      }
    }
  }
}
```

**Search Xnxx:**

```graphql
query {
  xnxx {
    search(key: "milf", page: "1") {
      data {
        title
        link
      }
    }
  }
}
```

**Random Redtube:**

```graphql
query {
  redtube {
    random {
      success
      data {
        title
        id
      }
    }
  }
}
```

## Rest

- These `parameter?`: means is optional

- `/` : index page

### PornHub

The missing piece of pornhub.com - https://sinkaroid.github.io/lustpress/#api-pornhub

- `/pornhub` : pornhub api
  - **get**, takes parameters : `id`
  - **search**, takes parameters : `key`, `?page`, `?sort`
  - **related**, takes parameters : `id`
  - **random**
  - <u>sort parameters on search</u>
    - "mr", "mv", "tr", "lg"
  - Example
    - http://localhost:3000/pornhub/get?id=6484dd996d97a
    - http://localhost:3000/pornhub/search?key=milf&page=2&sort=mr
    - http://localhost:3000/pornhub/related?id=6484dd996d97a
    - http://localhost:3000/pornhub/random

### Xnxx

The missing piece of xnxx.com - https://sinkaroid.github.io/lustpress/#api-xnxx

- `/xnxx` : xnxx api
  - **get**, takes parameters : `id`
  - **search**, takes parameters : `key`, `?page`, and TBD
  - **related**, takes parameters : `id`
  - **random**
  - <u>sort parameters on search</u>
    - TBD
  - Example
    - http://localhost:3000/xnxx/get?id=video-1crugx78/chainsaw_man_hentai
    - http://localhost:3000/xnxx/search?key=bbc&page=2
    - http://localhost:3000/xnxx/related?id=video-1crugx78/chainsaw_man_hentai
    - http://localhost:3000/xnxx/random

### RedTube

The missing piece of redtube.com - https://sinkaroid.github.io/lustpress/#api-redtube

- `/redtube` : redtube api
  - **get**, takes parameters : `id`
  - **search**, takes parameters : `key`, `?page`, and TBD
  - **related**, takes parameters : `id`
  - **random**
  - <u>sort parameters on search</u>
    - TBD
  - Example
    - http://localhost:3000/redtube/get?id=42763661
    - http://localhost:3000/redtube/search?key=asian&page=2
    - http://localhost:3000/redtube/related?id=42763661
    - http://localhost:3000/redtube/random

### Xvideos

The missing piece of xvideos.com - https://sinkaroid.github.io/lustpress/#api-xvideos

- `/xvideos` : xvideos api
  - **get**, takes parameters : `id`
  - **search**, takes parameters : `key`, `?page`, and TBD
  - **related**, takes parameters : `id`
  - **random**
  - <u>sort parameters on search</u>
    - TBD
  - Example
    - http://localhost:3000/xvideos/get?id=video.olpkhivb703/chizuru_mizuhara_ntr_cheating_sex_anime_hentai_animation
    - http://localhost:3000/xvideos/search?key=hentai&page=2
    - http://localhost:3000/xvideos/related?id=video.olpkhivb703/chizuru_mizuhara_ntr_cheating_sex_anime_hentai_animation
    - http://localhost:3000/xvideos/random

### Xhamster

The missing piece of xhamster.com - https://sinkaroid.github.io/lustpress/#api-xhamster

- `/xhamster` : xhamster api
  - **get**, takes parameters : `id`
  - **search**, takes parameters : `key`, `?page`, and TBD
  - **related**, takes parameters : `id`
  - **random**
  - Example
    - http://localhost:3000/xhamster/get?id=spx-x-family-animation-xhonCAu
    - http://localhost:3000/xhamster/search?key=arab&page=2
    - http://localhost:3000/xhamster/related?id=spx-x-family-animation-xhonCAu
    - http://localhost:3000/xhamster/random

### YouPorn

The missing piece of youporn.com - https://sinkaroid.github.io/lustpress/#api-youporn

- `/youporn` : youporn api
  - **get**, takes parameters : `id`
  - **search**, takes parameters : `key`, `?page`
  - **related**, takes parameters : `id`
  - **random**
  - Example
    - http://localhost:3000/youporn/get?id=190798561
    - http://localhost:3000/youporn/search?key=teen&page=2
    - http://localhost:3000/youporn/related?id=190798561
    - http://localhost:3000/youporn/random

### Eporner

https://sinkaroid.github.io/lustpress/#api-eporner

- `/eporner` : eporner api
  - **get**, takes parameters : `id`
  - **search**, takes parameters : `key`, `?page`
  - **related**, takes parameters : `id`
  - **random**
  - <u>sort parameters on search</u>
    - TBD
  - Example
    - http://localhost:3000/eporner/get?id=QA9SDiaykxh
    - http://localhost:3000/eporner/search?key=makima&page=2
    - http://localhost:3000/eporner/related?id=GPOFlSQLukS
    - http://localhost:3000/eporner/random

### Txxx

https://sinkaroid.github.io/lustpress/#api-txxx

- `/txxx` : txxx api
  - **get**, takes parameters : `id`
  - **search**, takes parameters : `key`, `?page`
  - **related**, takes parameters : `id`
  - **random**
  - Example
    - http://localhost:3000/txxx/get?id=5309183
    - http://localhost:3000/txxx/search?key=femboy&page=1
    - http://localhost:3000/txxx/related?id=7794034
    - http://localhost:3000/txxx/random

## Status response

`"success": true,` or `"success": false,`

    HTTP/1.1 200 OK
    HTTP/1.1 400 Bad Request
    HTTP/1.1 401 Unauthorized
    HTTP/1.1 500 Fail to get data

## Frequently asked questions

**Q: The website response is slow**

> That's unfortunate, this repository was opensource already, You can host and deploy Lustpress with your own instance. Any fixes and improvements will updating to this repo.

> **March 11, 2026**:
> We have discontinued providing public APIs and playground services due to ongoing abuse and excessive usage.
> To continue using Lustpress, please deploy and run your own self-hosted instance.

## Pronunciation

`en_US` • **/lʌstˈprɛs/** — "lust" stand for this project and "press" for express.

## Legal

This tool can be freely copied, modified, altered, distributed without any attribution whatsoever. However, if you feel
like this tool deserves an attribution, mention it. It won't hurt anybody.

> Licence: WTF.

## Microservices

Microservices and subprojects is part of a broader ecosystem of specialized services, each focused on a specific platform or content source while sharing a common design philosophy maintained by [ScathachGrip](https://github.com/ScathachGrip)

- **sinkaroid/lustpress** — Unified REST and GraphQL API for PornHub and other R18 platforms
- [sinkaroid/jandapress](https://github.com/sinkaroid/jandapress) — Unified REST and GraphQL API for nhentai and other doujinshi.
- [sinkaroid/matoi](https://github.com/sinkaroid/matoi) — Unified REST + GraphQL gateway for booru imageboards
- [sinkaroid/pixivHono](https://github.com/sinkaroid/pixivHono) — Unified REST and GraphQL API for Pixiv

Each service is developed independently, enabling modular deployments, isolated maintenance, and platform-specific optimizations while remaining interoperable within the ecosystem.
