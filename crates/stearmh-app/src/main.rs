//! STEArMh: a fast, native, open-source desktop client for the Steam network.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backend;
mod credentials;
mod fonts;
mod images;
mod theme;
mod views;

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

    let options = eframe::NativeOptions {
        renderer,
        viewport: egui::ViewportBuilder::default()
            .with_title("STEArMh")
            .with_app_id("io.github.rmhstudios.stearmh")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "STEArMh",
        options,
        Box::new(move |cc| Ok(Box::new(app::StearmhApp::new(cc, handle, offline)))),
    );
    runtime.shutdown_timeout(std::time::Duration::from_secs(2));
    result
}
