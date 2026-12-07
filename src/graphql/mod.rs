use crate::error::{AppError, ErrorResponse};
use crate::model::{SearchResponse, VideoResponse};
use crate::providers::{eporner, pornhub, redtube, txxx, xhamster, xnxx, xvideos, youporn};
use crate::state::AppState;
use crate::util::is_valid_id;
use async_graphql::{
    BatchRequest, Context, EmptyMutation, EmptySubscription, Object, Request, Schema, Variables,
    http::GraphiQLSource,
};
use async_graphql_axum::GraphQLResponse;
use axum::{
    Json,
    body::Bytes,
    extract::{Extension, Query},
    http::{HeaderMap, StatusCode, header::CONTENT_TYPE},
    response::{Html, IntoResponse, Response},
};
use serde::Deserialize;

fn validate_video_id(id: Option<String>) -> Result<String, AppError> {
    let video_id = id.ok_or_else(|| AppError::Validation("id is required".to_string()))?;
    if !is_valid_id(&video_id) {
        return Err(AppError::Validation("Invalid video ID format".to_string()));
    }
    Ok(video_id)
}

fn validate_search_key(key: &str) -> Result<(), AppError> {
    if key.trim().is_empty() {
        return Err(AppError::Validation(
            "Parameter key is required".to_string(),
        ));
    }
    Ok(())
}

pub type AppSchema = Schema<QueryRoot, EmptyMutation, EmptySubscription>;

pub fn build_schema(state: AppState) -> AppSchema {
    Schema::build(QueryRoot, EmptyMutation, EmptySubscription)
        .data(state)
        .limit_depth(5)
        .limit_complexity(100)
        .finish()
}

pub struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn pornhub(&self) -> PornhubQueries {
        PornhubQueries
    }
    async fn xnxx(&self) -> XnxxQueries {
        XnxxQueries
    }
    async fn redtube(&self) -> RedtubeQueries {
        RedtubeQueries
    }
    async fn xvideos(&self) -> XvideosQueries {
        XvideosQueries
    }
    async fn xhamster(&self) -> XhamsterQueries {
        XhamsterQueries
    }
    async fn youporn(&self) -> YoupornQueries {
        YoupornQueries
    }
    async fn eporner(&self) -> EpornerQueries {
        EpornerQueries
    }
    async fn txxx(&self) -> TxxxQueries {
        TxxxQueries
    }
}

// 1. Pornhub
#[derive(Default)]
pub struct PornhubQueries;

#[Object(name = "PornhubQueries")]
impl PornhubQueries {
    async fn get(&self, ctx: &Context<'_>, id: Option<String>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        pornhub::fetch_get(state, &video_id).await
    }

    async fn search(
        &self,
        ctx: &Context<'_>,
        key: String,
        page: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        validate_search_key(&key)?;
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let p: u32 = page.as_deref().unwrap_or("1").parse().unwrap_or(1);
        pornhub::fetch_search(state, &key, p).await
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        pornhub::fetch_random(state).await
    }

    async fn related(
        &self,
        ctx: &Context<'_>,
        id: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        pornhub::fetch_related(state, &video_id).await
    }
}

// 2. XNXX
#[derive(Default)]
pub struct XnxxQueries;

#[Object(name = "XnxxQueries")]
impl XnxxQueries {
    async fn get(&self, ctx: &Context<'_>, id: Option<String>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        xnxx::fetch_get(state, &video_id).await
    }

    async fn search(
        &self,
        ctx: &Context<'_>,
        key: String,
        page: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        validate_search_key(&key)?;
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let p: u32 = page.as_deref().unwrap_or("1").parse().unwrap_or(1);
        xnxx::fetch_search(state, &key, p).await
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        xnxx::fetch_random_video(state).await
    }

    async fn related(
        &self,
        ctx: &Context<'_>,
        id: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        xnxx::fetch_related(state, &video_id).await
    }
}

// 3. Redtube
#[derive(Default)]
pub struct RedtubeQueries;

#[Object(name = "RedtubeQueries")]
impl RedtubeQueries {
    async fn get(&self, ctx: &Context<'_>, id: Option<String>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        redtube::fetch_get(state, &video_id).await
    }

    async fn search(
        &self,
        ctx: &Context<'_>,
        key: String,
        page: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        validate_search_key(&key)?;
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let p: u32 = page.as_deref().unwrap_or("1").parse().unwrap_or(1);
        redtube::fetch_search(state, &key, p).await
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        redtube::fetch_random(state).await
    }

    async fn related(
        &self,
        ctx: &Context<'_>,
        id: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        redtube::fetch_related(state, &video_id).await
    }
}

