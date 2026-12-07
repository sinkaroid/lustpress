use crate::error::AppError;
use crate::model::{SearchItem, SearchResponse, VideoDetails, VideoResponse};
use crate::util::second_to_minute;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EpornerThumb {
    pub size: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub src: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EpornerApiVideo {
    pub id: String,
    pub title: Option<String>,
    pub keywords: Option<String>,
    pub views: Option<serde_json::Value>,
    pub rate: Option<serde_json::Value>,
    pub url: Option<String>,
    pub added: Option<String>,
    pub length_sec: Option<u64>,
    pub length_min: Option<String>,
    pub embed: Option<String>,
    pub default_thumb: Option<EpornerThumb>,
    pub thumbs: Option<Vec<EpornerThumb>>,
}

#[derive(Debug, Deserialize)]
pub struct EpornerSearchApiResponse {
    pub count: Option<u32>,
    pub total_count: Option<u32>,
    pub total_pages: Option<u32>,
    pub videos: Option<Vec<EpornerApiVideo>>,
}

fn value_to_string(v: Option<&serde_json::Value>) -> Option<String> {
    match v {
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        Some(serde_json::Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn parse_rate_to_f64(v: Option<&serde_json::Value>) -> Option<f64> {
    match v {
        Some(serde_json::Value::Number(n)) => n.as_f64(),
        Some(serde_json::Value::String(s)) => s.parse::<f64>().ok(),
        _ => None,
    }
}

pub fn clean_eporner_id(raw: &str) -> &str {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix("https://www.eporner.com/") {
        s = rest;
    }
    if let Some(rest) = s.strip_prefix("http://www.eporner.com/") {
        s = rest;
    }
    if let Some(rest) = s.strip_prefix("hd-porn/") {
        s = rest;
    }
    if let Some(rest) = s.strip_prefix("video-") {
        s = rest;
    }
    s.split('/').next().unwrap_or(s).trim()
}

pub fn parse_eporner_video_info(body: &[u8]) -> Result<EpornerApiVideo, AppError> {
    if body.is_empty() || body == b"[]" {
        return Err(AppError::Scraper("Video not found".to_string()));
    }

    serde_json::from_slice::<EpornerApiVideo>(body)
        .map_err(|_| AppError::Scraper("Video not found".to_string()))
}

pub fn parse_eporner_get(body: &[u8], _url: &str) -> Result<VideoResponse, AppError> {
    let video = parse_eporner_video_info(body)?;

    let clean_id = &video.id;
    let full_id = format!("video-{clean_id}");
    let title = video.title.clone().unwrap_or_else(|| "None".to_string());

    let image = video
        .default_thumb
        .as_ref()
        .and_then(|t| t.src.clone())
        .or_else(|| {
            video
                .thumbs
                .as_ref()
                .and_then(|ts| ts.first())
                .and_then(|t| t.src.clone())
        });

    let duration = video
        .length_sec
        .map(second_to_minute)
        .or_else(|| video.length_min.clone())
        .unwrap_or_else(|| "0min, 0sec".to_string());

    let views = value_to_string(video.views.as_ref()).unwrap_or_else(|| "0".to_string());

    // Convert 5-star rate into 100% percentage scale matching legacy format (e.g. 4.57 -> "91.40")
    let rating =
        parse_rate_to_f64(video.rate.as_ref()).map(|r| format!("{:.2}", (r / 5.0) * 100.0));
    let uploaded = video.added.clone().unwrap_or_else(|| "None".to_string());

    let tags: Vec<String> = video
        .keywords
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let source = video
        .url
        .clone()
        .unwrap_or_else(|| format!("https://www.eporner.com/{full_id}/"));

    let embed = video
        .embed
        .clone()
        .unwrap_or_else(|| format!("https://www.eporner.com/embed/{clean_id}/"));

    let image_asset = image.clone().unwrap_or_else(|| "None".to_string());

    Ok(VideoResponse {
        success: true,
        data: VideoDetails {
            title,
            id: full_id,
            image,
            duration,
            views,
            rating,
            uploaded,
            upvoted: Some("0".to_string()),
            downvoted: Some("0".to_string()),
            channel: None,
            models: Vec::new(),
            tags,
        },
        source,
        assets: vec![embed, image_asset],
    })
}

pub fn parse_eporner_search(body: &[u8], url: &str) -> Result<SearchResponse, AppError> {
    if body.is_empty() || body == b"[]" {
        return Err(AppError::Scraper("No result found".to_string()));
    }

    let resp: EpornerSearchApiResponse = serde_json::from_slice(body)
        .map_err(|e| AppError::Scraper(format!("Invalid API response: {e}")))?;

    let videos = resp.videos.unwrap_or_default();
    if videos.is_empty() {
        return Err(AppError::Scraper("No result found".to_string()));
    }

    let mut items = Vec::with_capacity(videos.len());

    for video in videos {
        let clean_id = &video.id;
        let id = format!("video-{clean_id}");
        let link = video
            .url
            .clone()
            .unwrap_or_else(|| format!("https://www.eporner.com/{id}/"));
        let title = video.title;
        let image = video
            .default_thumb
            .as_ref()
            .and_then(|t| t.src.clone())
            .or_else(|| {
                video
                    .thumbs
                    .as_ref()
                    .and_then(|ts| ts.first())
                    .and_then(|t| t.src.clone())
            });
        let duration = video.length_min;
        // Search rating formatted as percentage e.g. "91%" matching legacy
        let rating =
            parse_rate_to_f64(video.rate.as_ref()).map(|r| format!("{:.0}%", (r / 5.0) * 100.0));
        let views = value_to_string(video.views.as_ref());
        let embed = video
            .embed
            .clone()
            .unwrap_or_else(|| format!("https://www.eporner.com/embed/{clean_id}/"));

        items.push(SearchItem {
            link,
            id,
            title,
            image,
            duration,
            rating,
            views,
            uploader: None,
            video: Some(embed),
        });
    }

    Ok(SearchResponse {
        success: true,
        data: items,
        source: url.to_string(),
    })
}

pub fn parse_eporner_related(body: &[u8], url: &str) -> Result<SearchResponse, AppError> {
    parse_eporner_search(body, url)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_eporner_id() {
        assert_eq!(clean_eporner_id("video-pPAyWiJwOFY"), "pPAyWiJwOFY");
        assert_eq!(clean_eporner_id("pPAyWiJwOFY"), "pPAyWiJwOFY");
        assert_eq!(
            clean_eporner_id("video-pPAyWiJwOFY/test-slug/"),
            "pPAyWiJwOFY"
        );
        assert_eq!(
            clean_eporner_id("hd-porn/pPAyWiJwOFY/test-slug/"),
            "pPAyWiJwOFY"
        );
        assert_eq!(
            clean_eporner_id("https://www.eporner.com/video-pPAyWiJwOFY/test-slug/"),
            "pPAyWiJwOFY"
        );
    }

    #[test]
    fn test_parse_eporner_get_valid() {
        let live_json = r#"{
            "id": "QA9SDiaykxh",
            "title": "Makima's Sweet Blowjob And Her Tasty Cum",
            "keywords": "anal, big ass, big tits, blowjob, cosplay, cumshot",
            "views": 1991,
            "rate": "4.72",
            "url": "https://www.eporner.com/video-QA9SDiaykxh/makima-s-sweet-blowjob-and-her-tasty-cum/",
            "added": "2026-11-29 11:33:59",
            "length_sec": 1026,
            "length_min": "17:06",
            "embed": "https://www.eporner.com/embed/QA9SDiaykxh/",
            "default_thumb": {
                "size": "medium",
                "width": 427,
                "height": 240,
                "src": "https://static-ca-cdn.eporner.com/thumbs/static4/1/19/191/19122946/15_240.jpg"
            }
        }"#;

        let res = parse_eporner_get(
            live_json.as_bytes(),
            "https://www.eporner.com/api/v2/video/id/?id=QA9SDiaykxh&format=json",
        )
        .unwrap();
        assert_eq!(res.data.id, "video-QA9SDiaykxh");
        assert_eq!(res.data.title, "Makima's Sweet Blowjob And Her Tasty Cum");
        assert_eq!(res.data.views, "1991");
        assert_eq!(res.data.duration, "17min, 6sec");
        assert_eq!(res.data.rating.as_deref(), Some("94.40"));
        assert_eq!(res.data.upvoted.as_deref(), Some("0"));
        assert_eq!(res.data.downvoted.as_deref(), Some("0"));
        assert!(res.data.tags.contains(&"cosplay".to_string()));
        assert_eq!(res.assets[0], "https://www.eporner.com/embed/QA9SDiaykxh/");
    }

    #[test]
    fn test_parse_eporner_search_and_related_valid() {
        let live_json = r#"{
            "count": 30,
            "total_count": 111,
            "videos": [
                {
                    "id": "QA9SDiaykxh",
                    "title": "Makima's Sweet Blowjob And Her Tasty Cum",
                    "views": 1991,
                    "rate": "4.72",
                    "url": "https://www.eporner.com/video-QA9SDiaykxh/makima-s-sweet-blowjob-and-her-tasty-cum/",
                    "length_min": "17:06",
                    "embed": "https://www.eporner.com/embed/QA9SDiaykxh/",
                    "default_thumb": {
                        "src": "https://static-ca-cdn.eporner.com/thumbs/static4/1/19/191/19122946/15_240.jpg"
                    }
                }
            ]
        }"#;

        let res = parse_eporner_search(
            live_json.as_bytes(),
            "https://www.eporner.com/search/makima/",
        )
        .unwrap();
        assert_eq!(res.data.len(), 1);
        assert_eq!(res.data[0].id, "video-QA9SDiaykxh");
        assert_eq!(
            res.data[0].title.as_deref(),
            Some("Makima's Sweet Blowjob And Her Tasty Cum")
        );
        assert_eq!(res.data[0].rating.as_deref(), Some("94%"));
        assert_eq!(res.data[0].views.as_deref(), Some("1991"));

        let rel = parse_eporner_related(
            live_json.as_bytes(),
            "https://www.eporner.com/video-QA9SDiaykxh/",
        )
        .unwrap();
        assert_eq!(rel.data.len(), 1);
    }

    #[test]
    fn test_parse_eporner_empty_search() {
        let mock_json = r#"{"count":0,"videos":[]}"#;
        let err = parse_eporner_search(mock_json.as_bytes(), "https://example.com").unwrap_err();
        match err {
            AppError::Scraper(msg) => assert_eq!(msg, "No result found"),
            _ => panic!("Expected Scraper error"),
        }
    }

    #[test]
    fn test_parse_eporner_get_not_found() {
        let err = parse_eporner_get(b"[]", "https://example.com").unwrap_err();
        match err {
            AppError::Scraper(msg) => assert_eq!(msg, "Video not found"),
            _ => panic!("Expected Scraper error"),
        }
    }
}
