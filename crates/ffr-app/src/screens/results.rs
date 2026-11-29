//! Results screen: filter rail, virtualized table (only the rows on screen are built), preview panel and the
//! selection footer.

use super::fmt_time;
use crate::app::{FfrApp, ResultsState, Screen, SortCol};
use crate::theme::{Palette, MONO};
use crate::widgets::{
    self, banner, button, card, icon, segment, segments, small, tip, top_bar, Icon, Kind,
};
use ffr_core::carve::Confidence;
use ffr_core::kinds::Category;
use ffr_core::scan::{flags, Hit, Session};
use ffr_core::util::human_size;
use gpui::{
    div, img, prelude::*, px, uniform_list, AnyElement, Context, FontWeight, SharedString, Window,
};
use std::borrow::Cow;
use std::collections::HashMap;
use std::time::{Duration, Instant};

fn ext_of<'a>(s: &'a Session, h: &Hit) -> Cow<'a, str> {
    if h.extra == u32::MAX {
        return Cow::Borrowed(h.kind().ext);
    }
    match s.extra(h).and_then(|e| e.name.as_deref()) {
        Some(n) => match n.rsplit_once('.') {
            Some((_, e)) if !e.is_empty() && e.len() <= 8 => Cow::Owned(e.to_ascii_lowercase()),
            _ => Cow::Borrowed(h.kind().ext),
        },
        None => Cow::Borrowed(h.kind().ext),
    }
}

fn conf_color(p: Palette, c: Confidence) -> gpui::Rgba {
    match c {
        Confidence::High => p.success,
        Confidence::Medium => p.warning,
        Confidence::Low => p.danger,
    }
}

/// Rebuild the filtered + sorted index and the per-extension counts.
pub fn rebuild(r: &mut ResultsState, s: &Session) {
    r.last_build = Instant::now();
    r.dirty = false;
    if r.selected.len() < s.hits.len() {
        r.selected.resize(s.hits.len(), false);
    }
    let q = r.search.trim().to_lowercase();
    let q_off = q
        .strip_prefix("0x")
        .and_then(|h| u64::from_str_radix(h, 16).ok())
        .or_else(|| q.parse::<u64>().ok().filter(|_| q.len() >= 4));
    let mut ext_map: HashMap<String, (Category, usize, u64)> = HashMap::new();
    let mut cat_counts = [(0usize, 0u64); 6];
    let mut filtered = Vec::new();
    for (i, h) in s.hits.iter().enumerate() {
        let cat = h.kind().category;
        let ext = ext_of(s, h);
        cat_counts[cat.index()].0 += 1;
        cat_counts[cat.index()].1 += h.len;
        let e = ext_map.entry(ext.to_string()).or_insert((cat, 0, 0));
        e.1 += 1;
        e.2 += h.len;
        if !r.cat_on[cat.index()] || r.ext_off.contains(ext.as_ref()) {
            continue;
        }
        if h.len < r.min_size || (r.max_size > 0 && h.len > r.max_size) {
            continue;
        }
        if h.confidence < r.min_conf {
            continue;
        }
        let extra = s.extra(h);
        if r.named_only && extra.and_then(|e| e.name.as_ref()).is_none() {
            continue;
        }
        if !q.is_empty() {
            let hit_off = q_off.is_some_and(|o| o >= h.offset && o < h.end().max(h.offset + 1));
            let name_hit = || s.display_name(h).to_lowercase().contains(&q);
            let path_hit = || {
                extra
                    .and_then(|e| e.path.as_ref())
                    .is_some_and(|p| p.to_lowercase().contains(&q))
            };
            if !(hit_off || ext.as_ref() == q || name_hit() || path_hit()) {
                continue;
            }
        }
        filtered.push(i as u32);
    }
    let asc = r.asc;
    match r.sort {
        SortCol::Offset => filtered.sort_by_key(|&i| s.hits[i as usize].offset),
        SortCol::Size => filtered.sort_by_key(|&i| s.hits[i as usize].len),
        SortCol::Confidence => {
            filtered.sort_by_key(|&i| (s.hits[i as usize].confidence, s.hits[i as usize].offset))
        }
        SortCol::Ext => {
            let keys: HashMap<u32, String> = filtered
                .iter()
                .map(|&i| (i, ext_of(s, &s.hits[i as usize]).into_owned()))
                .collect();
            filtered.sort_by(|a, b| keys[a].cmp(&keys[b]));
        }
        SortCol::Name => {
            let keys: HashMap<u32, String> = filtered
                .iter()
                .map(|&i| (i, s.display_name(&s.hits[i as usize]).to_lowercase()))
                .collect();
            filtered.sort_by(|a, b| keys[a].cmp(&keys[b]));
        }
        SortCol::Path => {
            let keys: HashMap<u32, String> = filtered
                .iter()
                .map(|&i| {
                    let h = &s.hits[i as usize];
                    (
                        i,
                        s.extra(h)
                            .and_then(|e| e.path.clone())
                            .unwrap_or_default()
                            .to_lowercase(),
                    )
                })
                .collect();
            filtered.sort_by(|a, b| keys[a].cmp(&keys[b]));
        }
    }
    if !asc {
        filtered.reverse();
    }
    r.filtered = filtered;
    let mut exts: Vec<_> = ext_map
        .into_iter()
        .map(|(e, (c, n, b))| (e, c, n, b))
        .collect();
    exts.sort_by_key(|a| (a.1, std::cmp::Reverse(a.2)));
    r.ext_counts = exts;
    r.cat_counts = cat_counts;
}

