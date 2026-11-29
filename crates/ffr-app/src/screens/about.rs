//! About screen: identity, version, updates (with release notes) and the safety promises.

use gpui::{div, img, prelude::*, px, AnyElement, Context, FontWeight, Window};

use crate::app::FfrApp;
use crate::branding::{self, APP_NAME, LICENSE, MADE_BY, REPO_URL, TAGLINE, VERSION};
use crate::shell::page;
use crate::theme::{Palette, MONO};
use crate::updater::{UpdateState, Updater};
use crate::widgets::{
    self, banner, button, card, icon, progress_bar, section_title, small, top_bar, Icon, Kind,
};
use ffr_core::util::human_size;

/// Release notes as simple text: headings bold, bullets with a dot; no markup shown.
fn markdown(p: Palette, text: &str) -> impl IntoElement {
    let mut out = div().flex().flex_col().gap(px(3.));
    for line in text.lines().take(60) {
        let t = line.trim_end();
        let clean = |s: &str| s.replace("**", "").replace('`', "");
        if let Some(h) = t
            .strip_prefix("### ")
            .or_else(|| t.strip_prefix("## "))
            .or_else(|| t.strip_prefix("# "))
        {
            out = out.child(
                div()
                    .mt(px(4.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(clean(h)),
            );
        } else if let Some(b) = t
            .trim_start()
            .strip_prefix("- ")
            .or_else(|| t.trim_start().strip_prefix("* "))
        {
            out = out.child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(div().text_color(p.accent).child("•"))
                    .child(div().flex_1().child(clean(b))),
            );
        } else if !t.is_empty() {
            out = out.child(div().child(clean(t)));
        }
    }
    out
}

pub fn ui(app: &mut FfrApp, _window: &mut Window, cx: &mut Context<FfrApp>) -> AnyElement {
    let p = app.p;
    let icon_img = std::sync::Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png,
        branding::ICON_256.to_vec(),
    ));
    let identity = card(p).child(
        div()
            .flex()
            .items_center()
            .gap(px(18.))
            .child(img(icon_img).size(px(96.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(24.))
                            .font_weight(FontWeight::BOLD)
                            .child(APP_NAME),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(px(13.))
                            .text_color(p.muted)
                            .child(format!("Version {VERSION}")),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.accent)
                            .child(MADE_BY),
                    )
                    .child(
                        div()
                            .id("repo")
                            .text_color(p.accent)
                            .cursor_pointer()
                            .child(REPO_URL)
                            .on_click(|_, _, _| {
                                let _ = crate::app::open_path(std::path::Path::new(REPO_URL));
                            }),
                    )
                    .child(small(p, format!("{LICENSE} · {}", branding::os_arch())))
                    .when(crate::elevate::is_elevated(), |d| {
                        d.child(small(p, "Running with administrator rights"))
                    }),
            ),
    );

    let mut updates = card(p).child(section_title(p, "Updates"));
    if let Some(reason) = Updater::disabled_reason() {
        updates = updates.child(widgets::muted(p, reason));
    } else {
        let job = app.job_running();
        let busy = app.updater.busy();
        let mut row = div().flex().gap(px(8.)).child(
            button(
                "check-upd",
                p,
                Some(Icon::Refresh),
                "Check for updates",
                Kind::Secondary,
                !busy,
            )
            .when(!busy, |b| {
                b.on_click(cx.listener(|app, _, _, cx| {
                    app.updater.check_now();
                    cx.notify();
                }))
            }),
        );
        if let Some(r) = app.updater.available() {
            row = row.child(
                button(
                    "do-upd",
                    p,
                    Some(Icon::Download),
                    format!("Update to v{}", r.version),
                    Kind::Primary,
                    !job,
                )
                .when(!job, |b| {
                    b.on_click(cx.listener(|app, _, _, cx| {
                        app.updater.start_update();
                        cx.notify();
                    }))
                }),
            );
        }
        updates = updates.child(row);
        if job && app.updater.available().is_some() {
            updates = updates.child(
                div()
                    .text_color(p.warning)
                    .child("Finish or stop the current job first."),
            );
        }
        updates = match &app.updater.state {
            UpdateState::Idle => updates.child(widgets::muted(p, "Not checked yet.")),
            UpdateState::Checking => updates.child(widgets::muted(p, "Checking…")),
            UpdateState::UpToDate => updates.child(
                div()
                    .text_color(p.success)
                    .child("You have the latest version."),
            ),
            UpdateState::Available(r) => updates
                .child(
                    div()
                        .text_color(p.accent)
                        .child(format!("Version {} is available.", r.version)),
                )
                .child(
                    div()
                        .p(px(12.))
                        .rounded(px(10.))
                        .bg(p.bg)
                        .child(markdown(p, &r.notes)),
                ),
            UpdateState::Downloading { done, total } => {
                let f = if *total > 0 {
                    *done as f32 / *total as f32
                } else {
                    0.0
                };
                updates
                    .child(progress_bar(p, f, p.accent))
                    .child(widgets::mono(
                        p,
                        format!("{} / {}", human_size(*done), human_size(*total)),
                    ))
            }
            UpdateState::Verifying => updates.child(widgets::muted(p, "Verifying SHA-256…")),
            UpdateState::Applying => updates.child(widgets::muted(
                p,
                "Installing the update; the app will restart.",
            )),
            UpdateState::Error(e) => updates.child(banner(p, p.danger, Icon::Alert, e.clone())),
        };
    }

    let mut safety = card(p).child(section_title(p, "Safety and privacy"));
    for line in [
        "The source disk is opened read-only. Nothing is ever written to it.",
        "Recovered files must go to a different physical disk; the app enforces this.",
        "The disk is locked during a scan so the system can't reuse freed space.",
        "No telemetry. The network is used only to check for updates.",
    ] {
        safety = safety.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon(Icon::Check, 14., p.success))
                .child(line),
        );
    }
    if cfg!(target_os = "macos") {
        safety = safety.child(small(p, "macOS: give the app Full Disk Access (System Settings → Privacy & Security) to read external disks. Internal sealed system volumes on Apple Silicon can't be read raw; external disks and images work."));
    }
    let keys = [
        ("Ctrl+O", "open a disk image"),
        ("F5", "refresh disks"),
        ("Ctrl+F", "search results"),
        ("Ctrl+A", "select all shown"),
        ("Space", "select the focused file"),
        ("↑ ↓ / PgUp PgDn", "move through results"),
        ("Ctrl+R", "recover selected"),
        ("Esc", "close a dialog"),
    ];
    let mut shortcuts = card(p).child(section_title(p, "Keyboard"));
    for (k, v) in keys {
        shortcuts = shortcuts.child(
            div()
                .flex()
                .gap(px(10.))
                .child(
                    div()
                        .w(px(150.))
                        .font_family(MONO)
                        .text_size(px(12.5))
                        .child(k),
                )
                .child(small(p, v)),
        );
    }

    let content = div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(top_bar(p, "About", TAGLINE, div()))
        .child(identity)
        .child(updates)
        .child(safety)
        .child(shortcuts);
    page(app, "about", 1000., content)
}
