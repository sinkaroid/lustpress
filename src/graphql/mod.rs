use crate::error::{AppError, ErrorResponse};
use crate::model::{SearchResponse, VideoResponse};
use crate::providers::{
    xhamster::build_xhamster_url, xnxx::build_xnxx_url, xvideos::build_xvideos_url,
};
use crate::state::AppState;
use crate::util::{encode_query, is_valid_id};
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
        let url = format!("https://www.pornhub.com/view_video.php?viewkey={video_id}");
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::pornhub::parse::parse_pornhub_get(&body)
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
        let encoded = encode_query(&key);
        let url = if p <= 1 {
            format!("https://www.pornhub.com/video/search?search={encoded}")
        } else {
            format!("https://www.pornhub.com/video/search?search={encoded}&page={p}")
        };
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::pornhub::parse::parse_pornhub_search(&body, &url)
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let url = "https://www.pornhub.com/video/random";
        let body = state.fetch.fetch_body(url).await?;
        crate::providers::pornhub::parse::parse_pornhub_get(&body)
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
        let url = format!("https://www.pornhub.com/view_video.php?viewkey={video_id}");
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::pornhub::parse::parse_pornhub_search(&body, &url)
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
        let url = build_xnxx_url(&video_id);
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::xnxx::parse::parse_xnxx_get(&body)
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
        let encoded = encode_query(&key);
        let url = if p <= 1 {
            format!("https://www.xnxx.com/search/{encoded}")
        } else {
            format!("https://www.xnxx.com/search/{encoded}/{p}")
        };
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::xnxx::parse::parse_xnxx_search(&body, &url)
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        crate::providers::xnxx::fetch_random_video(state).await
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
        let url = build_xnxx_url(&video_id);
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::xnxx::parse::parse_xnxx_related(&body, &url)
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
        let url = format!(
            "https://www.redtube.com/{}",
            video_id.trim_start_matches('/')
        );
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::redtube::parse::parse_redtube_get(&body)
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
        let encoded = encode_query(&key);
        let url = if p <= 1 {
            format!("https://www.redtube.com/?search={encoded}")
        } else {
            format!("https://www.redtube.com/?search={encoded}&page={p}")
        };
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::redtube::parse::parse_redtube_search(&body, &url)
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let home_url = "https://www.redtube.com/";
        let body = state.fetch.fetch_body(home_url).await?;
        let search_res = crate::providers::redtube::parse::parse_redtube_search(&body, home_url)?;
        if search_res.data.is_empty() {
            return Err(AppError::Scraper("No videos found on homepage".to_string()));
        }
        let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % search_res.data.len();
        let item = &search_res.data[idx];
        let url = format!("https://www.redtube.com/{}", item.id);
        let video_body = state.fetch.fetch_body(&url).await?;
        crate::providers::redtube::parse::parse_redtube_get(&video_body)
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
        let url = format!(
            "https://www.redtube.com/{}",
            video_id.trim_start_matches('/')
        );
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::redtube::parse::parse_redtube_search(&body, &url)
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
        let url = build_xvideos_url(&video_id);
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::xvideos::parse::parse_xvideos_get(&body)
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
        let encoded = encode_query(&key);
        let url = if p <= 1 {
            format!("https://www.xvideos.com/?k={encoded}")
        } else {
            format!("https://www.xvideos.com/?k={encoded}&p={p}")
        };
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::xvideos::parse::parse_xvideos_search(&body, &url)
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let home_url = "https://www.xvideos.com/";
        let body = state.fetch.fetch_body(home_url).await?;
        let search_res = crate::providers::xvideos::parse::parse_xvideos_search(&body, home_url)?;
        if search_res.data.is_empty() {
            return Err(AppError::Scraper("No videos found on homepage".to_string()));
        }
        let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % search_res.data.len();
        let item = &search_res.data[idx];
        let url = build_xvideos_url(&item.id);
        let video_body = state.fetch.fetch_body(&url).await?;
        crate::providers::xvideos::parse::parse_xvideos_get(&video_body)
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
        let url = build_xvideos_url(&video_id);
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::xvideos::parse::parse_xvideos_related(&body, &url)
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
        let url = build_xhamster_url(&video_id);
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::xhamster::parse::parse_xhamster_get(&body)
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
        let encoded = encode_query(&key);
        let url = if p <= 1 {
            format!("https://xhamster.com/search/{encoded}")
        } else {
            format!("https://xhamster.com/search/{encoded}?page={p}")
        };
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::xhamster::parse::parse_xhamster_search(&body, &url)
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let newest_url = "https://xhamster.com/newest";
        let body = state.fetch.fetch_body(newest_url).await?;
        let search_res =
            crate::providers::xhamster::parse::parse_xhamster_search(&body, newest_url)?;
        if search_res.data.is_empty() {
            return Err(AppError::Scraper(
                "No videos found on newest page".to_string(),
            ));
        }
        let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % search_res.data.len();
        let item = &search_res.data[idx];
        let url = build_xhamster_url(&item.id);
        let video_body = state.fetch.fetch_body(&url).await?;
        crate::providers::xhamster::parse::parse_xhamster_get(&video_body)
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
        let url = build_xhamster_url(&video_id);
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::xhamster::parse::parse_xhamster_search(&body, &url)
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
        let url = format!(
            "https://www.youporn.com/watch/{}",
            video_id.trim_start_matches('/')
        );
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::youporn::parse::parse_youporn_get(&body)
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
        let encoded = encode_query(&key);
        let url = if p <= 1 {
            format!("https://www.youporn.com/search/?query={encoded}")
        } else {
            format!("https://www.youporn.com/search/?query={encoded}&page={p}")
        };
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::youporn::parse::parse_youporn_search(&body, &url)
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let home_url = "https://www.youporn.com/";
        let body = state.fetch.fetch_body(home_url).await?;
        let search_res = crate::providers::youporn::parse::parse_youporn_search(&body, home_url)?;
        if search_res.data.is_empty() {
            return Err(AppError::Scraper("No videos found on homepage".to_string()));
        }
        let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % search_res.data.len();
        let item = &search_res.data[idx];
        let url = format!("https://www.youporn.com/watch/{}", item.id);
        let video_body = state.fetch.fetch_body(&url).await?;
        crate::providers::youporn::parse::parse_youporn_get(&video_body)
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
        let url = format!(
            "https://www.youporn.com/watch/{}",
            video_id.trim_start_matches('/')
        );
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::youporn::parse::parse_youporn_search(&body, &url)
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
        let clean_id = crate::providers::eporner::clean_eporner_id(&video_id);
        let url = format!("https://www.eporner.com/api/v2/video/id/?id={clean_id}&format=json");
        let body = state.fetch.fetch_body(&url).await?;
        crate::providers::eporner::parse::parse_eporner_get(&body, &url)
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
        let encoded = encode_query(&key);
        let api_url = format!(
            "https://www.eporner.com/api/v2/video/search/?query={encoded}&page={p}&per_page=30&format=json"
        );
        let web_url = if p <= 1 {
            format!("https://www.eporner.com/search/{encoded}/")
        } else {
            format!("https://www.eporner.com/search/{encoded}/{p}/")
        };
        let body = state.fetch.fetch_body(&api_url).await?;
        crate::providers::eporner::parse::parse_eporner_search(&body, &web_url)
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<VideoResponse, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let weekly_api_url =
            "https://www.eporner.com/api/v2/video/search/?order=top-weekly&per_page=30&format=json";
        let weekly_web_url = "https://www.eporner.com/cat/all/SORT-top-weekly/";
        let body = state.fetch.fetch_body(weekly_api_url).await?;
        let search_res =
            crate::providers::eporner::parse::parse_eporner_search(&body, weekly_web_url)?;
        if search_res.data.is_empty() {
            return Err(AppError::Scraper("No weekly top videos found".to_string()));
        }
        let idx = (chrono::Local::now().timestamp_subsec_nanos() as usize) % search_res.data.len();
        let item = &search_res.data[idx];
        let clean_id = crate::providers::eporner::clean_eporner_id(&item.id);
        let url = format!("https://www.eporner.com/api/v2/video/id/?id={clean_id}&format=json");
        let video_body = state.fetch.fetch_body(&url).await?;
        crate::providers::eporner::parse::parse_eporner_get(&video_body, &url)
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
        let clean_id = crate::providers::eporner::clean_eporner_id(&video_id);
        let info_url =
            format!("https://www.eporner.com/api/v2/video/id/?id={clean_id}&format=json");
        let body = state.fetch.fetch_body(&info_url).await?;
        let video_info = crate::providers::eporner::parse::parse_eporner_video_info(&body)?;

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
        let search_body = state.fetch.fetch_body(&search_url).await?;
        crate::providers::eporner::parse::parse_eporner_search(&search_body, &web_url)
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
        let id_num: u64 = video_id
            .trim()
            .parse()
            .map_err(|_| AppError::Validation("Invalid video id: must be numeric".to_string()))?;
        let million = (id_num / 1_000_000) * 1_000_000;
        let thousand = (id_num / 1_000) * 1_000;
        let api_url =
            format!("https://txxx.com/api/json/video/86400/{million}/{thousand}/{id_num}.json");
        let body = state.fetch.fetch_body(&api_url).await?;
        crate::providers::txxx::parse::parse_txxx_get(&body)
    }

    async fn search(
        &self,
        ctx: &Context<'_>,
        key: String,
        page: Option<String>,
    ) -> Result<serde_json::Value, AppError> {
        validate_search_key(&key)?;
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let p: u32 = page.as_deref().unwrap_or("1").parse().unwrap_or(1);
        let encoded = encode_query(&key);
        let api_url = format!(
            "https://txxx.com/api/videos2.php?params=259200/str/relevance/60/search..{p}.all..&s={encoded}"
        );
        let body = state.fetch.fetch_body(&api_url).await?;
        crate::providers::txxx::parse::parse_txxx_search(&body, p)
    }

    async fn random(&self, ctx: &Context<'_>) -> Result<serde_json::Value, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let api_url =
            "https://txxx.com/api/json/videos2/14400/str/most-popular/60/..1.all..day.json";
        let body = state.fetch.fetch_body(api_url).await?;
        crate::providers::txxx::parse::parse_txxx_random(&body, api_url)
    }

    async fn related(
        &self,
        ctx: &Context<'_>,
        id: Option<String>,
    ) -> Result<serde_json::Value, AppError> {
        let state = ctx
            .data::<AppState>()
            .map_err(|e| AppError::Internal(e.message))?;
        let video_id = id.ok_or_else(|| AppError::Validation("id is required".to_string()))?;
        let id_num: u64 = video_id
            .trim()
            .parse()
            .map_err(|_| AppError::Validation("Invalid video id: must be numeric".to_string()))?;
        let million = (id_num / 1_000_000) * 1_000_000;
        let thousand = (id_num / 1_000) * 1_000;
        let api_url = format!(
            "https://txxx.com/api/json/videos_related2/432000/50/{million}/{thousand}/{id_num}.all.1.json"
        );
        let body = state.fetch.fetch_body(&api_url).await?;
        crate::providers::txxx::parse::parse_txxx_related(&body, &video_id, 1)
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
#[allow(clippy::unwrap_used, clippy::expect_used)]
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
