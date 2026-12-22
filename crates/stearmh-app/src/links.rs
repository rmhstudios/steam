//! Recognises Steam web addresses that have a native page in STEArMh.

use crate::app::ProfileSection;

/// Where a Steam address leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    StoreHome,
    StoreApp(u32),
    /// Any other store page.
    StoreWeb,
    CommunityHome,
    /// `profiles/<SteamID>` or `id/<name>`, and the part of the profile.
    Profile(String, ProfileSection),
    /// Any other community page.
    CommunityWeb,
    /// Another Valve site.
    OtherSteam,
}

/// Classifies `url`, or returns `None` when it is not a Steam address.
pub fn target(url: &str) -> Option<Target> {
    if !crate::webview::is_allowed(url) {
        return None;
    }
    let parsed = url::Url::parse(url).ok()?;
    let mut parts = parsed.path_segments()?.filter(|p| !p.is_empty());
    let first = parts.next();
    let second = parts.next();
    let third = parts.next();
    Some(match parsed.host_str()? {
        "store.steampowered.com" => match (first, second) {
            (None, _) if parsed.query().is_none() => Target::StoreHome,
            (Some("app"), Some(id)) => match id.parse() {
                Ok(id) => Target::StoreApp(id),
                Err(_) => Target::StoreWeb,
            },
            _ => Target::StoreWeb,
        },
        "steamcommunity.com" => match (first, second) {
            (None, _) => Target::CommunityHome,
            (Some(kind @ ("profiles" | "id")), Some(who)) => {
                match profile_section(third, parts.next(), parsed.query()) {
                    Some(section) => Target::Profile(format!("{kind}/{who}"), section),
                    None => Target::CommunityWeb,
                }
            }
            _ => Target::CommunityWeb,
        },
        _ => Target::OtherSteam,
    })
}

fn profile_section(
    part: Option<&str>,
    rest: Option<&str>,
    query: Option<&str>,
) -> Option<ProfileSection> {
    // Deeper pages (one game's cards, one review) and filtered lists have no
    // native page.
    if rest.is_some() {
        return None;
    }
    let Some(part) = part else {
        return Some(ProfileSection::Main);
    };
    let filtered = ["tab=followedgames", "tab=wishlist", "appid="];
    if query.is_some_and(|q| filtered.iter().any(|f| q.contains(f))) {
        return None;
    }
    Some(match part {
        "home" | "myactivity" => ProfileSection::Activity,
        "games" => ProfileSection::Games,
        "friends" => ProfileSection::Friends,
        "groups" => ProfileSection::Groups,
        "screenshots" => ProfileSection::Screenshots,
        "images" => ProfileSection::Artwork,
        "videos" => ProfileSection::Videos,
        "myworkshopfiles" if query.is_some_and(|q| q.contains("section=guides")) => {
            ProfileSection::Guides
        }
        "myworkshopfiles" => ProfileSection::Workshop,
        "recommended" => ProfileSection::Reviews,
        "badges" => ProfileSection::Badges,
        "inventory" => ProfileSection::Inventory,
        "allcomments" => ProfileSection::Comments,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_addresses() {
        let t = |u| target(u);
        assert_eq!(
            t("https://store.steampowered.com/"),
            Some(Target::StoreHome)
        );
        assert_eq!(
            t("https://store.steampowered.com/app/440/Team_Fortress_2/"),
            Some(Target::StoreApp(440))
        );
        assert_eq!(
            t("https://store.steampowered.com/wishlist/"),
            Some(Target::StoreWeb)
        );
        assert_eq!(t("https://example.com/app/440"), None);
        assert_eq!(
            t("https://help.steampowered.com/"),
            Some(Target::OtherSteam)
        );
    }

    #[test]
    fn community_addresses() {
        let t = |u| target(u);
        assert_eq!(
            t("https://steamcommunity.com/"),
            Some(Target::CommunityHome)
        );
        assert_eq!(
            t("https://steamcommunity.com/id/example"),
            Some(Target::Profile("id/example".into(), ProfileSection::Main))
        );
        assert_eq!(
            t("https://steamcommunity.com/profiles/76561197960287930/badges/"),
            Some(Target::Profile(
                "profiles/76561197960287930".into(),
                ProfileSection::Badges
            ))
        );
        // One badge's own page stays on the web.
        assert_eq!(
            t("https://steamcommunity.com/id/example/badges/13"),
            Some(Target::CommunityWeb)
        );
        assert_eq!(
            t("https://steamcommunity.com/market/"),
            Some(Target::CommunityWeb)
        );
    }
}
