use crate::error::AppError;
use crate::model::{SearchItem, SearchResponse, VideoDetails, VideoResponse};
use crate::util::{second_to_minute, static_selector};
use scraper::{Html, Selector};
use std::sync::LazyLock;

static SEL_CANONICAL: LazyLock<Selector> =
    LazyLock::new(|| static_selector("link[rel='canonical']"));
static SEL_OG_TITLE: LazyLock<Selector> =
    LazyLock::new(|| static_selector("meta[property='og:title']"));
static SEL_OG_IMAGE: LazyLock<Selector> =
    LazyLock::new(|| static_selector("meta[property='og:image']"));
static SEL_OG_DURATION: LazyLock<Selector> =
    LazyLock::new(|| static_selector("meta[property='video:duration']"));
static SEL_OG_VIDEO: LazyLock<Selector> =
    LazyLock::new(|| static_selector("meta[property='og:video:url']"));
static SEL_VIEWS: LazyLock<Selector> = LazyLock::new(|| static_selector("div.views > span.count"));
static SEL_RATING: LazyLock<Selector> =
    LazyLock::new(|| static_selector("div.ratingPercent > span.percent"));
static SEL_VIDEO_INFO: LazyLock<Selector> = LazyLock::new(|| static_selector("div.videoInfo"));
static SEL_UPVOTE: LazyLock<Selector> = LazyLock::new(|| static_selector("span.votesUp"));
static SEL_DOWNVOTE: LazyLock<Selector> = LazyLock::new(|| static_selector("span.votesDown"));
static SEL_TAGS: LazyLock<Selector> = LazyLock::new(|| static_selector("div.video-info-row a"));
static SEL_MODELS: LazyLock<Selector> =
    LazyLock::new(|| static_selector("div.pornstarsWrapper.js-pornstarsWrapper a"));

static SEL_SEARCH_WRAP: LazyLock<Selector> = LazyLock::new(|| static_selector("div.wrap"));
static SEL_SEARCH_A: LazyLock<Selector> = LazyLock::new(|| static_selector("a"));
static SEL_SEARCH_IMG: LazyLock<Selector> = LazyLock::new(|| static_selector("img"));
static SEL_SEARCH_DURATION: LazyLock<Selector> = LazyLock::new(|| static_selector("var.duration"));
static SEL_SEARCH_VIEWS: LazyLock<Selector> =
    LazyLock::new(|| static_selector("div.videoDetailsBlock span.views"));

/// Slices PornHub watch-page HTML before comments, recommendations, and footer bloat.
pub(crate) fn slice_pornhub_get(html: &str) -> &str {
    let end_pos = html
        .find("id=\"cmtWrapper\"")
        .or_else(|| html.find("class=\"recommendedVideos\""))
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .unwrap_or(html.len());
    &html[..end_pos]
}

/// Slices PornHub search/related HTML before pagination (on search pages) and footer bloat.
pub(crate) fn slice_pornhub_search<'a>(html: &'a str, url: &str) -> &'a str {
    let is_related = url.contains("view_video.php");

    // Do not prune at pagination for view_video.php (?related) since comment
    // pagination or tab controls may precede recommended video containers (div.wrap).
    let end_pos = if is_related {
        html.find("<footer")
            .or_else(|| html.find("id=\"footer\""))
            .or_else(|| html.find("class=\"footer-wrap\""))
            .unwrap_or(html.len())
    } else {
        html.find("class=\"page_numbers\"")
            .or_else(|| html.find("class=\"pagination3"))
            .or_else(|| html.find("class=\"pagination\""))
            .or_else(|| html.find("<footer"))
            .or_else(|| html.find("id=\"footer\""))
            .or_else(|| html.find("class=\"footer-wrap\""))
            .unwrap_or(html.len())
    };
    &html[..end_pos]
}

