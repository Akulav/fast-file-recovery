//! The window around the screens: the sidebar with the 1 → 4 step flow, dialogs, toasts and the keyboard.

use gpui::{div, img, prelude::*, px, AnyElement, Context, FontWeight, KeyDownEvent, Window};

use crate::app::{Dialog, FfrApp, Screen};
use crate::branding::{MADE_BY, VERSION};
use crate::install::StartupOffer;
use crate::screens;
use crate::theme::{Palette, FONT};
use crate::widgets::{self, button, icon, small, Icon, Kind, ToastKind};

fn app_icon() -> std::sync::Arc<gpui::Image> {
    static ICON: std::sync::OnceLock<std::sync::Arc<gpui::Image>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        std::sync::Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::Png,
            crate::branding::ICON_256.to_vec(),
        ))
    })
    .clone()
}

impl FfrApp {
    fn sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let has_scan = self.scan.is_some() || self.session.is_some();
        let has_hits = self.session.as_ref().is_some_and(|s| !s.hits.is_empty());
        let steps = [
            (Screen::Source, "Source", Icon::HardDrive, true, has_scan),
            (
                Screen::Scan,
                "Scan",
                Icon::Scan,
                self.scan.is_some(),
                self.scan.as_ref().is_some_and(|s| s.done.is_some()),
            ),
            (
                Screen::Results,
                "Results",
                Icon::List,
                has_hits || self.scan.is_some(),
                self.results.sel_count > 0,
            ),
            (
                Screen::Recover,
                "Recover",
                Icon::Recover,
                self.results.sel_count > 0 || self.recover.summary.is_some(),
                self.recover.summary.is_some(),
            ),
        ];
        let mut nav = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(label(p, "RECOVERY"));
        for (i, (screen, name, ic, reachable, done)) in steps.into_iter().enumerate() {
            nav = nav.child(nav_item(
                p,
                cx,
                screen,
                &format!("{}", i + 1),
                name,
                ic,
                reachable,
                done,
                self.screen == screen,
            ));
        }
        nav = nav
            .child(div().h(px(10.)))
            .child(label(p, "APP"))
            .child(nav_item(
                p,
                cx,
                Screen::Settings,
                "",
                "Settings",
                Icon::Settings,
                true,
                false,
                self.screen == Screen::Settings,
            ))
            .child(nav_item(
                p,
                cx,
                Screen::About,
                "",
                "About",
                Icon::Info,
                true,
                false,
                self.screen == Screen::About,
            ));

