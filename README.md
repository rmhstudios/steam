# STEArMh

A fast, native, open-source desktop client for the Steam® network, written in Rust.
It runs on Windows, macOS and Linux.

> **STEArMh is an independent project. It is not affiliated with, endorsed by,
> or sponsored by Valve Corporation.** Steam and the Steam logo are trademarks
> of Valve Corporation. STEArMh ships no Valve code, logos or fonts.

STEArMh talks to the same public Steam servers as the official client: the CM
network over TLS WebSockets, the Steam Web API and the SteamPipe content CDN.
Game installs use the standard Steam library layout
(`steamapps/common`, `appmanifest_*.acf`), so the official client recognises
games that STEArMh downloads, and STEArMh recognises the official client's.

## Features

- **Sign in.** Account name and password with Steam Guard (email code,
  authenticator code or mobile approval), or by QR code from the Steam mobile
  app. "Remember me" keeps only the refresh token, stored in the OS keychain.
  Your password is RSA-encrypted for Steam and never written to disk.
- **Store.** Like the official client, the Store tab is the real Steam store,
  shown in an embedded system webview (WebView2, WKWebView or WebKitGTK).
  Everything the website does works there: infinite-scrolling search, the
  discovery queue, wishlist, reviews and checkout. STEArMh signs the page in
  with a short-lived web token from your session. It hides the website's own
  header, opens `steam://` links in the client, and opens any page outside
  Valve's domains in your browser. If no webview is available, a native store
  (front page, search and app pages) is used instead.
- **Library.** Your owned games with playtime and artwork, a filter, installed
  and not-installed views, and a game page with Play, Install, Update and
  Resume. Right-click a game to add it to your favorites or your own
  collections. Games install into Steam's own library when there is one, or
  where Steam would put it. The library also includes Properties (launch options, verify files, browse
  local files, uninstall) and other Steam library folders it finds.