const ROW_H: f32 = 28.0;

/// Keys on the Results screen (the shell sends them here). True when one was used.
pub fn key(app: &mut FfrApp, k: &gpui::Keystroke, cmd: bool) -> bool {
    let Some(session) = app.session.as_ref() else {
        return false;
    };
    let r = &mut app.results;
    match (cmd, k.key.as_str()) {
        (true, "a") => {
            let ids = r.filtered.clone();
            for id in ids {
                r.set_selected(session, id, true);
            }
        }
        (false, "space") => {
            if let Some(id) = r.focus {
                let on = !r.selected.get(id as usize).copied().unwrap_or(false);
                r.set_selected(session, id, on);
            }
        }
        (false, "down") | (false, "up") | (false, "pagedown") | (false, "pageup") => {
            let step = match k.key.as_str() {
                "down" => 1i64,
                "up" => -1,
                "pagedown" => 20,
                _ => -20,
            };
            let pos = r
                .focus
                .and_then(|f| r.filtered.iter().position(|&x| x == f));
            let next = match pos {
                Some(i) => {
                    (i as i64 + step).clamp(0, r.filtered.len().saturating_sub(1) as i64) as usize
                }
                None => 0,
            };
            if let Some(&id) = r.filtered.get(next) {
                r.focus = Some(id);
                r.anchor = Some(next);
                app.table_scroll
                    .scroll_to_item(next, gpui::ScrollStrategy::Center);
            }
        }
        (false, "enter") => {
            if let Some(id) = r.focus {
                app.preview.request(id, session);
            }
        }
        _ => return false,
    }
    true
}

fn click_row(app: &mut FfrApp, idx: usize, shift: bool, ctrl: bool) {
    let Some(session) = app.session.as_ref() else {
        return;
    };
    let r = &mut app.results;
    let Some(&id) = r.filtered.get(idx) else {
        return;
    };
    if shift {
        let a = r.anchor.unwrap_or(idx);
        let (lo, hi) = (a.min(idx), a.max(idx));
        let ids: Vec<u32> = r.filtered[lo..=hi].to_vec();
        for i in ids {
            r.set_selected(session, i, true);
        }
    } else if ctrl {
        let on = !r.selected.get(id as usize).copied().unwrap_or(false);
        r.set_selected(session, id, on);
        r.anchor = Some(idx);
    } else {
        r.anchor = Some(idx);
    }
    r.focus = Some(id);
    app.preview.request(id, session);
}

