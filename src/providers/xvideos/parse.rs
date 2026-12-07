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
static SEL_VIEWS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div#v-views strong.mobile-hide"));
static SEL_RATING: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.rating-total-txt"));
static SEL_JSON_LD: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("script[type='application/ld+json']"));
static SEL_UPVOTE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.rating-good-nbr"));
static SEL_DOWNVOTE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.rating-bad-nbr"));
static SEL_TAGS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("a.is-keyword.btn.btn-default"));
static SEL_MODELS: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("li.model a"));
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
pub struct XvideosRelatedRaw {
    pub u: String,
    pub t: String,
    pub i: String,
    pub d: String,
    pub n: String,
    pub r: String,
    pub id: Option<StringOrNum>,
}

fn slice_xvideos_get_head(html: &str) -> Option<&str> {
    slice_head_meta(html, &["property=\"og:", "application/ld+json"])
}

fn slice_xvideos_get_meta(html: &str) -> Option<&str> {
    slice_tag_window(
        html,
        &[
            "video-metadata",
            "video-tags-list",
            "li class=\"model\"",
            "id=\"v-views\"",
        ],
        &[
            "var video_related",
            "html5player.",
            "<div id=\"footer\"",
            "<footer",
        ],
    )
}

fn slice_xvideos_get_tabs(html: &str) -> Option<&str> {
    slice_tag_window(
        html,
        &[
            "id=\"video-tabs\"",
            "id=\"v-views\"",
            "class=\"rating-total-txt\"",
        ],
        &["<div id=\"footer\"", "id=\"footer\"", "<footer"],
    )
}

pub(crate) fn slice_xvideos_search(html: &str) -> &str {
    slice_list_window(
        html,
        &["class=\"mozaique", "class=\"frame-block thumb-block"],
        &["class=\"pagination", "<div id=\"footer\"", "<footer"],
    )
}

