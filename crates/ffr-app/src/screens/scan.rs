//! Scan screen: the progress ring, read speed, the sector map and live counts per category.

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, Window};

use super::fmt_duration;
use crate::app::{FfrApp, Screen};
use crate::shell::page;
use crate::theme::{Palette, MONO};
use crate::widgets::{self, button, card, charts, icon, section_title, small, top_bar, Icon, Kind};
use ffr_core::kinds::Category;
use ffr_core::scan::Phase;
use ffr_core::util::human_size;

pub fn ui(app: &mut FfrApp, _window: &mut Window, cx: &mut Context<FfrApp>) -> AnyElement {
    let p = app.p;
    let Some(scan) = &app.scan else {
        return page(
            app,
            "scan",
            1400.,
            widgets::muted(p, "No scan yet. Pick a source and start one."),
        );
    };
    let running = scan.running();
    let paused = scan.handle.is_paused();
    let mut context = scan.title.clone();
    match &scan.lock_desc {
        Some(d) => context.push_str(&format!(" · locked ({d})")),
        None if scan.opts.lock => {}
        None => context.push_str(" · not locked"),
    }
    let has_hits = app.session.as_ref().is_some_and(|s| !s.hits.is_empty());
    let mut actions = div().flex().gap(px(8.));
    if running {
        actions = actions
            .child(
                button(
                    "pause",
                    p,
                    Some(if paused { Icon::Play } else { Icon::Pause }),
                    if paused { "Resume" } else { "Pause" },
                    Kind::Secondary,
                    true,
                )
                .on_click(cx.listener(|app, _, _, cx| {
                    app.toggle_pause();
                    cx.notify();
                })),
            )
            .child(
                button("stop", p, Some(Icon::Stop), "Stop", Kind::Danger, true).on_click(
                    cx.listener(|app, _, _, cx| {
                        app.stop_scan();
                        cx.notify();
                    }),
                ),
            );
    } else {
        actions = actions.child(
            button(
                "again",
                p,
                Some(Icon::Refresh),
                "New scan",
                Kind::Secondary,
                true,
            )
            .on_click(cx.listener(|app, _, _, cx| {
                app.screen = Screen::Source;
                cx.notify();
            })),
        );
    }
    let can_view = has_hits || !running;
    actions = actions.child(
        button(
            "view",
            p,
            Some(Icon::List),
            "View results",
            Kind::Primary,
            can_view,
        )
        .when(can_view, |b| {
            b.on_click(cx.listener(|app, _, _, cx| {
                app.screen = Screen::Results;
                cx.notify();
            }))
        }),
    );

    let status = if let Some(e) = &scan.failed {
        format!("Failed: {e}")
    } else if let Some(d) = &scan.done {
        if d.cancelled {
            "Stopped (saved; you can resume it)".to_string()
        } else {
            format!("Finished in {}", fmt_duration(d.elapsed))
        }
    } else if paused {
        "Paused".to_string()
    } else {
        scan.phase.label().to_string()
    };
    let quick = scan.phase == Phase::QuickScan || scan.phase == Phase::Preparing;
    let frac = if scan.done.is_some() {
        Some(1.0)
    } else if scan.bytes_total == 0 && running {
        None
    } else {
        Some(scan.smooth)
    };
    let big = frac
        .map(|f| format!("{:.0}%", f * 100.0))
        .unwrap_or_else(|| "…".into());
    let sub = if quick && running {
        "reading records".to_string()
    } else {
        format!(
            "{} / {}",
            human_size(scan.bytes_done),
            human_size(scan.bytes_total)
        )
    };
    let color = if scan.failed.is_some() {
        p.danger
    } else if paused {
        p.warning
    } else if scan.done.is_some() {
        p.success
    } else {
        p.accent
    };

    let ring = card(p)
        .flex_1()
        .min_w(px(320.))
        .min_h(px(320.))
        .items_center()
        .justify_center()
        .child(
            div()
                .relative()
                .size(px(230.))
                .child(charts::progress_ring(p, frac.unwrap_or(0.), 230., color))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_size(px(40.))
                                .font_weight(FontWeight::BOLD)
                                .child(big),
                        )
                        .child(
                            div()
                                .font_family(MONO)
                                .text_size(px(12.))
                                .text_color(p.faint)
                                .child(sub),
                        ),
                ),
        )
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(status),
        );

    let stat = |k: &str, v: String| {
        div()
            .flex()
            .justify_between()
            .child(widgets::muted(p, k.to_string()))
            .child(widgets::mono(p, v))
    };
    let speed = card(p)
        .flex_1()
        .min_w(px(320.))
        .child(section_title(p, "Speed"))
        .child(
            div()
                .font_family(MONO)
                .text_size(px(26.))
                .child(format!("{}/s", human_size(scan.bps as u64))),
        )
        .child(charts::sparkline(
            p,
            scan.throughput.iter().copied().collect(),
            90.,
            p.accent,
        ))
        .child(small(p, "last 60 seconds"))
        .child(stat("Elapsed", fmt_duration(scan.elapsed())))
        .child(stat(
            "Time left",
            match (scan.eta, running && !paused) {
                (Some(e), true) => fmt_duration(e),
                _ => "—".into(),
            },
        ))
        .child(stat("Phase", scan.phase.label().to_string()))
        .child(stat("Unreadable areas", scan.bad_ranges.to_string()));

    let mut legend = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(section_title(p, "Sector map"));
    for (state, label) in [
        (0u8, "not read"),
        (1, "read"),
        (2, "files found"),
        (3, "unreadable"),
    ] {
        legend = legend.child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .size(px(10.))
                        .rounded(px(2.))
                        .bg(charts::map_color(p, state)),
                )
                .child(small(p, label)),
        );
    }
    let map = card(p)
        .child(legend)
        .child(charts::sector_map(p, scan.sector_map.clone(), 120.));

    let mut cats = div().flex().flex_wrap().gap(px(10.));
    for c in Category::ALL {
        let (n, bytes) = app.category_totals[c.index()];
        let col = p.category(c);
        let hover = p.surface2;
        cats = cats.child(
            div()
                .id(("cat", c.index()))
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(8.))
                .rounded(px(12.))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(
                    div()
                        .size(px(30.))
                        .rounded(px(8.))
                        .bg(Palette::soft(col, 0.15))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(Icon::for_category(c), 16., col)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::MEDIUM).child(c.name()))
                        .child(small(p, format!("{n} · {}", human_size(bytes)))),
                )
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.results.cat_on = [false; 6];
                    app.results.cat_on[c.index()] = true;
                    app.results.dirty = true;
                    app.screen = Screen::Results;
                    cx.notify();
                })),
        );
    }

    let content = div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(top_bar(p, "Scanning", context, actions))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(18.))
                .child(ring)
                .child(speed),
        )
        .child(map)
        .child(cats);
    page(app, "scan", 1400., content)
}
