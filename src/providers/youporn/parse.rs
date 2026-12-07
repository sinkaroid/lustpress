use crate::error::AppError;
use crate::model::{SearchItem, SearchResponse, VideoDetails, VideoResponse};
use crate::util::{
    elem_first, second_to_minute, select_all, select_first, slice_before_footer, slice_head_meta,
    slice_list_window, slice_tag_window, static_selector,
};
use scraper::{Html, Selector};
use std::sync::LazyLock;

static SEL_CANONICAL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("link[rel='canonical']"));
static SEL_OG_TITLE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:title']"));
static SEL_OG_IMAGE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:image']"));
static SEL_OG_DURATION: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='video:duration']"));
static SEL_PUBLISH: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.publishedDate"));
static SEL_VIEWS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.tm_infoValue"));
static SEL_RATING: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.tm_rating_percent"));
static SEL_TAGS: LazyLock<Option<Selector>> = LazyLock::new(|| {
    static_selector(
        "div.js_scrollableContent a.bubble-porntag, a[data-espnode='category_tag'], a[data-espnode='porntag_tag']",
    )
});
static SEL_MODELS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("#metaDataPornstarInfo a.tm_pornstar_link span"));

static SEL_SEARCH_CARDS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("article.video-box.pc"));
static SEL_SEARCH_LINK: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("a.tm_video_link"));
static SEL_SEARCH_TITLE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("a.tm_video_title span"));
static SEL_SEARCH_IMG: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("img.thumb-image"));
static SEL_SEARCH_DURATION: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.tm_video_duration span"));
static SEL_SEARCH_VIEWS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector(".view-rating-container .info-views"));

fn slice_youporn_get_head(html: &str) -> Option<&str> {
    slice_head_meta(
        html,
        &[
            "rel=\"canonical\"",
            "rel='canonical'",
            "property=\"og:",
            "property=\"video:duration\"",
        ],
    )
}

fn slice_youporn_get_details(html: &str) -> Option<&str> {
    slice_tag_window(
        html,
        &[
            "js_scrollableContent",
            "tm_rating_percent",
            "tm_infoValue",
            "publishedDate",
            "metaDataPornstarInfo",
        ],
        &[
            "<article class=\"video-box",
            "id=\"relatedVideos\"",
            "id=\"comments\"",
            "<footer",
            "id=\"footer\"",
        ],
    )
}

pub(crate) fn slice_youporn_search(html: &str) -> &str {
    slice_list_window(
        html,
        &["<article class=\"video-box", "class=\"video-box pc"],
        &[
            "id=\"pagination\"",
            "class=\"pagination",
            "<footer",
            "id=\"footer\"",
        ],
    )
}

fn extract_youporn_get(head_doc: &Html, details_doc: &Html) -> VideoResponse {
    let link = select_first(head_doc, &SEL_CANONICAL)
        .and_then(|el| el.value().attr("href"))
        .unwrap_or("None")
        .to_string();

    let id = link
        .replace("https://www.youporn.com/watch/", "")
        .trim_end_matches('/')
        .to_string();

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

    let publish = select_first(details_doc, &SEL_PUBLISH)
        .map(|el| {
            el.text()
                .collect::<String>()
                .replace("Published on", "")
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let views = select_first(details_doc, &SEL_VIEWS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "0".to_string());

    let rating = select_first(details_doc, &SEL_RATING)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "0".to_string());

    let video = format!("https://www.youporn.com/embed/{id}");

    let tags: Vec<String> = select_all(details_doc, &SEL_TAGS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let models: Vec<String> = select_all(details_doc, &SEL_MODELS)
        .map(|el| {
            el.text()
                .collect::<String>()
                .replace(',', "")
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .collect();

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
            upvoted: Some("None".to_string()),
            downvoted: Some("None".to_string()),
            channel: None,
            models,
            tags,
        },
        source: link,
        assets: vec![video, image],
    }
}

pub fn parse_youporn_get(body: &[u8]) -> Result<VideoResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);

    if let (Some(head_slice), Some(details_slice)) = (
        slice_youporn_get_head(&html_str),
        slice_youporn_get_details(&html_str),
    ) {
        let head_doc = Html::parse_document(head_slice);
        let details_doc = Html::parse_document(details_slice);
        let raw = extract_youporn_get(&head_doc, &details_doc);
        drop(head_doc);
        drop(details_doc);

        if raw.data.id != "None" && raw.data.title != "None" {
            if raw.data.id.contains("video-inactive") || raw.source.contains("video-inactive") {
                return Err(AppError::Scraper("Video not found or inactive".to_string()));
            }
            return Ok(raw);
        }
    }

    let document = Html::parse_document(slice_before_footer(&html_str));
    let raw = extract_youporn_get(&document, &document);
    if raw.data.id.contains("video-inactive")
        || raw.data.title == "None"
        || raw.source.contains("video-inactive")
    {
        return Err(AppError::Scraper("Video not found or inactive".to_string()));
    }
    Ok(raw)
}

