//! Settings screen in tabs: General (appearance, updates, advanced), Scanning, File types, Recovery. Saved as
//! soon as something changes.

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString, Window};

use crate::app::FfrApp;
use crate::settings::{Settings, ThemePref};
use crate::shell::page;
use crate::widgets::{
    self, button, card, icon, section_title, segment, segments, small, switch, top_bar, Icon, Kind,
};
use ffr_core::kinds::Category;
use ffr_core::recover::{Layout, PartialPolicy};
use ffr_core::scan::ScanMode;
use ffr_core::signatures::{self, Preset};
use std::collections::BTreeSet;

pub fn preset_name(enabled: &BTreeSet<String>) -> String {
    Preset::ALL
        .iter()
        .find(|p| p.ids() == *enabled)
        .map(|p| p.label().to_string())
        .unwrap_or_else(|| "Custom".into())
}

/// Change the settings, then save them and refresh what depends on them.
fn change(app: &mut FfrApp, f: impl FnOnce(&mut Settings)) {
    f(&mut app.settings);
    app.preset_label = preset_name(&app.settings.enabled_formats);
    app.settings.save_async();
}

fn row(
    p: crate::theme::Palette,
    label: &str,
    hint: &str,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .py(px(4.))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .child(div().child(label.to_string()))
                .when(!hint.is_empty(), |d| d.child(small(p, hint.to_string()))),
        )
        .child(control)
}

/// A number with − and + (the old sliders' range and step).
fn stepper(
    p: crate::theme::Palette,
    cx: &mut Context<FfrApp>,
    id: &'static str,
    value: u32,
    unit: &str,
    set: fn(&mut Settings, i64),
    step: i64,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            button((id, 0usize), p, None, "−", Kind::Secondary, true)
                .w(px(34.))
                .px(px(0.))
                .on_click(cx.listener(move |app, _, _, cx| {
                    change(app, |s| set(s, -step));
                    cx.notify();
                })),
        )
        .child(
            div()
                .w(px(70.))
                .text_center()
                .font_family(crate::theme::MONO)
                .child(format!("{value}{unit}")),
        )
        .child(
            button((id, 1usize), p, None, "+", Kind::Secondary, true)
                .w(px(34.))
                .px(px(0.))
                .on_click(cx.listener(move |app, _, _, cx| {
                    change(app, |s| set(s, step));
                    cx.notify();
                })),
        )
}

