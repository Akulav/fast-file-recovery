//! Building blocks shared by the screens: icons (embedded Lucide SVGs, tinted), a one-line text field,
//! buttons, cards, chips, banners, segmented choices, switches, toasts and tooltips.

pub mod charts;
pub mod disk_card;

use std::borrow::Cow;
use std::time::{Duration, Instant};

use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, svg, AnyView, App, AssetSource,
    Context, Div, FocusHandle, FontWeight, Keystroke, Rgba, SharedString, Stateful, Window,
};

use crate::theme::{Palette, MONO};
use ffr_core::device::BusType;
use ffr_core::kinds::Category;

// ---------------------------------------------------------------------------------------------
// Icons
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    HardDrive,
    Usb,
    SdCard,
    Disc,
    Image,
    Film,
    Music,
    FileText,
    Archive,
    Box,
    Search,
    Settings,
    Info,
    Play,
    Pause,
    Stop,
    Refresh,
    Check,
    X,
    Lock,
    Unlock,
    Download,
    Alert,
    Scan,
    List,
    Recover,
    Folder,
    Save,
    Shield,
    Copy,
    ArrowRight,
    Cpu,
}

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        impl Icon {
            pub fn path(self) -> &'static str {
                match self { $(Icon::$name => concat!("icons/", $file)),* }
            }
        }
        fn icon_bytes(path: &str) -> Option<&'static [u8]> {
            match path {
                $(concat!("icons/", $file) => Some(include_bytes!(concat!("../../../../assets/ui-icons/", $file))),)*
                _ => None,
            }
        }
    };
}

icons! {
    HardDrive => "hard-drive.svg", Usb => "usb.svg", SdCard => "sd-card.svg", Disc => "disc.svg", Image => "image.svg",
    Film => "film.svg", Music => "music.svg", FileText => "file-text.svg", Archive => "archive.svg", Box => "box.svg",
    Search => "search.svg", Settings => "settings.svg", Info => "info.svg", Play => "play.svg", Pause => "pause.svg",
    Stop => "square.svg", Refresh => "refresh.svg", Check => "check.svg", X => "x.svg", Lock => "lock.svg",
    Unlock => "unlock.svg", Download => "download.svg", Alert => "alert.svg", Scan => "scan.svg", List => "list.svg",
    Recover => "recover.svg", Folder => "folder.svg", Save => "save.svg", Shield => "shield.svg", Copy => "copy.svg",
    ArrowRight => "arrow-right.svg", Cpu => "cpu.svg",
}

impl Icon {
    pub fn for_category(c: Category) -> Icon {
        match c {
            Category::Images => Icon::Image,
            Category::Video => Icon::Film,
            Category::Audio => Icon::Music,
            Category::Documents => Icon::FileText,
            Category::Archives => Icon::Archive,
            Category::Other => Icon::Box,
        }
    }

    pub fn for_bus(b: BusType, image_file: bool) -> Icon {
        if image_file {
            return Icon::Disc;
        }
        match b {
            BusType::Usb => Icon::Usb,
            BusType::Sd => Icon::SdCard,
            BusType::Nvme => Icon::Cpu,
            _ => Icon::HardDrive,
        }
    }
}

/// The UI icons, embedded in the binary.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(icon_bytes(path).map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

pub fn icon(i: Icon, size: f32, color: Rgba) -> impl IntoElement {
    svg()
        .path(i.path())
        .size(px(size))
        .flex_none()
        .text_color(color)
}

// ---------------------------------------------------------------------------------------------
// Text field
// ---------------------------------------------------------------------------------------------

/// One line of text: typing, Backspace, Ctrl+Backspace (a word), Ctrl+V, Ctrl+A clears.
pub struct Field {
    pub text: String,
    pub focus: FocusHandle,
    pub hint: &'static str,
}