pub fn ui(app: &mut FfrApp, window: &mut Window, cx: &mut Context<FfrApp>) -> AnyElement {
    let p = app.p;
    let Some(session) = app.session.as_ref() else {
        return crate::shell::page(app, "results", 1400., widgets::muted(p, "No results yet."));
    };
    if app.results.dirty && app.results.last_build.elapsed() > Duration::from_secs(5) {
        rebuild(&mut app.results, session);
    }
    let scanning = app.scan.as_ref().is_some_and(|s| s.running());
    let total = session.hits.len();
    let context = format!(
        "{} files found{} · showing {}",
        total,
        if scanning { " so far" } else { "" },
        app.results.filtered.len()
    );
    let sel = app.results.sel_count;
    let bar = top_bar(
        p,
        "Results",
        context,
        div()
            .flex()
            .gap(px(8.))
            .child(
                button(
                    "save",
                    p,
                    Some(Icon::Save),
                    "Save scan…",
                    Kind::Secondary,
                    total > 0,
                )
                .when(total > 0, |b| {
                    b.on_click(cx.listener(|app, _, _, cx| {
                        app.save_scan_as();
                        cx.notify();
                    }))
                }),
            )
            .child(
                button(
                    "go-recover",
                    p,
                    Some(Icon::ArrowRight),
                    "Recover selected",
                    Kind::Primary,
                    sel > 0,
                )
                .tooltip(tip(p, "Ctrl+R"))
                .when(sel > 0, |b| {
                    b.on_click(cx.listener(|app, _, _, cx| {
                        app.screen = Screen::Recover;
                        cx.notify();
                    }))
                }),
            ),
    );

    let rail = filter_rail(app, window, cx);
    let table = table(app, cx);
    let preview = preview_panel(app, cx);
    let r = &app.results;
    let footer = div()
        .flex()
        .items_center()
        .gap(px(14.))
        .pt(px(8.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
            "{} selected · {}",
            r.sel_count,
            human_size(r.sel_bytes)
        )))
        .child(
            link(p, "sel-all", "Select all shown")
                .tooltip(tip(p, "Ctrl+A"))
                .on_click(cx.listener(|app, _, _, cx| {
                    if let Some(s) = app.session.as_ref() {
                        let ids = app.results.filtered.clone();
                        for id in ids {
                            app.results.set_selected(s, id, true);
                        }
                    }
                    cx.notify();
                })),
        )
        .when(r.sel_count > 0, |d| {
            d.child(
                link(p, "sel-clear", "Clear").on_click(cx.listener(|app, _, _, cx| {
                    app.results.clear_selection();
                    cx.notify();
                })),
            )
        })
        .child(div().flex_1())
        .child(small(
            p,
            "Space toggles · Shift+click selects a range · ↑ ↓ move",
        ));

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(14.))
        .px(px(22.))
        .py(px(18.))
        .child(bar)
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .gap(px(14.))
                .child(rail)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .child(table)
                        .child(footer),
                )
                .child(preview),
        )
        .into_any_element()
}

fn link(p: Palette, id: &'static str, text: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .text_size(px(12.5))
        .text_color(p.accent)
        .cursor_pointer()
        .child(text)
}