// 4. Xvideos
#[derive(Default)]
pub struct XvideosQueries;

#[Object(name = "XvideosQueries")]
impl XvideosQueries {
    async fn get(&self, ctx: &Context<'_>, id: Option<String>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        xvideos::fetch_get(state, &video_id).await
    }

    async fn search(
        &self,
        ctx: &Context<'_>,
        key: String,
        page: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        validate_search_key(&key)?;
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let p: u32 = page.as_deref().unwrap_or("1").parse().unwrap_or(1);
        xvideos::fetch_search(state, &key, p).await
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        xvideos::fetch_random(state).await
    }

    async fn related(
        &self,
        ctx: &Context<'_>,
        id: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        xvideos::fetch_related(state, &video_id).await
    }
}

// 5. xHamster
#[derive(Default)]
pub struct XhamsterQueries;

#[Object(name = "XhamsterQueries")]
impl XhamsterQueries {
    async fn get(&self, ctx: &Context<'_>, id: Option<String>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        xhamster::fetch_get(state, &video_id).await
    }

    async fn search(
        &self,
        ctx: &Context<'_>,
        key: String,
        page: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        validate_search_key(&key)?;
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let p: u32 = page.as_deref().unwrap_or("1").parse().unwrap_or(1);
        xhamster::fetch_search(state, &key, p).await
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        xhamster::fetch_random(state).await
    }

    async fn related(
        &self,
        ctx: &Context<'_>,
        id: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        xhamster::fetch_related(state, &video_id).await
    }
}

// 6. YouPorn
#[derive(Default)]
pub struct YoupornQueries;

#[Object(name = "YoupornQueries")]
impl YoupornQueries {
    async fn get(&self, ctx: &Context<'_>, id: Option<String>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        youporn::fetch_get(state, &video_id).await
    }

    async fn search(
        &self,
        ctx: &Context<'_>,
        key: String,
        page: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        validate_search_key(&key)?;
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let p: u32 = page.as_deref().unwrap_or("1").parse().unwrap_or(1);
        youporn::fetch_search(state, &key, p).await
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        youporn::fetch_random(state).await
    }

    async fn related(
        &self,
        ctx: &Context<'_>,
        id: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = validate_video_id(id)?;
        youporn::fetch_related(state, &video_id).await
    }
}

// 7. Eporner
#[derive(Default)]
pub struct EpornerQueries;

#[Object(name = "EpornerQueries")]
impl EpornerQueries {
    async fn get(&self, ctx: &Context<'_>, id: Option<String>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = id
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::Validation("id is required".to_string()))?;
        eporner::fetch_get(state, &video_id).await
    }

    async fn search(
        &self,
        ctx: &Context<'_>,
        key: String,
        page: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        validate_search_key(&key)?;
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let p: u32 = page.as_deref().unwrap_or("1").parse().unwrap_or(1);
        eporner::fetch_search(state, &key, p).await
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        eporner::fetch_random(state).await
    }

    async fn related(
        &self,
        ctx: &Context<'_>,
        id: Option<String>,
    ) -> Result<SearchResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = id
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::Validation("id is required".to_string()))?;
        eporner::fetch_related(state, &video_id).await
    }
}

// 8. TXXX
#[derive(Default)]
pub struct TxxxQueries;

#[Object(name = "TxxxQueries")]
impl TxxxQueries {
    async fn get(&self, ctx: &Context<'_>, id: Option<String>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = id.ok_or_else(|| AppError::Validation("id is required".to_string()))?;
        txxx::fetch_get(state, &video_id).await
    }

    async fn search(
        &self,
        ctx: &Context<'_>,
        key: String,
        page: Option<String>,
    ) -> Result<async_graphql::Json<txxx::parse::TxxxSearchResponse>, AppError> {
        validate_search_key(&key)?;
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let p: u32 = page.as_deref().unwrap_or("1").parse().unwrap_or(1);
        Ok(async_graphql::Json(
            txxx::fetch_search(state, &key, p).await?,
        ))
    }

    async fn random(
        &self,
        ctx: &Context<'_>,
    ) -> Result<async_graphql::Json<txxx::parse::TxxxRandomResponse>, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        Ok(async_graphql::Json(txxx::fetch_random(state).await?))
    }

    async fn related(
        &self,
        ctx: &Context<'_>,
        id: Option<String>,
    ) -> Result<async_graphql::Json<txxx::parse::TxxxRelatedResponse>, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = id.ok_or_else(|| AppError::Validation("id is required".to_string()))?;
        Ok(async_graphql::Json(
            txxx::fetch_related(state, &video_id, 1).await?,
        ))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphQLGetQuery {
    pub query: Option<String>,
    pub operation_name: Option<String>,
    pub variables: Option<String>,
}