        let update = self.updater.available().map(|r| {
            div()
                .id("update-pill")
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(99.))
                .bg(p.accent_soft)
                .text_color(p.accent)
                .text_size(px(12.))
                .cursor_pointer()
                .child(icon(Icon::Download, 14., p.accent))
                .child(format!("Update to v{}", r.version))
                .on_click(cx.listener(|app, _, _, cx| {
                    app.screen = Screen::About;
                    cx.notify();
                }))
        });
        div()
            .w(px(240.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(14.))
            .p(px(14.))
            .border_r_1()
            .border_color(p.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(6.))
                    .child(img(app_icon()).size(px(36.)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Fast File Recovery"),
                            )
                            .child(small(p, "Get deleted files back")),
                    ),
            )
            .child(nav)
            .child(div().flex_1())
            .children(update)
            .child(
                div()
                    .px(px(6.))
                    .child(small(p, format!("{MADE_BY} · v{VERSION}"))),
            )
    }

    fn overlays(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.p;
        let mut out = Vec::new();
        if !self.toasts.list.is_empty() {
            let mut stack = div()
                .absolute()
                .bottom(px(16.))
                .right(px(16.))
                .w(px(380.))
                .flex()
                .flex_col()
                .gap(px(8.));
            for t in &self.toasts.list {
                let (c, ic) = match t.kind {
                    ToastKind::Info => (p.accent, Icon::Info),
                    ToastKind::Success => (p.success, Icon::Check),
                    ToastKind::Warning => (p.warning, Icon::Alert),
                    ToastKind::Error => (p.danger, Icon::Alert),
                };
                let id = t.id;
                stack = stack.child(
                    div()
                        .id(("toast", id as usize))
                        .flex()
                        .items_start()
                        .gap(px(10.))
                        .p(px(12.))
                        .rounded(px(12.))
                        .bg(p.surface)
                        .border_1()
                        .border_color(Palette::soft(c, 0.5))
                        .shadow_lg()
                        .child(icon(ic, 17., c))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(px(13.))
                                .child(t.text.clone()),
                        )
                        .child(
                            div()
                                .id(("toast-x", id as usize))
                                .cursor_pointer()
                                .child(icon(Icon::X, 14., p.faint))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.toasts.close(id);
                                    cx.notify();
                                })),
                        ),
                );
            }
            out.push(stack.into_any_element());
        }
        if self.dialog.is_some() {
            let d = self.dialog_body(window, cx);
            out.push(
                div()
                    .id("scrim")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .bg(p.scrim)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(widgets::card(p).w(px(480.)).p(px(22.)).shadow_lg().child(d))
                    .into_any_element(),
            );
        }
        out
    }

    fn dialog_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let row = || div().flex().flex_wrap().gap(px(8.)).mt(px(6.));
        let list = |items: &[String]| {
            div()
                .flex()
                .flex_col()
                .children(items.iter().map(|v| widgets::mono(p, format!("• {v}"))))
        };
        match self.dialog.as_ref() {
            Some(Dialog::LockFailed(vols)) => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(widgets::section_title(p, "Couldn't lock the disk"))
                .child(widgets::muted(p, "These volumes are in use by other programs:"))
                .child(list(vols))
                .child(widgets::muted(p, "Close programs that use them and retry, or continue without locking (the system may write to the disk)."))
                .child(
                    row()
                        .child(button("d-retry", p, Some(Icon::Refresh), "Retry", Kind::Primary, true).on_click(cx.listener(|app, _, _, cx| {
                            app.dialog = None;
                            app.request_scan(false, true);
                            cx.notify();
                        })))
                        .child(button("d-unlocked", p, Some(Icon::Unlock), "Continue unlocked", Kind::Secondary, true).on_click(cx.listener(|app, _, _, cx| {
                            app.dialog = None;
                            app.request_scan(true, true);
                            cx.notify();
                        })))
                        .child(cancel(p, cx)),
                )
                .into_any_element(),
            Some(Dialog::ConfirmUnmount(mounts)) => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(widgets::section_title(p, "Unmount the disk?"))
                .child(widgets::muted(p, "Locking unmounts these so nothing can write to the disk while it is scanned:"))
                .child(list(mounts))
                .child(
                    row()
                        .child(button("d-unmount", p, Some(Icon::Lock), "Unmount and scan", Kind::Primary, true).on_click(cx.listener(|app, _, _, cx| {
                            app.dialog = None;
                            app.request_scan(false, true);
                            cx.notify();
                        })))
                        .child(button("d-nolock", p, Some(Icon::Unlock), "Scan without locking", Kind::Secondary, true).on_click(cx.listener(|app, _, _, cx| {
                            app.dialog = None;
                            app.request_scan(true, true);
                            cx.notify();
                        })))
                        .child(cancel(p, cx)),
                )
                .into_any_element(),
            Some(Dialog::Install(offer)) => {
                let offer = offer.clone();
                let (title, text, action) = match &offer {
                    StartupOffer::UpdateInstalled { root, installed } => (
                        "Update the installed copy?",
                        format!(
                            "{} is installed in {}. This file is version {VERSION}. Your settings and saved scans stay where they are.",
                            installed.as_deref().map(|v| format!("Version {v}")).unwrap_or_else(|| "An older version".into()),
                            root.display()
                        ),
                        "Update installed copy",
                    ),
                    _ => (
                        "Install Fast File Recovery?",
                        "Choose a folder. The app and everything it saves (settings, saved scans, logs) go there, and updates keep using it. Nothing is installed system-wide.".to_string(),
                        "Install",
                    ),
                };
                let mut d = div().flex().flex_col().gap(px(10.)).child(widgets::section_title(p, title)).child(widgets::muted(p, text));
                if matches!(offer, StartupOffer::Install { .. }) {
                    d = d
                        .child(small(p, "Install folder"))
                        .child(self.install_dir.render("install-dir", p, window, Some(Icon::Folder)))
                        .child(small(p, "Also adds an app-menu entry and the fast-file-recovery command."));
                }
                if let Some(e) = &self.install_error {
                    d = d.child(div().text_color(p.danger).text_size(px(12.5)).child(e.clone()));
                }
                d.child(
                    row()
                        .child(button("d-install", p, Some(Icon::Download), action, Kind::Primary, true).on_click(cx.listener(move |app, _, _, cx| {
                            let result = match &offer {
                                StartupOffer::UpdateInstalled { root, .. } => crate::install::install_and_relaunch(root),
                                _ => crate::install::parse_install_dir(&app.install_dir.text).and_then(|dir| crate::install::install_and_relaunch(&dir)),
                            };
                            match result {
                                Ok(()) => {
                                    app.dialog = None;
                                    app.close_requested = true;
                                }
                                Err(e) => app.install_error = Some(e),
                            }
                            cx.notify();
                        })))
                        .child(button("d-run", p, None, "Just run it", Kind::Secondary, true).on_click(cx.listener(|app, _, _, cx| {
                            app.dialog = None;
                            cx.notify();
                        }))),
                )
                .into_any_element()
            }
            Some(Dialog::Resume { session, unlocked, unmount }) => {
                let (unlocked, unmount) = (*unlocked, *unmount);
                let pct = if session.source.device.size > 0 { session.bytes_scanned() as f64 / session.source.device.size as f64 * 100.0 } else { 0.0 };
                let text = format!("A scan of this disk stopped at {pct:.0}% with {} files found. Continue where it stopped, or start over.", session.hits.len());
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(widgets::section_title(p, "Resume the previous scan?"))
                    .child(widgets::muted(p, text))
                    .child(
                        row()
                            .child(button("d-resume", p, Some(Icon::Play), "Resume", Kind::Primary, true).on_click(cx.listener(move |app, _, _, cx| {
                                if let Some(Dialog::Resume { session, .. }) = app.dialog.take() {
                                    app.start_scan_now(Some(*session), unlocked, unmount);
                                }
                                cx.notify();
                            })))
                            .child(button("d-over", p, Some(Icon::Refresh), "Start over", Kind::Secondary, true).on_click(cx.listener(move |app, _, _, cx| {
                                app.dialog = None;
                                app.start_scan_now(None, unlocked, unmount);
                                cx.notify();
                            }))),
                    )
                    .into_any_element()
            }
            Some(Dialog::Imaging) => {
                let mut d = div().flex().flex_col().gap(px(10.)).child(widgets::section_title(p, "Creating disk image"));
                if let Some(img) = &self.imaging {
                    let f = if img.total > 0 { img.done as f32 / img.total as f32 } else { 0.0 };
                    d = d
                        .child(widgets::muted(p, img.dest.display().to_string()))
                        .child(widgets::progress_bar(p, f, p.accent))
                        .child(widgets::mono(
                            p,
                            format!(
                                "{:.0}% · {} / {} · {}/s{}",
                                f * 100.0,
                                ffr_core::util::human_size(img.done),
                                ffr_core::util::human_size(img.total),
                                ffr_core::util::human_size(img.bps as u64),
                                if img.bad > 0 { format!(" · {} unreadable", ffr_core::util::human_size(img.bad)) } else { String::new() }
                            ),
                        ));
                    d = match &img.finished {
                        None => d.child(row().child(button("d-img-cancel", p, Some(Icon::Stop), "Cancel", Kind::Danger, true).on_click(cx.listener(|app, _, _, cx| {
                            if let Some(i) = &app.imaging {
                                i.handle.cancel();
                            }
                            cx.notify();
                        })))),
                        Some(Ok(path)) => {
                            let path = path.clone();
                            d.child(
                                row()
                                    .child(button("d-img-scan", p, Some(Icon::Scan), "Scan this image", Kind::Primary, true).on_click(cx.listener(move |app, _, _, cx| {
                                        app.dialog = None;
                                        match ffr_core::device::image_device(&path) {
                                            Ok(dev) => {
                                                app.selected = Some((dev.id.clone(), None));
                                                if !app.devices.images.iter().any(|x| x.id == dev.id) {
                                                    app.devices.images.push(dev);
                                                }
                                                app.screen = Screen::Source;
                                            }
                                            Err(e) => app.toasts.error(e.to_string()),
                                        }
                                        cx.notify();
                                    })))
                                    .child(close(p, cx)),
                            )
                        }
                        Some(Err(e)) => d.child(widgets::banner(p, p.danger, Icon::Alert, e.clone())).child(row().child(close(p, cx))),
                    };
                }
                d.into_any_element()
            }
            None => div().into_any_element(),
        }
    }

    // ------------------------------------------------------------ keyboard

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let cmd = k.modifiers.control || k.modifiers.platform;
        // Typing into a field first.
        let paste = if cmd && k.key == "v" {
            cx.read_from_clipboard().and_then(|c| c.text())
        } else {
            None
        };
        if self.search.focus.is_focused(window) {
            if self.search.key(k, paste.clone()) {
                self.results.search = self.search.text.clone();
                self.results.dirty = true;
                cx.notify();
                return;
            }
        } else if self.install_dir.focus.is_focused(window) && self.install_dir.key(k, paste) {
            self.install_error = None;
            cx.notify();
            return;
        }
        if k.key == "escape" {
            if self.search.focus.is_focused(window) || self.install_dir.focus.is_focused(window) {
                window.focus(&self.root_focus);
            } else if self.dialog.is_some() && !matches!(self.dialog, Some(Dialog::Imaging)) {
                self.dialog = None;
            }
            cx.notify();
            return;
        }
        if self.dialog.is_some() {
            return;
        }
        let typing = self.search.focus.is_focused(window);
        match (cmd, k.key.as_str()) {
            (true, "o") => self.open_image(),
            (false, "f5") => self.devices.refresh(),
            (true, "f") if self.session.is_some() => {
                self.screen = Screen::Results;
                window.focus(&self.search.focus);
            }
            (true, "r") if self.results.sel_count > 0 => self.screen = Screen::Recover,
            _ if self.screen == Screen::Results
                && !(typing && !matches!(k.key.as_str(), "up" | "down" | "enter")) =>
            {
                if !screens::results::key(self, k, cmd) {
                    return;
                }
            }
            _ => return,
        }
        cx.notify();
    }
}