fn filter_rail(
    app: &mut FfrApp,
    window: &mut Window,
    cx: &mut Context<FfrApp>,
) -> impl IntoElement {
    let p = app.p;
    let r = &app.results;
    let mut cats = div().flex().flex_col().gap(px(2.));
    for c in Category::ALL {
        let on = r.cat_on[c.index()];
        let (n, bytes) = r.cat_counts[c.index()];
        let col = p.category(c);
        let hover = p.surface2;
        cats = cats.child(
            div()
                .id(("rail-cat", c.index()))
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(5.))
                .rounded(px(8.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .when(!on, |d| d.opacity(0.45))
                .child(icon(Icon::for_category(c), 15., col))
                .child(div().flex_1().child(c.name()))
                .child(
                    div()
                        .font_family(MONO)
                        .text_size(px(11.))
                        .text_color(p.faint)
                        .child(format!("{n} · {}", human_size(bytes))),
                )
                .on_click(cx.listener(move |app, _, _, cx| {
                    let r = &mut app.results;
                    r.cat_on[c.index()] = !r.cat_on[c.index()];
                    r.dirty = true;
                    cx.notify();
                })),
        );
    }
    let mut exts = div().flex().flex_col().gap(px(1.));
    for (e, c, n, _b) in r
        .ext_counts
        .iter()
        .filter(|x| r.cat_on[x.1.index()])
        .take(60)
    {
        let on = !r.ext_off.contains(e);
        let e2 = e.clone();
        exts = exts.child(
            div()
                .id(SharedString::from(format!("ext-{e}")))
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(3.))
                .rounded(px(6.))
                .cursor_pointer()
                .child(icon(
                    if on { Icon::Check } else { Icon::Stop },
                    13.,
                    if on { p.category(*c) } else { p.faint },
                ))
                .child(
                    div()
                        .flex_1()
                        .font_family(MONO)
                        .text_size(px(12.))
                        .child(e.clone()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.faint)
                        .child(n.to_string()),
                )
                .on_click(cx.listener(move |app, _, _, cx| {
                    let r = &mut app.results;
                    if !r.ext_off.remove(&e2) {
                        r.ext_off.insert(e2.clone());
                    }
                    r.dirty = true;
                    cx.notify();
                })),
        );
    }
    let mut sizes = segments(p).flex_wrap();
    for (i, (label, min)) in [
        ("Any", 0u64),
        ("> 100 KB", 100 << 10),
        ("> 1 MB", 1 << 20),
        ("> 10 MB", 10 << 20),
    ]
    .into_iter()
    .enumerate()
    {
        sizes = sizes.child(segment(("size", i), p, label, r.min_size == min).on_click(
            cx.listener(move |app, _, _, cx| {
                app.results.min_size = min;
                app.results.dirty = true;
                cx.notify();
            }),
        ));
    }
    let mut confs = segments(p).flex_wrap();
    for (i, (label, c)) in [
        ("Any", Confidence::Low),
        ("Medium+", Confidence::Medium),
        ("High", Confidence::High),
    ]
    .into_iter()
    .enumerate()
    {
        confs = confs.child(
            segment(("conf", i), p, label, r.min_conf == c).on_click(cx.listener(
                move |app, _, _, cx| {
                    app.results.min_conf = c;
                    app.results.dirty = true;
                    cx.notify();
                },
            )),
        );
    }
    let named = r.named_only;
    let some_off = r.cat_on.iter().any(|o| !o);
    div()
        .id("rail")
        .w(px(236.))
        .flex_none()
        .h_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(app.search.render("search", p, window, Some(Icon::Search)))
        .child(small(p, "CATEGORIES"))
        .child(cats)
        .when(some_off, |d| {
            d.child(
                link(p, "all-cats", "Show all categories").on_click(cx.listener(
                    |app, _, _, cx| {
                        app.results.cat_on = [true; 6];
                        app.results.dirty = true;
                        cx.notify();
                    },
                )),
            )
        })
        .child(small(p, "SIZE"))
        .child(sizes)
        .child(small(p, "CONFIDENCE"))
        .child(confs)
        .child(
            div()
                .id("named")
                .flex()
                .items_center()
                .gap(px(8.))
                .cursor_pointer()
                .child(icon(
                    if named { Icon::Check } else { Icon::Stop },
                    14.,
                    if named { p.accent } else { p.faint },
                ))
                .child("Has original name")
                .on_click(cx.listener(|app, _, _, cx| {
                    app.results.named_only = !app.results.named_only;
                    app.results.dirty = true;
                    cx.notify();
                })),
        )
        .child(small(p, "FILE TYPES"))
        .child(exts)
}

