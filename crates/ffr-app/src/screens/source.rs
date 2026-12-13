//! Source screen: pick a disk (or one partition), an image or a saved scan; choose mode, types and locking.

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, Window};

use crate::app::FfrApp;
use crate::shell::page;
use crate::widgets::{
    self, banner, button, card, disk_card::disk_card, icon, segment, segments, small, switch, tip,
    top_bar, Icon, Kind,
};
use ffr_core::device::DeviceKind;
use ffr_core::scan::ScanMode;
use ffr_core::signatures::Preset;

pub fn ui(app: &mut FfrApp, _window: &mut Window, cx: &mut Context<FfrApp>) -> AnyElement {
    let p = app.p;
    let busy = app.job_running();
    let ctx_line = match app.selected_device() {
        Some(_) => app.source_title(),
        None => "Pick the disk or image that held the deleted files".into(),
    };
    let can_start = app.selected_device().is_some() && !busy;
    let mut c = div().flex().flex_col().gap(px(18.)).child(top_bar(
        p,
        "Choose a source",
        ctx_line,
        button(
            "start",
            p,
            Some(Icon::Play),
            "Start scan",
            Kind::Primary,
            can_start,
        )
        .when(can_start, |b| {
            b.on_click(cx.listener(|app, _, _, cx| {
                app.request_scan(false, false);
                cx.notify();
            }))
        }),
    ));

    if !app.is_admin {
        let text = if cfg!(windows) {
            "Running without administrator rights: physical disks can't be read. Disk image files still work."
        } else {
            "Running without administrator rights: only disk image files can be scanned."
        };
        c = c.child(banner(p, p.warning, Icon::Shield, text)).child(
            div().flex().child(
                button(
                    "elevate",
                    p,
                    Some(Icon::Shield),
                    "Restart with administrator rights",
                    Kind::Secondary,
                    true,
                )
                .on_click(cx.listener(|app, _, _, cx| {
                    match crate::elevate::relaunch_elevated() {
                        Ok(()) => app.close_requested = true,
                        Err(e) => app.toasts.error(e),
                    }
                    cx.notify();
                })),
            ),
        );
    }

    let can_image = app
        .selected_device()
        .is_some_and(|d| d.kind != DeviceKind::ImageFile)
        && !busy;
    let refreshing = app.devices.refreshing();
    c = c.child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(button("open-img", p, Some(Icon::Disc), "Open disk image…", Kind::Secondary, true).tooltip(tip(p, "Ctrl+O")).on_click(cx.listener(|app, _, _, cx| {
                app.open_image();
                cx.notify();
            })))
            .child(
                button("make-img", p, Some(Icon::Copy), "Create disk image…", Kind::Secondary, can_image)
                    .tooltip(tip(p, "Copy the whole disk to an image file on another disk, then scan the copy. Best for failing drives."))
                    .when(can_image, |b| {
                        b.on_click(cx.listener(|app, _, _, cx| {
                            app.create_image();
                            cx.notify();
                        }))
                    }),
            )
            .child(button("open-scan", p, Some(Icon::Folder), "Open saved scan…", Kind::Secondary, true).on_click(cx.listener(|app, _, _, cx| {
                app.open_saved_scan();
                cx.notify();
            })))
            .child(
                button("refresh", p, Some(Icon::Refresh), if refreshing { "Refreshing…" } else { "Refresh" }, Kind::Ghost, !refreshing)
                    .tooltip(tip(p, "F5"))
                    .when(!refreshing, |b| {
                        b.on_click(cx.listener(|app, _, _, cx| {
                            app.devices.refresh();
                            cx.notify();
                        }))
                    }),
            ),
    );

    // The disks and images, as cards.
    let devices: Vec<_> = app
        .devices
        .list
        .iter()
        .chain(app.devices.images.iter())
        .cloned()
        .collect();
    if devices.is_empty() {
        c = c.child(card(p).items_center().py(px(36.)).child(widgets::muted(
            p,
            if app.devices.loaded {
                "No disks found. Open a disk image, or restart with administrator rights."
            } else {
                "Looking for disks…"
            },
        )));
    } else {
        // Two equal columns (one card alone fills the row), so every card has the same width.
        let cols = if devices.len() > 1 { 2 } else { 1 };
        let mut grid = div().flex().flex_col().gap(px(14.));
        for (r, row) in devices.chunks(cols).enumerate() {
            let mut line = div().flex().gap(px(14.));
            for (j, dev) in row.iter().enumerate() {
                let i = r * cols + j;
                let (sel, part) = match &app.selected {
                    Some((id, part)) if *id == dev.id => (true, *part),
                    _ => (false, None),
                };
                line = line.child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(disk_card(p, cx, i, dev, sel, part, busy)),
                );
            }
            for _ in row.len()..cols {
                line = line.child(div().flex_1().min_w(px(0.)));
            }
            grid = grid.child(line);
        }
        c = c.child(grid);
    }

    if let Some(dev) = app.selected_device().cloned() {
        if dev.is_system {
            let os = if cfg!(windows) {
                "Windows"
            } else {
                "The system"
            };
            c = c.child(banner(
                p,
                p.warning,
                Icon::Alert,
                format!("{os} is running from this disk; new writes may overwrite deleted data. Stop using the computer and scan, or make an image from another computer."),
            ));
        }
    }

    // Options: mode, file types, lock.
    let mut modes = segments(p);
    for (m, label) in [
        (ScanMode::Quick, "Quick"),
        (ScanMode::Deep, "Deep"),
        (ScanMode::Full, "Full"),
    ] {
        modes = modes.child(
            segment(("mode", m as usize), p, label, app.scan_mode == m).on_click(cx.listener(
                move |app, _, _, cx| {
                    app.scan_mode = m;
                    cx.notify();
                },
            )),
        );
    }
    let hint = match app.scan_mode {
        ScanMode::Quick => {
            "Reads file system records. Keeps names and folders. Seconds to minutes."
        }
        ScanMode::Deep => {
            "Searches the whole disk for file contents. Works on formatted and damaged disks."
        }
        ScanMode::Full => "Quick, then Deep. Recommended.",
    };
    let mut presets = segments(p);
    for (i, preset) in Preset::ALL.into_iter().enumerate() {
        let on = app.preset_label == preset.label();
        presets = presets.child(segment(("preset", i), p, preset.label(), on).on_click(
            cx.listener(move |app, _, _, cx| {
                app.settings.enabled_formats = preset.ids();
                app.preset_label = preset.label().into();
                app.settings.save_async();
                cx.notify();
            }),
        ));
    }
    let lock = app.lock_disk;
    let col = |title: &str| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(small(p, title.to_string()))
    };
    c = c.child(
        card(p).child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(28.))
                .child(col("Scan mode").child(modes).child(small(p, hint)))
                .child(col("File types").child(presets).child(small(
                    p,
                    format!("{} formats on · {} · pick single types in Settings", app.settings.enabled_formats.len(), app.preset_label),
                )))
                .child(
                    col("Lock disk")
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    switch("lock", p, lock)
                                        .tooltip(tip(p, "Locking stops the system from writing to the disk while it is scanned, so deleted data can't be overwritten. Recommended."))
                                        .on_click(cx.listener(|app, _, _, cx| {
                                            app.lock_disk = !app.lock_disk;
                                            cx.notify();
                                        })),
                                )
                                .child(icon(if lock { Icon::Lock } else { Icon::Unlock }, 15., if lock { p.success } else { p.faint }))
                                .child(div().font_weight(FontWeight::MEDIUM).child(if lock { "On" } else { "Off" })),
                        )
                        .child(small(p, "Nothing is ever written to the source.")),
                ),
        ),
    );
    page(app, "source", 1400., c)
}
