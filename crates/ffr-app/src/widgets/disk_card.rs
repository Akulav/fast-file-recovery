//! A disk card on the Source screen: bus icon, model, size, badges, and a partition bar whose segments pick a
//! single partition to scan.

use gpui::{div, prelude::*, px, Context, FontWeight, Rgba};

use super::{chip, icon, tip, Icon};
use crate::app::FfrApp;
use crate::theme::{Palette, MONO};
use ffr_core::device::{DeviceInfo, DeviceKind, FsType};
use ffr_core::util::human_size;

fn fs_color(p: Palette, fs: &FsType) -> Rgba {
    match fs {
        FsType::Ntfs => p.images,
        FsType::Fat12 | FsType::Fat16 | FsType::Fat32 | FsType::ExFat => p.documents,
        FsType::Ext | FsType::Btrfs | FsType::Xfs => p.audio,
        FsType::Apfs | FsType::HfsPlus => p.video,
        FsType::Iso9660 => p.archives,
        _ => p.faint,
    }
}

pub fn disk_card(
    p: Palette,
    cx: &mut Context<FfrApp>,
    idx: usize,
    dev: &DeviceInfo,
    selected: bool,
    part: Option<u32>,
    busy: bool,
) -> impl IntoElement {
    let id = dev.id.clone();
    let mut badges = div().flex().flex_wrap().gap(px(6.));
    if dev.is_system {
        badges = badges.child(chip(p, "System disk", p.warning));
    }
    if dev.removable {
        badges = badges.child(chip(p, "Removable", p.audio));
    }
    if !dev.readable && dev.kind != DeviceKind::ImageFile {
        badges = badges.child(chip(p, "Needs admin", p.danger));
    }
    match dev.rotational {
        Some(true) => badges = badges.child(chip(p, "HDD", p.faint)),
        Some(false) => badges = badges.child(chip(p, "SSD", p.faint)),
        None => {}
    }
    let kind = if dev.kind == DeviceKind::ImageFile {
        "Disk image".to_string()
    } else {
        format!("{} · {}", dev.bus.label(), dev.id)
    };

    let size = dev.size.max(1) as f64;
    let mut bar = div()
        .relative()
        .h(px(24.))
        .w_full()
        .rounded(px(6.))
        .bg(p.map_unread);
    for (i, pt) in dev.partitions.iter().enumerate() {
        let left = (pt.offset as f64 / size) as f32;
        let width = (pt.len as f64 / size).max(0.012) as f32;
        let is_sel = selected && part == Some(pt.index);
        let c = fs_color(p, &pt.fs);
        let label = match &pt.label {
            Some(l) => format!("{} {l}", pt.fs.label()),
            None => pt.fs.label().to_string(),
        };
        let note = format!(
            "{label} · {} at {}{} · click to scan just this partition",
            human_size(pt.len),
            human_size(pt.offset),
            if pt.mount_points.is_empty() {
                String::new()
            } else {
                format!(" · mounted at {}", pt.mount_points.join(", "))
            }
        );
        let (pid, index) = (id.clone(), pt.index);
        bar = bar.child(
            div()
                .id(("part", idx * 1000 + i))
                .absolute()
                .top(px(1.))
                .bottom(px(1.))
                .left(gpui::relative(left))
                .w(gpui::relative(width.min(1.0 - left)))
                .px(px(4.))
                .rounded(px(5.))
                .bg(Palette::soft(c, if is_sel { 0.85 } else { 0.45 }))
                .hover(move |s| s.bg(Palette::soft(c, 0.7)))
                .when(is_sel, |d| d.border_1().border_color(p.text))
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .text_color(p.text)
                .whitespace_nowrap()
                .child(label)
                .tooltip(tip(p, note))
                .when(!busy, |d| {
                    d.cursor_pointer()
                        .on_click(cx.listener(move |app, _, _, cx| {
                            cx.stop_propagation();
                            app.selected = Some((pid.clone(), Some(index)));
                            cx.notify();
                        }))
                }),
        );
    }

    let hover = p.surface2;
    div()
        .id(("disk", idx))
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(14.))
        .rounded(px(16.))
        .bg(if selected { p.surface2 } else { p.surface })
        .border_1()
        .border_color(if selected { p.accent } else { p.border })
        .when(!selected, move |d| d.hover(move |s| s.bg(hover)))
        .when(!busy, |d| d.cursor_pointer())
        .child(
            div()
                .flex()
                .gap(px(12.))
                .child(
                    div()
                        .size(px(38.))
                        .flex_none()
                        .rounded(px(10.))
                        .bg(p.accent_soft)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(
                            Icon::for_bus(dev.bus, dev.kind == DeviceKind::ImageFile),
                            19.,
                            p.accent,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(dev.model.clone()),
                        )
                        .child(
                            div()
                                .font_family(MONO)
                                .text_size(px(11.5))
                                .text_color(p.muted)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(format!("{} · {kind}", human_size(dev.size))),
                        )
                        .child(badges),
                )
                .when(selected, |d| {
                    d.child(
                        div()
                            .size(px(20.))
                            .rounded(px(10.))
                            .bg(p.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(Icon::Check, 12., p.on_accent)),
                    )
                }),
        )
        .child(bar)
        .when(!busy, |d| {
            d.on_click(cx.listener(move |app, _, _, cx| {
                app.selected = Some((id.clone(), None));
                cx.notify();
            }))
        })
}
