use crate::error::AppError;
use crate::model::{SearchItem, SearchResponse, StringOrNum, VideoDetails, VideoResponse};
use crate::util::{
    capture_group, elem_first, second_to_minute, select_all, select_first, slice_before_footer,
    slice_head_meta, slice_list_window, slice_tag_window, static_regex, static_selector,
};
use regex::Regex;
use scraper::{Html, Selector};
use serde::Deserialize;
use std::sync::LazyLock;

static SEL_OG_URL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:url']"));
static SEL_OG_TITLE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:title']"));
static SEL_OG_IMAGE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:image']"));
static SEL_OG_DURATION: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:duration']"));
static SEL_VIEWS: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("span.metadata"));
static SEL_RATING: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.rating-total-txt"));
static SEL_JSON_LD: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("script[type='application/ld+json']"));
static SEL_VOTE_ACTIONS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.vote-actions span.value"));
static SEL_TAGS: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a.is-keyword"));
static SEL_MODELS: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a.is-pornstar"));
static SEL_EMBED_INPUT: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("input#copy-video-embed"));

static SEL_SEARCH_BLOCK: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.mozaique.cust-nb-cols div.thumb"));
static SEL_SEARCH_THUMB_UNDER: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.thumb-under"));
static SEL_SEARCH_A: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a"));
static SEL_SEARCH_IMG: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("img"));
static SEL_SEARCH_DURATION: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.duration"));