fn extract_youporn_search_items(document: &Html) -> Vec<SearchItem> {
    let mut items = Vec::new();

    for el in select_all(document, &SEL_SEARCH_CARDS) {
        let link_rel = elem_first(&el, &SEL_SEARCH_LINK)
            .and_then(|a| a.value().attr("href"))
            .unwrap_or_default();

        let id = link_rel.split('/').nth(2).unwrap_or_default().to_string();

        let title = elem_first(&el, &SEL_SEARCH_TITLE)
            .map(|t| t.text().collect::<String>().trim().to_string());

        let image = elem_first(&el, &SEL_SEARCH_IMG)
            .and_then(|img| {
                img.value()
                    .attr("data-src")
                    .or_else(|| img.value().attr("data-poster"))
                    .or_else(|| img.value().attr("src"))
            })
            .map(|s| s.to_string());

        let duration = elem_first(&el, &SEL_SEARCH_DURATION)
            .map(|t| t.text().collect::<String>().trim().to_string());

        let views = elem_first(&el, &SEL_SEARCH_VIEWS)
            .map(|t| {
                let txt = t.text().collect::<String>();
                txt.replace("Views:", "")
                    .replace("views:", "")
                    .trim()
                    .to_string()
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "None".to_string());

        let video = format!("https://www.youporn.com/embed/{id}");

        items.push(SearchItem {
            link: format!("https://www.youporn.com{link_rel}"),
            id,
            title,
            image,
            duration,
            rating: None,
            views: Some(views),
            uploader: None,
            video: Some(video),
        });
    }

    items
}

pub fn parse_youporn_search(body: &[u8], url: &str) -> Result<SearchResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);
    let sliced = slice_youporn_search(&html_str);
    let mut items = {
        let document = Html::parse_document(sliced);
        extract_youporn_search_items(&document)
    };

    if items.is_empty() && sliced.len() < html_str.len() {
        let full_doc = Html::parse_document(&html_str);
        items = extract_youporn_search_items(&full_doc);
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
    fn test_youporn_static_selectors_compile() {
        assert!(SEL_CANONICAL.is_some());
        assert!(SEL_OG_TITLE.is_some());
        assert!(SEL_OG_IMAGE.is_some());
        assert!(SEL_OG_DURATION.is_some());
        assert!(SEL_PUBLISH.is_some());
        assert!(SEL_VIEWS.is_some());
        assert!(SEL_RATING.is_some());
        assert!(SEL_TAGS.is_some());
        assert!(SEL_MODELS.is_some());
        assert!(SEL_SEARCH_CARDS.is_some());
        assert!(SEL_SEARCH_LINK.is_some());
        assert!(SEL_SEARCH_TITLE.is_some());
        assert!(SEL_SEARCH_IMG.is_some());
        assert!(SEL_SEARCH_DURATION.is_some());
        assert!(SEL_SEARCH_VIEWS.is_some());
    }

    const YOUPORN_GET_HTML: &str = r##"<!DOCTYPE html>
<html>
<head>
    <link rel="canonical" href="https://www.youporn.com/watch/190798561/" />
    <meta property="og:title" content="&quot;Fuck me Hard while your Wife is away!&quot; - Busty Blonde neighbor girl is slutty as hell (Polly Yangs)" />
    <meta property="og:image" content="https://fi1-ph.ypncdn.com/videos/202409/15/457805241/original/0.jpg" />
    <meta property="video:duration" content="2074" />
</head>
<body>
    <span class="publishedDate">Published on December 9, 2024</span>
    <span class="infoValue tm_infoValue" data-testid="video-view-count">2.6M</span>
    <span class="tm_rating_percent" data-testid="video-rating-percent">86%</span>
    <div id="metaDataPornstarInfo"><a class="tm_pornstar_link" href="/pornstar/polly-yangs/"><span>Polly Yangs,</span></a></div>
    <div class="js_scrollableContent list-container">
        <a class="button bubble-button bubble-porntag categories-tags tm_carousel_tag" data-espnode="category_tag" href="/category/bigtits/">Big Tits</a>
        <a class="button bubble-button bubble-porntag" href="/porntags/cum-in-mouth/">cum in mouth</a>
    </div>
    <footer role="contentinfo"><ins class="adsbytrafficjunky">TrafficJunky Footer Ad</ins></footer>
</body>
</html>"##;

    const YOUPORN_SEARCH_HTML: &str = r##"<!DOCTYPE html>
<html><body>
<article class="video-box pc js_video-box" data-video-id="205140451">
    <a href="/watch/205140451/" class="tm_video_link">
        <img class="thumb-image" data-src="https://fi1-ph.ypncdn.com/videos/202402/26/448712221/original/7.jpg" src="data:image/png;base64,AA==" />
        <div class="tm_video_duration"><span>05:45</span></div>
    </a>
    <a class="tm_video_title" href="/watch/205140451/"><span>Bundet en pige og sperm i hendes mund</span></a>
    <div class="view-rating-container"><span class="info-views">Views: 855K</span></div>
</article>
<footer role="contentinfo"><ins class="adsbytrafficjunky">TrafficJunky Footer Ad</ins></footer>
</body></html>"##;

    #[test]
    fn test_parse_youporn_get_inactive_and_footer_slice() {
        let head = slice_youporn_get_head(YOUPORN_GET_HTML).expect("head slice");
        let details = slice_youporn_get_details(YOUPORN_GET_HTML).expect("details slice");
        assert!(head.contains("190798561"));
        assert!(details.contains("2.6M"));
        assert!(!details.contains("TrafficJunky Footer Ad"));

        let res = parse_youporn_get(YOUPORN_GET_HTML.as_bytes()).expect("YouPorn get should pass");
        assert_eq!(res.data.id, "190798561");
        assert_eq!(
            res.data.title,
            "\"Fuck me Hard while your Wife is away!\" - Busty Blonde neighbor girl is slutty as hell (Polly Yangs)"
        );
        assert_eq!(res.data.duration, "34min, 34sec");
        assert_eq!(res.data.views, "2.6M");
        assert_eq!(res.data.rating.as_deref(), Some("86%"));
        assert_eq!(res.data.uploaded, "December 9, 2024");
        assert_eq!(res.data.models, vec!["Polly Yangs"]);
        assert_eq!(res.data.tags, vec!["Big Tits", "cum in mouth"]);

        let inactive = b"<link rel='canonical' href='https://www.youporn.com/watch/video-inactive/' /><meta property='og:title' content='Inactive' />";
        let err = parse_youporn_get(inactive).unwrap_err();
        assert!(matches!(err, AppError::Scraper(ref m) if m.contains("inactive")));
    }

    #[test]
    fn test_parse_youporn_search_and_fallback() {
        let url = "https://www.youporn.com/search/?query=teen";
        let with_chrome =
            YOUPORN_SEARCH_HTML.replace("<body>", "<body><header>Header Bloat</header>");
        let pruned = slice_youporn_search(&with_chrome);
        assert!(!pruned.contains("Header Bloat"));
        assert!(!pruned.contains("TrafficJunky Footer Ad"));

        let res =
            parse_youporn_search(with_chrome.as_bytes(), url).expect("YouPorn search should pass");
        assert_eq!(res.data.len(), 1);
        assert_eq!(res.data[0].id, "205140451");
        assert_eq!(
            res.data[0].title.as_deref(),
            Some("Bundet en pige og sperm i hendes mund")
        );
        assert_eq!(res.data[0].duration.as_deref(), Some("05:45"));
        assert_eq!(res.data[0].views.as_deref(), Some("855K"));

        let premature = format!(
            "<article class=\"video-box pc\"><div id=\"pagination\">top</div></article>\n{YOUPORN_SEARCH_HTML}"
        );
        assert!(!slice_youporn_search(&premature).contains("205140451"));
        let recovered = parse_youporn_search(premature.as_bytes(), url)
            .expect("Adaptive fallback must recover YouPorn items after premature pagination");
        assert_eq!(recovered.data.len(), 1);
    }
}
