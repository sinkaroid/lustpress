use crate::error::AppError;
use crate::model::{SearchItem, SearchResponse, VideoDetails, VideoResponse};
use crate::util::{
    elem_first, find_earliest_tag_marker, find_first_prioritized_tag_marker, second_to_minute,
    select_all, select_first, slice_head_meta, slice_tag_window, static_selector,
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
static SEL_OG_VIDEO: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:video:url']"));
static SEL_VIEWS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.views > span.count"));
static SEL_RATING: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.ratingPercent > span.percent"));
static SEL_VIDEO_INFO: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.videoInfo"));
static SEL_UPVOTE: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("span.votesUp"));
static SEL_DOWNVOTE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.votesDown"));
static SEL_TAGS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.video-info-row a"));
static SEL_MODELS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.pornstarsWrapper.js-pornstarsWrapper a"));

static SEL_SEARCH_WRAP: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("div.wrap"));
static SEL_SEARCH_A: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a"));
static SEL_SEARCH_IMG: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("img"));
static SEL_SEARCH_DURATION: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("var.duration"));
static SEL_SEARCH_VIEWS: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.videoDetailsBlock span.views"));

const PH_GET_TAIL_MARKERS: &[&str] = &[
    "class=\"sideColumn\"",
    "recommendedVideos js-recommendedVideos",
    "class=\"recommendedVideos\"",
    "id=\"under-player-comments\"",
    "id=\"cmtWrapper\"",
    "<footer",
    "id=\"footer\"",
];

/// Slices PornHub watch-page HTML before sidebars, recommendations, comments, and footer bloat.
pub(crate) fn slice_pornhub_get(html: &str) -> &str {
    let end_pos = find_earliest_tag_marker(html, 0, PH_GET_TAIL_MARKERS).unwrap_or(html.len());
    html.get(..end_pos).unwrap_or(html)
}

fn slice_pornhub_get_head(html: &str) -> Option<&str> {
    slice_head_meta(html, &["<link rel=\"canonical\"", "<meta property=\"og:"])
}

fn slice_pornhub_get_details(html: &str) -> Option<&str> {
    slice_tag_window(
        html,
        &["class=\"title-container\"", "<div class=\"views\""],
        PH_GET_TAIL_MARKERS,
    )
}

/// Slices PornHub search/related HTML to the video list window before pagination and footer bloat.
pub(crate) fn slice_pornhub_search<'a>(html: &'a str, url: &str) -> &'a str {
    let is_related = url.contains("view_video.php");

    if is_related {
        let start = find_first_prioritized_tag_marker(
            html,
            0,
            &[
                "class=\"extraRelatedVid",
                "class=\"sideColumn\"",
                "recommendedVideos js-recommendedVideos",
                "class=\"recommendedVideos\"",
            ],
        )
        .unwrap_or(0);
        let end = find_earliest_tag_marker(
            html,
            start,
            &[
                "id=\"under-player-comments\"",
                "id=\"cmtWrapper\"",
                "<footer",
                "id=\"footer\"",
                "class=\"footer-wrap\"",
            ],
        )
        .unwrap_or(html.len());
        return html.get(start..end).unwrap_or(html);
    }

    let start = html
        .find("class=\"pcVideoListItem")
        .and_then(|p| html.get(..p).and_then(|s| s.rfind('<')))
        .unwrap_or(0);
    let end = find_earliest_tag_marker(
        html,
        start,
        &[
            "class=\"page_numbers\"",
            "class=\"pagination3",
            "class=\"pagination\"",
            "<footer",
            "id=\"footer\"",
            "class=\"footer-wrap\"",
        ],
    )
    .unwrap_or(html.len());
    html.get(start..end).unwrap_or(html)
}