fn bad_request_json(message: String) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse {
            success: false,
            message,
        }),
    )
        .into_response()
}

pub async fn graphql_handler(
    Extension(schema): Extension<AppSchema>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if content_type
        .to_ascii_lowercase()
        .starts_with("application/graphql")
    {
        let query = match std::str::from_utf8(&body) {
            Ok(q) => q,
            Err(_) => return bad_request_json("Invalid UTF-8 GraphQL query".to_string()),
        };
        if query.trim().is_empty() {
            return bad_request_json("GraphQL query body must not be empty".to_string());
        }
        return GraphQLResponse::from(schema.execute(Request::new(query)).await).into_response();
    }

    match serde_json::from_slice::<BatchRequest>(&body) {
        Ok(batch_req) => {
            GraphQLResponse::from(schema.execute_batch(batch_req).await).into_response()
        }
        Err(e) => bad_request_json(format!("Invalid GraphQL request: {e}")),
    }
}

pub async fn graphql_get_handler(
    Extension(schema): Extension<AppSchema>,
    Query(params): Query<GraphQLGetQuery>,
) -> Response {
    if let Some(q) = params.query.filter(|s| !s.trim().is_empty()) {
        let mut req = Request::new(q);
        if let Some(op) = params.operation_name.filter(|s| !s.trim().is_empty()) {
            req = req.operation_name(op);
        }
        if let Some(vars_raw) = params.variables.filter(|s| !s.trim().is_empty()) {
            match serde_json::from_str::<serde_json::Value>(&vars_raw) {
                Ok(val) => {
                    req = req.variables(Variables::from_json(val));
                }
                Err(e) => return bad_request_json(format!("Invalid variables JSON: {e}")),
            }
        }
        return GraphQLResponse::from(schema.execute(req).await).into_response();
    }

    Html(GraphiQLSource::build().endpoint("/graphql").finish()).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::routes::create_router;
    use axum::body::{Body, to_bytes};
    use axum::http::Request as HttpRequest;
    use tower::ServiceExt;

    async fn build_graphql_test_router() -> axum::Router {
        let mut cfg = Config::from_env().expect("default config");
        cfg.redis_url = None;
        cfg.lustpress_graphql = true;
        let state = AppState::new(cfg).await.expect("app state");
        create_router(state)
    }

    #[tokio::test]
    async fn test_graphql_get_playground_and_query() {
        let app = build_graphql_test_router().await;

        let html_res = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .uri("/graphql")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(html_res.status(), StatusCode::OK);
        let html_bytes = to_bytes(html_res.into_body(), 1_048_576).await.unwrap();
        let html = String::from_utf8(html_bytes.to_vec()).unwrap();
        assert!(html.contains("GraphiQL"));

        let query_res = app
            .oneshot(
                HttpRequest::builder()
                    .uri("/graphql?query=%7B__typename%7D")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(query_res.status(), StatusCode::OK);
        let json_bytes = to_bytes(query_res.into_body(), 65_536).await.unwrap();
        let val: serde_json::Value = serde_json::from_slice(&json_bytes).unwrap();
        assert_eq!(val["data"]["__typename"], "QueryRoot");
    }

    #[tokio::test]
    async fn test_graphql_post_json_and_raw_application_graphql() {
        let app = build_graphql_test_router().await;

        let json_res = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/graphql")
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"query":"{ __typename }"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(json_res.status(), StatusCode::OK);
        let json_bytes = to_bytes(json_res.into_body(), 65_536).await.unwrap();
        let val: serde_json::Value = serde_json::from_slice(&json_bytes).unwrap();
        assert_eq!(val["data"]["__typename"], "QueryRoot");

        let raw_res = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/graphql")
                    .header(CONTENT_TYPE, "application/graphql")
                    .body(Body::from("{ __typename }"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(raw_res.status(), StatusCode::OK);
        let raw_bytes = to_bytes(raw_res.into_body(), 65_536).await.unwrap();
        let raw_val: serde_json::Value = serde_json::from_slice(&raw_bytes).unwrap();
        assert_eq!(raw_val["data"]["__typename"], "QueryRoot");

        let empty_key_res = app
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/graphql")
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"query":"{ pornhub { search(key: \"  \") { success } } }"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(empty_key_res.status(), StatusCode::OK);
        let err_bytes = to_bytes(empty_key_res.into_body(), 65_536).await.unwrap();
        let err_val: serde_json::Value = serde_json::from_slice(&err_bytes).unwrap();
        assert!(err_val["errors"].as_array().is_some_and(|a| !a.is_empty()));
    }
}
