//! Recover screen: destination, layout, checks, progress and summary.

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, Window};

use super::fmt_duration;
use crate::app::{open_path, FfrApp, Screen};
use crate::shell::page;
use crate::theme::Palette;
use crate::widgets::{
    self, button, card, icon, mono, progress_bar, section_title, small, top_bar, Icon, Kind,
};
use ffr_core::recover::{Layout, RecoverOptions};
use ffr_core::util::human_size;
use std::time::Duration;

fn start(app: &mut FfrApp) {
    let (count, bytes) = (app.results.sel_count, app.results.sel_bytes);
    let (Some(session), Some(dest)) = (app.session.as_ref(), app.recover.dest.clone()) else {
        return;
    };
    let opts = RecoverOptions {
        dest,
        layout: app.settings.layout,
        partial_policy: app.settings.partial_policy,
        write_timestamps: app.settings.write_timestamps,
        retries: app.settings.retries,
        chown: crate::elevate::original_ids(),
        dest_rotational: app.recover.dest_rotational,
    };
    let sel = app.results.selection();
    let (h, rx) = ffr_core::start_recovery(session, sel, opts);
    app.recover.files_total = count as u64;
    app.recover.bytes_total = bytes;
    app.recover.files_done = 0;
    app.recover.bytes_done = 0;
    app.recover.job = Some((h, rx));
}