fn extract_pornhub_get(head_doc: &Html, details_doc: &Html) -> VideoResponse {
    let link = select_first(head_doc, &SEL_CANONICAL)
        .and_then(|el| el.value().attr("href"))
        .unwrap_or("None")
        .to_string();

    let id = link.split('=').nth(1).unwrap_or("None").to_string();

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

    let video = select_first(head_doc, &SEL_OG_VIDEO)
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .to_string();

    let views = select_first(details_doc, &SEL_VIEWS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let rating = select_first(details_doc, &SEL_RATING)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let video_info = select_first(details_doc, &SEL_VIDEO_INFO)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let upvote = select_first(details_doc, &SEL_UPVOTE)
        .and_then(|el| el.value().attr("data-rating"))
        .unwrap_or("None")
        .to_string();

    let downvote = select_first(details_doc, &SEL_DOWNVOTE)
        .and_then(|el| el.value().attr("data-rating"))
        .unwrap_or("None")
        .to_string();

    let mut raw_tags: Vec<String> = select_all(details_doc, &SEL_TAGS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    if !raw_tags.is_empty() {
        raw_tags.remove(0); // Match JS tags.shift()
    }
    let tags: Vec<String> = raw_tags
        .into_iter()
        .filter(|t| t != "Suggest" && t != " Suggest")
        .collect();

    let models: Vec<String> = select_all(details_doc, &SEL_MODELS)
        .map(|el| el.text().collect::<String>().trim().to_string())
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
            uploaded: video_info,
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

pub fn parse_pornhub_get(body: &[u8]) -> Result<VideoResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);

    if let (Some(head_slice), Some(details_slice)) = (
        slice_pornhub_get_head(&html_str),
        slice_pornhub_get_details(&html_str),
    ) {
        let head_doc = Html::parse_document(head_slice);
        let details_doc = Html::parse_document(details_slice);
        let res = extract_pornhub_get(&head_doc, &details_doc);
        drop(head_doc);
        drop(details_doc);

        if res.data.id != "None" || res.data.title != "None" {
            return Ok(res);
        }
    }

    let document = Html::parse_document(slice_pornhub_get(&html_str));
    Ok(extract_pornhub_get(&document, &document))
}

fn extract_pornhub_search_items(document: &Html) -> Vec<SearchItem> {
    let mut items = Vec::new();

    for el in select_all(document, &SEL_SEARCH_WRAP) {
        let link_el = elem_first(&el, &SEL_SEARCH_A);
        let link_rel = link_el
            .and_then(|a| a.value().attr("href"))
            .unwrap_or_default();
        let title = link_el
            .and_then(|a| a.value().attr("title"))
            .unwrap_or("None")
            .to_string();

        if link_rel.contains("javascript:void(0)") {
            continue;
        }

        let id = link_rel.split('=').nth(1).unwrap_or("None").to_string();

        let image = elem_first(&el, &SEL_SEARCH_IMG)
            .and_then(|img| img.value().attr("src"))
            .unwrap_or("None")
            .to_string();

        if image.starts_with("data:image") {
            continue;
        }

        let duration = elem_first(&el, &SEL_SEARCH_DURATION)
            .map(|d| d.text().collect::<String>().trim().to_string())
            .unwrap_or_else(|| "None".to_string());

        let views = elem_first(&el, &SEL_SEARCH_VIEWS)
            .map(|v| v.text().collect::<String>().trim().to_string())
            .unwrap_or_else(|| "None".to_string());

        let video = format!("https://www.pornhub.com/embed/{id}");

        items.push(SearchItem {
            link: format!("https://www.pornhub.com{link_rel}"),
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

pub fn parse_pornhub_search(body: &[u8], url: &str) -> Result<SearchResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);
    let sliced = slice_pornhub_search(&html_str, url);
    let mut items = {
        let document = Html::parse_document(sliced);
        extract_pornhub_search_items(&document)
    };

    if items.is_empty() && sliced.len() < html_str.len() {
        let full_doc = Html::parse_document(&html_str);
        items = extract_pornhub_search_items(&full_doc);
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
    fn test_pornhub_static_selectors_compile() {
        assert!(SEL_CANONICAL.is_some());
        assert!(SEL_OG_TITLE.is_some());
        assert!(SEL_OG_IMAGE.is_some());
        assert!(SEL_OG_DURATION.is_some());
        assert!(SEL_OG_VIDEO.is_some());
        assert!(SEL_VIEWS.is_some());
        assert!(SEL_RATING.is_some());
        assert!(SEL_VIDEO_INFO.is_some());
        assert!(SEL_UPVOTE.is_some());
        assert!(SEL_DOWNVOTE.is_some());
        assert!(SEL_TAGS.is_some());
        assert!(SEL_MODELS.is_some());
        assert!(SEL_SEARCH_WRAP.is_some());
        assert!(SEL_SEARCH_A.is_some());
        assert!(SEL_SEARCH_IMG.is_some());
        assert!(SEL_SEARCH_DURATION.is_some());
        assert!(SEL_SEARCH_VIEWS.is_some());
    }

    const PH_GET_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
    <link rel="canonical" href="https://www.pornhub.com/view_video.php?viewkey=6484dd996d97a" />
    <meta property="og:title" content="Makima Gives Denji a &quot;reward&quot;! (Chainsaw Man)" />
    <meta property="og:image" content="https://ei.phncdn.com/videos/202306/10/433289231/original/(m=eaAaGwObaaaa)(mh=Y1iwE-U2AI7tyCAx)13.jpg" />
    <meta property="video:duration" content="212" />
    <meta property="og:video:url" content="https://www.pornhub.com/embed/6484dd996d97a" />
</head>
<body>
    <div class="views"><span class="count">21.5M</span> Views</div>
    <div class="videoInfo">3 years ago</div>
    <span class="votesUp" data-rating="68909">69K</span>
    <div class="video-info-row showLess">
        <div class="tagsWrapper">
            <p>Tags</p>
            <a data-event="video_underplayer" data-label="tag" class="gtm-event-video-underplayer item isTag" href="/video/search?search=hentai">Hentai</a>
            <a data-event="video_underplayer" data-label="tag" class="gtm-event-video-underplayer item isTag" href="/video/search?search=makima">makima</a>
            <a data-event="video_underplayer" data-label="tag" class="gtm-event-video-underplayer item isTag" href="/video/search?search=chainsaw+man">chainsaw man</a>
        </div>
    </div>
    <div id="cmtWrapper" class="videoViewPage">
        <div class="cmtHeader"><h2>All Comments <span>(210)</span></h2></div>
    </div>
    <div id="footer">
        <div class="footerContent"><a href="https://www.pornhub.com/sitemap">Sitemap</a></div>
    </div>
</body>
</html>"##;

    const PH_SEARCH_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head><link rel="canonical" href="https://www.pornhub.com/video/search?search=milf" /></head>
<body>
<ul class="videos search-video-thumbs">
    <li class="pcVideoListItem js-pop videoblock videoBox" id="v494038435" data-video-vkey="6aec8d09a6458">
        <div class="wrap flexibleHeight">
            <a href="/view_video.php?viewkey=6aec8d09a6458" title="The Slut Wife Cheats with a Worker Fuck Him in the Sauna While He’s Her Husband Away">
                <img src="https://pix-cdn77.phncdn.com/c6531/videos/202611/05/68048355/thumb1.jpg" />
                <var class="duration">14:22</var>
            </a>
            <div class="videoDetailsBlock"><span class="views"><var>160K</var> views</span></div>
        </div>
    </li>
    <li class="pcVideoListItem js-pop videoblock videoBox" id="v494477645" data-video-vkey="6af5ea9c8500d">
        <div class="wrap flexibleHeight">
            <a href="/view_video.php?viewkey=6af5ea9c8500d" title="The ultimate fantasy - Stepson asks to use the shower with his busty stepmom">
                <img src="https://pix-cdn77.phncdn.com/c6531/videos/202611/10/68099999/thumb2.jpg" />
                <var class="duration">18:05</var>
            </a>
            <div class="videoDetailsBlock"><span class="views"><var>412K</var> views</span></div>
        </div>
    </li>
</ul>
<div class="pagination3 paginationGated">
    <ul class="firstPage"><li class="page_number"><a class="greyButton" href="/video/search?search=milf&amp;page=2">2</a></li></ul>
</div>
<div id="footer">
    <div class="footerContent"><a href="https://www.pornhub.com/sitemap">Sitemap</a></div>
</div>
</body>
</html>"##;

    #[test]
    fn test_parse_pornhub_get_dual_invariants() {
        let with_script_bloat = PH_GET_HTML
            .replace(
                "<head>",
                "<head><script>var head_bloat = 'recommendedVideos';</script>",
            )
            .replace(
                "<body>",
                "<body><script>var player_bloat = 'recommendedVideos';</script>",
            )
            .replace(
                "<div id=\"cmtWrapper\" class=\"videoViewPage\">",
                "<div class=\"sideColumn\"><div class=\"extraRelatedVid\">Sidebar Card</div></div><div id=\"cmtWrapper\" class=\"videoViewPage\">",
            );
        let head_slice =
            slice_pornhub_get_head(&with_script_bloat).expect("head slice should match");
        let details_slice =
            slice_pornhub_get_details(&with_script_bloat).expect("details slice should match");
        assert!(!head_slice.contains("head_bloat"));
        assert!(!details_slice.contains("player_bloat"));
        assert!(!details_slice.contains("Sidebar Card"));
        assert!(!details_slice.contains("All Comments"));
        assert!(!details_slice.contains("Sitemap"));

        let pruned = slice_pornhub_get(PH_GET_HTML);
        assert!(pruned.contains("6484dd996d97a"));
        assert!(
            !pruned.contains("All Comments"),
            "Comment wrapper must be severed"
        );
        assert!(!pruned.contains("Sitemap"), "Footer links must be severed");

        let res =
            parse_pornhub_get(with_script_bloat.as_bytes()).expect("PH get parse should succeed");
        assert!(res.success);
        assert_eq!(res.data.id, "6484dd996d97a");
        assert_eq!(
            res.data.title,
            "Makima Gives Denji a \"reward\"! (Chainsaw Man)"
        );
        assert_eq!(res.data.duration, "3min, 32sec");
        assert_eq!(res.data.views, "21.5M");
        assert_eq!(res.data.rating.as_deref(), Some("None"));
        assert_eq!(res.data.uploaded, "3 years ago");
        assert_eq!(res.data.upvoted.as_deref(), Some("68909"));
        assert_eq!(res.data.downvoted.as_deref(), Some("None"));
        assert!(res.data.tags.contains(&"makima".to_string()));
        assert!(res.data.models.is_empty());
        assert_eq!(res.assets[0], "https://www.pornhub.com/embed/6484dd996d97a");
    }

    #[test]
    fn test_parse_pornhub_search_with_pagination3_pruning() {
        let url = "https://www.pornhub.com/video/search?search=milf";
        let with_head_bloat = PH_SEARCH_HTML.replace(
            "<head>",
            "<head><script>var search_head_bloat = 1;</script>",
        );
        let pruned = slice_pornhub_search(&with_head_bloat, url);
        assert!(pruned.contains("6aec8d09a6458"));
        assert!(
            !pruned.contains("search_head_bloat"),
            "Head script bloat before cards must be severed"
        );
        assert!(
            !pruned.contains("page_number"),
            "pagination3 block must be severed"
        );
        assert!(!pruned.contains("Sitemap"), "Footer must be severed");

        let res = parse_pornhub_search(with_head_bloat.as_bytes(), url)
            .expect("PH search parse should succeed");
        assert_eq!(res.data.len(), 2);
        assert_eq!(res.data[0].id, "6aec8d09a6458");
        assert_eq!(res.data[1].id, "6af5ea9c8500d");
    }

    #[test]
    fn test_parse_pornhub_related_with_comments_pagination() {
        let html = r##"<!DOCTYPE html>
<html><body>
    <ul class="dropdownHottestVideos">
        <li class="pcVideoListItem"><div class="wrap"><a href="/view_video.php?viewkey=nav000" title="Navbar Hottest"><img src="https://ei.phncdn.com/nav.jpg" /></a></div></li>
    </ul>
    <div id="cmtWrapper"><div class="pagination3"><li class="page_number">2</li></div></div>
    <div class="sideColumn">
        <div class="extraRelatedVid latestThumbDesign">
            <ul class="videos">
                <li class="pcVideoListItem videoblock">
                    <div class="wrap flexibleHeight">
                        <a href="/view_video.php?viewkey=65d3c46b9ab65" title="Sidebar Extra Related">
                            <img src="https://ei.phncdn.com/videos/side.jpg" />
                            <var class="duration">06:30</var>
                        </a>
                        <div class="videoDetailsBlock"><span class="views"><var>80K</var> views</span></div>
                    </div>
                </li>
            </ul>
        </div>
    </div>
    <div class="video-wrapper js-videosTabContent recommendedVideos js-recommendedVideos">
        <ul class="recommendedVideosListing">
            <li class="pcVideoListItem videoblock">
                <div class="wrap flexibleHeight">
                    <a href="/view_video.php?viewkey=650474dde2a9d" title="Makima &amp; Power Cosplay Related">
                        <img src="https://ei.phncdn.com/videos/rel.jpg" />
                        <var class="duration">08:15</var>
                    </a>
                    <div class="videoDetailsBlock"><span class="views"><var>120K</var> views</span></div>
                </div>
            </li>
        </ul>
    </div>
    <div id="under-player-comments"><div id="cmtWrapper">Comments</div></div>
    <div id="footer"><a href="https://www.pornhub.com/sitemap">Sitemap</a></div>
</body></html>"##;
        let url = "https://www.pornhub.com/view_video.php?viewkey=6484dd996d97a";
        let pruned = slice_pornhub_search(html, url);
        assert!(pruned.contains("65d3c46b9ab65"));
        assert!(pruned.contains("650474dde2a9d"));
        assert!(!pruned.contains("nav000"));
        assert!(!pruned.contains("page_number"));
        assert!(!pruned.contains("Comments"));
        assert!(!pruned.contains("Sitemap"));

        let res = parse_pornhub_search(html.as_bytes(), url)
            .expect("Related parse must include sideColumn extraRelatedVid and recommendedVideos");
        assert_eq!(res.data.len(), 2);
        assert_eq!(res.data[0].id, "65d3c46b9ab65");
        assert_eq!(res.data[1].id, "650474dde2a9d");
    }

    #[test]
    fn test_parse_pornhub_search_premature_footer_fallback() {
        let premature = PH_SEARCH_HTML.replace(
            "<div class=\"wrap flexibleHeight\">",
            "<!-- class=\"page_numbers\" inline marker --><div class=\"wrap flexibleHeight\">",
        );
        let url = "https://www.pornhub.com/video/search?search=milf";
        assert!(!slice_pornhub_search(&premature, url).contains("class=\"wrap"));
        let res = parse_pornhub_search(premature.as_bytes(), url)
            .expect("Adaptive fallback must recover all real cards after premature marker");
        assert_eq!(res.data.len(), 2);
        assert_eq!(res.data[0].id, "6aec8d09a6458");
    }
}
