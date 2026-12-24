//! STEArMh: a fast, native, open-source desktop client for the Steam network.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod art;
mod backend;
mod credentials;
mod fonts;
mod icons;
mod images;
mod links;
mod theme;
mod views;
mod webview;
mod windows_games;

use eframe::egui;

fn main() -> eframe::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new("warn,stearmh_app=info,stearmh_steam=info")
            }),
        )
        .init();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(4)
        .thread_name("stearmh-io")
        .build()
        .expect("failed to start async runtime");
    let handle = runtime.handle().clone();

    // `STEARMH_RENDERER=glow` selects the OpenGL renderer for systems without Vulkan/Metal/DX12.
    let renderer = match std::env::var("STEARMH_RENDERER").as_deref() {
        Ok("glow" | "gl" | "opengl") => eframe::Renderer::Glow,
        _ => eframe::Renderer::Wgpu,
    };
    let offline = std::env::args().any(|a| a == "--offline");
    // `stearmh <Steam address>` opens that page.
    let page = std::env::args()
        .skip(1)
        .map(|a| a.trim_start_matches("steam://openurl/").to_owned())
        .find(|a| links::target(a).is_some());

    let options = eframe::NativeOptions {
        renderer,
        event_loop_builder: event_loop_hook(),
        viewport: egui::ViewportBuilder::default()
            .with_title("STEArMh")
            .with_app_id("io.github.rmhstudios.stearmh")
            .with_icon(app_icon())
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "STEArMh",
        options,
        Box::new(move |cc| {
            let mut app = app::StearmhApp::new(cc, handle, offline);
            if let Some(url) = page {
                app.open_url(&cc.egui_ctx, &url);
            }
            Ok(Box::new(app))
        }),
    );
    runtime.shutdown_timeout(std::time::Duration::from_secs(2));
    result
}

/// The window, taskbar and Dock icon. The macOS one has the margin that Apple's
/// icon grid asks for.
fn app_icon() -> egui::IconData {
    #[cfg(target_os = "macos")]
    let png = include_bytes!("../assets/icon/stearmh-macos.png");
    #[cfg(not(target_os = "macos"))]
    let png = include_bytes!("../assets/icon/stearmh.png");
    eframe::icon_data::from_png_bytes(png).expect("the built-in icon is a valid PNG")
}

/// On Linux the embedded store is an X11 child window, so the app runs on X11
/// (XWayland under Wayland), as the official client does. `STEARMH_WAYLAND=1`
/// keeps native Wayland; the store then uses STEArMh's built-in pages.
#[cfg(target_os = "linux")]
fn event_loop_hook() -> Option<eframe::EventLoopBuilderHook> {
    if std::env::var_os("STEARMH_WAYLAND").is_some() {
        return None;
    }
    Some(Box::new(|builder| {
        use winit::platform::x11::EventLoopBuilderExtX11 as _;
        builder.with_x11();
    }))
}

#[cfg(not(target_os = "linux"))]
fn event_loop_hook() -> Option<eframe::EventLoopBuilderHook> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn app_icon_decodes() {
        let icon = super::app_icon();
        assert_eq!(icon.width, icon.height);
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
        // Rounded corners stay clear, the tile itself is solid.
        assert_eq!(icon.rgba[3], 0);
        let middle = ((icon.height / 2 * icon.width + icon.width / 2) * 4 + 3) as usize;
        assert_eq!(icon.rgba[middle], 255);
    }
}
