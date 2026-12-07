use crate::error::AppError;
use crate::model::{SearchItem, SearchResponse, StringOrNum, VideoDetails, VideoResponse};
use crate::util::{
    capture_group, elem_first, find_earliest_tag_marker, select_all, select_first,
    slice_before_footer, slice_list_window, slice_tag_window, static_regex, static_selector,
};
use regex::Regex;
use scraper::{Html, Selector};
use serde::Deserialize;
use std::sync::LazyLock;

static SEL_CANONICAL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("link[rel='canonical']"));
static SEL_OG_TITLE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:title']"));
static SEL_OG_IMAGE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:image']"));
static SEL_INITIALS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("#initials-script"));
static SEL_DATE_CONTAINER: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.entity-info-container__date"));

static SEL_SEARCH_LINKS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("a.video-thumb__image-container"));
static SEL_SEARCH_VIEWS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.video-thumb-views"));
static SEL_SEARCH_DURATION: LazyLock<Option<Selector>> = LazyLock::new(|| {
    static_selector("span[data-role='video-duration'], div[data-role='video-duration']")
});
static SEL_SEARCH_IMG: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("img"));

static RE_DURATION: LazyLock<Option<Regex>> =
    LazyLock::new(|| static_regex(r#""duration"\s*:\s*(\d+)"#));
static RE_VIEWS: LazyLock<Option<Regex>> = LazyLock::new(|| static_regex(r#""views"\s*:\s*(\d+)"#));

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
    pub value: Option<StringOrNum>,
    pub likes: Option<StringOrNum>,
    pub dislikes: Option<StringOrNum>,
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

fn slice_xhamster_get_head(html: &str) -> Option<&str> {
    let head_end = find_earliest_tag_marker(
        html,
        0,
        &["id='initials-script'", "id=\"initials-script\"", "</head>"],
    )?;
    let head_slice = html.get(..head_end)?;
    let head_start = find_earliest_tag_marker(
        head_slice,
        0,
        &["rel=\"canonical\"", "rel='canonical'", "property=\"og:"],
    )
    .or_else(|| head_slice.find("<head"))
    .unwrap_or(0);
    html.get(head_start..head_end)
}

fn slice_xhamster_get_date(html: &str) -> Option<&str> {
    slice_tag_window(
        html,
        &["entity-info-container__date"],
        &["</div>", "<footer", "id=\"footer\""],
    )
}

fn extract_xhamster_initials_raw(html: &str) -> Option<&str> {
    let id_pos = html
        .find("id='initials-script'")
        .or_else(|| html.find("id=\"initials-script\""))?;
    let tag_gt = html.get(id_pos..)?.find('>')?;
    let content_start = id_pos + tag_gt + 1;
    let script_end = html.get(content_start..)?.find("</script>")?;
    html.get(content_start..content_start + script_end)
}

pub(crate) fn slice_xhamster_search(html: &str) -> &str {
    slice_list_window(
        html,
        &[
            "class=\"thumb-list ",
            "thumb-list__item",
            "video-thumb__image-container",
        ],
        &[
            "class=\"pager",
            "data-testid=\"pagination\"",
            "<footer",
            "id=\"footer\"",
        ],
    )
}

fn parse_initials_json(raw_script: &str) -> Option<XhamsterInitials> {
    let json_str = raw_script
        .trim()
        .trim_start_matches("window.initials =")
        .trim_start_matches("window.initials=")
        .trim_end_matches(';')
        .trim();
    serde_json::from_str::<XhamsterInitials>(json_str).ok()
}

fn extract_xhamster_get(
    html_str: &str,
    head_doc: &Html,
    date_doc: Option<&Html>,
    initials_raw: Option<&str>,
) -> VideoResponse {
    let link = select_first(head_doc, &SEL_CANONICAL)
        .and_then(|el| el.value().attr("href"))
        .unwrap_or("None")
        .to_string();

    let id = link.split('/').nth(4).unwrap_or("None").to_string();

    let title = select_first(head_doc, &SEL_OG_TITLE)
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .trim()
        .to_string();

    let image = select_first(head_doc, &SEL_OG_IMAGE)
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .to_string();

    let duration = capture_group(&RE_DURATION, html_str, 1)
        .unwrap_or("None")
        .to_string();

    let views = capture_group(&RE_VIEWS, html_str, 1)
        .unwrap_or("None")
        .to_string();

    let publish = select_first(date_doc.unwrap_or(head_doc), &SEL_DATE_CONTAINER)
        .and_then(|el| el.value().attr("data-tooltip"))
        .unwrap_or("None")
        .to_string();

    let mut rating = "None".to_string();
    let mut upvote = "None".to_string();
    let mut downvote = "None".to_string();
    let mut tags = Vec::new();
    let mut models = Vec::new();

    if let Some(initials) = initials_raw.and_then(parse_initials_json) {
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
                match (t.is_tag.unwrap_or(false), t.is_pornstar.unwrap_or(false)) {
                    (true, true) => {
                        tags.push(t.name.clone());
                        models.push(t.name);
                    }
                    (true, false) => tags.push(t.name),
                    (false, true) => models.push(t.name),
                    (false, false) => {}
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

    VideoResponse {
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
    }
}

pub fn parse_xhamster_get(body: &[u8]) -> Result<VideoResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);
    let direct_initials = extract_xhamster_initials_raw(&html_str);

    if let Some(head_slice) = slice_xhamster_get_head(&html_str) {
        let head_doc = Html::parse_document(head_slice);
        let date_doc = slice_xhamster_get_date(&html_str).map(Html::parse_document);
        let res = extract_xhamster_get(&html_str, &head_doc, date_doc.as_ref(), direct_initials);
        drop(date_doc);
        drop(head_doc);

        if res.data.id != "None" && res.data.title != "None" {
            return Ok(res);
        }
    }

    let document = Html::parse_document(slice_before_footer(&html_str));
    let script_text = select_first(&document, &SEL_INITIALS).map(|s| s.text().collect::<String>());
    Ok(extract_xhamster_get(
        &html_str,
        &document,
        None,
        direct_initials.or(script_text.as_deref()),
    ))
}

fn extract_xhamster_search_items(document: &Html) -> Vec<SearchItem> {
    let views_list: Vec<String> = select_all(document, &SEL_SEARCH_VIEWS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect();

    let duration_list: Vec<String> = select_all(document, &SEL_SEARCH_DURATION)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect();

    let mut items = Vec::new();

    for (i, el) in select_all(document, &SEL_SEARCH_LINKS).enumerate() {
        let link_rel = el.value().attr("href").unwrap_or_default();
        let id = link_rel.split('/').nth(4).unwrap_or("None").to_string();

        let img_el = elem_first(&el, &SEL_SEARCH_IMG);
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
    let sliced = slice_xhamster_search(&html_str);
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
mod tests {
    use super::*;

    #[test]
    fn test_xhamster_static_patterns_compile() {
        assert!(SEL_CANONICAL.is_some());
        assert!(SEL_OG_TITLE.is_some());
        assert!(SEL_OG_IMAGE.is_some());
        assert!(SEL_INITIALS.is_some());
        assert!(SEL_DATE_CONTAINER.is_some());
        assert!(SEL_SEARCH_LINKS.is_some());
        assert!(SEL_SEARCH_VIEWS.is_some());
        assert!(SEL_SEARCH_DURATION.is_some());
        assert!(SEL_SEARCH_IMG.is_some());
        assert!(RE_DURATION.is_some());
        assert!(RE_VIEWS.is_some());
    }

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
        let head = slice_xhamster_get_head(XHAMSTER_GET_HTML).expect("head slice");
        assert!(head.contains("xhamster.com/videos/spx-x-family-animation-xhonCAu"));
        assert!(!head.contains("xHamster Footer Navigation"));
        let date = slice_xhamster_get_date(XHAMSTER_GET_HTML).expect("date slice");
        assert!(date.contains("2024-03-15 10:00:00"));
        assert!(!date.contains("xHamster Footer Navigation"));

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
        let with_chrome = format!(
            "<html><head><style>.nav{{}}</style></head><body><nav>Header Bloat</nav><div class=\"thumb-list x\">{}<div class=\"pager\">Next</div><footer>Footer</footer></body></html>",
            XHAMSTER_SEARCH_HTML
                .split("<body>")
                .nth(1)
                .unwrap()
                .split("<footer")
                .next()
                .unwrap()
        );
        let pruned = slice_xhamster_search(&with_chrome);
        assert!(!pruned.contains("Header Bloat"));
        assert!(!pruned.contains("class=\"pager\""));
        assert!(!pruned.contains("<footer>Footer"));

        let res = parse_xhamster_search(with_chrome.as_bytes(), url)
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

        let premature = format!(
            "<div class=\"thumb-list x\"><div class=\"pager\">premature</div></div>\n{XHAMSTER_SEARCH_HTML}"
        );
        assert!(!slice_xhamster_search(&premature).contains("arab-jiness-sakheen-xhN7Mnd"));
        let recovered = parse_xhamster_search(premature.as_bytes(), url)
            .expect("Adaptive fallback must recover xHamster items after premature pager");
        assert_eq!(recovered.data.len(), 1);

        let challenge_html =
            b"<html><head><title>Just a moment...</title></head><body>Enable JS</body></html>";
        let err = parse_xhamster_search(challenge_html, url).unwrap_err();
        assert!(matches!(err, AppError::Scraper(ref m) if m == "No result found"));
    }
}
