use axum::{
    http::header::CONTENT_TYPE,
    response::{Html, IntoResponse, Response},
};
pub const OPENAPI_JSON: &str = include_str!("../../resources/swagger.json");

pub async fn openapi_json_handler() -> Response {
    (
        [(CONTENT_TYPE, "application/json; charset=utf-8")],
        OPENAPI_JSON,
    )
        .into_response()
}

pub async fn swagger_ui_handler() -> Html<&'static str> {
    Html(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>LustPress API Playground</title>
    <link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist@5.11.0/swagger-ui.css" />
    <style>
        body { margin: 0; padding: 0; font-family: system-ui, -apple-system, sans-serif; }
        .swagger-ui .topbar { display: none; }
        .lp-bar { position: sticky; top: 0; z-index: 1000; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 10px 16px; background: #18181b; color: #f4f4f5; border-bottom: 1px solid #27272a; }
        .lp-bar label { display: flex; align-items: center; gap: 6px; font-size: 13px; color: #d4d4d8; }
        .lp-bar input { padding: 6px 10px; border-radius: 6px; border: 1px solid #3f3f46; background: #09090b; color: #f4f4f5; font-size: 13px; }
        .lp-bar input.lp-url { width: 260px; max-width: 100%; }
        .lp-bar input.lp-key { width: 180px; max-width: 100%; }
        .lp-bar button { padding: 6px 12px; border-radius: 6px; border: 1px solid #3f3f46; background: #27272a; color: #f4f4f5; font-size: 13px; cursor: pointer; }
        .lp-bar button.lp-apply { background: #e11d48; border-color: #e11d48; }
        .lp-bar button:hover { filter: brightness(1.1); }
        .lp-status { font-size: 12px; color: #a1a1aa; }
        .lp-status.err { color: #fda4af; }
    </style>
</head>
<body>
    <form id="lp-config-form" class="lp-bar">
        <label for="lp-base-url">Base URL
            <input id="lp-base-url" class="lp-url" type="url" placeholder="http://localhost:3000" required />
        </label>
        <label for="lp-auth-key">Auth Key
            <input id="lp-auth-key" class="lp-key" type="password" placeholder="Optional (LUSTPRESS_AUTH)" autocomplete="off" />
        </label>
        <button type="button" id="lp-toggle-key" aria-label="Show or hide auth key">Show</button>
        <button type="submit" class="lp-apply">Apply</button>
        <button type="button" id="lp-reset">Reset</button>
        <span id="lp-status" class="lp-status"></span>
    </form>
    <div id="swagger-ui"></div>
    <script src="https://unpkg.com/swagger-ui-dist@5.11.0/swagger-ui-bundle.js"></script>
    <script src="https://unpkg.com/swagger-ui-dist@5.11.0/swagger-ui-standalone-preset.js"></script>
    <script>
        (function () {
            const URL_KEY = 'lustpress_playground_base_url';
            const AUTH_KEY = 'lustpress_playground_auth_key';
            const defaultUrl = window.location.origin;

            const normalizeBaseUrl = (raw) => {
                const trimmed = (raw || '').trim().replace(/\/+$/, '');
                if (!/^https?:\/\/.+/i.test(trimmed)) return null;
                return trimmed;
            };

            const savedUrl = normalizeBaseUrl(localStorage.getItem(URL_KEY)) || defaultUrl;
            const savedKey = (localStorage.getItem(AUTH_KEY) || '').trim();

            const form = document.getElementById('lp-config-form');
            const urlInput = document.getElementById('lp-base-url');
            const keyInput = document.getElementById('lp-auth-key');
            const toggleBtn = document.getElementById('lp-toggle-key');
            const resetBtn = document.getElementById('lp-reset');
            const statusEl = document.getElementById('lp-status');

            urlInput.value = savedUrl;
            keyInput.value = savedKey;
            statusEl.textContent = savedKey ? 'Target: ' + savedUrl + ' (auth enabled)' : 'Target: ' + savedUrl;

            toggleBtn.addEventListener('click', () => {
                const showing = keyInput.type === 'text';
                keyInput.type = showing ? 'password' : 'text';
                toggleBtn.textContent = showing ? 'Show' : 'Hide';
            });

            form.addEventListener('submit', (e) => {
                e.preventDefault();
                const normalized = normalizeBaseUrl(urlInput.value);
                if (!normalized) {
                    statusEl.textContent = 'Base URL must start with http:// or https://';
                    statusEl.className = 'lp-status err';
                    return;
                }
                localStorage.setItem(URL_KEY, normalized);
                const key = keyInput.value.trim();
                if (key) {
                    localStorage.setItem(AUTH_KEY, key);
                } else {
                    localStorage.removeItem(AUTH_KEY);
                }
                window.location.reload();
            });

            resetBtn.addEventListener('click', () => {
                localStorage.removeItem(URL_KEY);
                localStorage.removeItem(AUTH_KEY);
                window.location.reload();
            });

            window.onload = async () => {
                try {
                    const resp = await fetch('/docs/json');
                    if (!resp.ok) {
                        throw new Error('HTTP ' + resp.status);
                    }
                    const spec = await resp.json();
                    const targetOrigin = new URL(savedUrl).origin;
                    spec.servers = [{ url: savedUrl, description: 'Configured server' }];
                    window.ui = SwaggerUIBundle({
                        spec,
                        dom_id: '#swagger-ui',
                        deepLinking: true,
                        presets: [SwaggerUIBundle.presets.apis, SwaggerUIStandalonePreset],
                        plugins: [SwaggerUIBundle.plugins.DownloadUrl],
                        requestInterceptor: (req) => {
                            try {
                                if (
                                    savedKey &&
                                    req.url &&
                                    new URL(req.url, window.location.href).origin === targetOrigin
                                ) {
                                    req.headers['Authorization'] = 'Bearer ' + savedKey;
                                }
                            } catch (_) {}
                            return req;
                        },
                    });
                } catch (err) {
                    statusEl.textContent = 'Failed to load OpenAPI spec: ' + (err && err.message ? err.message : err);
                    statusEl.className = 'lp-status err';
                }
            };
        })();
    </script>
</body>
</html>"#,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_openapi_spec_loaded() {
        let parsed: serde_json::Value =
            serde_json::from_str(OPENAPI_JSON).expect("valid swagger json");
        assert_eq!(parsed["openapi"], "3.0.3");
        assert_eq!(parsed["info"]["title"], "Lustpress API");
        assert!(parsed["servers"].is_array());
        assert!(parsed["components"]["securitySchemes"]["bearerAuth"].is_object());
        assert!(parsed["components"]["securitySchemes"]["apiKeyHeader"].is_object());
        assert_eq!(
            parsed["components"]["securitySchemes"]["apiKeyQuery"]["name"],
            "lustpress_auth"
        );
        assert!(parsed["paths"]["/pornhub/search"]["get"]["security"].is_array());
        assert!(parsed["paths"]["/pornhub/search"]["get"]["responses"]["401"].is_object());
        assert!(parsed["paths"]["/"]["get"]["security"].is_null());
        assert!(parsed["paths"]["/metrics"]["get"]["security"].is_null());
    }

    #[tokio::test]
    async fn test_swagger_ui_html() {
        let html = swagger_ui_handler().await;
        assert!(html.0.contains("SwaggerUIBundle"));
        assert!(html.0.contains("fetch('/docs/json')"));
        assert!(html.0.contains("id=\"lp-config-form\""));
        assert!(html.0.contains("id=\"lp-base-url\""));
        assert!(html.0.contains("id=\"lp-auth-key\""));
        assert!(html.0.contains("requestInterceptor"));
        assert!(
            html.0
                .contains("new URL(req.url, window.location.href).origin === targetOrigin")
        );
    }
}
