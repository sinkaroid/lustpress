use crate::error::AppError;
use crate::model::{SearchItem, SearchResponse, VideoDetails, VideoResponse};
use crate::util::{slice_before_footer, static_selector};
use regex::Regex;
use scraper::{Html, Selector};
use serde::Deserialize;
use std::sync::LazyLock;

static SEL_CANONICAL: LazyLock<Selector> =
    LazyLock::new(|| static_selector("link[rel='canonical']"));
static SEL_OG_TITLE: LazyLock<Selector> =
    LazyLock::new(|| static_selector("meta[property='og:title']"));
static SEL_OG_IMAGE: LazyLock<Selector> =
    LazyLock::new(|| static_selector("meta[property='og:image']"));
static SEL_INITIALS: LazyLock<Selector> = LazyLock::new(|| static_selector("#initials-script"));
static SEL_DATE_CONTAINER: LazyLock<Selector> =
    LazyLock::new(|| static_selector("div.entity-info-container__date"));

static SEL_SEARCH_LINKS: LazyLock<Selector> =
    LazyLock::new(|| static_selector("a.video-thumb__image-container"));
static SEL_SEARCH_VIEWS: LazyLock<Selector> =
    LazyLock::new(|| static_selector("div.video-thumb-views"));
static SEL_SEARCH_DURATION: LazyLock<Selector> = LazyLock::new(|| {
    static_selector("span[data-role='video-duration'], div[data-role='video-duration']")
});
static SEL_SEARCH_IMG: LazyLock<Selector> = LazyLock::new(|| static_selector("img"));

static RE_DURATION: LazyLock<Regex> =
    LazyLock::new(|| match Regex::new(r#""duration"\s*:\s*(\d+)"#) {
        Ok(r) => r,
        Err(e) => panic!("Invalid regex: {e}"),
    });
static RE_VIEWS: LazyLock<Regex> = LazyLock::new(|| match Regex::new(r#""views"\s*:\s*(\d+)"#) {
    Ok(r) => r,
    Err(e) => panic!("Invalid regex: {e}"),
});

#[derive(Debug, Deserialize)]
pub struct XhamsterTag {
    #[serde(rename = "isTag")]
    pub is_tag: Option<bool>,
    #[serde(rename = "isPornstar")]
    pub is_pornstar: Option<bool>,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct XhamsterRatingModel {
    pub value: Option<serde_json::Value>,
    pub likes: Option<serde_json::Value>,
    pub dislikes: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct XhamsterRatingComponent {
    #[serde(rename = "ratingModel")]
    pub rating_model: Option<XhamsterRatingModel>,
}

#[derive(Debug, Deserialize)]
pub struct XhamsterVideoTagsComponent {
    pub tags: Option<Vec<XhamsterTag>>,
}

#[derive(Debug, Deserialize)]
pub struct XhamsterInitials {
    #[serde(rename = "ratingComponent")]
    pub rating_component: Option<XhamsterRatingComponent>,
    #[serde(rename = "videoTagsComponent")]
    pub video_tags_component: Option<XhamsterVideoTagsComponent>,
}

pub fn parse_xhamster_get(body: &[u8]) -> Result<VideoResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);
    let document = Html::parse_document(slice_before_footer(&html_str));

    let link = document
        .select(&SEL_CANONICAL)
        .next()
        .and_then(|el| el.value().attr("href"))
        .unwrap_or("None")
        .to_string();

    let id = link.split('/').nth(4).unwrap_or("None").to_string();

    let title = document
        .select(&SEL_OG_TITLE)
        .next()
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .trim()
        .to_string();

    let image = document
        .select(&SEL_OG_IMAGE)
        .next()
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .to_string();

    let duration = RE_DURATION
        .captures(&html_str)
        .map(|c| c[1].to_string())
        .unwrap_or_else(|| "None".to_string());

    let views = RE_VIEWS
        .captures(&html_str)
        .map(|c| c[1].to_string())
        .unwrap_or_else(|| "None".to_string());

    let publish = document
        .select(&SEL_DATE_CONTAINER)
        .next()
        .and_then(|el| el.value().attr("data-tooltip"))
        .unwrap_or("None")
        .to_string();

    // Parse initials JSON script
    let mut rating = "None".to_string();
    let mut upvote = "None".to_string();
    let mut downvote = "None".to_string();
    let mut tags = Vec::new();
    let mut models = Vec::new();