impl Field {
    pub fn new<T: 'static>(cx: &mut Context<T>, text: String, hint: &'static str) -> Self {
        Self {
            text,
            focus: cx.focus_handle(),
            hint,
        }
    }

    pub fn key(&mut self, k: &Keystroke, paste: Option<String>) -> bool {
        edit(&mut self.text, k, paste)
    }

    pub fn render(
        &self,
        id: &'static str,
        p: Palette,
        window: &Window,
        lead: Option<Icon>,
    ) -> Stateful<Div> {
        let focused = self.focus.is_focused(window);
        let empty = self.text.is_empty();
        let shown = if empty {
            self.hint.to_string()
        } else {
            self.text.clone()
        };
        let focus = self.focus.clone();
        div()
            .id(id)
            .track_focus(&self.focus)
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, _| {
                window.focus(&focus)
            })
            .h(px(34.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .overflow_hidden()
            .rounded(px(10.))
            .bg(p.surface)
            .border_1()
            .border_color(if focused { p.accent } else { p.border2 })
            .cursor_text()
            .when_some(lead, |d, i| d.child(icon(i, 15., p.faint)))
            .child(
                div()
                    .whitespace_nowrap()
                    .text_color(if empty { p.faint } else { p.text })
                    .child(shown),
            )
            .when(focused, |d| {
                d.child(div().w(px(1.5)).h(px(17.)).ml(px(-6.)).bg(p.accent))
            })
    }
}

pub fn edit(text: &mut String, k: &Keystroke, paste: Option<String>) -> bool {
    let cmd = k.modifiers.control || k.modifiers.platform;
    if let Some(p) = paste {
        let clean: String = p.chars().filter(|c| !c.is_control()).collect();
        text.push_str(clean.trim());
        return true;
    }
    match k.key.as_str() {
        "backspace" if cmd => {
            let cut = text
                .trim_end()
                .rfind(|c: char| c.is_whitespace() || c == '/' || c == '\\')
                .map(|i| i + 1)
                .unwrap_or(0);
            text.truncate(cut);
            true
        }
        "backspace" => text.pop().is_some(),
        "a" if cmd => {
            text.clear();
            true
        }
        _ => match k.key_char.as_ref().filter(|_| !cmd) {
            Some(ch) if !ch.chars().any(char::is_control) && text.len() < 1024 => {
                text.push_str(ch);
                true
            }
            _ => false,
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Buttons, cards, chips
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn button(
    id: impl Into<gpui::ElementId>,
    p: Palette,
    i: Option<Icon>,
    label: impl Into<SharedString>,
    kind: Kind,
    enabled: bool,
) -> Stateful<Div> {
    let fg = match kind {
        Kind::Primary => p.on_accent,
        Kind::Danger => p.danger,
        Kind::Secondary => p.text,
        Kind::Ghost => p.muted,
    };
    let b = div()
        .id(id.into())
        .h(px(34.))
        .px(px(14.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .rounded(px(10.))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(fg)
        .when_some(i, |d, i| d.child(icon(i, 15., fg)))
        .child(label.into());
    let b = match kind {
        Kind::Primary => b.bg(linear_gradient(
            135.,
            linear_color_stop(p.brand_a, 0.),
            linear_color_stop(p.brand_b, 1.),
        )),
        Kind::Secondary | Kind::Danger => b.bg(p.surface2).border_1().border_color(p.border2),
        Kind::Ghost => b,
    };
    if enabled {
        let hover = p.raised;
        b.cursor_pointer()
            .when(kind == Kind::Primary, |b| b.hover(|s| s.opacity(0.9)))
            .when(kind != Kind::Primary, move |b| {
                b.hover(move |s| s.bg(hover))
            })
            .active(|s| s.opacity(0.8))
    } else {
        b.opacity(0.42)
    }
}

pub fn card(p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(18.))
        .rounded(px(16.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
}

pub fn section_title(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text)
        .child(text.into())
}

pub fn muted(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(p.muted)
        .child(text.into())
}

pub fn small(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .text_color(p.faint)
        .child(text.into())
}

pub fn mono(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(12.5))
        .text_color(p.text)
        .child(text.into())
}

pub fn chip(p: Palette, text: impl Into<SharedString>, color: Rgba) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .px(px(8.))
        .py(px(2.))
        .rounded(px(99.))
        .bg(Palette::soft(color, if p.dark { 0.16 } else { 0.12 }))
        .text_color(color)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(text.into())
}

pub fn banner(p: Palette, color: Rgba, i: Icon, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(14.))
        .py(px(10.))
        .rounded(px(12.))
        .bg(Palette::soft(color, 0.10))
        .border_1()
        .border_color(Palette::soft(color, 0.45))
        .child(icon(i, 17., color))
        .child(
            div()
                .flex_1()
                .text_size(px(13.))
                .text_color(p.text)
                .child(text.into()),
        )
}

/// The screen's title, its one-line context, and its main actions on the right.
pub fn top_bar(
    p: Palette,
    title: &str,
    context: impl Into<SharedString>,
    right: impl IntoElement,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.))
                .child(
                    div()
                        .text_size(px(24.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.faint)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(context.into()),
                ),
        )
        .child(div().flex().flex_none().gap(px(8.)).child(right))
}

