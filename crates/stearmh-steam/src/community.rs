//! Reading from and writing to the Steam Community site.

use scraper::{ElementRef, Html};

use crate::Error;
use crate::SteamId;
use crate::html::{
    Span, all, has, href, href_of, number, one, own_text, plain, rich, squash, src, src_of, text,
    text_of,
};
use crate::net::{self, HttpClient};
use crate::profile::{Comments, parse_comments};

const HOST: &str = "https://steamcommunity.com";

/// Access to the community site, signed in when a web token is known.
#[derive(Clone)]
pub struct Community {
    http: HttpClient,
    login: Option<Login>,
}

#[derive(Clone)]
struct Login {
    steam_id: SteamId,
    token: String,
    /// Steam wants the same made-up value in a cookie and in every request
    /// that changes something.
    session: String,
}

/// Whose profile: `profiles/<SteamID>` or `id/<name>`.
///
/// Only those two forms are accepted, so a link cannot send a request
/// elsewhere on the site.
pub fn user_path(user: &str) -> Option<String> {
    let (kind, name) = user.trim_matches('/').split_once('/')?;
    let fine = match kind {
        "profiles" => name.len() == 17 && name.bytes().all(|b| b.is_ascii_digit()),
        "id" => {
            !name.is_empty()
                && name.len() <= 64
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        }
        _ => false,
    };
    fine.then(|| format!("{kind}/{name}"))
}

impl Community {
    /// `login` is the signed-in user and their web access token.
    pub fn new(login: Option<(SteamId, String)>) -> Result<Self, Error> {
        let login = match login {
            Some((steam_id, token)) => {
                let mut bytes = [0u8; 12];
                rustls::crypto::aws_lc_rs::default_provider()
                    .secure_random
                    .fill(&mut bytes)
                    .map_err(|_| Error::Tls("no random numbers".into()))?;
                Some(Login {
                    steam_id,
                    token,
                    session: hex::encode(bytes),
                })
            }
            None => None,
        };
        Ok(Self {
            http: net::http_client()?,
            login,
        })
    }

    pub fn signed_in(&self) -> bool {
        self.login.is_some()
    }

    fn cookie(&self) -> String {
        // English pages, whatever the country: the readers look for its words.
        let mut cookie = "Steam_Language=english; timezoneOffset=0,0".to_owned();
        if let Some(l) = &self.login {
            cookie.push_str(&format!(
                "; sessionid={}; steamLoginSecure={}%7C%7C{}",
                l.session, l.steam_id.0, l.token
            ));
        }
        cookie
    }