fn label(p: Palette, text: &str) -> impl IntoElement {
    div()
        .px(px(10.))
        .pt(px(6.))
        .pb(px(2.))
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.faint)
        .child(text.to_string())
}

#[allow(clippy::too_many_arguments)]
fn nav_item(
    p: Palette,
    cx: &mut Context<FfrApp>,
    screen: Screen,
    num: &str,
    name: &str,
    ic: Icon,
    reachable: bool,
    done: bool,
    on: bool,
) -> impl IntoElement {
    let hover = p.surface2;
    let lead = if done {
        div()
            .size(px(20.))
            .rounded(px(10.))
            .bg(p.success)
            .flex()
            .items_center()
            .justify_center()
            .child(icon(Icon::Check, 12., p.on_accent))
            .into_any_element()
    } else if num.is_empty() {
        div()
            .w(px(20.))
            .flex()
            .justify_center()
            .child(icon(ic, 16., if on { p.accent } else { p.faint }))
            .into_any_element()
    } else {
        div()
            .size(px(20.))
            .rounded(px(10.))
            .border_1()
            .border_color(if on { p.accent } else { p.border2 })
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(11.))
            .text_color(if on { p.accent } else { p.faint })
            .child(num.to_string())
            .into_any_element()
    };
    div()
        .id(("nav", screen as usize))
        .relative()
        .h(px(38.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(10.))
        .when(on, |d| {
            d.bg(p.surface2)
                .text_color(p.text)
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!on && reachable, move |d| {
            d.text_color(p.muted)
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
        })
        .when(!reachable, |d| d.text_color(p.faint).opacity(0.55))
        .when(on, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(11.))
                    .w(px(3.))
                    .h(px(16.))
                    .rounded(px(2.))
                    .bg(p.accent),
            )
        })
        .child(lead)
        .child(div().flex_1().child(name.to_string()))
        .when(reachable, |d| {
            d.on_click(cx.listener(move |app, _, _, cx| {
                app.screen = screen;
                cx.notify();
            }))
        })
}