/// A switch drawn like a Windows 11 toggle (the caller adds `.on_click`).
pub fn switch(id: impl Into<gpui::ElementId>, p: Palette, on: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .w(px(40.))
        .h(px(22.))
        .px(px(3.))
        .flex_none()
        .rounded(px(11.))
        .flex()
        .items_center()
        .cursor_pointer()
        .when(on, |d| d.bg(p.accent).justify_end())
        .when(!on, |d| d.bg(p.raised))
        .child(div().size(px(16.)).rounded(px(8.)).bg(gpui::rgb(0xffffff)))
}

/// One option of a segmented choice (the caller adds `.on_click`).
pub fn segment(
    id: impl Into<gpui::ElementId>,
    p: Palette,
    label: impl Into<SharedString>,
    on: bool,
) -> Stateful<Div> {
    let hover = p.raised;
    div()
        .id(id.into())
        .h(px(30.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .cursor_pointer()
        .text_size(px(13.))
        .when(on, |d| {
            d.bg(p.surface)
                .text_color(p.text)
                .font_weight(FontWeight::SEMIBOLD)
                .border_1()
                .border_color(p.border2)
        })
        .when(!on, move |d| {
            d.text_color(p.muted).hover(move |s| s.bg(hover))
        })
        .child(label.into())
}

pub fn segments(p: Palette) -> Div {
    div()
        .flex()
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(10.))
        .bg(p.surface2)
}

pub fn progress_bar(p: Palette, fraction: f32, color: Rgba) -> Div {
    div().h(px(6.)).w_full().rounded(px(3.)).bg(p.raised).child(
        div()
            .h_full()
            .w(gpui::relative(fraction.clamp(0., 1.)))
            .rounded(px(3.))
            .bg(color),
    )
}

/// Move `current` toward `target` smoothly (progress values).
pub fn lerp_towards(current: &mut f32, target: f32, dt: f32) {
    let k = 1.0 - (-dt * 10.0).exp();
    *current += (target - *current) * k;
    if (*current - target).abs() < 0.0005 {
        *current = target;
    }
}

/// Lines of a hex dump: offset, 16 bytes, ASCII.
pub fn hex_lines(bytes: &[u8], base: u64) -> Vec<(String, String, String)> {
    bytes
        .chunks(16)
        .enumerate()
        .map(|(row, chunk)| {
            let mut hex = String::with_capacity(52);
            for i in 0..16 {
                match chunk.get(i) {
                    Some(b) => hex.push_str(&format!("{b:02x} ")),
                    None => hex.push_str("   "),
                }
                if i == 7 {
                    hex.push(' ');
                }
            }
            let ascii: String = chunk
                .iter()
                .map(|&b| {
                    if (0x20..0x7F).contains(&b) {
                        b as char
                    } else {
                        '·'
                    }
                })
                .collect();
            (format!("{:08x}", base + row as u64 * 16), hex, ascii)
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Tooltip
// ---------------------------------------------------------------------------------------------

pub struct Tip {
    text: SharedString,
    p: Palette,
}

impl Render for Tip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(360.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(8.))
            .bg(self.p.raised)
            .border_1()
            .border_color(self.p.border2)
            .text_color(self.p.text)
            .text_size(px(12.))
            .font_family(crate::theme::FONT)
            .child(self.text.clone())
    }
}

pub fn tip(
    p: Palette,
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| {
        cx.new(|_| Tip {
            text: text.clone(),
            p,
        })
        .into()
    }
}

// ---------------------------------------------------------------------------------------------
// Toasts: bottom right, auto-hide after 4 s; errors stay until closed
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub text: String,
    pub created: Instant,
}

#[derive(Default)]
pub struct Toasts {
    pub list: Vec<Toast>,
    next: u64,
}

impl Toasts {
    pub fn push(&mut self, kind: ToastKind, text: impl Into<String>) {
        self.next += 1;
        self.list.push(Toast {
            id: self.next,
            kind,
            text: text.into(),
            created: Instant::now(),
        });
        if self.list.len() > 5 {
            self.list.remove(0);
        }
    }
    pub fn info(&mut self, t: impl Into<String>) {
        self.push(ToastKind::Info, t);
    }
    pub fn success(&mut self, t: impl Into<String>) {
        self.push(ToastKind::Success, t);
    }
    pub fn warning(&mut self, t: impl Into<String>) {
        self.push(ToastKind::Warning, t);
    }
    pub fn error(&mut self, t: impl Into<String>) {
        self.push(ToastKind::Error, t);
    }
    /// Drop expired toasts; true when one went.
    pub fn expire(&mut self) -> bool {
        let before = self.list.len();
        self.list
            .retain(|t| t.kind == ToastKind::Error || t.created.elapsed() < Duration::from_secs(4));
        before != self.list.len()
    }
    pub fn close(&mut self, id: u64) {
        self.list.retain(|t| t.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: &str, ch: Option<&str>, ctrl: bool) -> Keystroke {
        Keystroke {
            modifiers: gpui::Modifiers {
                control: ctrl,
                ..Default::default()
            },
            key: k.into(),
            key_char: ch.map(str::to_string),
        }
    }

    #[test]
    fn field_editing() {
        let mut f = String::new();
        assert!(edit(&mut f, &key("j", Some("j"), false), None));
        assert!(edit(&mut f, &key("v", None, true), Some(" pg\n".into())));
        assert_eq!(f, "jpg");
        assert!(edit(&mut f, &key("backspace", None, false), None));
        assert_eq!(f, "jp");
        assert!(!edit(&mut f, &key("f", None, true), None));
        f = "C:\\Users\\me".into();
        assert!(edit(&mut f, &key("backspace", None, true), None));
        assert_eq!(f, "C:\\Users\\");
    }

    #[test]
    fn every_icon_is_embedded() {
        for i in [
            Icon::HardDrive,
            Icon::Cpu,
            Icon::ArrowRight,
            Icon::Stop,
            Icon::Recover,
        ] {
            assert!(icon_bytes(i.path()).is_some_and(|b| b.starts_with(b"<svg")));
        }
    }

    #[test]
    fn hex_rows() {
        let l = hex_lines(b"ABCDEFGHIJKLMNOPQ", 0x10);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].0, "00000010");
        assert_eq!(l[0].2, "ABCDEFGHIJKLMNOP");
        assert_eq!(l[1].2, "Q");
    }

    #[test]
    fn toasts_expire_but_errors_stay() {
        let mut t = Toasts::default();
        t.info("a");
        t.error("b");
        t.list[0].created -= Duration::from_secs(5);
        t.list[1].created -= Duration::from_secs(5);
        assert!(t.expire());
        assert_eq!(t.list.len(), 1);
        assert_eq!(t.list[0].kind, ToastKind::Error);
    }
}