fn table(app: &mut FfrApp, cx: &mut Context<FfrApp>) -> impl IntoElement {
    let p = app.p;
    let r = &app.results;
    let arrow = |c: SortCol| {
        if r.sort == c {
            if r.asc {
                " ↑"
            } else {
                " ↓"
            }
        } else {
            ""
        }
    };
    let cols: [(Option<SortCol>, &str, f32); 8] = [
        (None, "", 30.),
        (None, "", 24.),
        (Some(SortCol::Name), "Name", 0.),
        (Some(SortCol::Ext), "Type", 64.),
        (Some(SortCol::Size), "Size", 90.),
        (Some(SortCol::Confidence), "Confidence", 104.),
        (Some(SortCol::Offset), "Offset", 120.),
        (Some(SortCol::Path), "Original path · modified", 0.),
    ];
    let mut header = div()
        .flex()
        .items_center()
        .h(px(30.))
        .px(px(8.))
        .border_b_1()
        .border_color(p.border)
        .text_size(px(12.))
        .text_color(p.faint);
    for (i, (col, label, w)) in cols.iter().enumerate() {
        let mut cell = div()
            .id(("th", i))
            .flex_none()
            .overflow_hidden()
            .whitespace_nowrap();
        cell = if *w > 0. {
            cell.w(px(*w))
        } else {
            cell.flex_1().min_w(px(80.))
        };
        cell = cell.child(format!("{label}{}", col.map(arrow).unwrap_or("")));
        if let Some(c) = *col {
            cell = cell
                .cursor_pointer()
                .on_click(cx.listener(move |app, _, _, cx| {
                    let r = &mut app.results;
                    if r.sort == c {
                        r.asc = !r.asc;
                    } else {
                        r.sort = c;
                        r.asc = !matches!(c, SortCol::Size | SortCol::Confidence);
                    }
                    r.dirty = true;
                    cx.notify();
                }));
        }
        header = header.child(cell);
    }
    let count = r.filtered.len();
    let body = if count == 0 {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .child(widgets::muted(
                p,
                if app.session.as_ref().is_some_and(|s| s.hits.is_empty()) {
                    "Nothing found yet."
                } else {
                    "No files match these filters."
                },
            ))
            .into_any_element()
    } else {
        uniform_list(
            "hits",
            count,
            cx.processor(move |app, range: std::ops::Range<usize>, _window, cx| {
                let p = app.p;
                let mut rows = Vec::with_capacity(range.len());
                let Some(s) = app.session.as_ref() else {
                    return rows;
                };
                for idx in range {
                    let Some(&id) = app.results.filtered.get(idx) else {
                        break;
                    };
                    let h = &s.hits[id as usize];
                    let extra = s.extra(h);
                    let selected = app
                        .results
                        .selected
                        .get(id as usize)
                        .copied()
                        .unwrap_or(false);
                    let focus = app.results.focus == Some(id);
                    let c = h.kind().category;
                    let mut path = String::new();
                    if let Some(e) = extra {
                        if let Some(pth) = &e.path {
                            path.push('/');
                            path.push_str(pth);
                        }
                        if let Some(m) = e.modified {
                            if !path.is_empty() {
                                path.push_str(" · ");
                            }
                            path.push_str(&fmt_time(m));
                        }
                    }
                    let warn = if h.has(flags::BAD_SECTORS) {
                        Some("Overlaps unreadable sectors")
                    } else if h.has(flags::TRUNCATED) {
                        Some("Cut short; may be incomplete")
                    } else {
                        None
                    };
                    let named = extra.and_then(|e| e.name.as_ref()).is_some();
                    let hover = p.surface2;
                    rows.push(
                        div()
                            .id(("row", idx))
                            .h(px(ROW_H))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .cursor_pointer()
                            .when(focus, |d| d.bg(p.accent_soft))
                            .when(!focus, move |d| d.hover(move |st| st.bg(hover)))
                            .child(
                                div()
                                    .id(("chk", idx))
                                    .w(px(30.))
                                    .flex_none()
                                    .child(icon(
                                        if selected { Icon::Check } else { Icon::Stop },
                                        15.,
                                        if selected { p.accent } else { p.faint },
                                    ))
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(s) = app.session.as_ref() {
                                            let on = !app
                                                .results
                                                .selected
                                                .get(id as usize)
                                                .copied()
                                                .unwrap_or(false);
                                            app.results.set_selected(s, id, on);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(div().w(px(24.)).flex_none().child(icon(
                                Icon::for_category(c),
                                15.,
                                p.category(c),
                            )))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(80.))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .text_color(if named { p.text } else { p.muted })
                                            .child(s.display_name(h)),
                                    )
                                    .when_some(warn, |d, w| {
                                        d.child(
                                            div()
                                                .id(("warn", idx))
                                                .child(icon(Icon::Alert, 13., p.warning))
                                                .tooltip(tip(p, w)),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(64.))
                                    .flex_none()
                                    .font_family(MONO)
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .child(ext_of(s, h).into_owned()),
                            )
                            .child(
                                div()
                                    .w(px(90.))
                                    .flex_none()
                                    .font_family(MONO)
                                    .text_size(px(12.))
                                    .child(human_size(h.len)),
                            )
                            .child(
                                div()
                                    .w(px(104.))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .size(px(8.))
                                            .rounded(px(4.))
                                            .bg(conf_color(p, h.confidence)),
                                    )
                                    .child(small(p, h.confidence.label())),
                            )
                            .child(
                                div()
                                    .w(px(120.))
                                    .flex_none()
                                    .font_family(MONO)
                                    .text_size(px(11.5))
                                    .text_color(p.faint)
                                    .child(format!("0x{:x}", h.offset)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(80.))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .text_size(px(12.))
                                    .text_color(p.faint)
                                    .child(path),
                            )
                            .on_click(cx.listener(move |app, e: &gpui::ClickEvent, _, cx| {
                                let m = e.modifiers();
                                click_row(app, idx, m.shift, m.control || m.platform);
                                cx.notify();
                            })),
                    );
                }
                rows
            }),
        )
        .track_scroll(app.table_scroll.clone())
        .flex_1()
        .into_any_element()
    };
    card(p)
        .p(px(6.))
        .gap(px(0.))
        .flex_1()
        .min_h(px(0.))
        .child(header)
        .child(body)
}