pub fn parse_pornhub_get(body: &[u8]) -> Result<VideoResponse, AppError> {
    let html_str = String::from_utf8_lossy(body);
    let document = Html::parse_document(slice_pornhub_get(&html_str));

    let link = document
        .select(&SEL_CANONICAL)
        .next()
        .and_then(|el| el.value().attr("href"))
        .unwrap_or("None")
        .to_string();

    let id = link.split('=').nth(1).unwrap_or("None").to_string();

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

    let views = document
        .select(&SEL_VIEWS)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let rating = document
        .select(&SEL_RATING)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let video_info = document
        .select(&SEL_VIDEO_INFO)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "None".to_string());

    let upvote = document
        .select(&SEL_UPVOTE)
        .next()
        .and_then(|el| el.value().attr("data-rating"))
        .unwrap_or("None")
        .to_string();

    let downvote = document
        .select(&SEL_DOWNVOTE)
        .next()
        .and_then(|el| el.value().attr("data-rating"))
        .unwrap_or("None")
        .to_string();

    let video = document
        .select(&SEL_OG_VIDEO)
        .next()
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("None")
        .to_string();

    let mut raw_tags: Vec<String> = document
        .select(&SEL_TAGS)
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

    let models: Vec<String> = document
        .select(&SEL_MODELS)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    Ok(VideoResponse {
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
    })
}

fn extract_pornhub_search_items(document: &Html) -> Vec<SearchItem> {
    let mut items = Vec::new();

    for el in document.select(&SEL_SEARCH_WRAP) {
        let link_el = el.select(&SEL_SEARCH_A).next();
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

        let image = el
            .select(&SEL_SEARCH_IMG)
            .next()
            .and_then(|img| img.value().attr("src"))
            .unwrap_or("None")
            .to_string();

        if image.starts_with("data:image") {
            continue;
        }

        let duration = el
            .select(&SEL_SEARCH_DURATION)
            .next()
            .map(|d| d.text().collect::<String>().trim().to_string())
            .unwrap_or_else(|| "None".to_string());

        let views = el
            .select(&SEL_SEARCH_VIEWS)
            .next()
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
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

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
        let pruned = slice_pornhub_get(PH_GET_HTML);
        assert!(pruned.contains("6484dd996d97a"));
        assert!(
            !pruned.contains("All Comments"),
            "Comment wrapper must be severed"
        );
        assert!(!pruned.contains("Sitemap"), "Footer links must be severed");

        let res = parse_pornhub_get(PH_GET_HTML.as_bytes()).expect("PH get parse should succeed");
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
        let pruned = slice_pornhub_search(PH_SEARCH_HTML, url);
        assert!(pruned.contains("6aec8d09a6458"));
        assert!(
            !pruned.contains("page_number"),
            "pagination3 block must be severed"
        );
        assert!(!pruned.contains("Sitemap"), "Footer must be severed");

        let res = parse_pornhub_search(PH_SEARCH_HTML.as_bytes(), url)
            .expect("PH search parse should succeed");
        assert_eq!(res.data.len(), 2);
        assert_eq!(res.data[0].id, "6aec8d09a6458");
        assert_eq!(res.data[1].id, "6af5ea9c8500d");
    }

    #[test]
    fn test_parse_pornhub_related_with_comments_pagination() {
        let html = r##"<!DOCTYPE html>
<html><body>
    <div id="cmtWrapper"><div class="pagination3"><li class="page_number">2</li></div></div>
    <ul class="recommendedVideos">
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
    <div id="footer"><a href="https://www.pornhub.com/sitemap">Sitemap</a></div>
</body></html>"##;
        let url = "https://www.pornhub.com/view_video.php?viewkey=6484dd996d97a";
        let pruned = slice_pornhub_search(html, url);
        assert!(pruned.contains("650474dde2a9d"));
        assert!(!pruned.contains("Sitemap"));

        let res = parse_pornhub_search(html.as_bytes(), url)
            .expect("Related parse must ignore comment pagination before cards");
        assert_eq!(res.data.len(), 1);
        assert_eq!(res.data[0].id, "650474dde2a9d");
    }

    #[test]
    fn test_parse_pornhub_search_premature_footer_fallback() {
        let premature = format!(
            "<!-- class=\"page_numbers\" inline marker -->\n{}",
            PH_SEARCH_HTML
        );
        let url = "https://www.pornhub.com/video/search?search=milf";
        assert!(!slice_pornhub_search(&premature, url).contains("6aec8d09a6458"));
        let res = parse_pornhub_search(premature.as_bytes(), url)
            .expect("Adaptive fallback must recover all real cards after premature marker");
        assert_eq!(res.data.len(), 2);
        assert_eq!(res.data[0].id, "6aec8d09a6458");
    }
}
