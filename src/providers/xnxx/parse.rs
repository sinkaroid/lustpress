use crate::error::AppError;
use crate::model::{SearchItem, SearchResponse, VideoDetails, VideoResponse};
use crate::util::{second_to_minute, slice_before_footer, static_selector};
use regex::Regex;
use scraper::{Html, Selector};
use serde::Deserialize;
use std::sync::LazyLock;

static SEL_OG_URL: LazyLock<Selector> =
    LazyLock::new(|| static_selector("meta[property='og:url']"));
static SEL_OG_TITLE: LazyLock<Selector> =
    LazyLock::new(|| static_selector("meta[property='og:title']"));
static SEL_OG_IMAGE: LazyLock<Selector> =
    LazyLock::new(|| static_selector("meta[property='og:image']"));
static SEL_OG_DURATION: LazyLock<Selector> =
    LazyLock::new(|| static_selector("meta[property='og:duration']"));
static SEL_VIEWS: LazyLock<Selector> = LazyLock::new(|| static_selector("span.metadata"));
static SEL_RATING: LazyLock<Selector> = LazyLock::new(|| static_selector("span.rating-total-txt"));
static SEL_JSON_LD: LazyLock<Selector> =
    LazyLock::new(|| static_selector("script[type='application/ld+json']"));
static SEL_VOTE_ACTIONS: LazyLock<Selector> =
    LazyLock::new(|| static_selector("span.vote-actions span.value"));
static SEL_TAGS: LazyLock<Selector> = LazyLock::new(|| static_selector("a.is-keyword"));
static SEL_MODELS: LazyLock<Selector> = LazyLock::new(|| static_selector("a.is-pornstar"));
static SEL_EMBED_INPUT: LazyLock<Selector> =
    LazyLock::new(|| static_selector("input#copy-video-embed"));

static SEL_SEARCH_BLOCK: LazyLock<Selector> =
    LazyLock::new(|| static_selector("div.mozaique.cust-nb-cols div.thumb"));
static SEL_SEARCH_THUMB_UNDER: LazyLock<Selector> =
    LazyLock::new(|| static_selector("div.thumb-under"));
static SEL_SEARCH_A: LazyLock<Selector> = LazyLock::new(|| static_selector("a"));
static SEL_SEARCH_IMG: LazyLock<Selector> = LazyLock::new(|| static_selector("img"));
static SEL_SEARCH_DURATION: LazyLock<Selector> = LazyLock::new(|| static_selector("span.duration"));

static RE_THUMB_SLIDE: LazyLock<Regex> = LazyLock::new(|| {
    match Regex::new(r#"html5player\.setThumbSlideBig\((?:'|")?(.*?)(?:'|")?\)"#) {
        Ok(r) => r,
        Err(e) => panic!("Invalid regex: {e}"),
    }
});
static RE_THUMB_169: LazyLock<Regex> =
    LazyLock::new(
        || match Regex::new(r#"html5player\.setThumbUrl169\((?:'|")?(.*?)(?:'|")?\)"#) {
            Ok(r) => r,
            Err(e) => panic!("Invalid regex: {e}"),
        },
    );
static RE_VIDEO_URL: LazyLock<Regex> = LazyLock::new(|| {
    match Regex::new(r#"html5player\.setVideoUrlHigh\((?:'|")?(.*?)(?:'|")?\)"#) {
        Ok(r) => r,
        Err(e) => panic!("Invalid regex: {e}"),
    }
});
static RE_VIDEO_RELATED: LazyLock<Regex> =
    LazyLock::new(
        || match Regex::new(r#"(?s)var video_related\s*=\s*(\[.*?\]);"#) {
            Ok(r) => r,
            Err(e) => panic!("Invalid regex: {e}"),
        },
    );
static RE_IFRAME_SRC: LazyLock<Regex> = LazyLock::new(|| match Regex::new(r#"src="([^"]+)""#) {
    Ok(r) => r,
    Err(e) => panic!("Invalid regex: {e}"),
});

#[derive(Debug, Deserialize)]
pub struct XnxxRelatedRaw {
    pub u: String,
    pub t: String,
    pub i: String,
    pub d: String,
    pub n: String,
    pub r: String,
    pub id: serde_json::Value,
}