fn preview_panel(app: &mut FfrApp, _cx: &mut Context<FfrApp>) -> impl IntoElement {
    let p = app.p;
    let panel = card(p).w(px(320.)).flex_none().h_full();
    let (Some(id), Some(s)) = (app.results.focus, app.session.as_ref()) else {
        return panel
            .items_center()
            .justify_center()
            .child(widgets::muted(p, "Select a file to preview it."))
            .into_any_element();
    };
    let Some(h) = s.hits.get(id as usize).copied() else {
        return panel.into_any_element();
    };
    app.preview.request(id, s);
    let extra = s.extra(&h).cloned();
    let mut body = div().flex().flex_col().gap(px(10.)).child(
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(s.display_name(&h)),
    );
    match app.preview.get(id) {
        None => body = body.child(small(p, "Loading preview…")),
        Some(pv) => {
            if let Some(image) = &pv.image {
                body = body.child(
                    div()
                        .w_full()
                        .h(px(220.))
                        .rounded(px(10.))
                        .bg(p.surface2)
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .child(img(image.clone()).max_w_full().max_h(px(220.))),
                );
            } else if let Some(text) = &pv.text {
                body = body.child(
                    div()
                        .id("textpv")
                        .max_h(px(240.))
                        .overflow_y_scroll()
                        .p(px(8.))
                        .rounded(px(8.))
                        .bg(p.surface2)
                        .font_family(MONO)
                        .text_size(px(11.5))
                        .child(text.chars().take(4096).collect::<String>()),
                );
            }
            if let Some(e) = &pv.error {
                body = body.child(banner(p, p.warning, Icon::Alert, e.clone()));
            }
            if pv.image.is_none() && pv.text.is_none() && !pv.hex.is_empty() {
                let mut hex = div()
                    .id("hex")
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .p(px(8.))
                    .rounded(px(8.))
                    .bg(p.surface2)
                    .font_family(MONO)
                    .text_size(px(10.5));
                for (off, bytes, ascii) in
                    widgets::hex_lines(&pv.hex[..pv.hex.len().min(1024)], h.offset)
                {
                    hex = hex.child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .whitespace_nowrap()
                            .child(div().text_color(p.faint).child(off))
                            .child(div().child(bytes))
                            .child(div().text_color(p.accent).child(ascii)),
                    );
                }
                body = body.child(small(p, "First bytes (hex)")).child(hex);
            }
        }
    }
    let row = |k: &str, v: String| {
        div()
            .flex()
            .gap(px(10.))
            .child(
                div()
                    .w(px(90.))
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(p.faint)
                    .child(k.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .font_family(MONO)
                    .text_size(px(12.))
                    .child(v),
            )
    };
    let mut meta = div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(row(
            "Size",
            format!("{} ({} bytes)", human_size(h.len), h.len),
        ))
        .child(row("Offset", format!("0x{:x}", h.offset)))
        .child(row("Confidence", h.confidence.label().into()))
        .child(row(
            "Found by",
            if h.has(flags::QUICK) {
                "Quick scan (file system)".into()
            } else {
                "Deep scan (content)".into()
            },
        ));
    if let Some(e) = &extra {
        if let Some(m) = &e.meta {
            if m.width > 0 {
                meta = meta.child(row("Dimensions", format!("{} × {}", m.width, m.height)));
            }
            if m.duration_ms > 0 {
                meta = meta.child(row(
                    "Duration",
                    super::fmt_duration(Duration::from_millis(m.duration_ms as u64)),
                ));
            }
            if let Some(t) = &m.title {
                meta = meta.child(row("Title", t.clone()));
            }
        }
        if let Some(path) = &e.path {
            meta = meta.child(row("Original path", format!("/{path}")));
        }
        if let Some(t) = e.modified {
            meta = meta.child(row("Modified", fmt_time(t)));
        }
        if let Some(t) = e.created {
            meta = meta.child(row("Created", fmt_time(t)));
        }
        if e.extents.len() > 1 {
            meta = meta.child(row("Fragments", e.extents.len().to_string()));
        }
    }
    if h.has(flags::TRUNCATED) {
        meta = meta.child(row("Note", "Cut short; may be incomplete".into()));
    }
    if h.has(flags::BAD_SECTORS) {
        meta = meta.child(row("Note", "Overlaps unreadable sectors".into()));
    }
    panel
        .id("preview")
        .overflow_y_scroll()
        .child(body)
        .child(meta)
        .into_any_element()
}
