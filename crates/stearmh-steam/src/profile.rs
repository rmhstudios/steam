//! Steam profiles, read from the community site.
//!
//! Profiles are only published as web pages, so this turns those pages into
//! plain data for the app to draw. Showcases are read as a list of generic
//! blocks (numbers, picture grids, games, text …), which covers every kind
//! Steam has and still shows something sensible for new ones.

use scraper::{ElementRef, Html};

use crate::Error;
use crate::SteamId;
use crate::html::{
    Span, all, background, has, href, href_of, https, number, one, own_text, percent, plain, rich,
    squash, src, src_of, text, text_of,
};
use crate::profile_theme::{Rgba, Theme};

/// A picture that may lead somewhere.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picture {
    pub src: String,
    pub url: Option<String>,
    pub title: String,
    /// Frame colour as `0xRRGGBB`, used for item rarity.
    pub border: Option<u32>,
    pub video: bool,
    pub votes: u64,
    pub comments: u64,
    pub favorites: u64,
    /// The widest it is shown, for one that is tall.
    pub max_width: Option<u16>,
}

/// A guide or a workshop item.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Submission {
    pub picture: Picture,
    pub about: Vec<Span>,
    /// "Created by - …"
    pub authors: Vec<Span>,
    /// The game it is for: its icon and name.
    pub app: Option<Picture>,
    /// "1,879 ratings", and the stars as a picture.
    pub rating: String,
    pub stars: String,
}

/// "Steam Replay": what someone played in a year.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Replay {
    pub url: Option<String>,
    /// The colours behind it, from one corner to the other.
    pub colors: Vec<Rgba>,
    /// The large number and its label, then the others.
    pub numbers: Vec<(String, String)>,
    /// The games played most, with the part of the time as their title.
    pub games: Vec<Picture>,
}

/// The picture behind a profile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Backdrop {
    pub src: String,
    /// It spans the window when that is wider than the picture.
    pub full_width: bool,
    /// The first picture of a moving background, which is always 1920 wide.
    pub moving: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Badge {
    pub icon: String,
    pub name: String,
    pub xp: String,
    pub url: Option<String>,
    pub about: String,
}

