//! Global state, the screen router and job polling. The window draws in `shell.rs` and `screens/`;
//! everything slow runs on workers and reports through channels, polled by a short timer while a job runs (and
//! once a second otherwise), and the view redraws only when something changed.

use crate::install::StartupOffer;
use crate::preview::PreviewManager;
use crate::screens;
use crate::settings::{Settings, ThemePref};
use crate::theme::Palette;
use crate::updater::{UpdateState, Updater};
use crate::widgets::{Field, Toasts};
use crossbeam_channel::{unbounded, Receiver};
use ffr_core::carve::Confidence;
use ffr_core::device::{DeviceId, DeviceInfo, DeviceKind};
use ffr_core::error::ScanError;
use ffr_core::image::ImageEvent;
use ffr_core::kinds::Category;
use ffr_core::recover::{DestCheck, RecoverEvent, RecoverSummary};
use ffr_core::scan::{
    Phase, ScanEvent, ScanHandle, ScanMode, ScanOptions, Session, SourceSpec, Summary,
};
use ffr_core::JobHandle;
use gpui::{Context, FocusHandle, ScrollHandle, UniformListScrollHandle, Window, WindowAppearance};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Source,
    Scan,
    Results,
    Recover,
    Settings,
    About,
}

pub enum Dialog {
    LockFailed(Vec<String>),
    ConfirmUnmount(Vec<String>),
    Install(StartupOffer),
    /// A resumable checkpoint was found; keeps the lock choices made before it.
    Resume {
        session: Box<Session>,
        unlocked: bool,
        unmount: bool,
    },
    Imaging,
}

/// Device list, refreshed on a worker thread.
#[derive(Default)]
pub struct Devices {
    pub list: Vec<DeviceInfo>,
    pub images: Vec<DeviceInfo>,
    rx: Option<Receiver<Vec<DeviceInfo>>>,
    last: Option<Instant>,
    pub loaded: bool,
}

impl Devices {
    pub fn refresh(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = unbounded();
        self.rx = Some(rx);
        self.last = Some(Instant::now());
        std::thread::spawn(move || {
            let _ = tx.send(ffr_core::device::list_devices());
        });
    }

    /// Returns whether the list changed.
    fn poll(&mut self) -> bool {
        let Some(Ok(v)) = self.rx.as_ref().map(|rx| rx.try_recv()) else {
            return false;
        };
        self.rx = None;
        let changed = !self.loaded || v != self.list;
        self.list = v;
        self.loaded = true;
        changed
    }

    pub fn refreshing(&self) -> bool {
        self.rx.is_some()
    }

    pub fn find(&self, id: &DeviceId) -> Option<&DeviceInfo> {
        self.list
            .iter()
            .chain(self.images.iter())
            .find(|d| &d.id == id)
    }
}

pub struct ScanState {
    pub handle: ScanHandle,
    rx: Receiver<ScanEvent>,
    pub phase: Phase,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub bps: f64,
    pub eta: Option<Duration>,
    pub started: Instant,
    pub finished_at: Option<Instant>,
    pub paused_total: Duration,
    pub paused_since: Option<Instant>,
    pub throughput: VecDeque<f32>,
    last_sample: Instant,
    pub sector_map: Vec<u8>,
    pub warnings: Vec<String>,
    pub done: Option<Summary>,
    pub failed: Option<ScanError>,
    pub lock_desc: Option<String>,
    pub bad_ranges: usize,
    pub smooth: f32,
    pub title: String,
    pub opts: ScanOptions,
}

impl ScanState {
    pub fn running(&self) -> bool {
        self.done.is_none() && self.failed.is_none()
    }

    pub fn elapsed(&self) -> Duration {
        let end = self.finished_at.unwrap_or_else(Instant::now);
        let paused = self.paused_total + self.paused_since.map(|t| t.elapsed()).unwrap_or_default();
        end.duration_since(self.started).saturating_sub(paused)
    }