pub fn ui(app: &mut FfrApp, _window: &mut Window, cx: &mut Context<FfrApp>) -> AnyElement {
    let p = app.p;
    let Some(session) = app.session.as_ref() else {
        return page(
            app,
            "recover",
            1400.,
            widgets::muted(p, "Scan a disk and select files first."),
        );
    };
    let count = app.results.sel_count;
    let bytes = app.results.sel_bytes;
    if !app.recover.running() {
        let devs: Vec<_> = app.devices.list.clone();
        let dev = session.source.device.clone();
        app.recover.ensure_check(&dev, &devs, count, bytes);
    }
    let scanning = app.scan.as_ref().is_some_and(|s| s.running());
    let can_start = count > 0
        && !app.recover.running()
        && app.recover.check.as_ref().is_some_and(|c| c.can_start())
        && !scanning;
    let reason = if count == 0 {
        Some("Select files on the Results screen first.".to_string())
    } else if app.recover.dest.is_none() {
        Some("Choose a destination folder on a different disk.".to_string())
    } else if scanning {
        Some("Wait for the scan to finish or stop it first.".to_string())
    } else {
        app.recover
            .check
            .as_ref()
            .and_then(|c| c.first_blocker())
            .map(|b| b.text.clone())
    };
    let bar = top_bar(
        p,
        "Recover files",
        format!("{count} files · {} selected", human_size(bytes)),
        button(
            "start-rec",
            p,
            Some(Icon::Recover),
            "Start recovery",
            Kind::Primary,
            can_start,
        )
        .when(can_start, |b| {
            b.on_click(cx.listener(|app, _, _, cx| {
                start(app);
                cx.notify();
            }))
        }),
    );
    let mut content = div().flex().flex_col().gap(px(18.)).child(bar);

    if let Some(s) = app.recover.summary.clone() {
        let mut tiles = div().flex().gap(px(12.));
        for (label, n, color) in [
            ("Recovered", s.recovered, p.success),
            ("Partial", s.partial, p.warning),
            ("Failed", s.failed, p.danger),
        ] {
            tiles = tiles.child(
                div()
                    .flex()
                    .flex_col()
                    .px(px(18.))
                    .py(px(10.))
                    .rounded(px(12.))
                    .bg(Palette::soft(color, 0.12))
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(color)
                            .child(n.to_string()),
                    )
                    .child(small(p, label)),
            );
        }
        let (folder, report) = (s.folder.clone(), s.report_csv.clone());
        content = content.child(
            card(p)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(icon(Icon::Check, 26., p.success))
                        .child(
                            div()
                                .text_size(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(if s.cancelled {
                                    "Recovery stopped"
                                } else {
                                    "Recovery finished"
                                }),
                        ),
                )
                .child(tiles)
                .child(widgets::muted(
                    p,
                    format!(
                        "{} written in {} to {}",
                        human_size(s.bytes),
                        fmt_duration(Duration::from_secs_f64(s.elapsed_secs)),
                        s.folder.display()
                    ),
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            button(
                                "open-folder",
                                p,
                                Some(Icon::Folder),
                                "Open folder",
                                Kind::Primary,
                                true,
                            )
                            .on_click(cx.listener(
                                move |app, _, _, cx| {
                                    if let Err(e) = open_path(&folder) {
                                        app.toasts.error(e);
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            button(
                                "open-report",
                                p,
                                Some(Icon::FileText),
                                "Open report",
                                Kind::Secondary,
                                true,
                            )
                            .on_click(cx.listener(
                                move |app, _, _, cx| {
                                    if let Err(e) = open_path(&report) {
                                        app.toasts.error(e);
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            button(
                                "back-results",
                                p,
                                Some(Icon::List),
                                "Back to results",
                                Kind::Secondary,
                                true,
                            )
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.recover.summary = None;
                                app.screen = Screen::Results;
                                cx.notify();
                            })),
                        ),
                ),
        );
        return page(app, "recover", 1400., content);
    }

    if app.recover.running() {
        let r = &app.recover;
        let f = if r.bytes_total > 0 {
            r.bytes_done as f32 / r.bytes_total as f32
        } else {
            0.0
        };
        let stat = |k: &str, v: String| {
            div()
                .flex()
                .gap(px(24.))
                .child(div().w(px(80.)).child(widgets::muted(p, k.to_string())))
                .child(mono(p, v))
        };
        content = content.child(
            card(p)
                .child(section_title(p, format!("Recovering… {:.0}%", f * 100.0)))
                .child(progress_bar(p, f, p.accent))
                .child(stat(
                    "Files",
                    format!("{} / {}", r.files_done, r.files_total),
                ))
                .child(stat(
                    "Data",
                    format!(
                        "{} / {}",
                        human_size(r.bytes_done),
                        human_size(r.bytes_total)
                    ),
                ))
                .child(stat("Speed", format!("{}/s", human_size(r.bps as u64))))
                .child(stat("Current", r.current.clone()))
                .child(div().child(
                    button("stop-rec", p, Some(Icon::Stop), "Stop", Kind::Danger, true).on_click(
                        cx.listener(|app, _, _, cx| {
                            if let Some((h, _)) = &app.recover.job {
                                h.cancel();
                            }
                            cx.notify();
                        }),
                    ),
                )),
        );
        return page(app, "recover", 1400., content);
    }

    let dest_label = app
        .recover
        .dest
        .as_ref()
        .map(|d| d.display().to_string())
        .unwrap_or_else(|| "No folder chosen".into());
    let free = app.recover.check.as_ref().and_then(|c| {
        c.items
            .iter()
            .find(|i| i.text.starts_with("Enough") || i.text.starts_with("Not enough"))
            .map(|i| i.text.clone())
    });
    let mut layouts = div().flex().flex_col().gap(px(6.));
    for l in Layout::ALL {
        let desc = match l {
            Layout::ByType => "FFR_<date>/<Category>/<type>/",
            Layout::OriginalPaths => "Original folders; carved files in _Carved/",
            Layout::Flat => "Everything in one folder",
        };
        let on = app.settings.layout == l;
        layouts = layouts.child(
            div()
                .id(("layout", l as usize))
                .flex()
                .items_center()
                .gap(px(10.))
                .cursor_pointer()
                .child(
                    div()
                        .size(px(16.))
                        .rounded(px(8.))
                        .border_2()
                        .border_color(if on { p.accent } else { p.border2 })
                        .when(on, |d| d.bg(p.accent)),
                )
                .child(div().font_weight(FontWeight::MEDIUM).child(l.label()))
                .child(small(p, desc))
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.settings.layout = l;
                    app.settings.save_async();
                    cx.notify();
                })),
        );
    }
    let left = card(p)
        .flex_1()
        .min_w(px(340.))
        .child(section_title(p, "Destination"))
        .child(small(p, "Pick a folder on a different disk. Recovering to the same disk would overwrite the files you want back."))
        .child(mono(p, dest_label))
        .child(div().child(button("pick-dest", p, Some(Icon::Folder), "Choose folder…", Kind::Secondary, true).on_click(cx.listener(|app, _, _, cx| {
            if let Some(d) = rfd::FileDialog::new().set_title("Recover files to…").pick_folder() {
                app.recover.dest = Some(d);
                app.recover.check_key = None;
            }
            cx.notify();
        }))))
        .when_some(free, |d, f| d.child(small(p, f)))
        .child(section_title(p, "Folder layout"))
        .child(layouts);

    let mut checks = card(p)
        .flex_1()
        .min_w(px(340.))
        .child(section_title(p, "Checks"));
    match &app.recover.check {
        None if app.recover.dest.is_some() => {
            checks = checks.child(widgets::muted(p, "Checking the destination…"))
        }
        None => checks = checks.child(widgets::muted(p, "Choose a destination to run the checks.")),
        Some(c) => {
            for item in &c.items {
                let (ic, color) = if item.ok {
                    (Icon::Check, p.success)
                } else if item.blocking {
                    (Icon::X, p.danger)
                } else {
                    (Icon::Alert, p.warning)
                };
                checks = checks.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.))
                        .child(icon(ic, 16., color))
                        .child(div().flex_1().child(item.text.clone())),
                );
            }
        }
    }
    checks = checks.child(small(p, "The source disk is only ever read. A report (CSV and JSON with BLAKE3 hashes) is written next to the files."));
    content = content.child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(18.))
            .child(left)
            .child(checks),
    );
    if let Some(r) = reason {
        content = content.child(div().text_color(p.warning).child(r));
    }
    page(app, "recover", 1400., content)
}