    async fn read(req: reqwest::RequestBuilder) -> Result<Vec<u8>, Error> {
        // Steam answers "too many requests" to profile requests that do not
        // name a language.
        let resp = req
            .header(reqwest::header::ACCEPT_LANGUAGE, "en")
            .send()
            .await?;
        // Without a sign-in, some pages lead to the sign-in form.
        if resp.url().path().starts_with("/login") {
            return Err(Error::Community(
                "Sign in to Steam to see this page.".into(),
            ));
        }
        if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(Error::Community(
                "Steam is asking for a short break. Try again in a minute.".into(),
            ));
        }
        if resp.status() == reqwest::StatusCode::FORBIDDEN {
            return Err(Error::Community("This is private.".into()));
        }
        Ok(resp.error_for_status()?.bytes().await?.to_vec())
    }

    async fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Vec<u8>, Error> {
        Self::read(
            self.http
                .get(format!("{HOST}/{path}"))
                .query(query)
                .header(reqwest::header::COOKIE, self.cookie()),
        )
        .await
    }

    async fn page(&self, path: &str, query: &[(&str, &str)]) -> Result<String, Error> {
        let bytes = self.get(path, query).await?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    async fn post(&self, path: &str, form: &[(&str, &str)]) -> Result<Vec<u8>, Error> {
        let login = self
            .login
            .as_ref()
            .ok_or_else(|| Error::Community("Sign in to Steam to do this.".into()))?;
        let mut form = form.to_vec();
        form.push(("sessionid", &login.session));
        Self::read(
            self.http
                .post(format!("{HOST}/{path}"))
                .header(reqwest::header::COOKIE, self.cookie())
                .header(reqwest::header::ORIGIN, HOST)
                .form(&form),
        )
        .await
    }

    /// A page of someone's profile. `section` is a path such as `friends/`.
    pub async fn profile_page(
        &self,
        user: &str,
        section: &str,
        query: &[(&str, &str)],
    ) -> Result<String, Error> {
        let user =
            user_path(user).ok_or_else(|| Error::Community("This is not a profile.".into()))?;
        let mut query = query.to_vec();
        query.push(("l", "english"));
        self.page(&format!("{user}/{section}"), &query).await
    }

    pub async fn comments(
        &self,
        profile: SteamId,
        start: u64,
        count: u32,
    ) -> Result<Comments, Error> {
        let (start, count) = (start.to_string(), count.to_string());
        let body = self
            .get(
                &format!("comment/Profile/render/{}/-1/", profile.0),
                &[("start", &start), ("count", &count), ("l", "english")],
            )
            .await?;
        parse_comments(&body)
    }

    pub async fn post_comment(&self, profile: SteamId, comment: &str) -> Result<Comments, Error> {
        let body = self
            .post(
                &format!("comment/Profile/post/{}/-1/", profile.0),
                &[("comment", comment), ("count", "6"), ("feature2", "-1")],
            )
            .await?;
        parse_comments(&body)
    }

    pub async fn delete_comment(&self, profile: SteamId, id: &str) -> Result<Comments, Error> {
        let body = self
            .post(
                &format!("comment/Profile/delete/{}/-1/", profile.0),
                &[
                    ("gidcomment", id),
                    ("start", "0"),
                    ("count", "6"),
                    ("feature2", "-1"),
                ],
            )
            .await?;
        parse_comments(&body)
    }

    /// Names someone used before, newest first, with when they changed.
    pub async fn aliases(&self, user: &str) -> Result<Vec<(String, String)>, Error> {
        #[derive(serde::Deserialize)]
        struct Alias {
            newname: String,
            #[serde(default)]
            timechanged: String,
        }
        let user =
            user_path(user).ok_or_else(|| Error::Community("This is not a profile.".into()))?;
        let body = self.get(&format!("{user}/ajaxaliases/"), &[]).await?;
        let list: Vec<Alias> =
            serde_json::from_slice(&body).map_err(|e| Error::Protocol(format!("names: {e}")))?;
        Ok(list
            .into_iter()
            .map(|a| (a.newname, a.timechanged))
            .collect())
    }

    /// Part of someone's items for one game.
    pub async fn items(
        &self,
        owner: SteamId,
        app_id: u32,
        context: &str,
        from: Option<&str>,
    ) -> Result<crate::profile::Items, Error> {
        if !context.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Error::Community("This inventory is not available.".into()));
        }
        let mut query = vec![("l", "english"), ("count", "500")];
        if let Some(from) = from {
            query.push(("start_assetid", from));
        }
        let body = self
            .get(&format!("inventory/{}/{app_id}/{context}", owner.0), &query)
            .await?;
        crate::profile::parse_items(&body)
    }

    /// What people shared across all games.
    pub async fn feed(&self, section: Section, recent: bool, page: u32) -> Result<Feed, Error> {
        let page = page.to_string();
        let n = section.number().to_string();
        let mut query: Vec<(&str, &str)> = vec![
            ("l", "english"),
            ("browsefilter", if recent { "mostrecent" } else { "trend" }),
            ("appHubSubSection", &n),
            ("forceanon", "1"),
            ("p", &page),
            ("numperpage", "10"),
        ];
        // Each kind of content counts its own pages.
        for key in [
            "workshopitemspage",
            "readytouseitemspage",
            "mtxitemspage",
            "itemspage",
            "screenshotspage",
            "videospage",
            "artpage",
            "allguidepage",
            "webguidepage",
            "integratedguidepage",
            "discussionspage",
        ] {
            query.push((key, &page));
        }
        let html = self.page("apps/allcontenthome", &query).await?;
        Ok(Feed {
            cards: parse_feed(&html),
        })
    }

    /// The hubs Steam features on the community's front page.
    pub async fn popular_hubs(&self) -> Result<Vec<Hub>, Error> {
        Ok(parse_hubs(&self.page("", &[("l", "english")]).await?))
    }

    /// Finds community hubs by name.
    pub async fn search_hubs(&self, term: &str) -> Result<Vec<Hub>, Error> {
        #[derive(serde::Deserialize)]
        struct App {
            appid: String,
            name: String,
            icon: String,
        }
        // The term is a path segment, so it is encoded as one.
        let mut url = url::Url::parse(HOST).map_err(|e| Error::Protocol(e.to_string()))?;
        if let Ok(mut path) = url.path_segments_mut() {
            path.extend(["actions", "SearchApps", term]);
        }
        let body = Self::read(self.http.get(url)).await?;
        let list: Vec<App> = serde_json::from_slice(&body)
            .map_err(|e| Error::Protocol(format!("hub search: {e}")))?;
        Ok(list
            .into_iter()
            .filter_map(|a| {
                Some(Hub {
                    app_id: a.appid.parse().ok()?,
                    name: a.name,
                    icon: a.icon,
                    note: String::new(),
                })
            })
            .collect())
    }

    /// Finds people by name. Steam only answers this for signed-in users.
    pub async fn search_people(&self, term: &str) -> Result<Vec<Found>, Error> {
        #[derive(serde::Deserialize)]
        struct Reply {
            #[serde(default)]
            html: String,
        }
        let login = self
            .login
            .as_ref()
            .ok_or_else(|| Error::Community("Sign in to Steam to find people.".into()))?;
        let body = self
            .get(
                "search/SearchCommunityAjax",
                &[
                    ("text", term),
                    ("filter", "users"),
                    ("sessionid", &login.session),
                    ("steamid_user", "false"),
                    ("page", "1"),
                ],
            )
            .await?;
        let reply: Reply = serde_json::from_slice(&body)
            .map_err(|e| Error::Protocol(format!("people search: {e}")))?;
        Ok(parse_people(&reply.html))
    }
}

