pub mod parse;

use crate::error::{AppError, SafeQuery};
use crate::state::AppState;
use crate::util::encode_query;
use axum::{Json, Router, extract::State, routing::get};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct IdQuery {
    pub id: String,
    pub page: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub key: String,
    pub page: Option<String>,
}

fn get_api_url(video_id: &str) -> Result<String, AppError> {
    let id: u64 = video_id
        .trim()
        .parse()
        .map_err(|_| AppError::Validation("Invalid video id: must be numeric".to_string()))?;

    let million = (id / 1_000_000) * 1_000_000;
    let thousand = (id / 1_000) * 1_000;

    Ok(format!(
        "https://txxx.com/api/json/video/86400/{million}/{thousand}/{id}.json"
    ))
}

fn get_related_api_url(video_id: &str, page: u32, count: u32) -> Result<String, AppError> {
    let id: u64 = video_id
        .trim()
        .parse()
        .map_err(|_| AppError::Validation("Invalid video id: must be numeric".to_string()))?;

    let million = (id / 1_000_000) * 1_000_000;
    let thousand = (id / 1_000) * 1_000;

    Ok(format!(
        "https://txxx.com/api/json/videos_related2/432000/{count}/{million}/{thousand}/{id}.all.{page}.json"
    ))
}

pub async fn fetch_get(
    state: &AppState,
    id: &str,
) -> Result<crate::model::VideoResponse, AppError> {
    let api_url = get_api_url(id)?;
    let cache_key = format!("v2:video:{api_url}");
    state
        .fetch
        .fetch_parsed(&cache_key, &api_url, parse::parse_txxx_get)
        .await
}

pub async fn fetch_search(
    state: &AppState,
    key: &str,
    page: u32,
) -> Result<parse::TxxxSearchResponse, AppError> {
    let encoded_key = encode_query(key);
    let api_url = format!(
        "https://txxx.com/api/videos2.php?params=259200/str/relevance/60/search..{page}.all..&s={encoded_key}"
    );
    let cache_key = format!("v2:txxx_search:{api_url}");
    state
        .fetch
        .fetch_parsed(&cache_key, &api_url, |b| parse::parse_txxx_search(b, page))
        .await
}

pub async fn fetch_related(
    state: &AppState,
    id: &str,
    page: u32,
) -> Result<parse::TxxxRelatedResponse, AppError> {
    let api_url = get_related_api_url(id, page, 50)?;
    let cache_key = format!("v2:txxx_related:{api_url}");
    state
        .fetch
        .fetch_parsed(&cache_key, &api_url, |b| {
            parse::parse_txxx_related(b, id, page)
        })
        .await
}

pub async fn fetch_random(state: &AppState) -> Result<parse::TxxxRandomResponse, AppError> {
    let api_url = "https://txxx.com/api/json/videos2/14400/str/most-popular/60/..1.all..day.json";
    let body = state.fetch.fetch_body(api_url).await?;
    parse::parse_txxx_random(&body, api_url)
}

pub async fn get_handler(
    State(state): State<AppState>,
    SafeQuery(query): SafeQuery<IdQuery>,
) -> Result<Json<crate::model::VideoResponse>, AppError> {
    if query.id.is_empty() {
        return Err(AppError::Validation("Parameter id is required".to_string()));
    }
    Ok(Json(fetch_get(&state, &query.id).await?))
}

pub async fn search_handler(
    State(state): State<AppState>,
    SafeQuery(query): SafeQuery<SearchQuery>,
) -> Result<Json<parse::TxxxSearchResponse>, AppError> {
    if query.key.is_empty() {
        return Err(AppError::Validation(
            "Parameter key is required".to_string(),
        ));
    }
    let page: u32 = query.page.as_deref().unwrap_or("1").parse().unwrap_or(1);
    Ok(Json(fetch_search(&state, &query.key, page).await?))
}

pub async fn related_handler(
    State(state): State<AppState>,
    SafeQuery(query): SafeQuery<IdQuery>,
) -> Result<Json<parse::TxxxRelatedResponse>, AppError> {
    if query.id.is_empty() {
        return Err(AppError::Validation("Parameter id is required".to_string()));
    }
    let page: u32 = query.page.as_deref().unwrap_or("1").parse().unwrap_or(1);
    Ok(Json(fetch_related(&state, &query.id, page).await?))
}

pub async fn random_handler(
    State(state): State<AppState>,
) -> Result<Json<parse::TxxxRandomResponse>, AppError> {
    Ok(Json(fetch_random(&state).await?))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/get", get(get_handler))
        .route("/search", get(search_handler))
        .route("/related", get(related_handler))
        .route("/random", get(random_handler))
}