/// A game someone plays, with their progress.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GameCard {
    /// A favourite or reviewed game, whose name is written large.
    pub featured: bool,
    pub name: String,
    pub url: Option<String>,
    pub capsule: String,
    /// "26 hrs on record", "last played on Nov 13".
    pub details: Vec<String>,
    pub badge: Option<Badge>,
    /// Label such as "65 / 641 Achievements" and the fraction done.
    pub achievements: Option<(String, f32)>,
    /// "22 Rare"
    pub rare: String,
    pub icons: Vec<String>,
    /// How many achievements are not pictured, as "+60".
    pub more: String,
    /// "Screenshots 30" and where they are.
    pub files: Vec<(String, Option<String>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridKind {
    Badge,
    Item,
    Capsule,
    Header,
    Square,
    Achievement,
    /// Profile awards; the title is how many there are.
    Award,
}

/// A number, its label and where it leads.
pub type Stat = (String, String, Option<String>);

/// A part of a showcase.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Text(Vec<Span>),
    Caption(String),
    /// Large numbers with a label and a link.
    Stats(Vec<Stat>),
    /// One large picture with smaller ones beside it.
    Gallery {
        /// Only the large picture, at its own size.
        single: bool,
        main: Option<Picture>,
        small: Vec<Picture>,
        more: Option<(String, Option<String>)>,
    },
    Grid(GridKind, Vec<Picture>),
    Game(Box<GameCard>),
    Group {
        name: String,
        /// "Public Group".
        kind: String,
        avatar: String,
        url: Option<String>,
        about: String,
        stats: Vec<Stat>,
    },
    /// A shaded box around other blocks.
    Boxed(Vec<Block>),
    /// Whose workshop or guides these are.
    Owner {
        name: String,
        avatar: String,
        url: Option<String>,
    },
    /// A guide or workshop item, with its description.
    Entry(Box<Submission>),
    /// Their own guides, two in a row.
    Guides(Vec<Submission>),
    Replay(Box<Replay>),
    /// Pictures drawn on top of each other.
    Layers(Vec<String>),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Showcase {
    pub title: String,
    /// Small text at the right of the title.
    pub note: String,
    pub blocks: Vec<Block>,
}

/// A line of the right column, such as "Badges 6,506".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Count {
    pub label: String,
    pub total: String,
    pub url: Option<String>,
    pub previews: Vec<Picture>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Presence {
    InGame,
    Online,
    #[default]
    Offline,
}

impl Presence {
    fn of(el: ElementRef<'_>) -> Self {
        if has(el, "in-game") {
            Presence::InGame
        } else if has(el, "online") {
            Presence::Online
        } else {
            Presence::Offline
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Person {
    pub steam_id: SteamId,
    pub name: String,
    pub url: Option<String>,
    pub avatar: String,
    pub presence: Presence,
    /// The game played, or "Online".
    pub detail: String,
    pub level: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GroupCard {
    pub name: String,
    pub url: Option<String>,
    pub avatar: String,
    /// "151 Members", "55 Online".
    pub stats: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comment {
    pub id: String,
    pub author: String,
    pub author_url: Option<String>,
    pub avatar: String,
    pub presence: Presence,
    pub time: u64,
    pub text: Vec<Span>,
    /// The signed-in user may remove it.
    pub deletable: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comments {
    pub total: u64,
    pub start: u64,
    pub list: Vec<Comment>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profile {
    pub steam_id: SteamId,
    pub name: String,
    pub real_name: String,
    pub location: String,
    pub flag: Option<String>,
    pub avatar: String,
    pub avatar_frame: Option<String>,
    pub background: Option<Backdrop>,
    pub theme: Theme,
    pub summary: Vec<Span>,
    pub level: Option<u32>,
    pub badge: Option<Badge>,
    pub presence: Presence,
    /// "Currently Online", then the game.
    pub status: String,
    pub game: String,
    /// "This profile is private."
    pub private: Option<String>,
    pub bans: Vec<String>,
    /// Steam's words of caution on the profiles of Valve's own people.
    pub notice: Option<String>,
    pub showcases: Vec<Showcase>,
    pub counts: Vec<Count>,
    pub groups_total: String,
    pub groups: Vec<GroupCard>,
    pub friends_total: String,
    pub friends: Vec<Person>,
    /// `None` when the profile shows no comments.
    pub comments: Option<Comments>,
    pub can_comment: bool,
}

/// The message of Steam's error page, if `doc` is one.
fn error_page(root: ElementRef<'_>) -> Option<String> {
    let box_ = one(root, "#message")?;
    let h3 = text_of(box_, "h3");
    Some(if h3.is_empty() { text(box_) } else { h3 })
}

fn page(html: &str) -> Html {
    Html::parse_document(html)
}

fn check(root: ElementRef<'_>) -> Result<(), Error> {
    match error_page(root) {
        Some(e) => Err(Error::Community(e)),
        None => Ok(()),
    }
}

fn account_id(el: ElementRef<'_>) -> SteamId {
    el.value()
        .attr("data-miniprofile")
        .and_then(|v| v.parse().ok())
        .map(SteamId::individual)
        .unwrap_or_default()
}

/// Reads a profile's front page.
pub fn parse(html: &str) -> Result<Profile, Error> {
    let doc = page(html);
    let root = doc.root_element();
    check(root)?;
    let header = one(root, ".profile_header")
        .ok_or_else(|| Error::Protocol("this page is not a profile".into()))?;
    let avatar_box = one(header, ".profile_header_size");
    let frame = avatar_box.and_then(|a| one(a, ".profile_avatar_frame"));
    let frame_src = frame.and_then(|f| src_of(f, "img"));
    let avatar = avatar_box
        .and_then(|a| {
            all(a, "img")
                .into_iter()
                .filter_map(src)
                .find(|s| Some(s) != frame_src.as_ref())
        })
        .unwrap_or_default();
    let status = one(root, ".profile_in_game");
    let location = one(header, ".header_location");
    let badge = one(header, ".favorite_badge").map(|b| Badge {
        icon: src_of(b, "img").unwrap_or_default(),
        name: text_of(b, ".name"),
        xp: text_of(b, ".xp"),
        url: href(b).or_else(|| href_of(b, "a")),
        about: tooltip(b),
    });
    let mut counts = Vec::new();
    for area in all(root, ".profile_awards, .profile_badges") {
        counts.extend(count(area));
    }
    for line in all(root, ".profile_item_links .profile_count_link") {
        counts.extend(count(line));
    }
    let total = |css: &str| {
        one(root, css)
            .map(|a| text_of(a, ".profile_count_link_total"))
            .unwrap_or_default()
    };
    Ok(Profile {
        steam_id: steam_id(html, avatar_box),
        name: text_of(header, ".actual_persona_name"),
        real_name: text_of(header, ".header_real_name bdi"),
        location: location.map(text).unwrap_or_default(),
        flag: location.and_then(|l| src_of(l, "img")),
        avatar,
        avatar_frame: frame_src,
        background: backdrop(root),
        theme: Theme::of(
            one(root, "body")
                .and_then(|b| b.value().attr("class"))
                .unwrap_or_default(),
            &all(root, "style")
                .into_iter()
                .flat_map(|s| s.text())
                .collect::<String>(),
        ),
        summary: one(header, ".profile_summary")
            .map(rich)
            .unwrap_or_default(),
        level: one(header, ".friendPlayerLevelNum")
            .and_then(|l| number(&text(l)))
            .map(|l| l as u32),
        badge,
        presence: status.map(Presence::of).unwrap_or_default(),
        status: status
            .map(|s| text_of(s, ".profile_in_game_header"))
            .unwrap_or_default(),
        game: status
            .map(|s| text_of(s, ".profile_in_game_name"))
            .unwrap_or_default(),
        private: one(root, ".profile_private_info").map(text),
        bans: all(root, ".profile_ban")
            .into_iter()
            .map(|b| text(b).replace(" | Info", ""))
            .collect(),
        notice: one(root, ".profile_header_valve_employee").map(text),
        showcases: all(root, ".profile_customization")
            .into_iter()
            .chain(
                all(root, ".profile_recentgame_header")
                    .into_iter()
                    .filter_map(
                        // Recent activity is a customization without the wrapper on
                        // some profiles; skip it when the wrapper was already read.
                        |h| {
                            let parent = ElementRef::wrap(h.parent()?)?;
                            (!has(parent, "profile_customization")).then_some(parent)
                        },
                    ),
            )
            .filter_map(showcase)
            .collect(),
        counts,
        groups_total: total(".profile_group_links"),
        groups: all(root, ".profile_group_links .profile_group")
            .into_iter()
            .map(|g| GroupCard {
                name: text_of(g, "a.whiteLink"),
                url: href_of(g, "a.whiteLink"),
                avatar: src_of(g, "img").unwrap_or_default(),
                stats: vec![text_of(g, ".profile_group_membercount")],
            })
            .collect(),
        friends_total: total(".profile_friend_links"),
        friends: all(root, ".profile_topfriends .friendBlock")
            .into_iter()
            .map(friend_block)
            .collect(),
        comments: one(root, ".commentthread_area").map(|c| Comments {
            total: one(c, "[id$=_totalcount]")
                .and_then(|t| number(&text(t)))
                .unwrap_or_default(),
            start: 0,
            list: comments(c),
        }),
        can_comment: one(root, ".commentthread_entry").is_some(),
    })
}

fn backdrop(root: ElementRef<'_>) -> Option<Backdrop> {
    let page = one(root, ".no_header.profile_page")?;
    let full_width = has(page, "full_width_background");
    if let Some(src) = background(page) {
        return Some(Backdrop {
            src,
            full_width,
            moving: false,
        });
    }
    // A moving background is a film; its poster is its first picture.
    let film = one(page, ".profile_animated_background video")?;
    Some(Backdrop {
        src: https(film.value().attr("poster")?)?,
        full_width,
        moving: true,
    })
}

fn steam_id(html: &str, avatar: Option<ElementRef<'_>>) -> SteamId {
    // `g_rgProfileData = {"url":…,"steamid":"7656…"}`.
    html.split_once("g_rgProfileData")
        .and_then(|(_, rest)| rest.split_once("\"steamid\":\""))
        .and_then(|(_, rest)| rest.split_once('"'))
        .and_then(|(id, _)| id.parse().ok())
        .map(SteamId)
        .or_else(|| avatar.map(account_id))
        .unwrap_or_default()
}

fn tooltip(el: ElementRef<'_>) -> String {
    let own = el.value().attr("data-tooltip-html");
    let raw = own.map(str::to_owned).or_else(|| {
        one(el, "[data-tooltip-html]")?
            .value()
            .attr("data-tooltip-html")
            .map(str::to_owned)
    });
    raw.map(|r| {
        r.split("<br>")
            .map(|line| {
                squash(
                    &Html::parse_fragment(line)
                        .root_element()
                        .text()
                        .collect::<String>(),
                )
            })
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    })
    .unwrap_or_default()
}

fn count(area: ElementRef<'_>) -> Option<Count> {
    let label = text_of(area, ".count_link_label");
    (!label.is_empty()).then(|| Count {
        label,
        total: text_of(area, ".profile_count_link_total"),
        url: href_of(area, "a"),
        previews: all(area, ".profile_badges_badge")
            .into_iter()
            .filter_map(|b| {
                Some(Picture {
                    src: src_of(b, "img")?,
                    url: href_of(b, "a"),
                    title: tooltip(b),
                    ..Default::default()
                })
            })
            .collect(),
    })
}

fn friend_block(b: ElementRef<'_>) -> Person {
    let content = one(b, ".friendBlockContent");
    Person {
        steam_id: account_id(b),
        name: content.map(own_text).unwrap_or_default(),
        url: href_of(b, "a"),
        avatar: src_of(b, ".playerAvatar img").unwrap_or_default(),
        presence: Presence::of(b),
        detail: content
            .and_then(|c| one(c, ".friendSmallText"))
            .map(|s| plain(&rich(s)).trim().to_owned())
            .unwrap_or_default(),
        level: one(b, ".friendPlayerLevelNum")
            .and_then(|l| number(&text(l)))
            .map(|l| l as u32),
    }
}

// --- Showcases ---------------------------------------------------------------

fn showcase(z: ElementRef<'_>) -> Option<Showcase> {
    let mut out = Showcase::default();
    if let Some(h) = one(
        z,
        ".profile_customization_header, .profile_recentgame_header",
    ) {
        out.note = text_of(h, ".recentgame_recentplaytime");
        // Artwork showcases do not show their title.
        if !has(z, "myart") {
            out.title = text(h).replace(&out.note, "").trim().to_owned();
        }
    }
    if let Some(h) = one(z, ".myworkshop_showcase_header") {
        out.blocks.push(Block::Owner {
            name: text_of(h, ".myworkshop_playerName"),
            avatar: src_of(h, "img").unwrap_or_default(),
            url: href_of(h, "a"),
        });
    }
    let body = one(z, ".profile_customization_block")?;
    blocks(body, &mut out.blocks, 0);
    (!out.blocks.is_empty()).then_some(out)
}

fn color(el: ElementRef<'_>) -> Option<u32> {
    let style = el.value().attr("style")?;
    let hex = style
        .split_once("border-color:")?
        .1
        .trim()
        .strip_prefix('#')?;
    u32::from_str_radix(hex.get(..6)?, 16).ok()
}

fn picture(el: ElementRef<'_>) -> Option<Picture> {
    let imgs = all(el, "img");
    let shown = imgs.iter().copied().find(|i| {
        !has(*i, "play_video_icon") && !has(*i, "screenshot_showcase_staticon") && src(*i).is_some()
    })?;
    let stat = |name: &str| {
        all(el, ".screenshot_showcase_stat")
            .into_iter()
            .find(|s| s.value().attr("title") == Some(name))
            .and_then(|s| number(&text(s)))
            .unwrap_or_default()
    };
    let mut title = text_of(
        el,
        ".screenshot_showcase_itemname, .showcase_item_detail_title",
    );
    if title.is_empty() {
        title = tooltip(el);
    }
    if title.is_empty() {
        title = one(el, "a[title]")
            .and_then(|a| a.value().attr("title"))
            .map(squash)
            .unwrap_or_default();
    }
    Some(Picture {
        src: src(shown)?,
        url: href_of(el, "a"),
        title,
        border: color(el),
        video: imgs.iter().any(|i| has(*i, "play_video_icon")),
        votes: stat("Up Votes"),
        comments: stat("Comments"),
        favorites: stat("Favorites"),
        max_width: shown
            .value()
            .attr("style")
            .and_then(|s| s.split_once("max-width:"))
            .and_then(|(_, v)| v.trim().split_once("px")?.0.parse().ok()),
    })
}

/// Adds a picture to the grid being built, or starts one.
fn grid(out: &mut Vec<Block>, kind: GridKind, picture: Option<Picture>) {
    let Some(p) = picture else { return };
    match out.last_mut() {
        Some(Block::Grid(k, list)) if *k == kind => list.push(p),
        _ => out.push(Block::Grid(kind, vec![p])),
    }
}

fn blocks(el: ElementRef<'_>, out: &mut Vec<Block>, depth: u32) {
    if depth > 30 {
        return;
    }
    for child in el.children().filter_map(ElementRef::wrap) {
        let is = |c: &str| has(child, c);
        if is("showcase_content_bg") {
            // Text sits right in the box; anything else is read piece by piece.
            let mut inner = Vec::new();
            if is("showcase_notes") {
                let spans = rich(child);
                if !spans.is_empty() {
                    inner.push(Block::Text(spans));
                }
            } else {
                blocks(child, &mut inner, depth + 1);
            }
            if !inner.is_empty() {
                out.push(Block::Boxed(inner));
            }
        } else if is("showcase_stat") {
            let stat = stat(child);
            match out.last_mut() {
                Some(Block::Stats(list)) => list.push(stat),
                _ => out.push(Block::Stats(vec![stat])),
            }
        } else if is("screenshot_showcase") {
            out.push(gallery(child));
        } else if is("recent_game") {
            let card = game_card(child);
            if !card.capsule.is_empty() || !card.name.is_empty() {
                out.push(Block::Boxed(vec![Block::Game(Box::new(card))]));
            }
        } else if is("favoritegame_showcase_game") || is("game_info_stats") {
            // A favourite game: its name and numbers in one box, then what has
            // been achieved.
            out.push(Block::Game(Box::new(game_card(child))));
        } else if is("showcase_award") {
            let award = src_of(child, "img").map(|src| Picture {
                src,
                title: text_of(child, ".showcase_award_count"),
                ..Default::default()
            });
            grid(out, GridKind::Award, award);
        } else if is("item_showcase_item") {
            grid(out, GridKind::Item, picture(child));
        } else if is("showcase_badge") {
            grid(out, GridKind::Badge, picture(child));
        } else if is("showcase_gamecollector_game") {
            grid(out, GridKind::Capsule, picture(child));
        } else if is("showcase_achievement") {
            // Rare ones shine in gold.
            let p = picture(child).map(|mut p| {
                if is("rare") {
                    p.border = Some(0xff_b84e);
                }
                p
            });
            grid(out, GridKind::Achievement, p);
        } else if is("showcase_achievementscompletionist_game") {
            let p = picture(child).map(|mut p| {
                p.title = [
                    text_of(child, ".num_achievements"),
                    text_of(child, ".subtitle"),
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
                p
            });
            grid(out, GridKind::Header, p);
        } else if is("workshop_showcase_multiitem") {
            grid(out, GridKind::Square, picture(child));
        } else if is("favoritegroup_showcase_group") {
            out.push(Block::Group {
                name: text_of(child, ".favoritegroup_name"),
                kind: one(child, ".favoritegroup_namerow")
                    .map(own_text)
                    .unwrap_or_default()
                    .trim_start_matches(['-', ' '])
                    .to_owned(),
                avatar: src_of(child, "img").unwrap_or_default(),
                url: href_of(child, "a"),
                about: text_of(child, ".favoritegroup_description"),
                stats: all(child, ".showcase_stat").into_iter().map(stat).collect(),
            });
        } else if is("workshop_showcase_item") {
            if let Some(item) = submission(child) {
                out.push(Block::Entry(Box::new(item)));
            }
        } else if is("myguide_showcase_item_ctn") {
            if let Some(item) = submission(child) {
                match out.last_mut() {
                    Some(Block::Guides(list)) => list.push(item),
                    _ => out.push(Block::Guides(vec![item])),
                }
            }
        } else if is("replay") {
            out.push(Block::Replay(Box::new(replay(child))));
        } else if is("showcase_salien") {
            let layers: Vec<String> = all(child, "img").into_iter().filter_map(src).collect();
            out.push(Block::Layers(layers));
        } else if is("showcase_bodylabel") {
            out.push(Block::Caption(text(child)));
        } else if is("showcase_notes") {
            let spans = rich(child);
            if !spans.is_empty() {
                out.push(Block::Text(spans));
            }
        } else if !own_text(child).is_empty() {
            // Something this does not know: show it as text.
            let spans = rich(child);
            if !spans.is_empty() {
                out.push(Block::Text(spans));
            }
        } else {
            blocks(child, out, depth + 1);
        }
    }
}

fn stat(el: ElementRef<'_>) -> Stat {
    (text_of(el, ".value"), text_of(el, ".label"), href(el))
}

fn submission(el: ElementRef<'_>) -> Option<Submission> {
    let mut picture = picture(el)?;
    let title = text_of(el, ".guide_showcase_title");
    if !title.is_empty() {
        picture.title = title;
    }
    let spans = |css: &str| one(el, css).map(rich).unwrap_or_default();
    let app = src_of(
        el,
        ".workshop_showcase_app img, .workshop_showcase_mini_app img",
    );
    Some(Submission {
        picture,
        about: spans(".guide_showcase_item_description, .workshop_showcase_item_description"),
        authors: spans(
            ".guide_showcase_contributors, .workshop_showcase_creator_details, \
             .guide_showcase_author",
        ),
        app: app.map(|src| Picture {
            src,
            title: text_of(el, ".workshop_showcase_app"),
            url: href_of(el, ".workshop_showcase_app a"),
            ..Default::default()
        }),
        rating: text_of(el, ".workshop_showcase_stars"),
        stars: src_of(el, ".workshop_showcase_stars img").unwrap_or_default(),
    })
}

fn replay(el: ElementRef<'_>) -> Replay {
    let number = |css: &str| {
        all(el, css).into_iter().map(|e| {
            let label = text_of(e, ".games_played_title");
            let label = if label.is_empty() { own_text(e) } else { label };
            (text_of(e, ".big_stat, .mid_stat"), label)
        })
    };
    // Each year has its own colours, in a style sheet beside it.
    let page = el.ancestors().filter_map(ElementRef::wrap).last();
    let class = el
        .value()
        .classes()
        .find(|c| c.starts_with("replay_background_gradient"));
    let colors = page
        .zip(class)
        .and_then(|(page, class)| {
            let rule = format!(".{class} {{");
            all(page, "style").into_iter().find_map(|s| {
                let css: String = s.text().collect();
                let css = css.split_whitespace().collect::<Vec<_>>().join(" ");
                Some(css.split_once(&rule)?.1.split_once('}')?.0.to_owned())
            })
        })
        .map(|rule| {
            rule.split([' ', ',', '('])
                .filter(|word| word.starts_with('#'))
                .filter_map(crate::profile_theme::color)
                .map(u32::to_be_bytes)
                .collect()
        })
        .unwrap_or_default();
    Replay {
        url: el
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find_map(|a| a.value().attr("href"))
            .and_then(https),
        colors,
        numbers: number(".games_played_ctn")
            .chain(number(".stat_ctn"))
            .collect(),
        games: all(el, ".most_played_app")
            .into_iter()
            .filter_map(|g| {
                Some(Picture {
                    src: src_of(g, "img")?,
                    title: text_of(g, ".most_played_percent"),
                    ..Default::default()
                })
            })
            .collect(),
    }
}

fn gallery(el: ElementRef<'_>) -> Block {
    let more = one(el, ".screenshot_count").map(|m| (text(m), href(m)));
    Block::Gallery {
        single: one(el, ".screenshot_showcase_primary.single").is_some(),
        main: one(el, ".screenshot_showcase_primary").and_then(picture),
        small: all(el, "div.screenshot_showcase_smallscreenshot")
            .into_iter()
            .filter_map(picture)
            .collect(),
        more,
    }
}

fn game_card(el: ElementRef<'_>) -> GameCard {
    let segments = one(el, ".achievement_segmented_bar")
        .and_then(|b| b.value().attr("style"))
        .and_then(segment_fraction)
        .or_else(|| one(el, ".achievement_progress_bar_ctn .progress_bar").and_then(percent));
    let rare = text_of(el, ".game_info_achievement_summary .num_rare");
    let label = text_of(el, ".game_info_achievement_summary");
    let label = label.trim_end_matches(&rare).trim_end().to_owned();
    let fraction = segments.unwrap_or_else(|| ratio(&label));
    GameCard {
        featured: has(el, "favoritegame_showcase_game"),
        name: text_of(el, ".game_name, .showcase_item_detail_title"),
        url: href_of(el, ".game_info_cap a, .favorite_game_cap a"),
        capsule: src_of(el, "img.game_capsule").unwrap_or_default(),
        details: one(el, ".game_info_details, .favorite_game_playtime")
            .map(|d| {
                plain(&rich(d))
                    .lines()
                    .map(squash)
                    .filter(|l| !l.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
        badge: one(el, ".game_info_badge").map(|b| Badge {
            icon: src_of(b, "img").unwrap_or_default(),
            name: text_of(b, ".name"),
            xp: text_of(b, ".xp"),
            url: href_of(b, "a"),
            about: String::new(),
        }),
        achievements: (!label.is_empty()).then_some((label, fraction)),
        rare,
        icons: all(el, ".game_info_achievement img")
            .into_iter()
            .filter_map(src)
            .collect(),
        more: text_of(el, ".game_info_achievement.plus_more"),
        files: all(el, ".published_file_link")
            .into_iter()
            .map(|a| (text(a), href(a)))
            .collect(),
    }
}

/// The filled share of `grid-template-columns: minmax(1px, 65fr) 576fr`.
fn segment_fraction(style: &str) -> Option<f32> {
    let cols = style.split_once("grid-template-columns:")?.1;
    let parts: Vec<f32> = cols
        .split("fr")
        .filter_map(|p| {
            p.rsplit(|c: char| !(c.is_ascii_digit() || c == '.'))
                .next()?
                .parse()
                .ok()
        })
        .collect();
    let total: f32 = parts.iter().sum();
    let locked = *parts.last()?;
    if parts.len() < 2 {
        return None;
    }
    (total > 0.0).then_some((total - locked) / total)
}

/// `65 / 641 Achievements` as a fraction.
fn ratio(label: &str) -> f32 {
    label
        .split_once('/')
        .and_then(|(a, b)| Some(number(a)? as f32 / number(b)?.max(1) as f32))
        .unwrap_or_default()
        .clamp(0.0, 1.0)
}

// --- Comments ----------------------------------------------------------------

fn comments(area: ElementRef<'_>) -> Vec<Comment> {
    all(area, ".commentthread_comment")
        .into_iter()
        .map(|c| {
            let avatar = one(c, ".commentthread_comment_avatar");
            Comment {
                id: c
                    .value()
                    .attr("id")
                    .and_then(|i| i.strip_prefix("comment_"))
                    .unwrap_or_default()
                    .to_owned(),
                author: text_of(c, ".commentthread_author_link"),
                author_url: href_of(c, ".commentthread_author_link"),
                avatar: avatar
                    .and_then(|a| src_of(a, "a[data-miniprofile] img"))
                    .unwrap_or_default(),
                presence: avatar.map(Presence::of).unwrap_or_default(),
                time: one(c, "[data-timestamp]")
                    .and_then(|t| t.value().attr("data-timestamp")?.parse().ok())
                    .unwrap_or_default(),
                text: one(c, ".commentthread_comment_text")
                    .map(rich)
                    .unwrap_or_default(),
                deletable: all(c, ".commentthread_comment_actions a")
                    .into_iter()
                    .any(|a| {
                        ["href", "onclick"].iter().any(|k| {
                            a.value()
                                .attr(k)
                                .is_some_and(|v| v.contains("DeleteComment"))
                        })
                    }),
            }
        })
        .collect()
}

/// Reads the reply of the comment service.
pub fn parse_comments(json: &[u8]) -> Result<Comments, Error> {
    #[derive(serde::Deserialize)]
    struct Reply {
        success: serde_json::Value,
        #[serde(default)]
        start: serde_json::Value,
        #[serde(default)]
        total_count: serde_json::Value,
        #[serde(default)]
        comments_html: String,
        #[serde(default)]
        error: Option<String>,
    }
    let r: Reply =
        serde_json::from_slice(json).map_err(|e| Error::Protocol(format!("comments: {e}")))?;
    if r.success != true && r.success != 1 {
        return Err(Error::Community(
            r.error
                .filter(|e| !e.is_empty())
                .unwrap_or_else(|| "Steam did not accept this.".into()),
        ));
    }
    // Numbers come as text in some replies.
    let num = |v: &serde_json::Value| {
        v.as_u64()
            .or_else(|| v.as_str()?.parse().ok())
            .unwrap_or_default()
    };
    let doc = Html::parse_fragment(&r.comments_html);
    Ok(Comments {
        total: num(&r.total_count),
        start: num(&r.start),
        list: comments(doc.root_element()),
    })
}

// --- Other pages ---------------------------------------------------------------

/// Reads a friends page, in the order Steam lists them.
pub fn parse_friends(html: &str) -> Result<Vec<Person>, Error> {
    let doc = page(html);
    let root = doc.root_element();
    check(root)?;
    Ok(all(root, ".friend_block_v2")
        .into_iter()
        .map(|b| {
            let content = one(b, ".friend_block_content");
            Person {
                steam_id: b
                    .value()
                    .attr("data-steamid")
                    .and_then(|v| v.parse().ok())
                    .map(SteamId)
                    .unwrap_or_default(),
                name: content.map(own_text).unwrap_or_default(),
                url: href_of(b, "a.selectable_overlay"),
                avatar: src_of(b, ".player_avatar img").unwrap_or_default(),
                presence: Presence::of(b),
                detail: text_of(b, ".friend_small_text"),
                level: None,
            }
        })
        .collect())
}

pub fn parse_groups(html: &str) -> Result<Vec<GroupCard>, Error> {
    let doc = page(html);
    let root = doc.root_element();
    check(root)?;
    Ok(all(root, ".group_block")
        .into_iter()
        .map(|g| GroupCard {
            name: text_of(g, "a.linkTitle"),
            url: href_of(g, "a.linkTitle"),
            avatar: src_of(g, "img").unwrap_or_default(),
            stats: all(g, ".groupMemberStat").into_iter().map(text).collect(),
        })
        .collect())
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BadgesPage {
    pub level: Option<u32>,
    /// "XP 7,056" and "144 XP to reach Level 33".
    pub xp: String,
    pub remaining: String,
    pub progress: f32,
    pub badges: Vec<BadgeRow>,
    pub pages: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BadgeRow {
    /// The game or event, over the badge's own name.
    pub title: String,
    pub badge: Badge,
    pub unlocked: String,
    /// "3 of 8 cards collected" and similar.
    pub progress: String,
}

pub fn parse_badges(html: &str) -> Result<BadgesPage, Error> {
    let doc = page(html);
    let root = doc.root_element();
    check(root)?;
    let head = one(root, ".profile_xp_block");
    let of = |css: &str| head.map(|h| text_of(h, css)).unwrap_or_default();
    Ok(BadgesPage {
        level: number(&of(".friendPlayerLevelNum")).map(|l| l as u32),
        xp: of(".profile_xp_block_xp"),
        remaining: of(".profile_xp_block_remaining"),
        progress: one(root, ".profile_xp_block_remaining_bar_progress")
            .and_then(percent)
            .unwrap_or_default(),
        badges: all(root, ".badge_row")
            .into_iter()
            .map(|b| {
                let info = one(b, ".badge_info_description");
                BadgeRow {
                    title: one(b, ".badge_title").map(own_text).unwrap_or_default(),
                    badge: Badge {
                        icon: src_of(b, ".badge_info_image img, .badge_empty_circle img")
                            .unwrap_or_default(),
                        name: text_of(b, ".badge_info_title, .badge_empty_name"),
                        xp: info
                            .map(|i| {
                                all(i, "div")
                                    .into_iter()
                                    .map(text)
                                    .find(|t| t.contains("XP"))
                                    .unwrap_or_default()
                            })
                            .unwrap_or_default(),
                        url: href_of(b, "a.badge_row_overlay"),
                        about: String::new(),
                    },
                    unlocked: text_of(b, ".badge_info_unlocked"),
                    progress: text_of(b, ".badge_progress_info"),
                }
            })
            .collect(),
        pages: pages(root),
    })
}

/// The highest page number linked from a page.
fn pages(root: ElementRef<'_>) -> u32 {
    all(root, ".pagingPageLink, .pagelink, .profile_paging a")
        .into_iter()
        .filter_map(|a| number(&text(a)))
        .max()
        .unwrap_or(1)
        .clamp(1, 100_000) as u32
}

/// A page of screenshots, artwork, videos, guides or workshop items.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Files {
    pub items: Vec<(Picture, String)>,
    pub pages: u32,
}

pub fn parse_files(html: &str) -> Result<Files, Error> {
    let doc = page(html);
    let root = doc.root_element();
    check(root)?;
    let mut items = Vec::new();
    for a in all(root, "a.profile_media_item") {
        let image = one(a, ".imgWallItem")
            .and_then(background)
            .or_else(|| src_of(a, "img"));
        if let Some(src) = image {
            let video = src.contains("img.youtube.com");
            items.push((
                Picture {
                    src,
                    url: href(a),
                    title: text_of(a, ".imgWallHoverBottom"),
                    video,
                    ..Default::default()
                },
                String::new(),
            ));
        }
    }
    // Guides and collections, then single workshop items.
    for c in all(root, ".workshopItemCollectionContainer") {
        items.push((
            Picture {
                src: src_of(c, ".workshopItemPreviewImage").unwrap_or_default(),
                url: href_of(c, "a.workshopItemCollection"),
                title: text_of(c, ".workshopItemTitle"),
                ..Default::default()
            },
            text_of(c, ".workshopItemShortDesc"),
        ));
    }
    for c in all(root, ".workshopItem") {
        let nested = c
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| has(p, "workshopItemCollection"));
        if nested {
            continue;
        }
        items.push((
            Picture {
                src: src_of(c, ".workshopItemPreviewImage").unwrap_or_default(),
                url: href_of(c, "a.ugc"),
                title: text_of(c, ".workshopItemTitle"),
                ..Default::default()
            },
            String::new(),
        ));
    }
    Ok(Files {
        items,
        pages: pages(root),
    })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Review {
    pub capsule: String,
    pub app_url: Option<String>,
    pub url: Option<String>,
    pub recommended: bool,
    pub hours: String,
    pub helpful: Vec<String>,
    pub text: Vec<Span>,
    pub posted: String,
}

/// Reads a page of someone's reviews and how many pages there are.
pub fn parse_reviews(html: &str) -> Result<(Vec<Review>, u32), Error> {
    let doc = page(html);
    let root = doc.root_element();
    check(root)?;
    let list = all(root, ".review_box")
        .into_iter()
        .map(|r| {
            let title = text_of(r, ".title");
            Review {
                capsule: src_of(r, "img.game_capsule").unwrap_or_default(),
                app_url: href_of(r, "a.game_capsule_ctn"),
                url: href_of(r, ".title a"),
                recommended: !title.to_lowercase().starts_with("not"),
                hours: text_of(r, ".hours"),
                helpful: one(r, ".header")
                    .map(|h| {
                        plain(&rich(h))
                            .lines()
                            .map(squash)
                            // The rest are counts of awards.
                            .filter(|l| l.contains(' '))
                            .collect()
                    })
                    .unwrap_or_default(),
                text: one(r, ".content").map(rich).unwrap_or_default(),
                posted: text_of(r, ".posted"),
            }
        })
        .collect();
    Ok((list, pages(root)))
}

/// A game whose items someone owns.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InventoryApp {
    pub app_id: u32,
    pub name: String,
    pub icon: String,
    pub count: u64,
    /// Context ids with their names and sizes.
    pub contexts: Vec<(String, String, u64)>,
}

/// Reads which games an inventory page offers.
pub fn parse_inventory_apps(html: &str) -> Result<Vec<InventoryApp>, Error> {
    let doc = page(html);
    check(doc.root_element())?;
    let Some((_, rest)) = html.split_once("g_rgAppContextData = ") else {
        let why = text_of(doc.root_element(), ".profile_private_info, #no_inventories");
        return Err(Error::Community(if why.is_empty() {
            "This inventory is not available.".into()
        } else {
            why
        }));
    };
    let json = serde_json::Deserializer::from_str(rest)
        .into_iter::<serde_json::Value>()
        .next()
        .and_then(Result::ok)
        .unwrap_or_default();
    let num = |v: &serde_json::Value| {
        v.as_u64()
            .or_else(|| v.as_str()?.parse().ok())
            .unwrap_or_default()
    };
    let mut apps: Vec<InventoryApp> = json
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, app)| InventoryApp {
            app_id: id.parse().unwrap_or_default(),
            name: app["name"].as_str().unwrap_or_default().to_owned(),
            icon: app["icon"].as_str().unwrap_or_default().to_owned(),
            count: num(&app["asset_count"]),
            contexts: app["rgContexts"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(id, c)| {
                    (
                        id.clone(),
                        c["name"].as_str().unwrap_or_default().to_owned(),
                        num(&c["asset_count"]),
                    )
                })
                .collect(),
        })
        .filter(|a| a.count > 0)
        .collect();
    apps.sort_by_key(|a| std::cmp::Reverse(a.count));
    Ok(apps)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    pub asset_id: String,
    pub name: String,
    pub kind: String,
    pub icon: String,
    pub color: Option<u32>,
    pub amount: u64,
    pub tradable: bool,
    pub marketable: bool,
    pub market_name: String,
    pub about: Vec<Span>,
}

/// Part of an inventory.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Items {
    pub list: Vec<Item>,
    pub total: u64,
    /// Where the next part starts, if there is one.
    pub next: Option<String>,
}

pub fn parse_items(json: &[u8]) -> Result<Items, Error> {
    let v: serde_json::Value =
        serde_json::from_slice(json).map_err(|e| Error::Protocol(format!("inventory: {e}")))?;
    if v.is_null() {
        return Err(Error::Community("This inventory is private.".into()));
    }
    let key = |x: &serde_json::Value| {
        (
            x["classid"].as_str().unwrap_or_default().to_owned(),
            x["instanceid"].as_str().unwrap_or_default().to_owned(),
        )
    };
    let about: std::collections::HashMap<_, _> = v["descriptions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| (key(d), d))
        .collect();
    let list = v["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let d = about.get(&key(a))?;
            let s = |k: &str| d[k].as_str().unwrap_or_default().to_owned();
            let icon = s("icon_url");
            Some(Item {
                asset_id: a["assetid"].as_str().unwrap_or_default().to_owned(),
                name: s("name"),
                kind: s("type"),
                icon: format!("https://community.fastly.steamstatic.com/economy/image/{icon}"),
                color: u32::from_str_radix(&s("name_color"), 16).ok(),
                amount: a["amount"]
                    .as_str()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(1),
                tradable: d["tradable"] == 1,
                marketable: d["marketable"] == 1,
                market_name: s("market_hash_name"),
                about: d["descriptions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|l| l["value"].as_str())
                    .filter(|l| !l.trim().is_empty())
                    .flat_map(|l| {
                        let mut spans = rich(Html::parse_fragment(l).root_element());
                        spans.push(Span::Break);
                        spans
                    })
                    .collect(),
            })
        })
        .collect();
    Ok(Items {
        list,
        total: v["total_inventory_count"].as_u64().unwrap_or_default(),
        next: (v["more_items"] == 1)
            .then(|| v["last_assetid"].as_str().map(str::to_owned))
            .flatten(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"<html><body>
      <div class="no_header profile_page has_profile_background" style="background-image: url( 'https://i/bg.jpg' );">
      <div class="profile_header"><div class="playerAvatar profile_header_size in-game" data-miniprofile="22202">
        <div class="profile_avatar_frame"><picture><img src="https://i/frame.png"></picture></div>
        <picture><source srcset="https://i/still.jpg"><img srcset="https://i/avatar.jpg 1x"></picture></div>
        <span class="actual_persona_name">Someone</span>
        <div class="header_real_name"><bdi>Real</bdi><div class="header_location"><img class="profile_flag" src="https://i/us.gif"> Ohio </div></div>
        <div class="profile_summary">Hello <a href="https://steamcommunity.com/linkfilter/?u=x">link</a></div>
        <span class="friendPlayerLevelNum">32</span>
        <a class="favorite_badge" href="https://i/b"><div data-tooltip-html="Old<br>&#10;Since 2010"><img src="https://i/badge.png"></div>
          <div class="name">Years</div><div class="xp">100 XP</div></a></div>
      <div class="profile_in_game persona in-game"><div class="profile_in_game_header">Currently In-Game</div><div class="profile_in_game_name">Chess</div></div>
      <div class="profile_ban"> 1 VAC ban on record | <a>Info</a></div>
      <div class="profile_customization"><div class="profile_customization_header">Screens</div><div class="profile_customization_block">
        <div class="screenshot_showcase"><div class="screenshot_showcase_primary"><a href="https://i/f1"><img class="play_video_icon" src="https://i/play.png"><img src="https://i/1.jpg"></a>
          <div class="screenshot_showcase_itemname">One</div><span class="screenshot_showcase_stat" title="Up Votes">1,016</span></div>
          <div class="screenshot_showcase_smallscreenshot"><a href="https://i/f2"><img src="https://i/2.jpg"></a></div>
          <a class="screenshot_showcase_smallscreenshot screenshot_count" href="https://i/all">+ 12</a></div></div></div>
      <div class="profile_customization"><div class="profile_customization_header">Items</div><div class="profile_customization_block"><div class="item_showcase">
        <div class="item_showcase_item" style="border-color: #eb4b4b;"><a href="https://i/x"><img src="https://i/k.png"></a></div>
        <div class="item_showcase_item"><a href="https://i/y"><img src="https://i/l.png"></a></div>
        <a class="showcase_stat" href="https://i/inv"><div class="value">25</div><div class="label">Items Owned</div></a></div></div></div>
      <div class="profile_customization"><div class="profile_customization_header">New kind</div><div class="profile_customization_block"><div>Plain words</div></div></div>
      <div class="profile_customization"><div class="profile_recentgame_header"><div>Recent Activity</div><div class="recentgame_recentplaytime"><div>18 hours past 2 weeks</div></div></div>
        <div class="profile_customization_block"><div class="recent_games"><div class="recent_game">
          <div class="game_info_cap"><a href="https://i/app"><img class="game_capsule" src="https://i/cap.jpg"></a></div>
          <div class="game_info_details">26 hrs on record<br> Currently In-Game </div><div class="game_name"><a>Isaac</a></div>
          <span class="game_info_achievement_summary"><a>65 of</a> 65 / 641 Achievements</span>
          <div class="achievement_segmented_bar" style="grid-template-columns: minmax(1px, 25fr) 75fr;"></div>
        </div></div></div></div>
      <div class="profile_badges"><div class="profile_count_link"><a href="https://i/badges"><span class="count_link_label">Badges</span><span class="profile_count_link_total"> 6,506 </span></a></div>
        <div class="profile_badges_badge" data-tooltip-html="A"><a href="https://i/q"><img src="https://i/q.png"></a></div></div>
      <div class="profile_topfriends"><div class="friendBlock persona online" data-miniprofile="5"><a href="https://i/fr"></a><div class="playerAvatar"><img src="https://i/fa.jpg"></div>
        <div class="friendBlockContent">Pal<br><span class="friendSmallText">Online</span></div><span class="friendPlayerLevelNum">7</span></div></div>
      <div class="commentthread_area"><span id="c_totalcount">1,234</span><div class="commentthread_comment" id="comment_42">
        <div class="commentthread_comment_avatar playerAvatar online"><a data-miniprofile="6"><img src="https://i/ca.jpg"></a></div>
        <a class="commentthread_author_link" href="https://i/au"><bdi>Writer</bdi></a><div class="commentthread_comment_timestamp" data-timestamp="1696991831">x</div>
        <div class="commentthread_comment_text">Nice</div></div></div>
      </div></body></html>"#;

    #[test]
    fn reads_replays_and_guides() {
        let html = Html::parse_fragment(
            r##"<div><style>.replay_background_gradient_2026 {
              background: linear-gradient(-23deg, #193B12 0%, #26561A 32%, #26561A 52%); }</style>
            <div class="profile_customization"><a href="https://store.steampowered.com/yearinreview/1/2026">
            <div class="replay replay_background_gradient_2026">
              <div class="background_ctn"><img src="https://x.steamstatic.com/w.jpg"></div>
              <div class="games_played_ctn"><div class="big_stat">129</div>
                <div class="games_played_text"><div class="games_played_title">Games Played</div></div></div>
              <div class="stat_ctn"><div class="mid_stat">2,726</div> Sessions </div>
              <div class="most_played_app"><img src="https://x.steamstatic.com/a.jpg">
                <div class="most_played_percent">19%</div></div>
            </div></a>
            <div class="myguide_showcase_item_ctn"><a href="https://steamcommunity.com/g/1">
              <img src="https://x.steamstatic.com/g.jpg">
              <div class="workshop_showcase_mini_app"><img src="https://x.steamstatic.com/i.jpg"></div>
              <div class="guide_showcase_title">How to</div>
              <div class="guide_showcase_author">By Me</div></a></div>
            </div></div>"##,
        );
        let mut out = Vec::new();
        let el = one(html.root_element(), ".profile_customization").unwrap();
        blocks(el, &mut out, 0);
        let Block::Replay(r) = &out[0] else {
            panic!("{out:?}")
        };
        assert_eq!(r.colors[1], [0x26, 0x56, 0x1a, 0xff]);
        assert_eq!(r.numbers[0], ("129".into(), "Games Played".into()));
        assert_eq!(r.numbers[1], ("2,726".into(), "Sessions".into()));
        assert_eq!(r.games.len(), 1);
        assert!(r.url.as_deref().unwrap().ends_with("/2026"));
        let Block::Guides(g) = &out[1] else {
            panic!("{out:?}")
        };
        assert_eq!(g[0].picture.title, "How to");
        assert_eq!(plain(&g[0].authors).trim(), "By Me");
        assert!(g[0].app.is_some());
    }

    #[test]
    fn reads_a_profile() {
        let p = parse(PAGE).unwrap();
        assert_eq!(p.steam_id, SteamId::individual(22202));
        assert_eq!((p.name.as_str(), p.real_name.as_str()), ("Someone", "Real"));
        assert_eq!(p.location, "Ohio");
        assert_eq!(p.avatar, "https://i/avatar.jpg");
        assert_eq!(p.avatar_frame.as_deref(), Some("https://i/frame.png"));
        let bg = p.background.unwrap();
        assert_eq!((bg.src.as_str(), bg.moving), ("https://i/bg.jpg", false));
        assert_eq!(p.level, Some(32));
        let badge = p.badge.unwrap();
        assert_eq!(
            (badge.name.as_str(), badge.about.as_str()),
            ("Years", "Old\nSince 2010")
        );
        assert_eq!((p.presence, p.game.as_str()), (Presence::InGame, "Chess"));
        assert_eq!(p.bans, ["1 VAC ban on record"]);
        assert_eq!(p.counts[0].total, "6,506");
        assert_eq!(p.counts[0].previews[0].title, "A");
        assert_eq!(
            (p.friends[0].name.as_str(), p.friends[0].level),
            ("Pal", Some(7))
        );
        let c = p.comments.unwrap();
        assert_eq!(
            (c.total, c.list[0].id.as_str(), c.list[0].time),
            (1234, "42", 1_696_991_831)
        );
        assert_eq!(c.list[0].avatar, "https://i/ca.jpg");
    }

    #[test]
    fn a_moving_background_shows_its_poster() {
        let html = PAGE.replace(
            r#"has_profile_background" style="background-image: url( 'https://i/bg.jpg' );">"#,
            r#"has_profile_background full_width_background" style=""><div class="profile_animated_background">
               <video poster="https://i/first.jpg"><source src="https://i/film.webm"></video></div>"#,
        );
        assert_ne!(html, PAGE);
        assert_eq!(
            parse(&html).unwrap().background,
            Some(Backdrop {
                src: "https://i/first.jpg".into(),
                full_width: true,
                moving: true
            })
        );
    }

    #[test]
    fn boxes_and_owners_are_kept() {
        let html = r#"<div class="profile_header"></div>
          <div class="profile_customization"><div class="profile_customization_header">Favorite Group</div><div class="profile_customization_block">
            <div class="showcase_content_bg"><div class="favoritegroup_showcase_group"><img src="https://i/g.jpg">
              <div class="favoritegroup_namerow"><a class="favoritegroup_name">Pals</a> - Public Group</div>
              <div class="favoritegroup_stats"><div class="showcase_stat"><div class="value">9</div><div class="label">Members</div></div></div></div></div></div></div>
          <div class="profile_customization myart"><div class="profile_customization_header">Artwork</div><div class="profile_customization_block">
            <div class="screenshot_showcase"><div class="screenshot_showcase_primary single"><img src="https://i/a.jpg"></div></div></div></div>
          <div class="profile_customization"><div class="profile_customization_header">Workshop</div>
            <div class="myworkshop_showcase_header"><img src="https://i/me.jpg"><a class="myworkshop_playerName">Mine</a></div>
            <div class="profile_customization_block"><div class="workshop_showcase_multiitem"><img src="https://i/tall.gif"></div></div></div>"#;
        let s = parse(html).unwrap().showcases;
        let Block::Boxed(inner) = &s[0].blocks[0] else {
            panic!("{:?}", s[0])
        };
        assert!(matches!(&inner[0], Block::Group { name, kind, stats, .. }
            if name == "Pals" && kind == "Public Group" && stats[0].0 == "9"));
        assert_eq!(s[1].title, "");
        assert!(matches!(
            &s[1].blocks[0],
            Block::Gallery { single: true, .. }
        ));
        assert!(matches!(&s[2].blocks[0], Block::Owner { name, .. } if name == "Mine"));
        assert!(matches!(&s[2].blocks[1], Block::Grid(GridKind::Square, _)));
    }

    #[test]
    fn reads_showcases() {
        let s = parse(PAGE).unwrap().showcases;
        assert_eq!(s.len(), 4);
        let Block::Gallery {
            main: Some(m),
            small,
            more,
            ..
        } = &s[0].blocks[0]
        else {
            panic!("{:?}", s[0])
        };
        assert_eq!(
            (m.src.as_str(), m.video, m.votes),
            ("https://i/1.jpg", true, 1016)
        );
        assert_eq!(small.len(), 1);
        assert_eq!(more.as_ref().unwrap().0, "+ 12");
        let Block::Grid(GridKind::Item, items) = &s[1].blocks[0] else {
            panic!("{:?}", s[1])
        };
        assert_eq!((items.len(), items[0].border), (2, Some(0xeb4b4b)));
        assert!(matches!(&s[1].blocks[1], Block::Stats(v) if v[0].0 == "25"));
        assert!(matches!(&s[2].blocks[0], Block::Text(t) if plain(t) == "Plain words"));
        assert_eq!(s[3].title, "Recent Activity");
        assert_eq!(s[3].note, "18 hours past 2 weeks");
        let Block::Boxed(inner) = &s[3].blocks[0] else {
            panic!("{:?}", s[3])
        };
        let Block::Game(g) = &inner[0] else {
            panic!("{inner:?}")
        };
        assert_eq!(g.details, ["26 hrs on record", "Currently In-Game"]);
        assert!((g.achievements.as_ref().unwrap().1 - 0.25).abs() < 1e-6);
    }

    #[test]
    fn reports_missing_profiles() {
        let e = parse(
            r#"<div id="message"><h1>Sorry!</h1><h3>The specified profile could not be found.</h3></div>"#,
        );
        assert_eq!(
            e.unwrap_err().to_string(),
            "The specified profile could not be found."
        );
    }

    #[test]
    fn reads_an_inventory() {
        let apps = parse_inventory_apps(
            r#"<script>var g_rgAppContextData = {"440":{"appid":440,"name":"TF2","icon":"https://i/t.jpg","asset_count":3,
              "rgContexts":{"2":{"asset_count":3,"id":"2","name":"Backpack"}}},"1":{"name":"Empty","asset_count":0,"rgContexts":[]}};
              var x = 1;</script>"#,
        )
        .unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].contexts[0], ("2".into(), "Backpack".into(), 3));
        let items = parse_items(
            br#"{"assets":[{"assetid":"9","classid":"1","instanceid":"0","amount":"2"}],
              "descriptions":[{"classid":"1","instanceid":"0","icon_url":"abc","name":"Hat","type":"Level 1","name_color":"7D6D00",
               "tradable":1,"marketable":0,"market_hash_name":"Hat","descriptions":[{"value":"Warm"}]}],
              "total_inventory_count":30,"more_items":1,"last_assetid":"9"}"#,
        )
        .unwrap();
        assert_eq!((items.total, items.next.as_deref()), (30, Some("9")));
        assert_eq!(
            (items.list[0].amount, items.list[0].color),
            (2, Some(0x7d6d00))
        );
        assert!(items.list[0].tradable && !items.list[0].marketable);
        assert!(parse_items(b"null").is_err());
    }

    #[test]
    fn comment_replies() {
        let ok = parse_comments(
            br#"{"success":true,"start":6,"total_count":"8","comments_html":"<div class=\"commentthread_comment\" id=\"comment_1\"><div class=\"commentthread_comment_text\">a<br>b</div></div>"}"#,
        )
        .unwrap();
        assert_eq!((ok.total, ok.start, ok.list.len()), (8, 6, 1));
        let bad = parse_comments(br#"{"success":false,"error":"Too often."}"#).unwrap_err();
        assert_eq!(bad.to_string(), "Too often.");
    }
}