- **Steamworks games.** Achievements, multiplayer and Steam DRM need a Steam
  client running on the same machine. If you have such a game installed,
  STEArMh starts the official client out of sight when it opens (no windows,
  only Steam's tray icon) and closes it again when you quit, unless a game is
  still running. The client has a sign-in of its own, so the first time you
  play, its window opens once. Tick "Remember me" and use the account that
  owns the games; the window then closes and stays hidden. On Linux, use the
  native package: Flatpak and Snap copies cannot serve games outside their
  sandbox.
- **Windows games on a Mac.** On Apple silicon, a game without a Mac version
  (or with only a 32-bit one, which macOS no longer runs) installs its Windows
  version and plays through [Arak](https://github.com/rmhstudios/arak): Wine
  with DXMT, D3DMetal or DXVK, chosen per game. Press Install and Play as
  usual. The first time, STEArMh downloads Arak, Rosetta 2 and the engine
  (about 450 MB), and the Windows Steam client asks you to sign in once. An
  installed Arak app is used if you have one, along with its games. Games
  whose anti-cheat refuses to run on a Mac are turned down before the
  download. Needs macOS 14 or later.
- **Downloads.** Parallel chunk downloads from SteamPipe. Every chunk is
  AES-decrypted, LZMA/Zstd-decompressed and SHA-1-verified. Downloads resume
  and support verify and update.
- **Friends & Chat.** Your friends list with presence and in-game status,
  friend requests, adding and removing friends, one-to-one chat with history
  and typing indicators, and your own online status and name.
- **Community.** A native community home: the feed of screenshots, artwork,
  videos, Workshop items, guides and reviews, popular hubs, and search for hubs
  and people. Hubs, discussions, Workshop and the market open in the same
  embedded webview as the store.
- **Profile.** Native Steam profiles, yours and everyone's: showcases, comments,
  badges, games, friends, groups, shared files, reviews and inventory. Editing,
  trading and selling happen on Steam's own pages.
- **Offline mode** with your installed games.

See [docs/PARITY.md](docs/PARITY.md) for where STEArMh stands against the
official client, and what is still missing.

## Skins

Pick a skin in **Settings → Interface → Skin**. It applies immediately and is
remembered.

| Skin | Look |
| --- | --- |
| **Steam** (default) | The current Steam client and store design (the "v7" store). Colours, sizes and weights are taken from Steam's public stylesheets. |
| **RMH Studios** | After [rmhstudios.com](https://rmhstudios.com): warm paper with a dotted grid, floating white cards with soft shadows, pill buttons and a burnt-orange accent. |
| **Apple Style** | After Apple's website: white and light grey, large rounded cards, pill buttons, blue links and soft shadows. |
| **Frutiger Aero** | Windows 7-era glass: a sky backdrop with bubbles and a green hill, translucent panels, glossy buttons and a smoked-glass taskbar. |

The embedded Steam pages follow the skin too: their backgrounds, links,
buttons and fonts are retinted, while game artwork is left untouched.

### Fonts

Each skin prefers a typeface that cannot be redistributed, and bundles a
free fallback (all under the SIL Open Font License; see
`crates/stearmh-app/assets/fonts/`):

| Skin | Preferred, if installed | Bundled fallback |
| --- | --- | --- |
| Steam | Motiva Sans | Lato |
| RMH Studios | PP Neue Montreal | Inter (subset to Latin, Greek and Cyrillic) |
| Apple Style | SF Pro (included with macOS) | Inter |
| Frutiger Aero | Segoe UI (included with Windows) | Selawik, Microsoft's open Segoe UI stand-in |

At start-up a background thread looks for the preferred typefaces among your
system fonts, or in a folder named by `STEARMH_FONT_DIR`, and uses them if
found. Nothing is downloaded. The Steam client keeps its own copy of Motiva
Sans inside an encrypted file, which STEArMh does not unpack.

## Download

Every commit to `main` publishes a build on the
[Releases](https://github.com/rmhstudios/steam/releases) page:

| Platform | File |
| --- | --- |
| Windows x64 / ARM64 | `stearmh-<version>-windows-*.zip` |
| macOS, Apple Silicon (M1 or newer) | `stearmh-<version>-macos-apple-silicon.zip` |
| Linux x64 / ARM64 | `stearmh-<version>-linux-*.tar.gz` |

Each release includes `SHA256SUMS`, and every file carries a GitHub build
provenance attestation:

```bash
gh attestation verify stearmh-*.zip --repo rmhstudios/steam
```

Intel Macs are not supported.

The macOS builds are ad-hoc signed, not notarized. After unzipping, run this
once:

```bash
xattr -dr com.apple.quarantine STEArMh.app
```

On Linux, to add STEArMh and its icon to your app menu, put `stearmh` on your
`PATH` and run this in the unpacked folder:

```bash
install -Dm644 -t ~/.local/share/applications io.github.rmhstudios.stearmh.desktop
install -Dm644 -t ~/.local/share/icons/hicolor/scalable/apps io.github.rmhstudios.stearmh.svg
```

## Building from source

You need Rust 1.95 or newer. `protoc` is vendored, so nothing else is needed
on Windows or macOS.

```bash
cargo build --release
```

On Linux, the embedded store needs the WebKitGTK headers:

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev
```

The running app needs `libwebkit2gtk-4.1-0`, `libxkbcommon-x11` and Vulkan or
OpenGL drivers. WebKitGTK can only be embedded in X11 windows, so STEArMh runs
through XWayland on Wayland desktops.

The binary is `target/release/stearmh`.

### Runtime options

| Option | Effect |
| --- | --- |
| `<Steam address>` | Open this page, for example `stearmh https://steamcommunity.com/id/<name>`. `steam://openurl/` addresses work too |
| `--offline` | Start without signing in, using installed games only |
| `STEARMH_RENDERER=glow` | Use OpenGL instead of wgpu (for old GPUs or VMs) |
| `STEARMH_SKIN=steam\|rmh\|aero\|apple` | Use a skin for this run without changing settings |
| `STEARMH_FONT_DIR=/path` | A folder with Motiva Sans, PP Neue Montreal or Segoe UI font files |
| `STEARMH_WAYLAND=1` | Linux: use native Wayland. The store and community then use the native pages |
| `RUST_LOG=stearmh_app=debug,stearmh_steam=debug` | Verbose logging |
| `HTTPS_PROXY` / `NO_PROXY` | Honoured for all connections |

## Workspace layout

| Crate | Purpose |
| --- | --- |
| `stearmh-proto` | Protobuf messages generated from SteamDatabase/Protobufs |
| `stearmh-vdf` | Text and binary KeyValues (VDF) parser and writer |
| `stearmh-steam` | Steam protocol: CM connection, authentication, PICS, friends, store API, SteamPipe downloads |
| `stearmh-library` | Steam-compatible library folders, app manifests, settings, launching, running the official client and Arak |
| `stearmh-app` | The desktop app (egui / eframe) |

The `stearmh-steam` crate has runnable examples:

```bash
cargo run -p stearmh-steam --example anonymous
cargo run -p stearmh-steam --example download -- 1007 ./out
```

## Security

- TLS everywhere, through rustls with the aws-lc-rs provider, preferring the
  post-quantum hybrid key exchange (X25519MLKEM768). Certificates are checked
  against the operating system's trust store.
- All Rust code has `unsafe_code = "forbid"`.
- Download paths are sanitised: traversal, absolute paths and escaping
  symlinks are rejected. Every downloaded byte is hash-verified.
- Secrets (refresh tokens) live only in the OS keychain.

To report a vulnerability, see [SECURITY.md](SECURITY.md).

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE),
at your option. The vendored protobuf definitions are public domain
(`crates/stearmh-proto/proto/LICENSE-protobufs`). The bundled Lato font is
under the SIL Open Font License 1.1.