    if let Some(script) = document.select(&SEL_INITIALS).next() {
        let text: String = script.text().collect();
        let json_str = text
            .trim()
            .trim_start_matches("window.initials =")
            .trim_start_matches("window.initials=")
            .trim_end_matches(';')
            .trim();

        if let Ok(initials) = serde_json::from_str::<XhamsterInitials>(json_str) {
            if let Some(comp) = initials.rating_component.and_then(|r| r.rating_model) {
                if let Some(val) = comp.value {
                    rating = val.to_string();
                }
                if let Some(likes) = comp.likes {
                    upvote = likes.to_string();
                }
                if let Some(dislikes) = comp.dislikes {
                    downvote = dislikes.to_string();
                }
            }

            if let Some(tag_comp) = initials.video_tags_component.and_then(|v| v.tags) {
                for t in tag_comp {
                    if t.is_tag.unwrap_or(false) {
                        tags.push(t.name.clone());
                    }
                    if t.is_pornstar.unwrap_or(false) {
                        models.push(t.name);
                    }
                }
            }
        }
    }

    let embed_id = link.split('-').next_back().unwrap_or("").trim_matches('/');
    let video = if !embed_id.is_empty() {
        format!("https://xhamster.com/embed/{embed_id}")
    } else {
        "None".to_string()
    };

    Ok(VideoResponse {
        success: true,
        data: VideoDetails {
            title,
            id,
            image: Some(image.clone()),
            duration,
            views,
            rating: Some(rating),
            uploaded: publish,
            upvoted: Some(upvote),
            downvoted: Some(downvote),
            channel: None,
            models,
            tags,
        },
        source: link,
        assets: vec![video, image],
    })
}

