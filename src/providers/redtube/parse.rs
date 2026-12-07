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
    LazyLock::new(|| static_selector("meta[property='og:video:duration']"));
static SEL_VIEWS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.video_view_count"));
static SEL_RATING: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.rating_percent.js_rating_percent"));
static SEL_PUBLISH: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.video-infobox-date-added"));
static SEL_PLAYER: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[name='twitter:player']"));
static SEL_TAGS: LazyLock<Option<Selector>> = LazyLock::new(|| {
    static_selector(
        "a.item.video_carousel_item.video_carousel_category, a.item.video_carousel_item.video_carousel_tag",
    )
});
static SEL_MODELS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.pornstar-name.pornstarPopupWrapper a"));

static SEL_SEARCH_LINKS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("a.video_link"));
static SEL_SEARCH_IMG: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("img"));
static SEL_SEARCH_DURATION: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.duration"));
static SEL_SEARCH_VIEWS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.video_count"));

fn slice_redtube_get_head(html: &str) -> Option<&str> {
    slice_head_meta(
        html,
        &[
            "rel=\"canonical\"",
            "rel='canonical'",
            "property=\"og:",
            "name=\"twitter:player\"",
        ],
    )
}

fn slice_redtube_get_details(html: &str) -> Option<&str> {
    slice_tag_window(
        html,
        &[
            "video_carousel_item",
            "video_view_count",
            "js_rating_percent",
            "video-infobox-date-added",
            "pornstarPopupWrapper",
        ],
        &[
            "id=\"related_videos\"",
            "id=\"recommended_videos\"",
            "class=\"video_link",
            "id=\"comments\"",
            "id=\"footer_wrapper\"",
            "<footer",
        ],
    )
}

pub(crate) fn slice_redtube_search(html: &str) -> &str {
    slice_list_window(
        html,
        &[
            "id=\"search_results_block\"",
            "class=\"videoblock_list",
            "class=\"video_link",
        ],
        &[
            "id=\"w_pagination\"",
            "class=\"pagination\"",
            "id=\"footer_wrapper\"",
            "<footer",
        ],
    )
}

