# Feature parity with the official Steam client

The goal is full parity. This page tracks where STEArMh is today. Status:
**Done** works end to end; **Partial** is usable but incomplete; **Planned**
is not started.

## Account

| Feature | Status | Notes |
| --- | --- | --- |
| Password sign-in with Steam Guard (email, authenticator, mobile approval) | Done | |
| QR sign-in | Done | |
| Remember me / token refresh | Done | Refresh token kept in the OS keychain |
| Multiple saved accounts / account switcher | Partial | Change Account signs out; no quick switcher yet |
| Offline mode | Done | |
| Steam Guard mobile authenticator (generate codes) | Planned | |
| Family View / Steam Families | Planned | |

## Store

| Feature | Status | Notes |
| --- | --- | --- |
| Front page, infinite-scroll search, app pages | Done | Embedded Steam store, as in the official client; native fallback |
| Add free games | Done | |
| Purchasing, cart, wallet, gifting | Done | Embedded checkout, signed in with a web token |
| Wishlist, follow, ignore | Done | Embedded store |
| Discovery queue, recommendations | Done | Embedded store |
| Reviews (read and write) | Done | Embedded store |
| DLC and bundle pages | Done | Embedded store |
| Points Shop, Labs, News | Done | Embedded store |
| `steam://` links from web pages | Partial | install, run, store and openurl links; others show a notice |

## Library

| Feature | Status | Notes |
| --- | --- | --- |
| Owned games, playtime, artwork | Done | |
| Install, update, resume, verify, uninstall | Done | SteamPipe; Steam-compatible layout; installs into Steam's own library by default |
| Multiple library folders | Partial | Reads the official client's folders; adding new folders comes from settings |
| Launch native games | Done | Launch options, SteamAppId environment |
| Launch Windows games on Linux/macOS (Proton/Wine) | Partial | macOS on Apple silicon, through [Arak](https://github.com/rmhstudios/arak), which runs as a separate program. Launch options set in STEArMh do not apply to these games yet. Linux is planned |
| Game pages | Partial | Hero art, play bar, achievements, friends who play, news and links, laid out like Steam's; no DLC, screenshots or trading card sections yet |
| Favorites, collections, hidden games | Partial | Right-click a game; kept on this computer, not synced with Steam. No dynamic collections |
| Right-click menus | Done | Games, friends, profiles |
| Beta branches, DLC management | Planned | |
| Download scheduling, bandwidth limit | Planned | |
| Steam Cloud saves | Planned | |
| Achievements and stats UI | Partial | Progress on the game page |
| Workshop browsing and subscribing | Partial | Embedded Workshop pages; subscribed items are not downloaded yet |
| Non-Steam games | Planned | |
| Screenshots manager | Planned | |
| Move install folder | Planned | |

## Social

| Feature | Status | Notes |
| --- | --- | --- |
| Friends list, presence, rich presence game | Done | |
| Requests, add or remove friends | Done | |
| One-to-one chat, history, typing indicator | Done | |
| Group chats and chat rooms | Planned | |
| Voice chat | Planned | |
| Community home (feed by type, popular hubs, hub and people search) | Done | Native |
| Profiles: header, showcases, comments, friends, groups, badges, games, screenshots, artwork, videos, Workshop items, guides, reviews, inventory | Done | Native, with the owner's theme and background; moving backgrounds show their first picture |
| Game hubs, single screenshots and guides, discussions, Workshop, trading, market | Done | Embedded Steam Community |
| Activity feed, profile editing | Done | Embedded Steam Community |
| Notifications centre | Planned | |
| Broadcasts | Planned | |

## In-game and devices

| Feature | Status | Notes |
| --- | --- | --- |
| Steam overlay | Planned | Needs injection into game processes; may stay out of scope |
| Steamworks API for games (`steamclient` service) | Partial | Provided by the installed official client, which STEArMh runs out of sight (no windows, tray icon only) for games that need it. STEArMh has no service of its own yet |
| Big Picture mode | Planned | |
| Remote Play / Remote Play Together | Planned | |
| Steam Input | Planned | |
| VR | Planned | |

## Look and feel

| Item | Status | Notes |
| --- | --- | --- |
| Colours, sizes and weights from Steam's stylesheets | Done | Taken from the live v7 store CSS |
| Motiva Sans typeface | Partial | Used if a licensed copy is installed; otherwise bundled OFL Lato. Steam's own copy is encrypted and is not unpacked |
| Skins (beyond the official client) | Done | Steam, RMH Studios, Frutiger Aero and Apple Style, switchable live; web pages retinted to match |
| Menus, dropdowns and page transitions | Done | Short and per skin; can be turned off |
| Icons | Done | Drawn by STEArMh; Valve's icons are not redistributable |
| Text in every script | Done | Uses the system's fonts for scripts the skin's font lacks |
| Localization | Planned | English UI; store content follows the settings language |