pub fn parse_xnxx_get(body: &[u8]) -> Result<VideoResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);
    let document = Html::parse_document(slice_before_footer(&html_str));

    let link = document
        .select(&SEL_OG_URL)
        .next()
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .to_string();

    let id = link.split(".com/").nth(1).unwrap_or("None").to_string();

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

    let duration_sec: u64 = document
        .select(&SEL_OG_DURATION)
        .next()
        .and_then(|el| el.value().attr("content"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let duration = second_to_minute(duration_sec);

    let views_raw = document
        .select(&SEL_VIEWS)
        .next()
        .map(|el| el.text().collect::<String>())
        .unwrap_or_default();
    let views = views_raw
        .split('-')
        .nth(2)
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "None".to_string());

    let rating = document
        .select(&SEL_RATING)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let mut publish = "None".to_string();
    if let Some(script) = document.select(&SEL_JSON_LD).next() {
        let text: String = script.text().collect();
        if let Some(pos) = text.find("uploadDate") {
            let slice = &text[pos..];
            if let Some(val) = slice.split('"').nth(2) {
                publish = val.replace(',', "").trim().to_string();
            }
        }
    }

    let vote_actions: Vec<String> = document
        .select(&SEL_VOTE_ACTIONS)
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

    let thumbnail = RE_THUMB_SLIDE
        .captures(&html_str)
        .map(|c| c[1].trim_matches('\'').trim_matches('"').to_string())
        .unwrap_or_else(|| "None".to_string());

    let bigimg = RE_THUMB_169
        .captures(&html_str)
        .map(|c| c[1].trim_matches('\'').trim_matches('"').to_string())
        .unwrap_or_else(|| "None".to_string());

    let video_url = RE_VIDEO_URL
        .captures(&html_str)
        .map(|c| c[1].trim_matches('\'').trim_matches('"').to_string())
        .unwrap_or_else(|| "None".to_string());

    let embed = document
        .select(&SEL_EMBED_INPUT)
        .next()
        .and_then(|el| el.value().attr("value"))
        .and_then(|val| RE_IFRAME_SRC.captures(val))
        .map(|c| c[1].to_string())
        .unwrap_or_else(|| "None".to_string());

    let tags: Vec<String> = document
        .select(&SEL_TAGS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let models: Vec<String> = document
        .select(&SEL_MODELS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let assets: Vec<String> = vec![embed, thumbnail, bigimg, video_url]
        .into_iter()
        .filter(|s| s != "None" && !s.is_empty())
        .collect();

    Ok(VideoResponse {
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
    })
}

fn extract_xnxx_search_items(document: &Html) -> Vec<SearchItem> {
    let mut titles_durations = Vec::new();
    for el in document.select(&SEL_SEARCH_THUMB_UNDER) {
        let title = el
            .select(&SEL_SEARCH_A)
            .next()
            .and_then(|a| a.value().attr("title"))
            .unwrap_or("None")
            .to_string();

        let duration = el
            .select(&SEL_SEARCH_DURATION)
            .next()
            .map(|d| d.text().collect::<String>().trim().to_string())
            .unwrap_or_else(|| "None".to_string());

        titles_durations.push((title, duration));
    }

    let mut items = Vec::new();
    let thumbs: Vec<_> = document.select(&SEL_SEARCH_BLOCK).collect();

    for (i, el) in thumbs.iter().enumerate() {
        let href = el
            .select(&SEL_SEARCH_A)
            .next()
            .and_then(|a| a.value().attr("href"))
            .unwrap_or("None");

        if href.contains("THUMBNUM") || !href.contains("/video") {
            continue;
        }

        let img_el = el.select(&SEL_SEARCH_IMG).next();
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
    let sliced = slice_before_footer(&html_str);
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

    let related_json = RE_VIDEO_RELATED
        .captures(&html_str)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .ok_or_else(|| AppError::Scraper("No result found".to_string()))?;

    let raw_list: Vec<XnxxRelatedRaw> = serde_json::from_str(related_json)
        .map_err(|e| AppError::Scraper(format!("Failed to parse related videos JSON: {e}")))?;

    if raw_list.is_empty() {
        return Err(AppError::Scraper("No result found".to_string()));
    }

    let items: Vec<SearchItem> = raw_list
        .into_iter()
        .map(|rel| {
            let vid_str = match &rel.id {
                serde_json::Value::Number(n) => n.to_string(),
                serde_json::Value::String(s) => s.clone(),
                _ => "".to_string(),
            };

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
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::util::slice_before_footer;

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
        let pruned = slice_before_footer(XNXX_GET_HTML);
        assert!(pruned.contains("chainsaw_man_hentai"));
        assert!(!pruned.contains("TrafficFactory"), "Footer must be severed");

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
        let pruned = slice_before_footer(XNXX_SEARCH_HTML);
        assert!(!pruned.contains("TrafficFactory footer"));

        let res =
            parse_xnxx_search(XNXX_SEARCH_HTML.as_bytes(), url).expect("XNXX search should pass");
        assert_eq!(res.data.len(), 1);
        assert_eq!(
            res.data[0].id,
            "/video-1aq71na6/crazy_anal_fuck_with_sex_machine_mea_melone"
        );
        assert_eq!(
            res.data[0].video.as_deref(),
            Some("https://www.xnxx.com/embedframe/78484523")
        );

        let premature = format!("<!-- <footer> before search block -->\n{XNXX_SEARCH_HTML}");
        let recovered = parse_xnxx_search(premature.as_bytes(), url)
            .expect("Adaptive fallback must recover items after premature <footer");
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