fn cancel(p: Palette, cx: &mut Context<FfrApp>) -> impl IntoElement {
    button("d-cancel", p, None, "Cancel", Kind::Ghost, true).on_click(cx.listener(
        |app, _, _, cx| {
            app.dialog = None;
            cx.notify();
        },
    ))
}

fn close(p: Palette, cx: &mut Context<FfrApp>) -> impl IntoElement {
    button("d-close", p, None, "Close", Kind::Secondary, true).on_click(cx.listener(
        |app, _, _, cx| {
            app.dialog = None;
            cx.notify();
        },
    ))
}

impl Render for FfrApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.close_requested {
            self.close_requested = false;
            self.settings.save_now();
            window.remove_window();
        }
        let p = self.p;
        let page = match self.screen {
            Screen::Source => screens::source::ui(self, window, cx),
            Screen::Scan => screens::scan::ui(self, window, cx),
            Screen::Results => screens::results::ui(self, window, cx),
            Screen::Recover => screens::recover::ui(self, window, cx),
            Screen::Settings => screens::settings::ui(self, window, cx),
            Screen::About => screens::about::ui(self, window, cx),
        };
        let overlays = self.overlays(window, cx);
        div()
            .id("root")
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .relative()
            .flex()
            .bg(p.bg)
            .font_family(FONT)
            .text_color(p.text)
            .text_size(px(13.))
            .child(self.sidebar(cx))
            .child(div().flex_1().h_full().min_w(px(0.)).child(page))
            .children(overlays)
    }
}

/// A screen that scrolls, padded, at a readable width.
pub fn page(app: &FfrApp, id: &'static str, max_w: f32, content: impl IntoElement) -> AnyElement {
    div()
        .id(id)
        .size_full()
        .overflow_y_scroll()
        .track_scroll(&app.page_scroll)
        .child(
            div()
                .w_full()
                .max_w(px(max_w))
                .mx_auto()
                .px(px(26.))
                .py(px(22.))
                .flex()
                .flex_col()
                .gap(px(18.))
                .child(content),
        )
        .into_any_element()
}
