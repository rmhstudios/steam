//! What a library game page shows besides the game itself: news, achievements,
//! friends who play and where its logo goes.

use serde::Deserialize;
use stearmh_proto as pb;
use stearmh_vdf::KeyValues;

use crate::store::StoreLocale;
use crate::{Error, SteamClient, SteamId, net};

/// A news post or update from a game's developer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewsItem {
    /// Steam's name for the kind of post, such as "Small Update / Patch Notes".
    pub kind: &'static str,
    /// Major updates are shown larger.
    pub major: bool,
    pub title: String,
    pub summary: String,
    pub time: u64,
    pub image: Option<String>,
    pub votes_up: u32,
    pub comments: u32,
    pub url: String,
}

fn kind_name(event_type: u32) -> &'static str {
    match event_type {
        10 => "Game Release",
        11 => "Livestream",
        12 => "Small Update / Patch Notes",
        13 => "Regular Update",
        14 => "Major Update",
        15 => "DLC Release",
        16 => "Future Release",
        20 | 21 => "Sale",
        28 => "News",
        2..=9 | 22..=27 | 29..=35 => "Event",
        _ => "Announcement",
    }
}

fn parse_news(body: &[u8], app_id: u32) -> Result<Vec<NewsItem>, Error> {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Announcement {
        clanid: String,
        headline: String,
        posttime: u64,
        body: String,
        commentcount: u32,
        voteupcount: u32,
        hidden: u32,
        banned: u32,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Event {
        gid: String,
        event_name: String,
        event_type: u32,
        rtime32_start_time: u64,
        jsondata: String,
        announcement_body: Announcement,
    }
    #[derive(Deserialize)]
    struct Reply {
        #[serde(default)]
        events: Vec<Event>,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Extra {
        localized_title_image: Vec<Option<String>>,
        localized_capsule_image: Vec<Option<String>>,
        localized_summary: Vec<Option<String>>,
    }
    let reply: Reply =
        serde_json::from_slice(body).map_err(|e| Error::Protocol(format!("news: {e}")))?;
    Ok(reply
        .events
        .into_iter()
        .filter(|e| e.announcement_body.hidden == 0 && e.announcement_body.banned == 0)
        .map(|e| {
            let extra: Extra = serde_json::from_str(&e.jsondata).unwrap_or_default();
            // Index 0 is English, which is what is asked for.
            let first =
                |v: Vec<Option<String>>| v.into_iter().next().flatten().filter(|s| !s.is_empty());
            let post = e.announcement_body;
            // Only plain file names; anything else could point elsewhere.
            let image = first(extra.localized_capsule_image)
                .or_else(|| first(extra.localized_title_image))
                .filter(|f| {
                    f.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
                })
                .map(|f| {
                    format!(
                        "https://clan.fastly.steamstatic.com/images/{}/{f}",
                        post.clanid
                    )
                });
            let title = if post.headline.is_empty() {
                e.event_name
            } else {
                post.headline
            };
            NewsItem {
                kind: kind_name(e.event_type),
                major: e.event_type == 14,
                title,
                summary: first(extra.localized_summary)
                    .unwrap_or_else(|| plain_text(&post.body, 220)),
                time: if post.posttime > 0 {
                    post.posttime
                } else {
                    e.rtime32_start_time
                },
                image,
                votes_up: post.voteupcount,
                comments: post.commentcount,
                url: format!(
                    "https://store.steampowered.com/news/app/{app_id}/view/{}",
                    e.gid
                ),
            }
        })
        .collect())
}

/// Reduces Steam's BBCode to one line of plain text of at most `limit`
/// characters.
pub fn plain_text(bbcode: &str, limit: usize) -> String {
    let mut out = String::new();
    let mut rest = bbcode;
    while let Some(c) = rest.chars().next() {
        match c {
            '[' | '{' => {
                let end = if c == '[' { ']' } else { '}' };
                match rest.find(end) {
                    // `{STEAM_CLAN_IMAGE}/123/file.png` is an image address.
                    Some(i) if c == '{' => {
                        rest = &rest[i + 1..];
                        let stop = rest
                            .find(|c: char| c.is_whitespace() || c == '[')
                            .unwrap_or(rest.len());
                        rest = &rest[stop..];
                    }
                    Some(i) if i < 200 => {
                        rest = &rest[i + 1..];
                        out.push(' ');
                    }
                    _ => {
                        out.push(c);
                        rest = &rest[c.len_utf8()..];
                    }
                }
            }
            '\\' => rest = &rest[1..],
            _ => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    let mut text = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > limit {
        text = text.chars().take(limit).collect::<String>();
        let cut = text.rfind(' ').unwrap_or(text.len());
        text.truncate(cut);
        text.push('…');
    }
    text
}

/// The latest news and updates for a game, newest first.
pub async fn news(app_id: u32, count: u32, locale: &StoreLocale) -> Result<Vec<NewsItem>, Error> {
    let body = net::http_client()?
        .get("https://store.steampowered.com/events/ajaxgetpartnereventspageable/")
        .query(&[
            ("clan_accountid", "0"),
            ("appid", &app_id.to_string()),
            ("offset", "0"),
            ("count", &count.to_string()),
            ("l", "english"),
            ("cc", &locale.country),
        ])
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    parse_news(&body, app_id)
}

/// Artwork that is only described in the app's product info.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Branding {
    pub logo: Option<String>,
    pub hero: Option<String>,
    pub placement: LogoPlacement,
}

/// Where the logo sits on the hero image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogoPlacement {
    pub x: Pin,
    pub y: Pin,
    /// Largest size, as fractions of the hero.
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pin {
    Start,
    Center,
    End,
}

impl Default for LogoPlacement {
    fn default() -> Self {
        // The client's default: bottom left, half the width of the hero.
        Self {
            x: Pin::Start,
            y: Pin::End,
            width: 0.5,
            height: 0.5,
        }
    }
}

impl Branding {
    /// Reads the artwork section of an app's product info.
    pub fn from_appinfo(app_id: u32, app: &KeyValues) -> Self {
        let file = |kind: &str| {
            ["image2x", "image"].iter().find_map(|size| {
                app.str(&format!(
                    "common/library_assets_full/{kind}/{size}/english"
                ))
                .filter(|f| !f.is_empty() && !f.contains(".."))
                .map(|f| {
                    format!(
                        "https://shared.steamstatic.com/store_item_assets/steam/apps/{app_id}/{f}"
                    )
                })
            })
        };
        let position = [
            "common/library_assets_full/library_logo/logo_position",
            "common/library_assets/logo_position",
        ]
        .iter()
        .find_map(|p| app.obj(p));
        let mut placement = LogoPlacement::default();
        if let Some(pos) = position {
            let pin = pos.str("pinned_position").unwrap_or("BottomLeft");
            placement.x = if pin.ends_with("Left") {
                Pin::Start
            } else if pin.ends_with("Right") {
                Pin::End
            } else {
                Pin::Center
            };
            placement.y = if pin.starts_with("Bottom") {
                Pin::End
            } else if pin.starts_with("Upper") || pin.starts_with("Top") {
                Pin::Start
            } else {
                Pin::Center
            };
            let pct = |key: &str| {
                pos.str(key)
                    .and_then(|v| v.parse::<f32>().ok())
                    .filter(|v| (1.0..=100.0).contains(v))
                    .map(|v| v / 100.0)
            };
            placement.width = pct("width_pct").unwrap_or(placement.width);
            placement.height = pct("height_pct").unwrap_or(placement.height);
        }
        Self {
            logo: file("library_logo"),
            hero: file("library_hero"),
            placement,
        }
    }
}

/// The game's downloadable content, from its product info.
pub fn dlc_ids(app: &KeyValues) -> Vec<u32> {
    app.str("extended/listofdlc")
        .unwrap_or_default()
        .split(',')
        .filter_map(|id| id.trim().parse().ok())
        .collect()
}

/// One achievement and whether the user has it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Achievement {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub hidden: bool,
    pub unlocked: bool,
    pub unlock_time: u32,
    /// Share of all players who have it, in percent.
    pub global_percent: f32,
}

/// Friends who play a game, by how recently.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FriendsWhoPlay {
    pub in_game: Vec<Playtime>,
    pub recently: Vec<Playtime>,
    pub ever: Vec<Playtime>,
    pub wishlist: Vec<Playtime>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Playtime {
    pub friend: SteamId,
    /// Minutes in the last two weeks.
    pub recent: u32,
    pub forever: u32,
}

impl SteamClient {
    /// Which friends play `app_id`.
    pub async fn friends_who_play(&self, app_id: u32) -> Result<FriendsWhoPlay, Error> {
        use pb::c_player_get_friends_gameplay_info_response::FriendsGameplayInfo;
        let resp: pb::CPlayerGetFriendsGameplayInfoResponse = self
            .call(
                "Player.GetFriendsGameplayInfo#1",
                &pb::CPlayerGetFriendsGameplayInfoRequest {
                    appid: Some(app_id),
                    ..Default::default()
                },
            )
            .await?;
        let list = |v: Vec<FriendsGameplayInfo>| {
            v.into_iter()
                .map(|f| Playtime {
                    friend: SteamId(f.steamid.unwrap_or_default()),
                    recent: f.minutes_played.unwrap_or_default(),
                    forever: f.minutes_played_forever.unwrap_or_default(),
                })
                .collect()
        };
        Ok(FriendsWhoPlay {
            in_game: list(resp.in_game),
            recently: list(resp.played_recently),
            ever: list(resp.played_ever),
            wishlist: list(resp.in_wishlist),
        })
    }

    /// A game's achievements with the signed-in user's progress, unlocked
    /// ones first.
    pub async fn achievements(&self, app_id: u32) -> Result<Vec<Achievement>, Error> {
        let game_req = pb::CPlayerGetGameAchievementsRequest {
            appid: Some(app_id),
            language: Some("english".into()),
            ..Default::default()
        };
        let user_req = pb::CPlayerGetUserAchievementsRequest {
            steamid: Some(self.steam_id().0),
            appid: Some(app_id),
        };
        let game: pb::CPlayerGetGameAchievementsResponse =
            self.call("Player.GetGameAchievements#1", &game_req).await?;
        // A game that was never started has no progress to report.
        let user: pb::CPlayerGetUserAchievementsResponse = self
            .call("Player.GetUserAchievements#1", &user_req)
            .await
            .unwrap_or_default();
        Ok(join_achievements(app_id, game, user))
    }
}

fn join_achievements(
    app_id: u32,
    game: pb::CPlayerGetGameAchievementsResponse,
    user: pb::CPlayerGetUserAchievementsResponse,
) -> Vec<Achievement> {
    let progress: std::collections::HashMap<u32, (bool, u32)> = user
        .achievements
        .iter()
        .map(|a| {
            (
                a.internal_key.unwrap_or_default(),
                (
                    a.unlocked.unwrap_or(false),
                    a.unlock_time.unwrap_or_default(),
                ),
            )
        })
        .collect();
    let mut out: Vec<Achievement> = game
        .achievements
        .into_iter()
        .filter(|a| !a.archived.unwrap_or(false))
        .map(|a| {
            let (unlocked, unlock_time) = progress
                .get(&a.internal_key.unwrap_or(u32::MAX))
                .copied()
                .unwrap_or_default();
            let file = if unlocked { a.icon } else { a.icon_gray };
            Achievement {
                name: a.localized_name.or(a.internal_name).unwrap_or_default(),
                description: a.localized_desc.unwrap_or_default(),
                icon: format!(
                    "https://cdn.fastly.steamstatic.com/steamcommunity/public/images/apps/{app_id}/{}",
                    file.unwrap_or_default()
                ),
                hidden: a.hidden.unwrap_or(false),
                unlocked,
                unlock_time,
                global_percent: a
                    .player_percent_unlocked
                    .and_then(|p| p.parse().ok())
                    .unwrap_or_default(),
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.unlocked
            .cmp(&a.unlocked)
            .then(b.unlock_time.cmp(&a.unlock_time))
            .then(b.global_percent.total_cmp(&a.global_percent))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_is_parsed() {
        let body = br#"{"success":1,"events":[
          {"gid":"5","event_name":"x","event_type":14,"rtime32_start_time":9,
           "jsondata":"{\"localized_capsule_image\":[\"ab.png\",null],\"localized_summary\":[null]}",
           "announcement_body":{"clanid":"77","headline":"Big update","posttime":100,
             "body":"[h1]Hello[/h1] world {STEAM_CLAN_IMAGE}/77/a.png [b]now[/b]",
             "commentcount":3,"voteupcount":4,"hidden":0,"banned":0}},
          {"gid":"6","event_type":12,"jsondata":"{\"localized_title_image\":[\"../../x\"]}",
           "announcement_body":{"headline":"Patch","hidden":0,"banned":0}},
          {"gid":"7","event_type":12,"jsondata":"","announcement_body":{"hidden":1}}]}"#;
        let news = parse_news(body, 440).unwrap();
        assert_eq!(news.len(), 2);
        assert!(news[0].major);
        assert_eq!(news[0].summary, "Hello world now");
        assert_eq!(
            news[0].image.as_deref(),
            Some("https://clan.fastly.steamstatic.com/images/77/ab.png")
        );
        assert_eq!(
            news[0].url,
            "https://store.steampowered.com/news/app/440/view/5"
        );
        assert_eq!(news[1].kind, "Small Update / Patch Notes");
        assert_eq!(news[1].image, None);
    }

    #[test]
    fn plain_text_shortens_at_a_word() {
        assert_eq!(plain_text("one two three", 8), "one two…");
        assert_eq!(plain_text("a [unclosed", 50), "a [unclosed");
        assert_eq!(plain_text("é[b]ü[/b]", 50), "é ü");
    }

    #[test]
    fn branding_reads_logo_and_position() {
        let kv = stearmh_vdf::parse_text(
            r#""appinfo" { "extended" { "listofdlc" "10,20" }
              "common" { "library_assets_full" { "library_logo" {
                "image" { "english" "aa/logo.png" }
                "logo_position" { "pinned_position" "CenterCenter"
                  "width_pct" "40.5" "height_pct" "900" } } } } }"#,
        )
        .unwrap();
        let app = kv.obj("appinfo").unwrap();
        let b = Branding::from_appinfo(5, app);
        assert_eq!(
            b.logo.as_deref(),
            Some("https://shared.steamstatic.com/store_item_assets/steam/apps/5/aa/logo.png")
        );
        assert_eq!((b.placement.x, b.placement.y), (Pin::Center, Pin::Center));
        assert!((b.placement.width - 0.405).abs() < 1e-6);
        assert_eq!(b.placement.height, 0.5);
        assert_eq!(dlc_ids(app), [10, 20]);
    }

    #[test]
    fn achievements_join_progress() {
        use pb::{
            c_player_get_game_achievements_response::Achievement as G,
            c_player_get_user_achievements_response::Achievement as U,
        };
        let g = |key, name: &str| G {
            internal_key: Some(key),
            localized_name: Some(name.into()),
            icon: Some("c.jpg".into()),
            icon_gray: Some("g.jpg".into()),
            player_percent_unlocked: Some("12.5".into()),
            ..Default::default()
        };
        let game = pb::CPlayerGetGameAchievementsResponse {
            achievements: vec![g(0, "A"), g(1, "B")],
            ..Default::default()
        };
        let user = pb::CPlayerGetUserAchievementsResponse {
            achievements: vec![U {
                internal_key: Some(1),
                unlocked: Some(true),
                unlock_time: Some(50),
                ..Default::default()
            }],
            ..Default::default()
        };
        let list = join_achievements(9, game, user);
        assert_eq!(list[0].name, "B");
        assert!(list[0].unlocked && list[0].icon.ends_with("/9/c.jpg"));
        assert!(!list[1].unlocked && list[1].icon.ends_with("/9/g.jpg"));
        assert_eq!(list[1].global_percent, 12.5);
    }
}