fn extract_xhamster_search_items(document: &Html) -> Vec<SearchItem> {
    let views_list: Vec<String> = document
        .select(&SEL_SEARCH_VIEWS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect();

    let duration_list: Vec<String> = document
        .select(&SEL_SEARCH_DURATION)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect();

    let mut items = Vec::new();

    for (i, el) in document.select(&SEL_SEARCH_LINKS).enumerate() {
        let link_rel = el.value().attr("href").unwrap_or_default();
        let id = link_rel.split('/').nth(4).unwrap_or("None").to_string();

        let img_el = el.select(&SEL_SEARCH_IMG).next();
        let title = img_el
            .and_then(|img| img.value().attr("alt"))
            .unwrap_or("None")
            .to_string();
        let image = img_el
            .and_then(|img| img.value().attr("src"))
            .unwrap_or("None")
            .to_string();

        let duration = duration_list
            .get(i)
            .cloned()
            .unwrap_or_else(|| "None".to_string());
        let views = views_list
            .get(i)
            .cloned()
            .unwrap_or_else(|| "None".to_string());

        let embed_id = link_rel
            .split('-')
            .next_back()
            .unwrap_or("")
            .trim_matches('/');
        let video = format!("https://xhamster.com/embed/{embed_id}");

        items.push(SearchItem {
            link: link_rel.to_string(),
            id,
            title: Some(title),
            image: Some(image),
            duration: Some(duration),
            rating: None,
            views: Some(views),
            uploader: None,
            video: Some(video),
        });
    }

    items
}

pub fn parse_xhamster_search(body: &[u8], url: &str) -> Result<SearchResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);
    let sliced = slice_before_footer(&html_str);
    let mut items = {
        let document = Html::parse_document(sliced);
        extract_xhamster_search_items(&document)
    };

    if items.is_empty() && sliced.len() < html_str.len() {
        let full_doc = Html::parse_document(&html_str);
        items = extract_xhamster_search_items(&full_doc);
    }

    if items.is_empty() {
        return Err(AppError::Scraper("No result found".to_string()));
    }

    Ok(SearchResponse {
        success: true,
        data: items,
        source: url.to_string(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::util::slice_before_footer;

    const XHAMSTER_GET_HTML: &str = r##"<!DOCTYPE html>
<html>
<head>
    <link rel="canonical" href="https://xhamster.com/videos/spx-x-family-animation-xhonCAu" />
    <meta property="og:title" content="SPX X FAMILY Animation" />
    <meta property="og:image" content="https://ic-vt-nss.cdnsolutions.media/a/ZmE4ZjNkZjBj/2560x1440.204.webp" />
</head>
<body>
    <div class="entity-info-container__date" data-tooltip="2024-03-15 10:00:00">1 year ago</div>
    <script id='initials-script'>window.initials={"duration":73,"views":1868129,"ratingComponent":{"ratingModel":{"entityID":27082799,"likes":3853,"dislikes":67,"value":98}},"videoTagsComponent":{"tags":[{"isTag":true,"isPornstar":false,"name":"Hentai"},{"isTag":false,"isPornstar":true,"name":"Sleezy404"}]}};</script>
    <footer class="root-d16dd"><div class="widthWrap-d16dd">xHamster Footer Navigation</div></footer>
</body>
</html>"##;

    const XHAMSTER_SEARCH_HTML: &str = r##"<!DOCTYPE html>
<html><body>
<div class="container-88a92 thumb-list__item video-thumb video-thumb--type-video" data-video-id="20204224">
    <a class="video-thumb__image-container role-pop thumb-image-container" href="https://xhamster.com/videos/arab-jiness-sakheen-xhN7Mnd">
        <img class="thumb-image-container__image" src="https://ic-vt-nss.cdnsolutions.media/a/thumb.webp" alt="arab jiness sakheen" />
        <div data-role="video-duration"><div class="tiny-fda7e">01:51</div></div>
    </a>
    <div class="video-thumb-views">1.5M views</div>
</div>
<footer class="root-d16dd"><div class="widthWrap-d16dd">xHamster Footer Navigation</div></footer>
</body></html>"##;

    #[test]
    fn test_parse_xhamster_get_initials_and_footer_slice() {
        let pruned = slice_before_footer(XHAMSTER_GET_HTML);
        assert!(pruned.contains("initials-script"));
        assert!(!pruned.contains("xHamster Footer Navigation"));

        let res =
            parse_xhamster_get(XHAMSTER_GET_HTML.as_bytes()).expect("xHamster get should pass");
        assert_eq!(res.data.id, "spx-x-family-animation-xhonCAu");
        assert_eq!(res.data.title, "SPX X FAMILY Animation");
        assert_eq!(res.data.duration, "73");
        assert_eq!(res.data.views, "1868129");
        assert_eq!(res.data.uploaded, "2024-03-15 10:00:00");
        assert_eq!(res.data.rating.as_deref(), Some("98"));
        assert_eq!(res.data.upvoted.as_deref(), Some("3853"));
        assert_eq!(res.data.downvoted.as_deref(), Some("67"));
        assert_eq!(res.data.tags, vec!["Hentai"]);
        assert_eq!(res.data.models, vec!["Sleezy404"]);
        assert_eq!(res.assets[0], "https://xhamster.com/embed/xhonCAu");
    }

    #[test]
    fn test_parse_xhamster_search_fallback_and_challenge_error() {
        let url = "https://xhamster.com/search/arab";
        let pruned = slice_before_footer(XHAMSTER_SEARCH_HTML);
        assert!(!pruned.contains("xHamster Footer Navigation"));

        let res = parse_xhamster_search(XHAMSTER_SEARCH_HTML.as_bytes(), url)
            .expect("xHamster search should pass");
        assert_eq!(res.data.len(), 1);
        assert_eq!(res.data[0].id, "arab-jiness-sakheen-xhN7Mnd");
        assert_eq!(res.data[0].title.as_deref(), Some("arab jiness sakheen"));
        assert_eq!(res.data[0].duration.as_deref(), Some("01:51"));
        assert_eq!(res.data[0].views.as_deref(), Some("1.5M views"));
        assert_eq!(
            res.data[0].video.as_deref(),
            Some("https://xhamster.com/embed/xhN7Mnd")
        );

        let premature = format!("<!-- <footer> before list -->\n{XHAMSTER_SEARCH_HTML}");
        let recovered = parse_xhamster_search(premature.as_bytes(), url)
            .expect("Adaptive fallback must recover xHamster items after premature <footer");
        assert_eq!(recovered.data.len(), 1);

        let challenge_html =
            b"<html><head><title>Just a moment...</title></head><body>Enable JS</body></html>";
        let err = parse_xhamster_search(challenge_html, url).unwrap_err();
        assert!(matches!(err, AppError::Scraper(ref m) if m == "No result found"));
    }
}