fn extract_xvideos_get(
    html_str: &str,
    head_doc: &Html,
    meta_doc: &Html,
    tabs_doc: &Html,
) -> VideoResponse {
    let link = select_first(head_doc, &SEL_OG_URL)
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .to_string();

    let mut parts = link.split('/');
    let id = match (parts.nth(3), parts.next()) {
        (Some(p3), Some(p4)) => format!("{p3}/{p4}"),
        _ => "None".to_string(),
    };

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

    let views = select_first(tabs_doc, &SEL_VIEWS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let rating = select_first(tabs_doc, &SEL_RATING)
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

    let upvote = select_first(tabs_doc, &SEL_UPVOTE)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let downvote = select_first(tabs_doc, &SEL_DOWNVOTE)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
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

    let embed = select_first(tabs_doc, &SEL_EMBED_INPUT)
        .and_then(|el| el.value().attr("value"))
        .and_then(|val| capture_group(&RE_IFRAME_SRC, val, 1))
        .unwrap_or("None")
        .to_string();

    let mut tags: Vec<String> = select_all(meta_doc, &SEL_TAGS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if tags.is_empty() {
        tags = select_all(tabs_doc, &SEL_TAGS)
            .map(|el| el.text().collect::<String>().trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }

    let mut models: Vec<String> = select_all(meta_doc, &SEL_MODELS)
        .filter_map(|el| el.value().attr("href"))
        .filter_map(|h| h.split('/').nth(2))
        .map(|s| s.to_string())
        .collect();
    if models.is_empty() {
        models = select_all(tabs_doc, &SEL_MODELS)
            .filter_map(|el| el.value().attr("href"))
            .filter_map(|h| h.split('/').nth(2))
            .map(|s| s.to_string())
            .collect();
    }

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

pub fn parse_xvideos_get(body: &[u8]) -> Result<VideoResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);

    if let (Some(head_slice), Some(tabs_slice)) = (
        slice_xvideos_get_head(&html_str),
        slice_xvideos_get_tabs(&html_str),
    ) {
        let head_doc = Html::parse_document(head_slice);
        let tabs_doc = Html::parse_document(tabs_slice);
        let meta_doc = slice_xvideos_get_meta(&html_str).map(Html::parse_document);
        let res = extract_xvideos_get(
            &html_str,
            &head_doc,
            meta_doc.as_ref().unwrap_or(&tabs_doc),
            &tabs_doc,
        );
        drop(meta_doc);
        drop(tabs_doc);
        drop(head_doc);

        if res.data.id != "None" && res.data.title != "None" {
            return Ok(res);
        }
    }

    let document = Html::parse_document(slice_before_footer(&html_str));
    Ok(extract_xvideos_get(
        &html_str, &document, &document, &document,
    ))
}

fn extract_xvideos_search_items(document: &Html) -> Vec<SearchItem> {
    // Extract thumb-under titles & durations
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

        let video = format!("https://www.xvideos.com/embedframe/{video_id}");

        items.push(SearchItem {
            link: format!("https://www.xvideos.com{href}"),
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

pub fn parse_xvideos_search(body: &[u8], url: &str) -> Result<SearchResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);
    let sliced = slice_xvideos_search(&html_str);
    let mut items = {
        let document = Html::parse_document(sliced);
        extract_xvideos_search_items(&document)
    };

    if items.is_empty() && sliced.len() < html_str.len() {
        let full_doc = Html::parse_document(&html_str);
        items = extract_xvideos_search_items(&full_doc);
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

pub fn parse_xvideos_related(body: &[u8], url: &str) -> Result<SearchResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);

    let related_json = capture_group(&RE_VIDEO_RELATED, &html_str, 1)
        .ok_or_else(|| AppError::Scraper("No result found".to_string()))?;

    let raw_list: Vec<XvideosRelatedRaw> = serde_json::from_str(related_json)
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
                link: format!("https://www.xvideos.com{}", rel.u),
                id: trimmed_id,
                title: Some(rel.t),
                image: Some(rel.i),
                duration: Some(rel.d),
                rating: None,
                views: Some(format!("{}, {}", rel.n, rel.r)),
                uploader: None,
                video: Some(format!("https://www.xvideos.com/embedframe/{vid_str}")),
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
    fn test_xvideos_static_patterns_compile() {
        assert!(SEL_OG_URL.is_some());
        assert!(SEL_OG_TITLE.is_some());
        assert!(SEL_OG_IMAGE.is_some());
        assert!(SEL_OG_DURATION.is_some());
        assert!(SEL_VIEWS.is_some());
        assert!(SEL_RATING.is_some());
        assert!(SEL_JSON_LD.is_some());
        assert!(SEL_UPVOTE.is_some());
        assert!(SEL_DOWNVOTE.is_some());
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

    const XVIDEOS_GET_HTML: &str = r##"<!DOCTYPE html>
<html>
<head>
    <meta property="og:title" content="Chizuru Mizuhara ntr cheating sex &vert; Anime hentai animation" />
    <meta property="og:url" content="https://www.xvideos.com/video.olpkhivb703/chizuru_mizuhara_ntr_cheating_sex_anime_hentai_animation" />
    <meta property="og:duration" content="192" />
    <meta property="og:image" content="https://thumb-cdn77.xvideos-cdn.com/99a9dc16-3e19-4c51-b5c4-2509755606aa/6/xv_19_t.jpg" />
    <script type="application/ld+json">
    {"@context":"https://schema.org","@type":"VideoObject","uploadDate":"2026-11-28T02:37:47+00:00"}
    </script>
</head>
<body>
    <div id="v-views"><strong class="mobile-hide">674,201</strong></div>
    <span class="rating-total-txt">82%</span>
    <span class="rating-good-nbr">959</span>
    <span class="rating-bad-nbr">212</span>
    <input id="copy-video-embed" type="text" readonly value="&lt;iframe src=&quot;https://www.xvideos.com/embedframe/olpkhivb703&quot;&gt;&lt;/iframe&gt;" />
    <a href="/tags/hentai" class="is-keyword btn btn-default">hentai</a>
    <a href="/tags/anime" class="is-keyword btn btn-default">anime</a>
    <li class="model"><a href="/models/chizuru-hentai">Chizuru</a></li>
    <script>
        html5player.setVideoUrlHigh('https://mp4-gcore.xvideos-cdn.com/99a9dc16-3e19-4c51-b5c4-2509755606aa/6/mp4_sd.mp4?secure=6WbQKkPX7uzqatWeH2T43w==,1796514126');
        html5player.setThumbUrl169('https://thumb-cdn77.xvideos-cdn.com/99a9dc16-3e19-4c51-b5c4-2509755606aa/6/xv_19_p.avif');
        html5player.setThumbSlideBig('https://thumb-cdn77.xvideos-cdn.com/99a9dc16-3e19-4c51-b5c4-2509755606aa/6/mozaique_full.jpg');
        var video_related=[{"id":92746999,"u":"\/video.olmkufm929a\/monika_yandere_domination_anime_hentai_animation_doki_doki_literature_club_parody","i":"https:\/\/thumb-cdn77.xvideos-cdn.com\/06f9fb98-fdc6-43b1-9398-092554b3e4ff\/6\/xv_19_t.jpg","t":"Monika yandere domination","d":"5min","r":"91%","n":"120k"}];
    </script>
    <div id="footer"><footer><a href="https://info.xvideos.net/cpp">Make money with XVIDEOS</a></footer></div>
</body>
</html>"##;

    const XVIDEOS_SEARCH_HTML: &str = r##"<!DOCTYPE html>
<html><body>
<div class="mozaique cust-nb-cols">
    <div id="video_olpkhivb703" data-id="92680489" class="frame-block thumb-block">
        <div class="thumb-inside"><div class="thumb">
            <a href="/video.olpkhivb703/chizuru_mizuhara_ntr_cheating_sex_anime_hentai_animation">
                <img src="https://assets-cdn77.xvideos-cdn.com/img/lightbox/lightbox-blank.gif" data-src="https://thumb-cdn77.xvideos-cdn.com/99a9dc16-3e19-4c51-b5c4-2509755606aa/6/xv_19_t.jpg" data-videoid="92680489" />
            </a>
        </div></div>
        <div class="thumb-under">
            <p class="title"><a href="/video.olpkhivb703/chizuru_mizuhara_ntr_cheating_sex_anime_hentai_animation" title="Chizuru Mizuhara ntr cheating sex | Anime hentai animation">Chizuru Mizuhara</a></p>
            <span class="duration">3min</span>
        </div>
    </div>
</div>
<div id="footer"><footer><a href="https://info.xvideos.net/cpp">Make money with XVIDEOS</a></footer></div>
</body></html>"##;

    #[test]
    fn test_parse_xvideos_get_dual_invariants() {
        let head = slice_xvideos_get_head(XVIDEOS_GET_HTML).expect("head slice");
        let meta = slice_xvideos_get_meta(XVIDEOS_GET_HTML).expect("meta slice");
        let tabs = slice_xvideos_get_tabs(XVIDEOS_GET_HTML).expect("tabs slice");
        assert!(head.contains("video.olpkhivb703"));
        assert!(tabs.contains("674,201"));
        assert!(
            !meta.contains("var video_related") && !tabs.contains("Make money with XVIDEOS"),
            "Script and footer bloat must be severed"
        );

        let res = parse_xvideos_get(XVIDEOS_GET_HTML.as_bytes()).expect("XVideos get should pass");
        assert_eq!(
            res.data.id,
            "video.olpkhivb703/chizuru_mizuhara_ntr_cheating_sex_anime_hentai_animation"
        );
        assert_eq!(res.data.duration, "3min, 12sec");
        assert_eq!(res.data.views, "674,201");
        assert_eq!(res.data.upvoted.as_deref(), Some("959"));
        assert_eq!(res.data.downvoted.as_deref(), Some("212"));
        assert_eq!(res.data.tags, vec!["hentai", "anime"]);
        assert_eq!(res.data.models, vec!["chizuru-hentai"]);
        assert_eq!(
            res.assets[0],
            "https://www.xvideos.com/embedframe/olpkhivb703"
        );
    }

    #[test]
    fn test_parse_xvideos_search_related_and_fallback() {
        let url = "https://www.xvideos.com/?k=hentai";
        let with_chrome = XVIDEOS_SEARCH_HTML
            .replace("<body>", "<body><div class=\"pagination\">top</div>")
            .replace(
                "<div id=\"footer\">",
                "<div class=\"pagination\">bottom</div><div id=\"footer\">",
            );
        let pruned = slice_xvideos_search(&with_chrome);
        assert!(!pruned.contains("top</div>"));
        assert!(!pruned.contains("bottom</div>"));
        assert!(!pruned.contains("Make money with XVIDEOS"));

        let res =
            parse_xvideos_search(with_chrome.as_bytes(), url).expect("XVideos search should pass");
        assert_eq!(res.data.len(), 1);
        assert_eq!(
            res.data[0].id,
            "/video.olpkhivb703/chizuru_mizuhara_ntr_cheating_sex_anime_hentai_animation"
        );
        assert_eq!(
            res.data[0].video.as_deref(),
            Some("https://www.xvideos.com/embedframe/92680489")
        );

        let premature = format!(
            "<div class=\"mozaique cust-nb-cols\"><div class=\"pagination\">top</div></div>\n{XVIDEOS_SEARCH_HTML}"
        );
        assert!(!slice_xvideos_search(&premature).contains("video_olpkhivb703"));
        let recovered = parse_xvideos_search(premature.as_bytes(), url)
            .expect("Adaptive fallback must recover cards after premature pagination");
        assert_eq!(recovered.data.len(), 1);

        let rel = parse_xvideos_related(
            XVIDEOS_GET_HTML.as_bytes(),
            "https://www.xvideos.com/video.olpkhivb703/chizuru_mizuhara",
        )
        .expect("XVideos related JSON should pass");
        assert_eq!(rel.data.len(), 1);
        assert_eq!(
            rel.data[0].id,
            "video.olmkufm929a/monika_yandere_domination_anime_hentai_animation_doki_doki_literature_club_parody"
        );
    }
}
