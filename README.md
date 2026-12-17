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
  Resume. It also includes Properties (launch options, verify files, browse
  local files, uninstall) and other Steam library folders it finds.
- **Downloads.** Parallel chunk downloads from SteamPipe. Every chunk is
  AES-decrypted, LZMA/Zstd-decompressed and SHA-1-verified. Downloads resume
  and support verify and update.
- **Friends & Chat.** Your friends list with presence and in-game status,
  friend requests, adding and removing friends, one-to-one chat with history
  and typing indicators, and your own online status and name.
- **Community / Profile.** The real Steam Community (activity, Workshop,
  discussions, guides, market, profiles) in the same embedded webview, with a
  native fallback for friend activity and your profile summary.
- **Offline mode** with your installed games.

See [docs/PARITY.md](docs/PARITY.md) for where STEArMh stands against the
official client, and what is still missing.

## Look and feel

The UI follows the current Steam client and store design (the "v7" store).
Colours, sizes and weights are taken from Steam's public stylesheets.

Steam uses **Motiva Sans**, a commercial typeface licensed to Valve, so it
cannot be redistributed here. STEArMh handles this in two steps:

1. It bundles **Lato** (SIL Open Font License; see
   `crates/stearmh-app/assets/fonts/LICENSE-Lato-OFL.txt`), which has very
   similar proportions.
2. At start-up a background thread looks for a licensed copy of Motiva Sans
   that you have installed as a system font, or in a folder named by
   `STEARMH_FONT_DIR`, and uses it if found. Nothing is downloaded. The Steam
   client keeps its own copy inside an encrypted file, which STEArMh does not
   unpack.

## Download

Every commit to `main` publishes a build on the
[Releases](https://github.com/rmhstudios/steam/releases) page:

| Platform | File |
| --- | --- |
| Windows x64 / ARM64 | `stearmh-<version>-windows-*.zip` |
| macOS (Apple Silicon + Intel) | `stearmh-<version>-macos-universal.zip` |
| Linux x64 / ARM64 | `stearmh-<version>-linux-*.tar.gz` |

Each release includes `SHA256SUMS`, and every file carries a GitHub build
provenance attestation:

```bash
gh attestation verify stearmh-*.zip --repo rmhstudios/steam
```

The macOS build is ad-hoc signed, not notarized. After unzipping, run this
once:

```bash
xattr -dr com.apple.quarantine STEArMh.app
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
| `--offline` | Start without signing in, using installed games only |
| `STEARMH_RENDERER=glow` | Use OpenGL instead of wgpu (for old GPUs or VMs) |
| `STEARMH_FONT_DIR=/path` | A folder containing `MotivaSans-*.ttf` |
| `STEARMH_WAYLAND=1` | Linux: use native Wayland. The store and community then use the native pages |
| `RUST_LOG=stearmh_app=debug,stearmh_steam=debug` | Verbose logging |
| `HTTPS_PROXY` / `NO_PROXY` | Honoured for all connections |

## Workspace layout

| Crate | Purpose |
| --- | --- |
| `stearmh-proto` | Protobuf messages generated from SteamDatabase/Protobufs |
| `stearmh-vdf` | Text and binary KeyValues (VDF) parser and writer |
| `stearmh-steam` | Steam protocol: CM connection, authentication, PICS, friends, store API, SteamPipe downloads |
| `stearmh-library` | Steam-compatible library folders, app manifests, settings, launching |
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