    pub fn fraction(&self) -> f32 {
        if self.bytes_total == 0 {
            0.0
        } else {
            self.bytes_done as f32 / self.bytes_total as f32
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortCol {
    Name,
    Ext,
    Size,
    Confidence,
    Offset,
    Path,
}

pub struct ResultsState {
    pub cat_on: [bool; 6],
    pub ext_off: HashSet<String>,
    pub min_size: u64,
    pub max_size: u64,
    pub min_conf: Confidence,
    pub named_only: bool,
    pub search: String,
    pub sort: SortCol,
    pub asc: bool,
    pub filtered: Vec<u32>,
    pub dirty: bool,
    pub last_build: Instant,
    pub selected: Vec<bool>,
    pub sel_count: usize,
    pub sel_bytes: u64,
    pub anchor: Option<usize>,
    pub focus: Option<u32>,
    /// (ext, category, count, bytes) over all hits.
    pub ext_counts: Vec<(String, Category, usize, u64)>,
    pub cat_counts: [(usize, u64); 6],
}

impl Default for ResultsState {
    fn default() -> Self {
        Self {
            cat_on: [true; 6],
            ext_off: HashSet::new(),
            min_size: 0,
            max_size: 0,
            min_conf: Confidence::Low,
            named_only: false,
            search: String::new(),
            sort: SortCol::Offset,
            asc: true,
            filtered: Vec::new(),
            dirty: true,
            last_build: Instant::now() - Duration::from_secs(10),
            selected: Vec::new(),
            sel_count: 0,
            sel_bytes: 0,
            anchor: None,
            focus: None,
            ext_counts: Vec::new(),
            cat_counts: [(0, 0); 6],
        }
    }
}

impl ResultsState {
    pub fn set_selected(&mut self, session: &Session, id: u32, on: bool) {
        let i = id as usize;
        if self.selected.len() < session.hits.len() {
            self.selected.resize(session.hits.len(), false);
        }
        if self.selected[i] != on {
            self.selected[i] = on;
            let len = session.hits[i].len;
            if on {
                self.sel_count += 1;
                self.sel_bytes += len;
            } else {
                self.sel_count -= 1;
                self.sel_bytes -= len;
            }
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected.iter_mut().for_each(|s| *s = false);
        self.sel_count = 0;
        self.sel_bytes = 0;
    }

    pub fn selection(&self) -> Vec<u32> {
        self.selected
            .iter()
            .enumerate()
            .filter(|(_, s)| **s)
            .map(|(i, _)| i as u32)
            .collect()
    }
}

pub struct RecoverState {
    pub dest: Option<PathBuf>,
    pub check: Option<DestCheck>,
    pub dest_rotational: bool,
    check_rx: Option<Receiver<(DestCheck, bool)>>,
    pub job: Option<(JobHandle, Receiver<RecoverEvent>)>,
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub bps: f64,
    pub current: String,
    pub summary: Option<RecoverSummary>,
    pub check_key: Option<(PathBuf, usize, u64)>,
}

impl Default for RecoverState {
    fn default() -> Self {
        Self {
            dest: None,
            check: None,
            dest_rotational: false,
            check_rx: None,
            job: None,
            files_done: 0,
            files_total: 0,
            bytes_done: 0,
            bytes_total: 0,
            bps: 0.0,
            current: String::new(),
            summary: None,
            check_key: None,
        }
    }
}

impl RecoverState {
    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    /// The destination checks are running.
    pub fn checking(&self) -> bool {
        self.check_rx.is_some()
    }

    /// Re-run destination checks on a worker when the destination or selection changes.
    pub fn ensure_check(
        &mut self,
        source: &DeviceInfo,
        devices: &[DeviceInfo],
        count: usize,
        bytes: u64,
    ) {
        let Some(dest) = self.dest.clone() else {
            return;
        };
        let key = (dest.clone(), count, bytes);
        if self.check_key.as_ref() == Some(&key) {
            return;
        }
        self.check_key = Some(key);
        self.check = None;
        let (tx, rx) = unbounded();
        self.check_rx = Some(rx);
        let source = source.clone();
        let devices = devices.to_vec();
        std::thread::spawn(move || {
            let check = ffr_core::recover::check_destination(&source, &dest, bytes);
            let disks = ffr_core::device::disks_of_path(&dest);
            let rotational = devices
                .iter()
                .any(|d| disks.contains(&d.id) && d.rotational == Some(true));
            let _ = tx.send((check, rotational));
        });
    }

    /// Returns whether a destination check finished, and the job's new events.
    fn poll(&mut self) -> (bool, Vec<RecoverEvent>) {
        let mut checked = false;
        if let Some(Ok((c, rot))) = self.check_rx.as_ref().map(|rx| rx.try_recv()) {
            self.check = Some(c);
            self.dest_rotational = rot;
            self.check_rx = None;
            checked = true;
        }
        let out = match &self.job {
            Some((_, rx)) => rx.try_iter().collect(),
            None => Vec::new(),
        };
        (checked, out)
    }
}

pub struct ImagingState {
    pub handle: JobHandle,
    rx: Receiver<ImageEvent>,
    pub dest: PathBuf,
    pub done: u64,
    pub total: u64,
    pub bps: f64,
    pub bad: u64,
    pub finished: Option<Result<PathBuf, String>>,
}

pub struct FfrApp {
    pub p: Palette,
    pub settings: Settings,
    pub screen: Screen,
    pub toasts: Toasts,
    pub devices: Devices,
    pub selected: Option<(DeviceId, Option<u32>)>,
    pub scan_mode: ScanMode,
    pub preset_label: String,
    pub settings_tab: usize,
    pub lock_disk: bool,
    pub scan: Option<ScanState>,
    pub session: Option<Session>,
    pub results: ResultsState,
    pub recover: RecoverState,
    pub imaging: Option<ImagingState>,
    pub updater: Updater,
    pub preview: PreviewManager,
    pub dialog: Option<Dialog>,
    pub is_admin: bool,
    pending_start: Option<(Receiver<Option<Session>>, bool, bool)>,
    session_io: Option<Receiver<Result<Session, String>>>,
    save_io: Option<Receiver<Result<(), String>>>,
    pub category_totals: [(u64, u64); 6],
    /// Folder typed into the install dialog (Linux).
    pub install_dir: Field,
    pub install_error: Option<String>,
    pub search: Field,
    pub root_focus: FocusHandle,
    pub table_scroll: UniformListScrollHandle,
    pub page_scroll: ScrollHandle,
    /// Something changed since the last draw (the tick redraws only then).
    pub dirty: bool,
    /// The window should close (install, update): done by the view on its next draw.
    pub close_requested: bool,
    _tasks: Vec<gpui::Task<()>>,
}

impl FfrApp {
    pub fn new(
        settings: Settings,
        startup: StartupOffer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let root_focus = cx.focus_handle();
        window.focus(&root_focus);
        cx.observe_window_appearance(window, |app, window, cx| {
            app.apply_theme(window.appearance());
            cx.notify();
        })
        .detach();
        // Job polling: every 100 ms while something runs, every second otherwise (device hot-plug on the
        // Source screen every 3 s). A tick redraws only when something changed.
        let ticker = cx.spawn(async move |this, cx| loop {
            let Ok(busy) = this.update(cx, |app, cx| app.tick(cx)) else {
                break;
            };
            cx.background_executor()
                .timer(Duration::from_millis(if busy { 100 } else { 1000 }))
                .await;
        });
        let install_dir = match &startup {
            StartupOffer::Install { suggested } => suggested.display().to_string(),
            _ => String::new(),
        };
        let mut app = Self {
            p: Palette::dark(),
            scan_mode: settings.default_mode,
            settings,
            screen: Screen::Source,
            toasts: Toasts::default(),
            devices: Devices::default(),
            selected: None,
            preset_label: "Custom".into(),
            settings_tab: 0,
            lock_disk: true,
            scan: None,
            session: None,
            results: ResultsState::default(),
            recover: RecoverState::default(),
            imaging: None,
            updater: Updater::default(),
            preview: PreviewManager::new(),
            dialog: None,
            is_admin: crate::elevate::is_elevated(),
            pending_start: None,
            session_io: None,
            save_io: None,
            category_totals: [(0, 0); 6],
            install_dir: Field::new(cx, install_dir, "Folder"),
            install_error: None,
            search: Field::new(cx, String::new(), "Search name, type or 0xOffset"),
            root_focus,
            table_scroll: UniformListScrollHandle::new(),
            page_scroll: ScrollHandle::new(),
            dirty: true,
            close_requested: false,
            _tasks: vec![ticker],
        };
        app.apply_theme(window.appearance());
        app.preset_label = screens::settings::preset_name(&app.settings.enabled_formats);
        if startup != StartupOffer::None {
            app.dialog = Some(Dialog::Install(startup));
        }
        app.devices.refresh();
        // (development aid for screenshots: FFR_START_SCREEN=settings|about)
        match std::env::var("FFR_START_SCREEN").as_deref() {
            Ok("settings") => app.screen = Screen::Settings,
            Ok("about") => app.screen = Screen::About,
            _ => {}
        }
        app
    }

    pub fn apply_theme(&mut self, system: WindowAppearance) {
        let dark = match self.settings.theme {
            ThemePref::Dark => true,
            ThemePref::Light => false,
            ThemePref::System => matches!(
                system,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        self.p = if dark {
            Palette::dark()
        } else {
            Palette::light()
        };
    }

    pub fn job_running(&self) -> bool {
        self.scan.as_ref().is_some_and(|s| s.running())
            || self.recover.running()
            || self.imaging.as_ref().is_some_and(|i| i.finished.is_none())
    }

    pub fn selected_device(&self) -> Option<&DeviceInfo> {
        let (id, _) = self.selected.as_ref()?;
        self.devices.find(id)
    }

    pub fn source_title(&self) -> String {
        let Some(dev) = self.selected_device() else {
            return "No disk selected".into();
        };
        let mut t = dev.title();
        if let Some((_, Some(pi))) = &self.selected {
            if let Some(part) = dev.partitions.iter().find(|p| p.index == *pi) {
                t.push_str(&format!(
                    " · partition {} ({})",
                    part.index,
                    part.fs.label()
                ));
            }
        }
        t
    }

    // ------------------------------------------------------------ scanning

    /// Begin the start flow: look for a resumable checkpoint first.
    pub fn request_scan(&mut self, unlocked: bool, unmount_confirmed: bool) {
        let Some(dev) = self.selected_device().cloned() else {
            self.toasts.warning("Pick a disk or image first.");
            return;
        };
        if !dev.readable && dev.kind != DeviceKind::ImageFile {
            self.toasts.error(
                "This disk can't be read without administrator rights. Restart with administrator rights first.",
            );
            return;
        }
        // Linux: locking unmounts partitions; ask first.
        let mounted: Vec<String> = dev
            .partitions
            .iter()
            .flat_map(|p| p.mount_points.iter().cloned())
            .collect();
        let needs_unmount = cfg!(target_os = "linux")
            && self.lock_disk
            && !unlocked
            && !dev.is_system
            && dev.kind == DeviceKind::PhysicalDisk
            && !mounted.is_empty();
        if needs_unmount && !unmount_confirmed {
            self.dialog = Some(Dialog::ConfirmUnmount(mounted));
            return;
        }
        let range = self.selected_range(&dev);
        let (tx, rx) = unbounded();
        self.pending_start = Some((rx, unlocked, needs_unmount));
        let dir = crate::paths::sessions_dir();
        std::thread::spawn(move || {
            let _ = tx.send(find_resumable(&dir, &dev.id, &range));
        });
    }

    fn selected_range(&self, dev: &DeviceInfo) -> Option<std::ops::Range<u64>> {
        let (_, pi) = self.selected.as_ref()?;
        let pi = (*pi)?;
        dev.partitions
            .iter()
            .find(|p| p.index == pi)
            .map(|p| p.offset..p.offset + p.len)
    }

    pub fn start_scan_now(&mut self, resume: Option<Session>, unlocked: bool, unmount: bool) {
        let Some(dev) = self.selected_device().cloned() else {
            return;
        };
        let range = self.selected_range(&dev);
        let source = SourceSpec {
            device: dev.clone(),
            range,
        };
        let s = &self.settings;
        let mut opts = ScanOptions {
            mode: self.scan_mode,
            enabled: s.enabled_formats.clone(),
            chunk_size: s.chunk_mib as usize * 1024 * 1024,
            queue_depth: s.queue_depth as usize,
            retries: s.retries,
            cluster_aligned_only: s.cluster_aligned_only,
            lock: self.lock_disk && !unlocked,
            unmount,
            checkpoint_dir: Some(crate::paths::sessions_dir()),
            ..Default::default()
        };
        let mut session = Session::new(opts.session_id.clone(), source.clone(), self.scan_mode);
        if let Some(r) = resume {
            opts.session_id = r.id.clone();
            session = Session::new(r.id.clone(), source.clone(), r.mode);
            opts.mode = r.mode;
            opts.resume = Some(Box::new(r));
        }
        self.preview.clear();
        self.results = ResultsState::default();
        self.recover = RecoverState::default();
        self.category_totals = [(0, 0); 6];
        let (handle, rx) = ffr_core::start_scan(source.clone(), opts.clone());
        self.session = Some(session);
        self.scan = Some(ScanState {
            handle,
            rx,
            phase: Phase::Preparing,
            bytes_done: 0,
            bytes_total: 0,
            bps: 0.0,
            eta: None,
            started: Instant::now(),
            finished_at: None,
            paused_total: Duration::ZERO,
            paused_since: None,
            throughput: VecDeque::new(),
            last_sample: Instant::now(),
            sector_map: vec![0; ffr_core::scan::SECTOR_MAP_CELLS],
            warnings: Vec::new(),
            done: None,
            failed: None,
            lock_desc: None,
            bad_ranges: 0,
            smooth: 0.0,
            title: self.source_title(),
            opts: ScanOptions {
                resume: None,
                ..opts
            },
        });
        self.screen = Screen::Scan;
    }

    fn poll_scan(&mut self) {
        let Some(scan) = &mut self.scan else { return };
        let mut new_hits = false;
        let mut events = Vec::new();
        while let Ok(e) = scan.rx.try_recv() {
            events.push(e);
        }
        // Any event (phase, lock, warning, progress…) changes what the Scan screen shows.
        if !events.is_empty() {
            self.dirty = true;
        }
        for e in events {
            match e {
                ScanEvent::Phase(p) => scan.phase = p,
                ScanEvent::Locked(d) => scan.lock_desc = Some(d),
                ScanEvent::Fingerprint(f) => {
                    if let Some(s) = &mut self.session {
                        s.fingerprint = f;
                    }
                }
                ScanEvent::Progress {
                    bytes_done,
                    bytes_total,
                    bytes_per_sec,
                    eta,
                } => {
                    scan.bytes_done = bytes_done;
                    scan.bytes_total = bytes_total;
                    scan.bps = bytes_per_sec;
                    scan.eta = eta;
                }
                ScanEvent::Hits(batch) => {
                    for h in &batch.hits {
                        let c = h.kind().category.index();
                        self.category_totals[c].0 += 1;
                        self.category_totals[c].1 += h.len;
                    }
                    if let Some(s) = &mut self.session {
                        s.apply(batch);
                    }
                    new_hits = true;
                }
                ScanEvent::BadRange(_) => scan.bad_ranges += 1,
                ScanEvent::SectorMap(m) => scan.sector_map = m,
                ScanEvent::Warning(w) => {
                    self.toasts.warning(w.clone());
                    scan.warnings.push(w);
                }
                ScanEvent::Done(summary) => {
                    scan.finished_at = Some(Instant::now());
                    if summary.cancelled && scan.opts.mode == ScanMode::Quick {
                        self.toasts.info("Scan stopped.");
                    } else if summary.cancelled {
                        self.toasts
                            .info("Scan stopped. It was saved, so you can resume it later.");
                    } else {
                        self.toasts
                            .success(format!("Scan finished: {} files found.", summary.hits));
                    }
                    if let Some(s) = &mut self.session {
                        s.finished = !summary.cancelled;
                    }
                    scan.done = Some(summary);
                    new_hits = true;
                }
                ScanEvent::Failed(err) => {
                    scan.finished_at = Some(Instant::now());
                    match &err {
                        ScanError::LockFailed(v) => {
                            self.dialog = Some(Dialog::LockFailed(v.clone()))
                        }
                        e => self.toasts.error(e.to_string()),
                    }
                    scan.failed = Some(err);
                }
            }
        }
        if scan.last_sample.elapsed() >= Duration::from_secs(1) && scan.running() {
            scan.last_sample = Instant::now();
            if !scan.handle.is_paused() {
                scan.throughput.push_back(scan.bps as f32);
                while scan.throughput.len() > 60 {
                    scan.throughput.pop_front();
                }
            }
        }
        if new_hits {
            self.results.dirty = true;
        }
    }

    pub fn toggle_pause(&mut self) {
        if let Some(s) = &mut self.scan {
            if s.handle.is_paused() {
                s.handle.resume();
                if let Some(t) = s.paused_since.take() {
                    s.paused_total += t.elapsed();
                }
            } else {
                s.handle.pause();
                s.paused_since = Some(Instant::now());
            }
        }
    }

    pub fn stop_scan(&mut self) {
        if let Some(s) = &mut self.scan {
            s.handle.cancel();
            if let Some(t) = s.paused_since.take() {
                s.paused_total += t.elapsed();
            }
        }
    }

    // ------------------------------------------------------------ sessions

    pub fn open_saved_scan(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open a saved scan")
            .add_filter("Fast File Recovery scan", &["ffrscan"])
            .set_directory(crate::paths::sessions_dir())
            .pick_file()
        else {
            return;
        };
        let (tx, rx) = unbounded();
        self.session_io = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(ffr_core::scan::load_session(&path).map_err(|e| e.to_string()));
        });
    }

    pub fn save_scan_as(&mut self) {
        let Some(s) = self.session.clone() else {
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title("Save scan")
            .add_filter("Fast File Recovery scan", &["ffrscan"])
            .set_file_name(format!("{}.ffrscan", s.id))
            .save_file()
        else {
            return;
        };
        let (tx, rx) = unbounded();
        self.save_io = Some(rx);
        std::thread::spawn(move || {
            let r = ffr_core::scan::save_session(&path, &s).map_err(|e| {
                tracing::warn!("save failed: {e}");
                format!("Couldn't save the scan: {e}")
            });
            crate::elevate::give_to_original_user(&path);
            let _ = tx.send(r);
        });
    }

    fn poll_sessions(&mut self) {
        if let Some(rx) = &self.save_io {
            if let Ok(r) = rx.try_recv() {
                self.save_io = None;
                self.dirty = true;
                match r {
                    Ok(()) => self.toasts.success("Scan saved."),
                    Err(e) => self.toasts.error(e),
                }
            }
        }
        if let Some((rx, unlocked, unmount)) = &self.pending_start {
            if let Ok(found) = rx.try_recv() {
                let (unlocked, unmount) = (*unlocked, *unmount);
                self.pending_start = None;
                self.dirty = true;
                match found {
                    Some(s) => {
                        self.dialog = Some(Dialog::Resume {
                            session: Box::new(s),
                            unlocked,
                            unmount,
                        })
                    }
                    None => self.start_scan_now(None, unlocked, unmount),
                }
            }
        }
        if let Some(rx) = &self.session_io {
            if let Ok(r) = rx.try_recv() {
                self.session_io = None;
                self.dirty = true;
                match r {
                    Ok(s) => {
                        self.preview.clear();
                        self.results = ResultsState::default();
                        self.recover = RecoverState::default();
                        self.category_totals = [(0, 0); 6];
                        for h in &s.hits {
                            let c = h.kind().category.index();
                            self.category_totals[c].0 += 1;
                            self.category_totals[c].1 += h.len;
                        }
                        if !self.devices.list.iter().any(|d| d.id == s.source.device.id)
                            && s.source.device.kind == DeviceKind::ImageFile
                        {
                            self.devices.images.push(s.source.device.clone());
                        }
                        self.selected = Some((s.source.device.id.clone(), None));
                        self.toasts
                            .success(format!("Opened a scan with {} files.", s.hits.len()));
                        self.session = Some(s);
                        self.scan = None;
                        self.screen = Screen::Results;
                    }
                    Err(e) => self.toasts.error(e),
                }
            }
        }
    }

    // ------------------------------------------------------------ images

    pub fn open_image(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open disk image")
            .add_filter("Disk images", &["img", "dd", "raw", "bin", "iso", "vhd"])
            .add_filter("All files", &["*"])
            .pick_file()
        else {
            return;
        };
        match ffr_core::device::image_device(&path) {
            Ok(d) => {
                self.selected = Some((d.id.clone(), None));
                if !self.devices.images.iter().any(|x| x.id == d.id) {
                    self.devices.images.push(d);
                }
            }
            Err(e) => self.toasts.error(e.to_string()),
        }
    }

    pub fn create_image(&mut self) {
        let Some(dev) = self.selected_device().cloned() else {
            self.toasts.warning("Pick the disk to copy first.");
            return;
        };
        let name: String = dev
            .model
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let Some(dest) = rfd::FileDialog::new()
            .set_title("Save disk image on another disk")
            .add_filter("Disk image", &["img"])
            .set_file_name(format!("{name}.img"))
            .save_file()
        else {
            return;
        };
        let range = self.selected_range(&dev);
        let (handle, rx) = ffr_core::start_imaging(
            SourceSpec { device: dev, range },
            dest.clone(),
            ffr_core::ImageOptions {
                retries: self.settings.retries,
                ..Default::default()
            },
        );
        self.imaging = Some(ImagingState {
            handle,
            rx,
            dest,
            done: 0,
            total: 0,
            bps: 0.0,
            bad: 0,
            finished: None,
        });
        self.dialog = Some(Dialog::Imaging);
    }

    fn poll_imaging(&mut self) {
        let Some(img) = &mut self.imaging else { return };
        while let Ok(e) = img.rx.try_recv() {
            self.dirty = true;
            match e {
                ImageEvent::Progress {
                    bytes_done,
                    bytes_total,
                    bytes_per_sec,
                    bad_bytes,
                } => {
                    img.done = bytes_done;
                    img.total = bytes_total;
                    img.bps = bytes_per_sec;
                    img.bad = bad_bytes;
                }
                ImageEvent::Done {
                    path,
                    cancelled,
                    bad_ranges,
                    ..
                } => {
                    img.done = img.total;
                    crate::elevate::give_to_original_user(&path);
                    if cancelled {
                        img.finished = Some(Err("Imaging was cancelled.".into()));
                    } else {
                        if bad_ranges > 0 {
                            self.toasts.warning(format!(
                                "Image created with {bad_ranges} unreadable areas (zero-filled)."
                            ));
                        }
                        img.finished = Some(Ok(path));
                    }
                }
                ImageEvent::Failed(e) => img.finished = Some(Err(e)),
            }
        }
    }

    // ------------------------------------------------------------ recovery

    fn poll_recover(&mut self) {
        let (checked, events) = self.recover.poll();
        if checked || !events.is_empty() {
            self.dirty = true;
        }
        for e in events {
            match e {
                RecoverEvent::Progress {
                    files_done,
                    files_total,
                    bytes_done,
                    bytes_total,
                    bytes_per_sec,
                    current,
                } => {
                    let r = &mut self.recover;
                    r.files_done = files_done;
                    r.files_total = files_total;
                    r.bytes_done = bytes_done;
                    r.bytes_total = bytes_total;
                    r.bps = bytes_per_sec;
                    r.current = current;
                }
                RecoverEvent::Done(s) => {
                    self.recover.job = None;
                    crate::elevate::give_to_original_user(&s.folder);
                    if s.failed > 0 {
                        self.toasts.warning(format!(
                            "Recovered {} files; {} failed.",
                            s.recovered + s.partial,
                            s.failed
                        ));
                    } else {
                        self.toasts
                            .success(format!("Recovered {} files.", s.recovered + s.partial));
                    }
                    self.recover.summary = Some(s);
                }
                RecoverEvent::Failed(e) => {
                    self.recover.job = None;
                    self.toasts.error(e);
                }
            }
        }
    }

    // ------------------------------------------------------------ the tick

    /// Poll every job; redraw when something changed. Returns whether to poll again soon.
    fn tick(&mut self, cx: &mut Context<Self>) -> bool {
        let before = self.state_key();
        if self.devices.poll() {
            self.dirty = true;
        }
        self.poll_scan();
        self.poll_sessions();
        self.poll_recover();
        self.poll_imaging();
        if self.preview.poll() {
            self.dirty = true;
        }
        if self.toasts.expire() {
            self.dirty = true;
        }
        self.updater.tick(self.settings.auto_update);
        if self.updater.poll() {
            if self.job_running() {
                self.updater.state =
                    UpdateState::Error("Finish or stop the current job first.".into());
            } else {
                match self.updater.apply() {
                    Ok(()) => {
                        self.settings.save_now();
                        self.close_requested = true;
                    }
                    Err(e) => self.toasts.error(e),
                }
            }
            self.dirty = true;
        }
        if self.screen == Screen::Source
            && self
                .devices
                .last
                .is_none_or(|t| t.elapsed() > Duration::from_secs(3))
            && !self.job_running()
        {
            self.devices.refresh();
        }
        if let Some(s) = &mut self.scan {
            let target = s.fraction();
            if (s.smooth - target).abs() > 0.0005 {
                crate::widgets::lerp_towards(&mut s.smooth, target, 0.1);
                self.dirty = true;
            }
        }
        if self.results.dirty && self.screen == Screen::Results {
            // (while a scan runs, the list is rebuilt at most twice a second)
            let running = self.scan.as_ref().is_some_and(|s| s.running());
            if !running || self.results.last_build.elapsed() > Duration::from_millis(500) {
                if let Some(s) = &self.session {
                    screens::results::rebuild(&mut self.results, s);
                }
                self.dirty = true;
            }
        }
        if before != self.state_key() || self.dirty || self.close_requested {
            self.dirty = false;
            cx.notify();
        }
        self.job_running()
            || self.updater.busy()
            || self.devices.refreshing()
            || self.pending_start.is_some()
            || self.session_io.is_some()
            || self.save_io.is_some()
            || self.preview.busy()
            || (self.results.dirty && self.screen == Screen::Results)
            || self.recover.checking()
    }

    /// A cheap fingerprint of what the polls can change (redraw when it moves).
    fn state_key(&self) -> [u64; 7] {
        [
            (self.devices.list.len() + self.devices.images.len() * 1000) as u64,
            self.devices.refreshing() as u64,
            self.toasts.list.len() as u64,
            self.scan
                .as_ref()
                .map(|s| s.bytes_done ^ ((s.done.is_some() as u64) << 63))
                .unwrap_or(0)
                ^ self.recover.bytes_done
                ^ self.imaging.as_ref().map(|i| i.done).unwrap_or(0),
            self.session
                .as_ref()
                .map(|s| s.hits.len() as u64)
                .unwrap_or(0),
            self.dialog.is_some() as u64,
            self.recover.check.is_some() as u64 | ((self.recover.running() as u64) << 1),
        ]
    }

    /// Save the window's place and size with the settings, and stop a scan (on close).
    pub fn remember_window(&mut self, window: &Window) {
        let b = match window.window_bounds() {
            gpui::WindowBounds::Windowed(b)
            | gpui::WindowBounds::Maximized(b)
            | gpui::WindowBounds::Fullscreen(b) => b,
        };
        self.settings.window = Some(crate::settings::WindowGeom {
            x: b.origin.x.into(),
            y: b.origin.y.into(),
            w: b.size.width.into(),
            h: b.size.height.into(),
        });
        self.settings.save_now();
        if let Some(s) = &self.scan {
            s.handle.cancel();
        }
    }
}

/// Newest unfinished checkpoint for this device and range.
fn find_resumable(
    dir: &std::path::Path,
    id: &DeviceId,
    range: &Option<std::ops::Range<u64>>,
) -> Option<Session> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "ffrscan"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    for (_, p) in files.into_iter().take(10) {
        if let Ok(s) = ffr_core::scan::load_session(&p) {
            if !s.finished
                && &s.source.device.id == id
                && &s.source.range == range
                && !s.scanned.is_empty()
            {
                return Some(s);
            }
        }
    }
    None
}

/// Open a folder or file in the system file manager.
pub fn open_path(path: &std::path::Path) -> Result<(), String> {
    let mut cmd = if cfg!(windows) {
        let mut c = std::process::Command::new("explorer");
        c.arg(path);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(path);
        c
    };
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Couldn't open {}: {e}", path.display()))
}