pub fn ui(app: &mut FfrApp, _window: &mut Window, cx: &mut Context<FfrApp>) -> AnyElement {
    let p = app.p;
    let s = app.settings.clone();
    let tab = app.settings_tab;
    let mut tabs = segments(p);
    for (i, (ic, name)) in [
        (Icon::Settings, "General"),
        (Icon::Scan, "Scanning"),
        (Icon::FileText, "File types"),
        (Icon::Recover, "Recovery"),
    ]
    .into_iter()
    .enumerate()
    {
        tabs = tabs.child(
            segment(("tab", i), p, SharedString::from(name), tab == i)
                .child(div().w(px(0.)))
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.settings_tab = i;
                    cx.notify();
                }))
                .child(div().ml(px(6.)).child(icon(
                    ic,
                    14.,
                    if tab == i { p.accent } else { p.faint },
                ))),
        );
    }
    let mut content = div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(top_bar(p, "Settings", "Saved automatically", div()))
        .child(div().flex().child(tabs));

    match tab {
        0 => {
            let mut themes = segments(p);
            for (i, (t, label)) in [
                (ThemePref::Dark, "Dark"),
                (ThemePref::Light, "Light"),
                (ThemePref::System, "Follow system"),
            ]
            .into_iter()
            .enumerate()
            {
                themes = themes.child(segment(("theme", i), p, label, s.theme == t).on_click(
                    cx.listener(move |app, _, window, cx| {
                        change(app, |s| s.theme = t);
                        app.apply_theme(window.appearance());
                        cx.notify();
                    }),
                ));
            }
            content = content
                .child(card(p).child(section_title(p, "Appearance")).child(row(p, "Theme", "", themes)))
                .child(card(p).child(section_title(p, "Updates")).child(row(
                    p,
                    "Check automatically",
                    "Looks for a new release on GitHub every 6 hours. Nothing installs without your click.",
                    switch("auto-upd", p, s.auto_update).on_click(cx.listener(|app, _, _, cx| {
                        change(app, |s| s.auto_update = !s.auto_update);
                        cx.notify();
                    })),
                )))
                .child(
                    card(p)
                        .child(section_title(p, "Advanced"))
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(button("logs", p, Some(Icon::Folder), "Open log folder", Kind::Secondary, true).on_click(cx.listener(|app, _, _, cx| {
                                    let _ = std::fs::create_dir_all(crate::paths::logs_dir());
                                    if let Err(e) = crate::app::open_path(&crate::paths::logs_dir()) {
                                        app.toasts.error(e);
                                    }
                                    cx.notify();
                                })))
                                .child(button("reset", p, Some(Icon::Refresh), "Reset settings", Kind::Danger, true).on_click(cx.listener(|app, _, window, cx| {
                                    change(app, |s| {
                                        let window = s.window;
                                        *s = Settings { window, ..Settings::default() };
                                    });
                                    app.apply_theme(window.appearance());
                                    app.toasts.info("Settings reset.");
                                    cx.notify();
                                }))),
                        )
                        .child(small(p, format!("Settings: {}", crate::paths::settings_file().display()))),
                );
        }
        1 => {
            let mut modes = segments(p);
            for (i, (m, label)) in [
                (ScanMode::Quick, "Quick"),
                (ScanMode::Deep, "Deep"),
                (ScanMode::Full, "Full"),
            ]
            .into_iter()
            .enumerate()
            {
                modes = modes.child(
                    segment(("dmode", i), p, label, s.default_mode == m).on_click(cx.listener(
                        move |app, _, _, cx| {
                            change(app, |s| s.default_mode = m);
                            app.scan_mode = m;
                            cx.notify();
                        },
                    )),
                );
            }
            content = content.child(
                card(p)
                    .child(section_title(p, "Scanning"))
                    .child(row(p, "Default mode", "", modes))
                    .child(row(p, "Chunk size", "Bigger chunks suit fast disks", stepper(p, cx, "chunk", s.chunk_mib, " MiB", |s, d| s.chunk_mib = (s.chunk_mib as i64 + d).clamp(4, 64) as u32, 4)))
                    .child(row(p, "Queue depth", "Parallel readers for SSD/NVMe (0 = automatic)", stepper(p, cx, "qd", s.queue_depth, "", |s, d| s.queue_depth = (s.queue_depth as i64 + d).clamp(0, 16) as u32, 1)))
                    .child(row(p, "Retries on read errors", "Per sector, with a growing delay", stepper(p, cx, "retries", s.retries, "", |s, d| s.retries = (s.retries as i64 + d).clamp(0, 10) as u32, 1)))
                    .child(row(
                        p,
                        "Only cluster-aligned starts",
                        "File systems start files on cluster boundaries; this cuts false hits a lot",
                        switch("aligned", p, s.cluster_aligned_only).on_click(cx.listener(|app, _, _, cx| {
                            change(app, |s| s.cluster_aligned_only = !s.cluster_aligned_only);
                            cx.notify();
                        })),
                    )),
            );
        }
        2 => {
            let mut presets = div().flex().flex_wrap().gap(px(8.));
            for (i, preset) in Preset::ALL.into_iter().enumerate() {
                presets = presets.child(
                    button(("pset", i), p, None, preset.label(), Kind::Secondary, true).on_click(
                        cx.listener(move |app, _, _, cx| {
                            change(app, |s| s.enabled_formats = preset.ids());
                            cx.notify();
                        }),
                    ),
                );
            }
            presets = presets.child(
                button("pnone", p, None, "None", Kind::Ghost, true).on_click(cx.listener(
                    |app, _, _, cx| {
                        change(app, |s| s.enabled_formats.clear());
                        cx.notify();
                    },
                )),
            );
            const COLUMNS: [&[Category]; 4] = [
                &[Category::Images, Category::Video],
                &[Category::Audio, Category::Documents],
                &[Category::Archives],
                &[Category::Other],
            ];
            let mut cols = div().flex().flex_wrap().gap(px(24.));
            for cats in COLUMNS {
                let mut col = div().flex().flex_col().gap(px(3.)).min_w(px(200.)).flex_1();
                for c in cats {
                    col = col.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .mt(px(6.))
                            .child(icon(widgets::Icon::for_category(*c), 15., p.category(*c)))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(c.name())),
                    );
                    for sig in signatures::all().iter().filter(|g| g.category == *c) {
                        let on = s.enabled_formats.contains(sig.id);
                        let id = sig.id;
                        let label = if sig.default_enabled {
                            sig.name.to_string()
                        } else {
                            format!("{} ·", sig.name)
                        };
                        col = col.child(
                            div()
                                .id(SharedString::from(format!("fmt-{id}")))
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .cursor_pointer()
                                .child(icon(
                                    if on { Icon::Check } else { Icon::Stop },
                                    14.,
                                    if on { p.accent } else { p.faint },
                                ))
                                .child(
                                    div()
                                        .text_color(if on { p.text } else { p.muted })
                                        .child(label),
                                )
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    change(app, |s| {
                                        if !s.enabled_formats.remove(id) {
                                            s.enabled_formats.insert(id.to_string());
                                        }
                                    });
                                    cx.notify();
                                })),
                        );
                    }
                }
                cols = cols.child(col);
            }
            content = content.child(
                card(p)
                    .child(div().flex().items_center().gap(px(10.)).child(section_title(p, "Formats")).child(small(p, format!("{} on · {}", s.enabled_formats.len(), app.preset_label))))
                    .child(presets)
                    .child(cols)
                    .child(small(p, "Formats marked · are off by default because they match a lot of random text.")),
            );
        }
        _ => {
            let mut layouts = segments(p);
            for (i, l) in Layout::ALL.into_iter().enumerate() {
                layouts = layouts.child(segment(("lay", i), p, l.label(), s.layout == l).on_click(
                    cx.listener(move |app, _, _, cx| {
                        change(app, |s| s.layout = l);
                        cx.notify();
                    }),
                ));
            }
            let mut partial = segments(p);
            for (i, (pp, label)) in [
                (PartialPolicy::Suffix, "Add .partial to the name"),
                (PartialPolicy::ZeroFill, "Zero-fill, note in report"),
            ]
            .into_iter()
            .enumerate()
            {
                partial = partial.child(
                    segment(("partial", i), p, label, s.partial_policy == pp).on_click(
                        cx.listener(move |app, _, _, cx| {
                            change(app, |s| s.partial_policy = pp);
                            cx.notify();
                        }),
                    ),
                );
            }
            content = content.child(
                card(p)
                    .child(section_title(p, "Recovery"))
                    .child(row(p, "Folder layout", "", layouts))
                    .child(row(p, "Files with unreadable sectors", "", partial))
                    .child(row(
                        p,
                        "Restore original timestamps",
                        "When the file system recorded them",
                        switch("ts", p, s.write_timestamps).on_click(cx.listener(
                            |app, _, _, cx| {
                                change(app, |s| s.write_timestamps = !s.write_timestamps);
                                cx.notify();
                            },
                        )),
                    )),
            );
        }
    }
    page(app, "settings", 1200., content)
}
