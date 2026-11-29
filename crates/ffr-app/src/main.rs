//! Fast File Recovery: CLI flags, self-install dispatch, elevation and the GUI.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod branding;
mod elevate;
mod install;
mod paths;
mod platform_window;
mod preview;
mod screens;
mod settings;
mod shell;
mod theme;
mod updater;
mod widgets;

use branding::{APP_NAME, VERSION};
use std::process::ExitCode;

const USAGE: &str =
    "Usage: fast-file-recovery [--version] [--here] [--portable] [--uninstall [--delete-data]]

  --version              print the version and exit
  --here                 run without installing or asking to install
  --portable             keep data next to the program and never offer to install
  --uninstall            remove the installed copy (keeps settings and saved scans)
  --delete-data          with --uninstall, also delete settings, saved scans and logs";

fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    use tracing_subscriber::EnvFilter;
    let dir = paths::logs_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let appender = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("ffr")
        .filename_suffix("log")
        .max_log_files(7)
        .build(&dir)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .try_init()
        .ok()?;
    elevate::give_to_original_user(&dir);
    Some(guard)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    if has("--version") || has("-V") {
        platform_window::attach_console();
        println!("{APP_NAME} {VERSION}");
        return ExitCode::SUCCESS;
    }
    if has("--help") || has("-h") {
        platform_window::attach_console();
        println!("{APP_NAME} {VERSION} — {}\n\n{USAGE}", branding::MADE_BY);
        return ExitCode::SUCCESS;
    }
    if has("--uninstall") {
        platform_window::attach_console();
        return match install::uninstall(has("--delete-data")) {
            Ok(msg) => {
                println!("{msg}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(unknown) = args.iter().find(|a| {
        a.starts_with('-') && !["--here", "--elevated", "--portable"].contains(&a.as_str())
    }) {
        platform_window::attach_console();
        eprintln!("unknown option {unknown}\n\n{USAGE}");
        return ExitCode::from(2);
    }
    elevate::set_elevated_flag(has("--elevated"));
    if has("--portable") {
        std::env::set_var("FFR_PORTABLE", "1");
    }
    // The elevated copy on Linux/macOS (and anything run as root there) never installs, updates
    // or moves files. Windows always runs as administrator, so that alone doesn't count.
    let may_install = !elevate::is_elevated_instance() && !(cfg!(unix) && elevate::is_elevated());
    let startup = install::on_startup(has("--here"), may_install);
    let _log = init_logging();
    tracing::info!("{APP_NAME} {VERSION} starting ({})", branding::os_arch());
    tracing::info!("data folder: {}", paths::data_dir().display());
    let settings = settings::Settings::load();

    run_window(settings, startup);
    ExitCode::SUCCESS
}

fn run_window(settings: settings::Settings, startup: install::StartupOffer) {
    use gpui::{
        point, prelude::*, px, size, App, Application, Bounds, TitlebarOptions, WindowBounds,
        WindowOptions,
    };
    use std::borrow::Cow;
    Application::new()
        .with_assets(widgets::Assets)
        .run(move |cx: &mut App| {
            let _ = cx.text_system().add_fonts(vec![
                Cow::Borrowed(include_bytes!("../../../assets/fonts/Inter-Regular.ttf").as_slice()),
                Cow::Borrowed(
                    include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf").as_slice(),
                ),
                Cow::Borrowed(
                    include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf").as_slice(),
                ),
            ]);
            let bounds = match settings
                .window
                .filter(|w| w.w >= 960.0 && w.h >= 640.0 && w.x > -2000.0 && w.y > -2000.0)
            {
                Some(w) => Bounds {
                    origin: point(px(w.x), px(w.y)),
                    size: size(px(w.w), px(w.h)),
                },
                None => Bounds::centered(None, size(px(1200.), px(780.)), cx),
            };
            let opened = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    // (the system's own title bar: full-size minimise / maximise / close, snap layouts on Windows 11)
                    titlebar: Some(TitlebarOptions {
                        title: Some(APP_NAME.into()),
                        ..Default::default()
                    }),
                    window_min_size: Some(size(px(960.), px(640.))),
                    app_id: Some(branding::APP_ID.into()),
                    ..Default::default()
                },
                |window, cx| {
                    platform_window::set_window_icons(window);
                    let view = cx
                        .new(|cx| app::FfrApp::new(settings.clone(), startup.clone(), window, cx));
                    let v = view.clone();
                    window.on_window_should_close(cx, move |window, cx| {
                        v.update(cx, |app, _| app.remember_window(window));
                        true
                    });
                    view
                },
            );
            match opened {
                Ok(_) => {
                    cx.on_window_closed(|cx| cx.quit()).detach();
                    cx.activate(true);
                }
                Err(e) => {
                    tracing::error!("could not start the window: {e}");
                    platform_window::attach_console();
                    eprintln!("Fast File Recovery could not open its window: {e}");
                    cx.quit();
                }
            }
        });
}
