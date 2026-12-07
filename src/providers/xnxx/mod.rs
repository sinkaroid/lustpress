pub mod parse;

use crate::error::{AppError, SafeQuery};
use crate::model::{SearchResponse, VideoResponse};
use crate::state::AppState;
use crate::util::{encode_query, is_valid_id};
use axum::{Json, Router, extract::State, routing::get};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct IdQuery {
    pub id: String,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub key: String,
    pub page: Option<String>,
}

pub fn build_xnxx_url(id: &str) -> String {
    let clean = id.trim_start_matches('/');
    if clean.starts_with("video") {
        format!("https://www.xnxx.com/{clean}")
    } else {
        format!("https://www.xnxx.com/video-{clean}")
    }
}

pub async fn fetch_get(state: &AppState, id: &str) -> Result<VideoResponse, AppError> {
    let url = build_xnxx_url(id);
    let cache_key = format!("v2:video:{url}");
    state
        .fetch
        .fetch_parsed(&cache_key, &url, parse::parse_xnxx_get)
        .await
}

pub async fn fetch_search(
    state: &AppState,
    key: &str,
    page: u32,
) -> Result<SearchResponse, AppError> {
    let encoded_key = encode_query(key);
    let url = if page <= 1 {
        format!("https://www.xnxx.com/search/{encoded_key}")
    } else {
        format!("https://www.xnxx.com/search/{encoded_key}/{page}")
    };
    let cache_key = format!("v2:list:{url}");
    state
        .fetch
        .fetch_parsed(&cache_key, &url, |b| parse::parse_xnxx_search(b, &url))
        .await
}

pub async fn fetch_related(state: &AppState, id: &str) -> Result<SearchResponse, AppError> {
    let url = build_xnxx_url(id);
    let cache_key = format!("v2:list:{url}");
    state
        .fetch
        .fetch_parsed(&cache_key, &url, |b| parse::parse_xnxx_related(b, &url))
        .await
}

/// Fetches and parses a random video from XNXX's `/search/random/random` feed.
pub async fn fetch_random_video(state: &AppState) -> Result<VideoResponse, AppError> {
    let random_url = "https://www.xnxx.com/search/random/random";
    // Note: random_url intentionally contains "/random", bypassing cache cleanly on every call
    let list_key = format!("v2:list:{random_url}");
    let search_res: SearchResponse = state
        .fetch
        .fetch_parsed(&list_key, random_url, |b| {
            parse::parse_xnxx_search(b, random_url)
        })
        .await?;

    if search_res.data.is_empty() {
        return Err(AppError::Scraper(
            "No videos found on random page".to_string(),
        ));
    }

    let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % search_res.data.len();
    let random_item = &search_res.data[idx];
    fetch_get(state, &random_item.id).await
}

pub async fn get_handler(
    State(state): State<AppState>,
    SafeQuery(query): SafeQuery<IdQuery>,
) -> Result<Json<VideoResponse>, AppError> {
    if !is_valid_id(&query.id) {
        return Err(AppError::Validation("Invalid video ID format".to_string()));
    }
    Ok(Json(fetch_get(&state, &query.id).await?))
}

pub async fn search_handler(
    State(state): State<AppState>,
    SafeQuery(query): SafeQuery<SearchQuery>,
) -> Result<Json<SearchResponse>, AppError> {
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
) -> Result<Json<SearchResponse>, AppError> {
    if !is_valid_id(&query.id) {
        return Err(AppError::Validation("Invalid video ID format".to_string()));
    }
    Ok(Json(fetch_related(&state, &query.id).await?))
}

pub async fn random_handler(
    State(state): State<AppState>,
) -> Result<Json<VideoResponse>, AppError> {
    let res = fetch_random_video(&state).await?;
    Ok(Json(res))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/get", get(get_handler))
        .route("/search", get(search_handler))
        .route("/related", get(related_handler))
        .route("/random", get(random_handler))
}

#[cfg(test)]
mod tests {
    use super::build_xnxx_url;

    #[test]
    fn test_build_xnxx_url() {
        assert_eq!(
            build_xnxx_url("video-1crugx78/chainsaw_man_hentai"),
            "https://www.xnxx.com/video-1crugx78/chainsaw_man_hentai"
        );
        assert_eq!(
            build_xnxx_url("/video-1crugx78/chainsaw_man_hentai"),
            "https://www.xnxx.com/video-1crugx78/chainsaw_man_hentai"
        );
        assert_eq!(
            build_xnxx_url("1crugx78/chainsaw_man_hentai"),
            "https://www.xnxx.com/video-1crugx78/chainsaw_man_hentai"
        );
    }
}
