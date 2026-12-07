use crate::error::AppError;
use crate::model::{StringOrNum, VideoDetails, VideoResponse};
use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

/// Deserializes `Option<Vec<String>>` from either a JSON array (`["A", "B"]`) or a sparse PHP
/// JSON object (`{"0": "A", "5": "B"}`), returning `None` for `null`/missing fields.
fn deserialize_opt_string_seq_or_map<'de, D>(
    deserializer: D,
) -> Result<Option<Vec<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    struct SeqOrMapVisitor;

    impl<'de> Visitor<'de> for SeqOrMapVisitor {
        type Value = Option<Vec<String>>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("null, a sequence of strings, or a map of strings")
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserializer.deserialize_any(self)
        }

        fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
            while let Some(val) = seq.next_element::<String>()? {
                items.push(val);
            }
            Ok(Some(items))
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut items = Vec::with_capacity(map.size_hint().unwrap_or(0));
            while let Some((_, val)) = map.next_entry::<IgnoredAny, String>()? {
                items.push(val);
            }
            Ok(Some(items))
        }
    }

    deserializer.deserialize_option(SeqOrMapVisitor)
}

#[derive(Debug, Deserialize)]
pub struct TxxxCategory {
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct TxxxStatistics {
    pub viewed: Option<String>,
    pub rating: Option<String>,
    pub likes: Option<StringOrNum>,
    pub dislikes: Option<StringOrNum>,
}

#[derive(Debug, Deserialize)]
pub struct TxxxChannel {
    pub title: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TxxxVideoRaw {
    pub video_id: Option<StringOrNum>,
    pub title: Option<String>,
    pub dir: Option<String>,
    pub duration: Option<String>,
    pub thumbsrc: Option<String>,
    pub thumb: Option<String>,
    pub post_date: Option<String>,
    pub statistics: Option<TxxxStatistics>,
    pub channel: Option<TxxxChannel>,
    pub categories: Option<HashMap<String, TxxxCategory>>,
    pub tags: Option<HashMap<String, TxxxCategory>>,
    pub models: Option<HashMap<String, TxxxCategory>>,
    #[serde(default, deserialize_with = "deserialize_opt_string_seq_or_map")]
    pub models_suggested: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct TxxxGetResponse {
    pub video: Option<TxxxVideoRaw>,
}

pub fn parse_txxx_get(bytes: &[u8]) -> Result<VideoResponse, AppError> {
    let raw: TxxxGetResponse = serde_json::from_slice(bytes)
        .map_err(|e| AppError::Scraper(format!("Invalid API response: {e}")))?;

    let video = raw
        .video
        .ok_or_else(|| AppError::Scraper("Invalid API response".to_string()))?;

    let video_id_str = video
        .video_id
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_else(|| "None".to_string());

    let categories: Vec<String> = video
        .categories
        .unwrap_or_default()
        .into_values()
        .map(|c| c.title)
        .collect();

    let tags: Vec<String> = video
        .tags
        .unwrap_or_default()
        .into_values()
        .map(|t| t.title)
        .collect();

    let models: Vec<String> = {
        let m: Vec<String> = video
            .models
            .unwrap_or_default()
            .into_values()
            .map(|m| m.title)
            .collect();
        if !m.is_empty() {
            m
        } else {
            video.models_suggested.unwrap_or_default()
        }
    };

    let all_tags = [categories, tags].concat();
    let video_dir = video.dir.unwrap_or_default();
    let embed = format!("https://txxx.com/embed/{video_id_str}/");
    let image = video
        .thumbsrc
        .or(video.thumb)
        .unwrap_or_else(|| "None".to_string());

    let (views, rating, upvoted, downvoted) = if let Some(stats) = video.statistics {
        let v = stats.viewed.unwrap_or_else(|| "0".to_string());
        let r = stats.rating.unwrap_or_else(|| "0.00".to_string());
        let up = stats
            .likes
            .map(|l| l.to_string())
            .unwrap_or_else(|| "0".to_string());
        let down = stats
            .dislikes
            .map(|d| d.to_string())
            .unwrap_or_else(|| "0".to_string());
        (v, r, up, down)
    } else {
        (
            "0".to_string(),
            "0.00".to_string(),
            "0".to_string(),
            "0".to_string(),
        )
    };

    let mut assets = vec![embed];
    if image != "None" {
        assets.push(image.clone());
    }

    Ok(VideoResponse {
        success: true,
        data: VideoDetails {
            title: video.title.unwrap_or_else(|| "None".to_string()),
            id: video_id_str.clone(),
            image: Some(image),
            duration: video.duration.unwrap_or_else(|| "None".to_string()),
            views,
            rating: Some(rating),
            uploaded: video.post_date.unwrap_or_else(|| "None".to_string()),
            upvoted: Some(upvoted),
            downvoted: Some(downvoted),
            channel: video.channel.and_then(|c| c.title),
            models,
            tags: all_tags,
        },
        source: format!("https://txxx.com/videos/{video_id_str}/{video_dir}/"),
        assets,
    })
}

#[derive(Debug, Deserialize)]
pub struct TxxxSearchVideoRaw {
    pub video_id: Option<StringOrNum>,
    pub title: Option<String>,
    pub dir: Option<String>,
    pub duration: Option<String>,
    pub video_viewed: Option<StringOrNum>,
    pub rating: Option<StringOrNum>,
    pub post_date: Option<String>,
    pub likes: Option<StringOrNum>,
    pub dislikes: Option<StringOrNum>,
    pub scr: Option<String>,
    pub categories: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TxxxSearchResponseRaw {
    pub videos: Option<Vec<TxxxSearchVideoRaw>>,
    pub total_count: Option<StringOrNum>,
    pub pages: Option<StringOrNum>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxxxSearchItem {
    pub video_id: Option<StringOrNum>,
    pub title: String,
    pub dir: String,
    pub duration: String,
    pub views: Option<StringOrNum>,
    pub rating: Option<StringOrNum>,
    pub uploaded: Option<String>,
    pub likes: Option<StringOrNum>,
    pub dislikes: Option<StringOrNum>,
    pub image: Option<String>,
    pub categories: Vec<String>,
    pub embed: String,
}

impl From<TxxxSearchVideoRaw> for TxxxSearchItem {
    fn from(v: TxxxSearchVideoRaw) -> Self {
        let vid_str = v
            .video_id
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        let categories = v
            .categories
            .as_deref()
            .map(|c| c.split(',').map(str::to_owned).collect())
            .unwrap_or_default();

        Self {
            video_id: v.video_id,
            title: v.title.unwrap_or_default(),
            dir: v.dir.unwrap_or_default(),
            duration: v.duration.unwrap_or_default(),
            views: v.video_viewed,
            rating: v.rating,
            uploaded: v.post_date,
            likes: v.likes,
            dislikes: v.dislikes,
            image: v.scr,
            categories,
            embed: format!("https://txxx.com/embed/{vid_str}/"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxxxSearchResponse {
    pub success: bool,
    pub total_count: String,
    pub pages: u64,
    pub page: u32,
    pub data: Vec<TxxxSearchItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxxxRelatedItem {
    pub id: String,
    pub title: String,
    pub image: String,
    pub duration: String,
    pub views: String,
    pub rating: String,
    pub uploader: String,
    pub link: String,
    pub video: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxxxRelatedResponse {
    pub success: bool,
    pub total_count: String,
    pub pages: u64,
    pub page: u32,
    pub data: Vec<TxxxRelatedItem>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxxxRandomResponse {
    pub success: bool,
    pub data: TxxxSearchItem,
    pub source: String,
}

pub fn parse_txxx_search(bytes: &[u8], page: u32) -> Result<TxxxSearchResponse, AppError> {
    let raw: TxxxSearchResponseRaw = serde_json::from_slice(bytes)
        .map_err(|e| AppError::Scraper(format!("Invalid search response: {e}")))?;

    let videos = raw.videos.unwrap_or_default();
    let total_count = raw
        .total_count
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_else(|| videos.len().to_string());
    let pages = raw
        .pages
        .as_ref()
        .and_then(StringOrNum::as_u64)
        .unwrap_or(1);

    let data: Vec<TxxxSearchItem> = videos.into_iter().map(TxxxSearchItem::from).collect();

    Ok(TxxxSearchResponse {
        success: true,
        total_count,
        pages,
        page,
        data,
    })
}

#[derive(Debug, Deserialize)]
pub struct TxxxRelatedVideoRaw {
    pub video_id: Option<StringOrNum>,
    pub title: Option<String>,
    pub scr: Option<String>,
    pub thumb: Option<String>,
    pub duration: Option<String>,
    pub video_viewed: Option<StringOrNum>,
    pub rating: Option<StringOrNum>,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub dir: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TxxxRelatedResponseRaw {
    pub videos: Option<Vec<TxxxRelatedVideoRaw>>,
    pub total_count: Option<StringOrNum>,
    pub pages: Option<StringOrNum>,
}

pub fn parse_txxx_related(
    bytes: &[u8],
    id: &str,
    page: u32,
) -> Result<TxxxRelatedResponse, AppError> {
    let raw: TxxxRelatedResponseRaw = serde_json::from_slice(bytes)
        .map_err(|e| AppError::Scraper(format!("Invalid related response: {e}")))?;

    let videos = raw.videos.unwrap_or_default();
    let total_count = raw
        .total_count
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_else(|| "0".to_string());
    let pages = raw
        .pages
        .as_ref()
        .and_then(StringOrNum::as_u64)
        .unwrap_or(1);

    let data: Vec<TxxxRelatedItem> = videos
        .into_iter()
        .map(|v| {
            let vid_str = v
                .video_id
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default();
            let image = v.scr.or(v.thumb).unwrap_or_default();
            let uploader = v.username.or(v.display_name).unwrap_or_default();
            let dir = v.dir.unwrap_or_default();

            TxxxRelatedItem {
                link: format!("https://txxx.com/videos/{vid_str}/{dir}/"),
                video: format!("https://txxx.com/embed/{vid_str}/"),
                id: vid_str,
                title: v.title.unwrap_or_default(),
                image,
                duration: v.duration.unwrap_or_else(|| "None".to_string()),
                views: v
                    .video_viewed
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "0".to_string()),
                rating: v
                    .rating
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "0".to_string()),
                uploader,
            }
        })
        .collect();

    Ok(TxxxRelatedResponse {
        success: true,
        total_count,
        pages,
        page,
        data,
        source: format!("https://txxx.com/videos/{id}/"),
    })
}

pub fn parse_txxx_random(bytes: &[u8], source_url: &str) -> Result<TxxxRandomResponse, AppError> {
    let raw: TxxxSearchResponseRaw = serde_json::from_slice(bytes)
        .map_err(|e| AppError::Scraper(format!("Invalid random response: {e}")))?;

    let videos = raw.videos.unwrap_or_default();
    let picked = crate::util::take_random_item(videos)
        .ok_or_else(|| AppError::Scraper("No videos returned from upstream".to_string()))?;

    Ok(TxxxRandomResponse {
        success: true,
        data: TxxxSearchItem::from(picked),
        source: source_url.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TXXX_GET_JSON: &str = r#"{
        "video": {
            "video_id": "5309183",
            "dir": "femboy2",
            "title": "Femboy",
            "post_date": "2018-03-21 21:48:41",
            "duration": "9:35",
            "thumb": "https://tn.txxx.tube/contents/videos_screenshots/5309000/5309183/288x162/2.jpg",
            "thumbsrc": "https://tn.txxx.tube/contents/videos_screenshots/5309000/5309183/preview.jpg",
            "statistics": {"viewed": "7449", "rating": "4.0476", "likes": 16, "dislikes": 5},
            "channel": {"title": "FULL VIDEO"},
            "categories": {"530": {"title": "Doggystyle"}},
            "models_suggested": []
        }
    }"#;

    const TXXX_SEARCH_JSON: &str = r#"{
        "total_count": "48",
        "pages": 1,
        "videos": [{
            "video_id": "6709960",
            "title": "junior femboy teasing",
            "dir": "junior-femboy-teasing",
            "duration": "03:30",
            "video_viewed": "3584",
            "rating": "4.5000",
            "post_date": "2018-09-04 09:23:59",
            "likes": 8,
            "dislikes": 0,
            "scr": "https://tn.txxx.tube/contents/videos_screenshots/6709000/6709960/288x162/1.jpg",
            "categories": "Amateur,Masturbation,Small Tits,Teens (18+)"
        }]
    }"#;

    const TXXX_RELATED_JSON: &str = r#"{
        "total_count": "190902",
        "videos": [{
            "video_id": "20916759",
            "title": "My husband is a femboy cuck",
            "dir": "my-husband-is-a-femboy-cuck",
            "duration": "05:03",
            "video_viewed": "770",
            "rating": "5",
            "display_name": "Adult Prime Videos",
            "scr": "https://tn.txxx.tube/contents/videos_screenshots/20916000/20916759/288x162/1.jpg"
        }]
    }"#;

    const TXXX_RANDOM_JSON: &str = r#"{
        "total_count": "3793141",
        "pages": 63220,
        "videos": [{
            "video_id": "21876495",
            "title": "369-ana-cocoon-whato-sfs",
            "dir": "369-ana-cocoon-whato-sfs",
            "duration": "36:30",
            "video_viewed": "127983",
            "rating": "3.7895",
            "post_date": "2026-11-29 03:48:29",
            "likes": 152,
            "dislikes": 0,
            "scr": "https://tn.txxx.tube/contents/videos_screenshots/21876000/21876495/288x162/1.jpg",
            "categories": "Cuckold,HD,JAV Censored"
        }]
    }"#;

    #[test]
    fn test_parse_txxx_get_real_payload() {
        let res = parse_txxx_get(TXXX_GET_JSON.as_bytes()).expect("TXXX get should pass");
        assert_eq!(res.data.id, "5309183");
        assert_eq!(res.data.title, "Femboy");
        assert_eq!(res.data.duration, "9:35");
        assert_eq!(res.data.views, "7449");
        assert_eq!(res.data.channel.as_deref(), Some("FULL VIDEO"));
        assert_eq!(res.data.tags, vec!["Doggystyle"]);
        assert_eq!(res.source, "https://txxx.com/videos/5309183/femboy2/");
    }

    #[test]
    fn test_parse_txxx_get_sparse_map_models_suggested() {
        let trimmed_21582607 = r#"{
            "video": {
                "video_id": "21582607",
                "dir": "lesbians-in-hot-1",
                "title": "Lesbians In Hot 1",
                "post_date": "2026-02-27 13:55:09",
                "duration": "6:06",
                "thumb": "https://tn.txxx.tube/contents/videos_screenshots/21582000/21582607/288x162/1.jpg",
                "thumbsrc": "https://tn.txxx.tube/contents/videos_screenshots/21582000/21582607/preview.jpg",
                "statistics": {"viewed": "295", "rating": "0.0000", "likes": 0, "dislikes": 0},
                "channel": {"title": "1Pass"},
                "categories": {"7": {"title": "Big Ass"}},
                "models": {"179455": {"title": "Amanda Rendall"}},
                "tags": {"203305": {"title": "3some"}},
                "models_suggested": {"0": "Amanda Rendall", "1": "Leila Bee", "5": "Harley Kent", "7": "Natasha Marley"}
            }
        }"#;

        let res = parse_txxx_get(trimmed_21582607.as_bytes())
            .expect("sparse map models_suggested must deserialize cleanly");
        assert_eq!(res.data.id, "21582607");
        assert_eq!(res.data.models, vec!["Amanda Rendall"]);

        let fallback_only =
            trimmed_21582607.replace(r#""models": {"179455": {"title": "Amanda Rendall"}},"#, "");
        let res_fallback = parse_txxx_get(fallback_only.as_bytes())
            .expect("fallback to sparse map models_suggested must work");
        assert_eq!(
            res_fallback.data.models,
            vec![
                "Amanda Rendall",
                "Leila Bee",
                "Harley Kent",
                "Natasha Marley"
            ]
        );

        let null_suggested = trimmed_21582607.replace(
            r#""models_suggested": {"0": "Amanda Rendall", "1": "Leila Bee", "5": "Harley Kent", "7": "Natasha Marley"}"#,
            r#""models_suggested": null"#,
        );
        let res_null = parse_txxx_get(null_suggested.as_bytes())
            .expect("null models_suggested must deserialize cleanly");
        assert_eq!(res_null.data.id, "21582607");
    }

    #[test]
    fn test_parse_txxx_search_related_random_real_payloads() {
        let search = parse_txxx_search(TXXX_SEARCH_JSON.as_bytes(), 1).expect("TXXX search");
        assert_eq!(search.total_count, "48");
        assert_eq!(
            search.data[0]
                .video_id
                .as_ref()
                .map(ToString::to_string)
                .as_deref(),
            Some("6709960")
        );
        assert_eq!(search.data[0].title, "junior femboy teasing");

        let rel =
            parse_txxx_related(TXXX_RELATED_JSON.as_bytes(), "5309183", 1).expect("TXXX related");
        assert_eq!(rel.total_count, "190902");
        assert_eq!(rel.data[0].id, "20916759");
        assert_eq!(rel.data[0].uploader, "Adult Prime Videos");

        let rnd = parse_txxx_random(
            TXXX_RANDOM_JSON.as_bytes(),
            "https://txxx.com/api/json/videos2/14400/str/most-popular/60/..1.all..day.json",
        )
        .expect("TXXX random");
        assert_eq!(
            rnd.data
                .video_id
                .as_ref()
                .map(ToString::to_string)
                .as_deref(),
            Some("21876495")
        );
        assert_eq!(rnd.data.title, "369-ana-cocoon-whato-sfs");
    }
}
