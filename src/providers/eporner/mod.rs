pub mod parse;

pub use parse::clean_eporner_id;

use crate::error::{AppError, SafeQuery};
use crate::model::{SearchResponse, VideoResponse};
use crate::state::AppState;
use crate::util::encode_query;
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

fn build_eporner_api_get_url(id: &str) -> String {
    let clean_id = parse::clean_eporner_id(id);
    format!("https://www.eporner.com/api/v2/video/id/?id={clean_id}&format=json")
}

pub async fn fetch_get(state: &AppState, id: &str) -> Result<VideoResponse, AppError> {
    let url = build_eporner_api_get_url(id);
    let cache_key = format!("v2:video:{url}");
    state
        .fetch
        .fetch_parsed(&cache_key, &url, |b| parse::parse_eporner_get(b, &url))
        .await
}

pub async fn fetch_search(
    state: &AppState,
    key: &str,
    page: u32,
) -> Result<SearchResponse, AppError> {
    let encoded_key = encode_query(key);
    let api_url = format!(
        "https://www.eporner.com/api/v2/video/search/?query={encoded_key}&page={page}&per_page=30&format=json"
    );
    let web_url = if page <= 1 {
        format!("https://www.eporner.com/search/{encoded_key}/")
    } else {
        format!("https://www.eporner.com/search/{encoded_key}/{page}/")
    };
    let cache_key = format!("v2:list:{web_url}");
    state
        .fetch
        .fetch_parsed(&cache_key, &api_url, |b| {
            parse::parse_eporner_search(b, &web_url)
        })
        .await
}

pub async fn fetch_related(state: &AppState, id: &str) -> Result<SearchResponse, AppError> {
    let clean_id = parse::clean_eporner_id(id);
    let info_url = format!("https://www.eporner.com/api/v2/video/id/?id={clean_id}&format=json");
    let info_key = format!("v2:eporner_info:{info_url}");
    let video_info: parse::EpornerApiVideo = state
        .fetch
        .fetch_parsed(&info_key, &info_url, parse::parse_eporner_video_info)
        .await?;

    let keyword = video_info
        .keywords
        .as_deref()
        .and_then(|k| {
            k.split(',')
                .map(|s| s.trim())
                .find(|s| !s.is_empty() && s.len() > 2)
        })
        .unwrap_or("porn");

    let encoded_key = encode_query(keyword);
    let search_url = format!(
        "https://www.eporner.com/api/v2/video/search/?query={encoded_key}&per_page=30&format=json"
    );
    let web_url = format!("https://www.eporner.com/video-{clean_id}/");
    let cache_key = format!("v2:eporner_related:{clean_id}");
    state
        .fetch
        .fetch_parsed(&cache_key, &search_url, |b| {
            parse::parse_eporner_search(b, &web_url)
        })
        .await
}

pub async fn fetch_random(state: &AppState) -> Result<VideoResponse, AppError> {
    let weekly_api_url =
        "https://www.eporner.com/api/v2/video/search/?order=top-weekly&per_page=30&format=json";
    let weekly_web_url = "https://www.eporner.com/cat/all/SORT-top-weekly/";
    let list_key = format!("v2:list:{weekly_web_url}");
    let search_res: SearchResponse = state
        .fetch
        .fetch_parsed(&list_key, weekly_api_url, |b| {
            parse::parse_eporner_search(b, weekly_web_url)
        })
        .await?;

    if search_res.data.is_empty() {
        return Err(AppError::Scraper("No weekly top videos found".to_string()));
    }

    let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % search_res.data.len();
    let random_item = &search_res.data[idx];
    fetch_get(state, &random_item.id).await
}

pub async fn get_handler(
    State(state): State<AppState>,
    SafeQuery(query): SafeQuery<IdQuery>,
) -> Result<Json<VideoResponse>, AppError> {
    if query.id.is_empty() {
        return Err(AppError::Validation("Parameter id is required".to_string()));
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
    if query.id.is_empty() {
        return Err(AppError::Validation("Parameter id is required".to_string()));
    }
    Ok(Json(fetch_related(&state, &query.id).await?))
}

pub async fn random_handler(
    State(state): State<AppState>,
) -> Result<Json<VideoResponse>, AppError> {
    Ok(Json(fetch_random(&state).await?))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/get", get(get_handler))
        .route("/search", get(search_handler))
        .route("/related", get(related_handler))
        .route("/random", get(random_handler))
}
