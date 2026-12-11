//! Blitzbild – der schnelle Kontaktbogen.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    #[cfg(windows)]
    blitzbild_imaging::set_fallback_decoder(blitzbild_platform::wic::decode);
    #[cfg(target_os = "macos")]
    blitzbild_imaging::set_fallback_decoder(blitzbild_platform::imageio::decode);
    let mut args = std::env::args().skip(1);
    let mut folder: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        if a == "--folder" {
            folder = args.next().map(PathBuf::from);
        } else if folder.is_none() && !a.starts_with("--") {
            folder = Some(PathBuf::from(a));
        }
    }
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Blitzbild")
        .with_inner_size([1120.0, 740.0])
        .with_min_inner_size([430.0, 320.0])
        .with_app_id("blitzbild");
    if let Some(icon) = blitzbild_ui::icon_data() {
        viewport = viewport.with_icon(icon);
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(feature = "glow")]
    {
        options.renderer = eframe::Renderer::Glow;
    }
    eframe::run_native(
        "Blitzbild",
        options,
        Box::new(move |cc| Ok(Box::new(blitzbild_ui::BlitzbildApp::new(cc, folder)))),
    )
}
