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

/// Narrowest a partition segment is drawn, as a share of the bar, so tiny partitions stay clickable.
const MIN_SEGMENT: f32 = 0.012;
/// Roughly how much of the bar one label character needs (11 px text on the narrowest, ~300 px bar).
const CHAR_SHARE: f32 = 0.02;

/// The text a segment of `width` (share of the bar) can show: the full label, just the file system,
/// or nothing.
fn segment_text(label: &str, fs: &str, width: f32) -> Option<String> {
    let fits = |t: &str| (t.chars().count() as f32 + 2.0) * CHAR_SHARE <= width;
    if fits(label) {
        Some(label.to_string())
    } else if fits(fs) {
        Some(fs.to_string())
    } else {
        None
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
        let left = (pt.offset as f64 / size).clamp(0.0, 1.0) as f32;
        let width = ((pt.len as f64 / size) as f32)
            .max(MIN_SEGMENT)
            .min(1.0 - left);
        let is_sel = selected && part == Some(pt.index);
        let c = fs_color(p, &pt.fs);
        let label = match &pt.label {
            Some(l) if !l.trim().is_empty() => format!("{} {}", pt.fs.label(), l.trim()),
            _ => pt.fs.label().to_string(),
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
        // Only segments wide enough for their text get a label; narrow ones keep it in the tooltip, so
        // text never spills into a neighbour.
        let text = segment_text(&label, pt.fs.label(), width);
        let (pid, index) = (id.clone(), pt.index);
        bar = bar.child(
            // Outer box: the segment's slot, with a 1 px inset so neighbours never touch.
            div()
                .id(("part", idx * 1000 + i))
                .absolute()
                .top_0()
                .bottom_0()
                .left(gpui::relative(left))
                .w(gpui::relative(width))
                .p(px(1.))
                .tooltip(tip(p, note))
                .when(!busy, |d| {
                    d.cursor_pointer()
                        .on_click(cx.listener(move |app, _, _, cx| {
                            cx.stop_propagation();
                            app.selected = Some((pid.clone(), Some(index)));
                            cx.notify();
                        }))
                })
                .child(
                    div()
                        .size_full()
                        .min_w(px(0.))
                        .px(px(6.))
                        .rounded(px(5.))
                        .bg(Palette::soft(c, if is_sel { 0.85 } else { 0.45 }))
                        .hover(move |s| s.bg(Palette::soft(c, 0.7)))
                        .when(is_sel, |d| d.border_1().border_color(p.text))
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when_some(text, |d, t| {
                            d.child(
                                div()
                                    .min_w(px(0.))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.))
                                    .text_color(p.text)
                                    .child(t),
                            )
                        }),
                ),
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

#[cfg(test)]
mod tests {
    use super::segment_text;

    #[test]
    fn labels_only_when_they_fit() {
        let full = "NTFS Basic data partition";
        assert_eq!(segment_text(full, "NTFS", 0.9).as_deref(), Some(full));
        assert_eq!(segment_text(full, "NTFS", 0.15).as_deref(), Some("NTFS"));
        assert_eq!(segment_text(full, "NTFS", 0.012), None);
    }
}