static RE_THUMB_SLIDE: LazyLock<Option<Regex>> =
    LazyLock::new(|| static_regex(r#"html5player\.setThumbSlideBig\((?:'|")?(.*?)(?:'|")?\)"#));
static RE_THUMB_169: LazyLock<Option<Regex>> =
    LazyLock::new(|| static_regex(r#"html5player\.setThumbUrl169\((?:'|")?(.*?)(?:'|")?\)"#));
static RE_VIDEO_URL: LazyLock<Option<Regex>> =
    LazyLock::new(|| static_regex(r#"html5player\.setVideoUrlHigh\((?:'|")?(.*?)(?:'|")?\)"#));
static RE_VIDEO_RELATED: LazyLock<Option<Regex>> =
    LazyLock::new(|| static_regex(r#"(?s)var video_related\s*=\s*(\[.*?\]);"#));
static RE_IFRAME_SRC: LazyLock<Option<Regex>> = LazyLock::new(|| static_regex(r#"src="([^"]+)""#));

#[derive(Debug, Deserialize)]
pub struct XnxxRelatedRaw {
    pub u: String,
    pub t: String,
    pub i: String,
    pub d: String,
    pub n: String,
    pub r: String,
    pub id: Option<StringOrNum>,
}

fn slice_xnxx_get_head(html: &str) -> Option<&str> {
    slice_head_meta(html, &["property=\"og:", "application/ld+json"])
}

fn slice_xnxx_get_details(html: &str) -> Option<&str> {
    slice_tag_window(
        html,
        &[
            "class=\"video-title\"",
            "class=\"metadata\"",
            "class=\"rating-total-txt\"",
            "span class=\"vote-actions\"",
            "class=\"is-keyword\"",
            "class=\"is-pornstar\"",
            "id=\"copy-video-embed\"",
        ],
        &[
            "var video_related",
            "html5player.",
            "<div id=\"footer\"",
            "id=\"footer\"",
            "<footer",
        ],
    )
}

pub(crate) fn slice_xnxx_search(html: &str) -> &str {
    slice_list_window(
        html,
        &["class=\"mozaique", "class=\"thumb-block"],
        &["class=\"pagination", "<div id=\"footer\"", "<footer"],
    )
}

fn extract_xnxx_get(html_str: &str, head_doc: &Html, details_doc: &Html) -> VideoResponse {
    let link = select_first(head_doc, &SEL_OG_URL)
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .to_string();

    let id = link.split(".com/").nth(1).unwrap_or("None").to_string();

    let title = select_first(head_doc, &SEL_OG_TITLE)
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .trim()
        .to_string();

    let image = select_first(head_doc, &SEL_OG_IMAGE)
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .to_string();

    let duration_sec: u64 = select_first(head_doc, &SEL_OG_DURATION)
        .and_then(|el| el.value().attr("content"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let duration = second_to_minute(duration_sec);

    let views_raw = select_first(details_doc, &SEL_VIEWS)
        .map(|el| el.text().collect::<String>())
        .unwrap_or_default();
    let views = views_raw
        .split('-')
        .nth(2)
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "None".to_string());

    let rating = select_first(details_doc, &SEL_RATING)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let mut publish = "None".to_string();
    if let Some(script) = select_first(head_doc, &SEL_JSON_LD) {
        let text: String = script.text().collect();
        if let Some(pos) = text.find("uploadDate")
            && let Some(slice) = text.get(pos..)
            && let Some(val) = slice.split('"').nth(2)
        {
            publish = val.replace(',', "").trim().to_string();
        }
    }

    let vote_actions: Vec<String> = select_all(details_doc, &SEL_VOTE_ACTIONS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect();

    let upvote = vote_actions
        .first()
        .cloned()
        .unwrap_or_else(|| "None".to_string());
    let downvote = vote_actions
        .get(1)
        .cloned()
        .unwrap_or_else(|| "None".to_string());

    let thumbnail = capture_group(&RE_THUMB_SLIDE, html_str, 1)
        .map(|s| s.trim_matches('\'').trim_matches('"').to_string())
        .unwrap_or_else(|| "None".to_string());

    let bigimg = capture_group(&RE_THUMB_169, html_str, 1)
        .map(|s| s.trim_matches('\'').trim_matches('"').to_string())
        .unwrap_or_else(|| "None".to_string());

    let video_url = capture_group(&RE_VIDEO_URL, html_str, 1)
        .map(|s| s.trim_matches('\'').trim_matches('"').to_string())
        .unwrap_or_else(|| "None".to_string());

    let embed = select_first(details_doc, &SEL_EMBED_INPUT)
        .and_then(|el| el.value().attr("value"))
        .and_then(|val| capture_group(&RE_IFRAME_SRC, val, 1))
        .unwrap_or("None")
        .to_string();

    let tags: Vec<String> = select_all(details_doc, &SEL_TAGS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let models: Vec<String> = select_all(details_doc, &SEL_MODELS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let assets: Vec<String> = vec![embed, thumbnail, bigimg, video_url]
        .into_iter()
        .filter(|s| s != "None" && !s.is_empty())
        .collect();

    VideoResponse {
        success: true,
        data: VideoDetails {
            title,
            id,
            image: Some(image),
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
        assets,
    }
}

pub fn parse_xnxx_get(body: &[u8]) -> Result<VideoResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);

    if let (Some(head_slice), Some(details_slice)) = (
        slice_xnxx_get_head(&html_str),
        slice_xnxx_get_details(&html_str),
    ) {
        let head_doc = Html::parse_document(head_slice);
        let details_doc = Html::parse_document(details_slice);
        let res = extract_xnxx_get(&html_str, &head_doc, &details_doc);
        drop(head_doc);
        drop(details_doc);

        if res.data.id != "None" && res.data.title != "None" {
            return Ok(res);
        }
    }

    let document = Html::parse_document(slice_before_footer(&html_str));
    Ok(extract_xnxx_get(&html_str, &document, &document))
}

fn extract_xnxx_search_items(document: &Html) -> Vec<SearchItem> {
    let mut titles_durations = Vec::new();
    for el in select_all(document, &SEL_SEARCH_THUMB_UNDER) {
        let title = elem_first(&el, &SEL_SEARCH_A)
            .and_then(|a| a.value().attr("title"))
            .unwrap_or("None")
            .to_string();

        let duration = elem_first(&el, &SEL_SEARCH_DURATION)
            .map(|d| d.text().collect::<String>().trim().to_string())
            .unwrap_or_else(|| "None".to_string());

        titles_durations.push((title, duration));
    }

    let mut items = Vec::new();

    for (i, el) in select_all(document, &SEL_SEARCH_BLOCK).enumerate() {
        let href = elem_first(&el, &SEL_SEARCH_A)
            .and_then(|a| a.value().attr("href"))
            .unwrap_or("None");

        if href.contains("THUMBNUM") || !href.contains("/video") {
            continue;
        }

        let img_el = elem_first(&el, &SEL_SEARCH_IMG);
        let video_id = img_el
            .and_then(|img| img.value().attr("data-videoid"))
            .unwrap_or("");

        let image = img_el
            .and_then(|img| {
                img.value()
                    .attr("data-src")
                    .or_else(|| img.value().attr("src"))
            })
            .unwrap_or("None")
            .to_string();

        let (title, duration) = titles_durations
            .get(i)
            .cloned()
            .unwrap_or_else(|| ("None".to_string(), "None".to_string()));

        let video = format!("https://www.xnxx.com/embedframe/{video_id}");

        items.push(SearchItem {
            link: format!("https://www.xnxx.com{href}"),
            id: href.to_string(),
            title: Some(title),
            image: Some(image),
            duration: Some(duration),
            rating: None,
            views: None,
            uploader: None,
            video: Some(video),
        });
    }

    items
}

pub fn parse_xnxx_search(body: &[u8], url: &str) -> Result<SearchResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);
    let sliced = slice_xnxx_search(&html_str);
    let mut items = {
        let document = Html::parse_document(sliced);
        extract_xnxx_search_items(&document)
    };

    if items.is_empty() && sliced.len() < html_str.len() {
        let full_doc = Html::parse_document(&html_str);
        items = extract_xnxx_search_items(&full_doc);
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

pub fn parse_xnxx_related(body: &[u8], url: &str) -> Result<SearchResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);

    let related_json = capture_group(&RE_VIDEO_RELATED, &html_str, 1)
        .ok_or_else(|| AppError::Scraper("No result found".to_string()))?;

    let raw_list: Vec<XnxxRelatedRaw> = serde_json::from_str(related_json)
        .map_err(|e| AppError::Scraper(format!("Failed to parse related videos JSON: {e}")))?;

    if raw_list.is_empty() {
        return Err(AppError::Scraper("No result found".to_string()));
    }

    let items: Vec<SearchItem> = raw_list
        .into_iter()
        .map(|rel| {
            let vid_str = rel.id.as_ref().map(ToString::to_string).unwrap_or_default();

            let trimmed_id = rel.u.trim_matches('/').to_string();

            SearchItem {
                link: format!("https://www.xnxx.com{}", rel.u),
                id: trimmed_id,
                title: Some(rel.t),
                image: Some(rel.i),
                duration: Some(rel.d),
                rating: None,
                views: Some(format!("{}, {}", rel.n, rel.r)),
                uploader: None,
                video: Some(format!("https://www.xnxx.com/embedframe/{vid_str}")),
            }
        })
        .collect();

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
    fn test_xnxx_static_patterns_compile() {
        assert!(SEL_OG_URL.is_some());
        assert!(SEL_OG_TITLE.is_some());
        assert!(SEL_OG_IMAGE.is_some());
        assert!(SEL_OG_DURATION.is_some());
        assert!(SEL_VIEWS.is_some());
        assert!(SEL_RATING.is_some());
        assert!(SEL_JSON_LD.is_some());
        assert!(SEL_VOTE_ACTIONS.is_some());
        assert!(SEL_TAGS.is_some());
        assert!(SEL_MODELS.is_some());
        assert!(SEL_EMBED_INPUT.is_some());
        assert!(SEL_SEARCH_BLOCK.is_some());
        assert!(SEL_SEARCH_THUMB_UNDER.is_some());
        assert!(SEL_SEARCH_A.is_some());
        assert!(SEL_SEARCH_IMG.is_some());
        assert!(SEL_SEARCH_DURATION.is_some());
        assert!(RE_THUMB_SLIDE.is_some());
        assert!(RE_THUMB_169.is_some());
        assert!(RE_VIDEO_URL.is_some());
        assert!(RE_VIDEO_RELATED.is_some());
        assert!(RE_IFRAME_SRC.is_some());
    }

    const XNXX_GET_HTML: &str = r##"<!DOCTYPE html>
<html>
<head>
    <meta property="og:title" content="Chainsaw man hentai" />
    <meta property="og:url" content="https://www.xnxx.com/video-1crugx78/chainsaw_man_hentai" />
    <meta property="og:duration" content="170" />
    <meta property="og:image" content="https://thumb-cdn77.xnxx-cdn.com/3f12ce2c-a241-49bc-ab21-d3be18fda471/0/xn_1_t.jpg" />
    <script type="application/ld+json">
    {"@context":"https://schema.org","@type":"VideoObject","name":"Chainsaw man hentai","uploadDate":"2024-08-02T22:47:31+00:00"}
    </script>
</head>
<body>
    <span class="metadata">3min <span class="superfluous">-</span> 1080p - 145,200</span>
    <span class="rating-total-txt">94%</span>
    <span class="vote-actions"><span class="value">744</span><span class="value">45</span></span>
    <input id="copy-video-embed" type="text" readonly value="&lt;iframe src=&quot;https://www.xnxx.com/embedframe/ueitkthc9d5&quot;&gt;&lt;/iframe&gt;" />
    <a class="is-keyword" href="/search/sex">sex</a>
    <a class="is-keyword" href="/search/hentai">hentai</a>
    <a class="is-pornstar" href="/pornstar/makima">Makima</a>
    <script>
        html5player.setVideoUrlHigh('https://mp4-cdn77.xnxx-cdn.com/3f12ce2c-a241-49bc-ab21-d3be18fda471/0/video_360p.mp4?secure=D54KC-WSpIzS-nDLbWC0iA==,1796514119');
        html5player.setThumbUrl169('https://thumb-cdn77.xnxx-cdn.com/3f12ce2c-a241-49bc-ab21-d3be18fda471/0/xn_1_p.jpg');
        html5player.setThumbSlideBig('https://thumb-cdn77.xnxx-cdn.com/3f12ce2c-a241-49bc-ab21-d3be18fda471/0/mozaique_full.jpg');
        var video_related=[{"id":74719135,"u":"\/video-18hhnjc0\/running_away","i":"https:\/\/thumb-cdn77.xnxx-cdn.com\/0f5e6f03-e220-4391-bb43-b0df7f25d135\/0\/xn_9_t.jpg","t":"Running away","d":"4min","r":"100%","n":"50.6k"}];
    </script>
    <div id="footer"><div id="ad-footer"></div><div class="remove-ads">Ads by TrafficFactory</div></div>
</body>
</html>"##;

    const XNXX_SEARCH_HTML: &str = r##"<!DOCTYPE html>
<html><body>
<div class="mozaique cust-nb-cols">
    <div id="video_1aq71na6" data-id="78484523" class="thumb-block with-uploader">
        <div class="thumb-inside"><div class="thumb">
            <a href="/video-1aq71na6/crazy_anal_fuck_with_sex_machine_mea_melone">
                <img src="https://assets-cdn77.xnxx-cdn.com/img/lightbox/lightbox-blank.gif" data-src="https://thumb-cdn77.xnxx-cdn.com/8041ac87-8177-4a8c-9a3d-9ae298b1a666/0/xn_1_t.jpg" data-videoid="78484523" />
            </a>
        </div></div>
        <div class="thumb-under">
            <p><a href="/video-1aq71na6/crazy_anal_fuck_with_sex_machine_mea_melone" title="Crazy anal fuck with sex machine Mea Melone">Crazy anal fuck with sex machine Mea Melone</a></p>
            <p class="metadata">21min <span class="duration">21min</span></p>
        </div>
    </div>
</div>
<div id="footer"><div class="remove-ads">TrafficFactory footer</div></div>
</body></html>"##;

    #[test]
    fn test_parse_xnxx_get_dual_invariants() {
        let head = slice_xnxx_get_head(XNXX_GET_HTML).expect("head slice");
        let details = slice_xnxx_get_details(XNXX_GET_HTML).expect("details slice");
        assert!(head.contains("chainsaw_man_hentai"));
        assert!(details.contains("Makima"));
        assert!(
            !details.contains("var video_related") && !details.contains("TrafficFactory"),
            "Script and footer must be severed"
        );

        let res = parse_xnxx_get(XNXX_GET_HTML.as_bytes()).expect("XNXX get parse should succeed");
        assert_eq!(res.data.id, "video-1crugx78/chainsaw_man_hentai");
        assert_eq!(res.data.title, "Chainsaw man hentai");
        assert_eq!(res.data.duration, "2min, 50sec");
        assert_eq!(res.data.rating.as_deref(), Some("94%"));
        assert_eq!(res.data.uploaded, "2024-08-02T22:47:31+00:00");
        assert_eq!(res.data.upvoted.as_deref(), Some("744"));
        assert_eq!(res.data.downvoted.as_deref(), Some("45"));
        assert_eq!(res.data.tags, vec!["sex", "hentai"]);
        assert_eq!(res.data.models, vec!["Makima"]);
        assert_eq!(res.assets[0], "https://www.xnxx.com/embedframe/ueitkthc9d5");
    }

    #[test]
    fn test_parse_xnxx_search_and_fallback() {
        let url = "https://www.xnxx.com/search/random/random";
        let with_chrome = XNXX_SEARCH_HTML
            .replace("<body>", "<body><div class=\"pagination\">top</div>")
            .replace(
                "<div id=\"footer\">",
                "<div class=\"pagination\">bottom</div><div id=\"footer\">",
            );
        let pruned = slice_xnxx_search(&with_chrome);
        assert!(!pruned.contains("top</div>"));
        assert!(!pruned.contains("bottom</div>"));
        assert!(!pruned.contains("TrafficFactory footer"));

        let res = parse_xnxx_search(with_chrome.as_bytes(), url).expect("XNXX search should pass");
        assert_eq!(res.data.len(), 1);
        assert_eq!(
            res.data[0].id,
            "/video-1aq71na6/crazy_anal_fuck_with_sex_machine_mea_melone"
        );
        assert_eq!(
            res.data[0].video.as_deref(),
            Some("https://www.xnxx.com/embedframe/78484523")
        );

        let premature = format!(
            "<div class=\"mozaique cust-nb-cols\"><div class=\"pagination\">top</div></div>\n{XNXX_SEARCH_HTML}"
        );
        assert!(!slice_xnxx_search(&premature).contains("video_1aq71na6"));
        let recovered = parse_xnxx_search(premature.as_bytes(), url)
            .expect("Adaptive fallback must recover items after premature pagination");
        assert_eq!(recovered.data.len(), 1);
    }

    #[test]
    fn test_parse_xnxx_related_json_array() {
        let res = parse_xnxx_related(
            XNXX_GET_HTML.as_bytes(),
            "https://www.xnxx.com/video-1crugx78/chainsaw_man_hentai",
        )
        .expect("XNXX related JSON parse should succeed");
        assert_eq!(res.data.len(), 1);
        assert_eq!(res.data[0].id, "video-18hhnjc0/running_away");
        assert_eq!(res.data[0].title.as_deref(), Some("Running away"));
        assert_eq!(
            res.data[0].video.as_deref(),
            Some("https://www.xnxx.com/embedframe/74719135")
        );
    }
}