fn extract_redtube_get(head_doc: &Html, details_doc: &Html) -> VideoResponse {
    let link = select_first(head_doc, &SEL_CANONICAL)
        .and_then(|el| el.value().attr("href"))
        .unwrap_or("None")
        .to_string();

    let id = link.split('/').nth(3).unwrap_or("None").to_string();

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

    let views = select_first(details_doc, &SEL_VIEWS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let rating = select_first(details_doc, &SEL_RATING)
        .and_then(|el| el.value().attr("data-percent"))
        .map(|p| format!("{p}%"))
        .unwrap_or_else(|| "None".to_string());

    let publish = select_first(details_doc, &SEL_PUBLISH)
        .map(|el| {
            el.text()
                .collect::<String>()
                .replace("Published on ", "")
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let video = select_first(head_doc, &SEL_PLAYER)
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .to_string();

    let tags: Vec<String> = select_all(details_doc, &SEL_TAGS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let mut models: Vec<String> = Vec::new();
    for el in select_all(details_doc, &SEL_MODELS) {
        let name = el.text().collect::<String>().trim().to_string();
        if !name.is_empty()
            && !name.contains("Subscribe")
            && !name.contains("Rank")
            && !models.contains(&name)
        {
            models.push(name);
        }
    }

    VideoResponse {
        success: true,
        data: VideoDetails {
            title,
            id,
            image: Some(image.clone()),
            duration,
            views,
            rating: Some(rating.clone()),
            uploaded: publish,
            upvoted: Some(rating),
            downvoted: None,
            channel: None,
            models,
            tags,
        },
        source: link,
        assets: vec![video, image],
    }
}

pub fn parse_redtube_get(body: &[u8]) -> Result<VideoResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);

    if let (Some(head_slice), Some(details_slice)) = (
        slice_redtube_get_head(&html_str),
        slice_redtube_get_details(&html_str),
    ) {
        let head_doc = Html::parse_document(head_slice);
        let details_doc = Html::parse_document(details_slice);
        let res = extract_redtube_get(&head_doc, &details_doc);
        drop(head_doc);
        drop(details_doc);

        if res.data.id != "None" && res.data.title != "None" {
            return Ok(res);
        }
    }

    let document = Html::parse_document(slice_before_footer(&html_str));
    Ok(extract_redtube_get(&document, &document))
}

fn extract_redtube_search_items(document: &Html) -> Vec<SearchItem> {
    let views_list: Vec<String> = select_all(document, &SEL_SEARCH_VIEWS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect();

    let mut items = Vec::new();

    for (i, el) in select_all(document, &SEL_SEARCH_LINKS).enumerate() {
        let link_rel = el.value().attr("href").unwrap_or_default();
        if link_rel.contains("javascript:void(0)") {
            continue;
        }

        let id = link_rel.split('/').nth(1).unwrap_or("None").to_string();

        let img_el = elem_first(&el, &SEL_SEARCH_IMG);
        let title = img_el
            .and_then(|img| img.value().attr("alt"))
            .unwrap_or("None")
            .to_string();
        let image = img_el
            .and_then(|img| img.value().attr("data-src"))
            .unwrap_or("None")
            .to_string();

        if image.starts_with("data:image") {
            continue;
        }

        let duration_raw = elem_first(&el, &SEL_SEARCH_DURATION)
            .map(|d| d.text().collect::<String>())
            .unwrap_or_default();

        let duration: String = duration_raw
            .split_whitespace()
            .map(|w| {
                w.chars()
                    .filter(|c| c.is_ascii_digit() || *c == ':')
                    .collect::<String>()
            })
            .filter(|w| w.contains(':'))
            .collect::<Vec<_>>()
            .join(" ");

        let views = views_list
            .get(i)
            .cloned()
            .unwrap_or_else(|| "None".to_string());
        let video = format!("https://embed.redtube.com/?id={id}");

        items.push(SearchItem {
            link: format!("https://www.redtube.com{link_rel}"),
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

pub fn parse_redtube_search(body: &[u8], url: &str) -> Result<SearchResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);
    let sliced = slice_redtube_search(&html_str);
    let mut items = {
        let document = Html::parse_document(sliced);
        extract_redtube_search_items(&document)
    };

    if items.is_empty() && sliced.len() < html_str.len() {
        let full_doc = Html::parse_document(&html_str);
        items = extract_redtube_search_items(&full_doc);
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
    fn test_redtube_static_selectors_compile() {
        assert!(SEL_CANONICAL.is_some());
        assert!(SEL_OG_TITLE.is_some());
        assert!(SEL_OG_IMAGE.is_some());
        assert!(SEL_OG_DURATION.is_some());
        assert!(SEL_VIEWS.is_some());
        assert!(SEL_RATING.is_some());
        assert!(SEL_PUBLISH.is_some());
        assert!(SEL_PLAYER.is_some());
        assert!(SEL_TAGS.is_some());
        assert!(SEL_MODELS.is_some());
        assert!(SEL_SEARCH_LINKS.is_some());
        assert!(SEL_SEARCH_IMG.is_some());
        assert!(SEL_SEARCH_DURATION.is_some());
        assert!(SEL_SEARCH_VIEWS.is_some());
    }

    const REDTUBE_GET_HTML: &str = r##"<!DOCTYPE html>
<html>
<head>
    <meta property="og:title" content="SPYxFamily Fucked Yor Forger with a big cock. Cosplay" />
    <meta property="og:image" content="https://ei-ph.rdtcdn.com/videos/202207/30/412707821/original/16.jpg" />
    <meta property="og:video:duration" content="318" />
    <meta name="twitter:player" content="https://embed.redtube.com/?id=42763661" />
    <link rel="canonical" href="https://www.redtube.com/42763661" />
</head>
<body>
    <span class="video_view_count">2.1M Views</span>
    <div class="rating_percent js_rating_percent" data-percent="87">87%</div>
    <span class="video-infobox-date-added">Published on November 11, 2022</span>
    <a class="item video_carousel_item video_carousel_category" href="/redtube/blowjob">Blowjob</a>
    <a class="item video_carousel_item video_carousel_tag" href="/redtube/fetish">Fetish</a>
    <div class="pornstar-name pornstarPopupWrapper"><a href="/pornstar/yor-cosplay">Yor Forger Cosplay</a></div>
    <div id="footer_wrapper" class="tm_footer_wrapper"><div class="footer">Redtube Footer Bloat</div></div>
</body>
</html>"##;

    const REDTUBE_SEARCH_HTML: &str = r##"<!DOCTYPE html>
<html><body>
<ul>
<li id="tags_videos_240143801" class="videoblock_list tm_video_block" data-video-id="240143801">
    <a class="video_link tm_video_link" href="/240143801">
        <img alt="Sexy Chinese Babe" data-src="https://pix-cdn77.rdtcdn.com/c6371/videos/202606/10/51820595/thumb.jpg" />
        <span class="duration">15:10</span>
    </a>
    <span class="video_count">33.8K</span>
</li>
</ul>
<div id="footer_wrapper" class="tm_footer_wrapper">
    <div id="footer-textcloud">Welcome to RedTube Footer Promo</div>
    <a class="video_link" href="/103558001"><img alt="Footer Promo" data-src="https://pix-cdn77.rdtcdn.com/promo.jpg" /></a>
</div>
</body></html>"##;

    #[test]
    fn test_parse_redtube_get_dual_invariants() {
        let head = slice_redtube_get_head(REDTUBE_GET_HTML).expect("head slice");
        let details = slice_redtube_get_details(REDTUBE_GET_HTML).expect("details slice");
        assert!(head.contains("42763661"));
        assert!(details.contains("2.1M Views"));
        assert!(
            !details.contains("Redtube Footer Bloat"),
            "#footer_wrapper must be severed"
        );

        let res = parse_redtube_get(REDTUBE_GET_HTML.as_bytes()).expect("RedTube get should pass");
        assert_eq!(res.data.id, "42763661");
        assert_eq!(
            res.data.title,
            "SPYxFamily Fucked Yor Forger with a big cock. Cosplay"
        );
        assert_eq!(res.data.duration, "5min, 18sec");
        assert_eq!(res.data.views, "2.1M Views");
        assert_eq!(res.data.rating.as_deref(), Some("87%"));
        assert_eq!(res.data.uploaded, "November 11, 2022");
        assert_eq!(res.data.tags, vec!["Blowjob", "Fetish"]);
        assert_eq!(res.data.models, vec!["Yor Forger Cosplay"]);
    }

    #[test]
    fn test_parse_redtube_search_sever_footer_promo_and_fallback() {
        let url = "https://www.redtube.com/?search=asian";
        let with_header = REDTUBE_SEARCH_HTML.replace("<ul>", "<nav>Top Chrome</nav><ul>");
        let pruned = slice_redtube_search(&with_header);
        assert!(!pruned.contains("Top Chrome"));
        assert!(
            !pruned.contains("Footer Promo"),
            "Footer plw promo links must be severed"
        );

        let res =
            parse_redtube_search(with_header.as_bytes(), url).expect("RedTube search should pass");
        assert_eq!(res.data.len(), 1);
        assert_eq!(res.data[0].id, "240143801");
        assert_eq!(res.data[0].title.as_deref(), Some("Sexy Chinese Babe"));
        assert_eq!(res.data[0].duration.as_deref(), Some("15:10"));
        assert_eq!(res.data[0].views.as_deref(), Some("33.8K"));

        let premature = format!(
            "<div class=\"videoblock_list\"><div id=\"w_pagination\">top</div></div>\n{REDTUBE_SEARCH_HTML}"
        );
        assert!(!slice_redtube_search(&premature).contains("240143801"));
        let recovered = parse_redtube_search(premature.as_bytes(), url)
            .expect("Adaptive fallback must recover items after premature pagination marker");
        assert!(recovered.data.iter().any(|item| item.id == "240143801"));
    }
}