/// The tabs of the community's front page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Section {
    #[default]
    All,
    Screenshots,
    Artwork,
    Broadcasts,
    Videos,
    Workshop,
    Guides,
    Reviews,
}

impl Section {
    fn number(self) -> u32 {
        match self {
            Section::All => 11,
            Section::Screenshots => 2,
            Section::Videos => 3,
            Section::Artwork => 4,
            Section::Workshop => 6,
            Section::Guides => 9,
            Section::Reviews => 10,
            Section::Broadcasts => 13,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Feed {
    pub cards: Vec<Card>,
}

/// Something shared in the community.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    /// "Screenshot", "Guide", "Workshop Item" …; empty for reviews.
    pub kind: String,
    pub app: String,
    pub app_url: Option<String>,
    pub url: Option<String>,
    pub title: String,
    pub image: Option<String>,
    pub video: bool,
    pub about: String,
    pub review: Option<ReviewCard>,
    pub votes: String,
    pub comments: u64,
    pub viewers: String,
    pub author: String,
    pub author_url: Option<String>,
    pub avatar: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReviewCard {
    pub recommended: bool,
    pub hours: String,
    pub helpful: Vec<String>,
    pub posted: String,
    pub text: Vec<Span>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hub {
    pub app_id: u32,
    pub name: String,
    pub icon: String,
    /// "484 new guides this week".
    pub note: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub name: String,
    pub url: Option<String>,
    pub avatar: String,
    pub about: String,
}

fn parse_feed(html: &str) -> Vec<Card> {
    let doc = Html::parse_fragment(html);
    all(doc.root_element(), ".apphub_Card")
        .into_iter()
        .map(card)
        .collect()
}

fn card(c: ElementRef<'_>) -> Card {
    let label = text_of(c, ".apphub_CardContentType");
    let app_box = one(c, ".apphub_CardContentAppName a");
    // "Counter-Strike 2: Workshop Item"; games have colons in their names too.
    let (app, kind) = match label.rsplit_once(": ") {
        Some((app, kind)) => (app.to_owned(), kind.to_owned()),
        None => (String::new(), label),
    };
    let app = app_box.map(text).filter(|a| !a.is_empty()).unwrap_or(app);
    let author = all(c, ".apphub_CardContentAuthorName a")
        .into_iter()
        .find(|a| !text(*a).is_empty());
    let review = one(c, ".apphub_UserReviewCardContent").map(|r| {
        let body = one(r, ".apphub_CardTextContent");
        let posted = body.map(|b| text_of(b, ".date_posted")).unwrap_or_default();
        let mut spans = body.map(rich).unwrap_or_default();
        // The date is shown on its own.
        while let Some(first) = spans.first() {
            let date = match first {
                Span::Text { text, .. } => !posted.is_empty() && posted.contains(text.trim()),
                Span::Break => true,
                Span::Image { .. } => false,
            };
            if !date {
                break;
            }
            spans.remove(0);
        }
        ReviewCard {
            recommended: !text_of(r, ".title").to_lowercase().starts_with("not"),
            hours: text_of(r, ".hours"),
            helpful: one(r, ".found_helpful")
                .map(|h| {
                    plain(&rich(h))
                        .lines()
                        .map(squash)
                        .filter(|l| l.contains(' '))
                        .collect()
                })
                .unwrap_or_default(),
            posted,
            text: spans,
        }
    });
    Card {
        kind,
        app,
        app_url: app_box.and_then(href),
        url: c
            .value()
            .attr("data-modal-content-url")
            .filter(|u| u.starts_with("https://"))
            .map(str::to_owned)
            .or_else(|| href_of(c, "a")),
        title: one(c, ".apphub_CardContentTitle")
            .map(text)
            .filter(|t| !t.is_empty())
            .or_else(|| one(c, ".apphub_CardContentGuideTitle").map(own_text))
            .unwrap_or_default(),
        image: src_of(
            c,
            ".apphub_CardContentPreviewImage, .apphub_CardContentGuideImage",
        ),
        video: one(c, ".apphub_CardContentPlayVideoIcon").is_some(),
        about: text_of(c, ".apphub_CardContentGuideDesc"),
        review,
        votes: text_of(c, ".apphub_CardRating"),
        comments: number(&text_of(c, ".apphub_CardCommentCount")).unwrap_or_default(),
        viewers: text_of(c, ".apphub_CardContentViewers"),
        author: author.map(text).unwrap_or_default(),
        author_url: author.and_then(href),
        avatar: all(c, ".appHubIconHolder")
            .into_iter()
            .filter(|h| !has(*h, "greyOverlay"))
            .find_map(|h| one(h, "img").and_then(src))
            .unwrap_or_default(),
    }
}

fn parse_hubs(html: &str) -> Vec<Hub> {
    let doc = Html::parse_document(html);
    all(doc.root_element(), ".appHubShortcut")
        .into_iter()
        .filter_map(|h| {
            let app = href_of(h, "a")?;
            Some(Hub {
                app_id: app.rsplit('/').find(|p| !p.is_empty())?.parse().ok()?,
                name: text_of(h, ".appHubShortcut_Title"),
                icon: src_of(h, "img").unwrap_or_default(),
                note: text_of(h, ".new_items_num"),
            })
        })
        .collect()
}

fn parse_people(html: &str) -> Vec<Found> {
    let doc = Html::parse_fragment(html);
    all(doc.root_element(), ".search_row")
        .into_iter()
        .map(|r| Found {
            name: text_of(r, ".searchPersonaName"),
            url: href_of(r, ".searchPersonaName"),
            avatar: src_of(r, "img").unwrap_or_default(),
            about: one(r, ".searchPersonaInfo")
                .map(|i| {
                    let name = text_of(i, ".searchPersonaName");
                    text(i).replacen(&name, "", 1).trim().to_owned()
                })
                .unwrap_or_default(),
        })
        .filter(|f| !f.name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_profiles_are_paths() {
        assert_eq!(
            user_path("profiles/76561197960287930").as_deref(),
            Some("profiles/76561197960287930")
        );
        assert_eq!(
            user_path("id/some_one-1/").as_deref(),
            Some("id/some_one-1")
        );
        for bad in [
            "id/../market",
            "id/a/b",
            "groups/x",
            "profiles/12",
            "id/",
            "id/a?b",
        ] {
            assert_eq!(user_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn feed_cards() {
        let cards = parse_feed(
            r#"<div class="apphub_Card" data-modal-content-url="https://steamcommunity.com/sharedfiles/filedetails/?id=5">
              <div class="apphub_CardContentType">Game: Two: Screenshot</div>
              <img class="apphub_CardContentPreviewImage" src="https://i/a.jpg">
              <div class="apphub_CardRating rateUp">1,240</div><div class="apphub_CardCommentCount">12</div>
              <div class="apphub_CardContentTitle ellipsis"> A view </div>
              <div class="apphub_CardContentAppName"><a href="https://steamcommunity.com/app/9">Game: Two</a></div>
              <div class="appHubIconHolder offline"><img src="https://i/me.jpg"></div>
              <div class="appHubIconHolder greyOverlay"></div>
              <div class="apphub_CardContentAuthorName"><a href="https://steamcommunity.com/id/me/">Me</a></div></div>
            <div class="apphub_Card" data-modal-content-url="javascript:x"><div class="apphub_UserReviewCardContent">
              <div class="found_helpful">3 people found this review helpful<br>1 person found this review funny</div>
              <div class="title">Not Recommended</div><div class="hours">1.2 hrs on record</div>
              <div class="apphub_CardTextContent"><div class="date_posted">Posted: May 1</div> Too <b>short</b></div>
            </div></div>"#,
        );
        assert_eq!(cards.len(), 2);
        assert_eq!(
            (cards[0].app.as_str(), cards[0].kind.as_str()),
            ("Game: Two", "Screenshot")
        );
        assert_eq!(cards[0].title, "A view");
        assert_eq!((cards[0].votes.as_str(), cards[0].comments), ("1,240", 12));
        assert_eq!(
            (cards[0].author.as_str(), cards[0].avatar.as_str()),
            ("Me", "https://i/me.jpg")
        );
        assert_eq!(cards[1].url, None);
        let r = cards[1].review.as_ref().unwrap();
        assert!(!r.recommended);
        assert_eq!(r.helpful.len(), 2);
        assert_eq!(plain(&r.text).trim(), "Too short");
        assert_eq!(r.posted, "Posted: May 1");
    }

    #[test]
    fn hubs_and_people() {
        let hubs = parse_hubs(
            r#"<div class="appHubShortcut"><a href="https://steamcommunity.com/app/753"><img src="https://i/i.jpg"></a>
               <a class="appHubShortcut_Title">Steam</a><div class="new_items_num">4 new guides <span>this week</span></div></div>"#,
        );
        assert_eq!(hubs[0].app_id, 753);
        assert_eq!(hubs[0].note, "4 new guides this week");
        let people = parse_people(
            r#"<div class="search_row"><img src="https://i/p.jpg"><div class="searchPersonaInfo">
               <a class="searchPersonaName" href="https://steamcommunity.com/id/x">X</a><br>Real Name</div></div>"#,
        );
        assert_eq!(people[0].about, "Real Name");
    }
}
