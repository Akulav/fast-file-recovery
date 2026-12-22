# Changelog

All notable changes to Fast File Recovery are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.1.0] - 2026-12-22

### Changed

- Release files are named the same way in every Akulav project: `fast-file-recovery-X.Y.Z-windows-x64-setup.exe`, `fast-file-recovery-X.Y.Z-linux-x64` and `fast-file-recovery-X.Y.Z-SHA256SUMS.txt`. The app looks for these names from now on. This release also carries the old names, so installed copies update to it as usual.

## [1.0.1] - 2026-12-21

### Added

- [docs/API.md](docs/API.md): the full API reference (engine API, recovery reports, disk images and `.ffrmap` files, command line, update check).
- [docs/RELEASING.md](docs/RELEASING.md): versions, the changelog and how a tag becomes a release with checksums.

### Changed

- Releases follow the convention shared by every Akulav app ([docs/RELEASING.md](docs/RELEASING.md)): pushing a `vX.Y.Z` tag publishes the release (a push to `main` only runs the checks), and `SHA256SUMS.txt` now also lists the SHA-256 of the source archives. The workflows are `ci.yml` (checks and builds) and `release.yml`. The release file names are unchanged, so installed copies keep updating.
- `cargo xtask release` now pushes `main`, then tags `vX.Y.Z` and pushes the tag.

## [1.0.0] - 2026-12-13

### Removed
- **macOS is no longer supported.** Releases now ship two files: `FastFileRecovery-setup.exe` for Windows and
  `fast-file-recovery-linux-x64` for Linux. The macOS build, its installer and its CI job are gone. Disk images made on
  a Mac can still be scanned on Windows or Linux.
- "Open disk image…" no longer offers `.dmg` files (they are usually compressed, so they can't be scanned raw).

### Fixed
- Partition names no longer spill out of their segment on the disk card. Narrow partitions show no text (their name
  is in the tooltip), medium ones show just the file system, and segments have a small gap between them.
- The Scan screen now redraws as soon as the phase, lock state or a warning changes, not only when progress moves.
- The "Creating disk image" dialog always switches to its finished state when the image is done.
- Stopping a quick scan no longer says it can be resumed (only deep scans can).
- Scanning a freshly made image twice no longer lists that image twice.
- Long messages in notifications wrap inside the notification.

### Changed
- Disk cards on the Source screen are laid out in two equal columns, so every card has the same width.
- The disk list redraws only when a disk, partition or mount actually changes.
- Faster results list on very large scans: counting file types no longer allocates per file, and sorting by name,
  type or path computes each key once.

## [0.5.0] - 2026-11-29

### Fixed
- Builds on Linux: a newer `libc` dropped a constant that GPUI's archive code (`xattr` 0.2) still uses, so the lockfile pins `libc` 0.2.189 (and `mio` 1.2.0, which accepts it).

### Changed
- **A new window, drawn with GPUI** (Zed's GPU-accelerated UI) instead of egui. The system's own title bar with
  full-size Windows 11 minimise / maximise / close buttons and snap layouts; the look of Akulav's other apps
  (AutoNode, AkulavBox) in dark and light (or following the system), with the same category colours.
- **Idle means idle:** the window sleeps between changes. Jobs are polled every 100 ms only while one runs, once a
  second otherwise, and the window redraws only when something it shows changed.
- **Less memory on big disks:** the read buffers are one per core plus four, within 512 MiB and 1/8 of the RAM
  (they could reach 1 GiB). Scans on fast disks are unchanged: the matcher keeps up.
- The results list builds only the rows on screen, so a million found files scroll smoothly; PgUp / PgDn move by 20.
- Previews are decoded off the window's thread into small thumbnails, as before, and show at their real size.

### Added
- The About screen lists the keyboard shortcuts.

## [0.4.0] - 2026-11-22

### Changed
- **Centred pages that grow with the window:** Source, Scan, Recover, Settings and About sit in a centred column
  instead of stretching across a wide window. The results table still uses all the room it gets.
- **Settings in tabs:** General, Scanning, File types and Recovery. The file type list is laid out in four columns, so
  every tab fits a maximized window without scrolling.

## [0.3.0] - 2026-11-21

### Changed
- **New look:** Windows 11's style, in dark and light, like Akulav's other apps: a flat window background, card layers
  with hairline borders, the Windows accent blue (black text on it in the dark theme), 4 px controls and 8 px cards,
  the navigation pane flat with an accent pill on the current step, and Segoe UI on Windows (Inter elsewhere). No more
  glows, gradients or glass.

### Security
- A saved scan's disk is checked more strictly before it is read again: its id, path and kind must still belong
  together and its fingerprint must match, and a saved scan of an image must point to a real image file, never a disk.

### Removed
- Moving settings, saved scans and logs from versions before 0.1.3 (`%APPDATA%\FastFileRecovery`,
  `~/.config/fast-file-recovery`, …) into the install folder, and resuming saved scans made before fingerprints
  existed. Update to 0.2.1 first if you still have that data.

## [0.2.1] - 2026-11-20

### Changed
- Docs: a new `docs/ARCHITECTURE.md` (the engine, both scan kinds, carving and recovery), linked from the README.

## [0.2.0] - 2026-11-12

### Changed
- **New look**, in the style of Akulav's Hyve and Lumen: a deep blue-black background with soft glows, the sidebar as a floating glass panel with the app name at the top, glass cards, the current page highlighted with a gradient, softer translucent buttons and a clear accent ring around the focused text field.

## [0.1.3] - 2026-11-12

### Changed
- Everything the app saves now lives in the folder you installed it to: settings, saved scans, logs and downloaded
  updates. Nothing goes to `%APPDATA%`, `~/.config`, `~/.local/state` or the temp folder any more. Settings and saved
  scans from earlier versions are moved in on the first start, also when the install folder is on another drive.
- Linux and macOS: installing asks which folder to use (default `~/.local/share/fast-file-recovery` or
  `~/Applications/Fast File Recovery`), and a newer download offers to update the copy in that folder. An existing
  install is picked up automatically; on macOS the app moves from `~/Applications/Fast File Recovery.app` into
  `~/Applications/Fast File Recovery/`.
- Windows: the setup notes that all data is stored in the chosen folder, updates always install into the same folder,
  and the uninstaller offers to delete settings, saved scans and logs from it.
- One build workflow, the same as the other Akulav apps: every push is checked and built for all three systems, and a
  new version is released automatically. The Linux build now runs on older distributions too (glibc 2.28+).
- New README in the same style as the other Akulav apps.

### Added
- `--portable` (or an empty `portable.txt` next to the program) keeps data next to the program and never offers to
  install.

## [0.1.2] - 2026-11-10

### Changed
- Cleaner, more polished look: softer dividers, gentle card shadows, disk cards that lift on hover and show a check mark when picked, buttons with a subtle glow, a refined segmented control and toggle, banners and notifications with a coloured edge, and a tidier sidebar with section labels and step lines that turn green as you go.
- Buttons and toggles show a focus ring when you move through them with the keyboard.

### Fixed
- Recovery now checks that the connected disk is really the one the scan was made from. After a reboot or re-plug, disk numbers can change; before, a reopened scan could read the wrong disk and the "different disk" check could pass for the very disk being recovered.
- The destination is checked again right before recovery starts, not only when it was picked.
- Two recoveries started in the same second no longer share a folder, and recovery never overwrites an existing file.
- Names in the CSV report that start with `=`, `+`, `-` or `@` can no longer run as formulas in spreadsheet apps.
- Linux/macOS: when running as administrator, giving recovered files back to you no longer follows symbolic links, so it can't change the owner of other files.
- Updates download into a private, freshly made folder, only from GitHub over HTTPS, with a size limit.
- macOS: "Restart with administrator rights" works when the app sits in a folder whose name contains quotes or backslashes. Linux: the desktop entry works for install paths with special characters, and `pkexec` uses `/usr/bin/env` directly.
- Creating a disk image can't overwrite the image it copies from, even when the path is written differently.
- Previews from a previous scan no longer show up for files in a newly opened one, and a damaged image can't stop previews from working; very large images are refused instead of using lots of memory.
- Opening a damaged or oversized scan file can't use up all memory.
- "Resume the previous scan?" keeps your choice to scan without locking or to unmount first.
- "Save scan…" reports success only after the file is written, and shows an error if saving fails.

## [0.1.1] - 2026-11-08

### Changed
- The license is now the Akulav Source-Available License 1.0: use the releases, read and modify the code privately, but no redistribution or commercial use.
- The README ends with the app icon and a "Made by Akulav" link.

## [0.1.0] - 2026-11-08

### Added
- First release of Fast File Recovery, one program per OS: Windows 10/11 setup, Linux x64 and macOS Apple Silicon binaries that install and update themselves.
- Disk list with model, size, bus, partitions, system-disk and removable badges; scan one partition by clicking it; disk image files work like disks.
- Read-only access to the source disk, which is locked for the length of a scan (Windows volume lock, Linux read-only flag, macOS unmount).
- Quick scan of deleted NTFS, FAT12/16/32 and exFAT entries with original names, folders, timestamps and exact extents.
- Deep scan by file signatures across all CPU cores, with bad-sector retries, a live sector map, throughput graph, pause/resume and resumable checkpoints.
- Over 45 format families across images, video, audio, documents, archives and more, each parsed to find the exact file end.
- Results with category and type filters, size and confidence filters, search, sorting, image thumbnails, text and hex preview, and multi-select.
- Recovery to another disk only, with destination checks, three folder layouts, original timestamps and a CSV/JSON report with BLAKE3 hashes.
- Disk image creation for failing drives, with a map of unreadable areas.
- Save and open scans.
- Dark and light themes, keyboard shortcuts, verified one-click updates, About screen.
- Project guide (`CLAUDE.md`): the architecture, recovery engine design, UI design system, install/update model, release workflow and implementation plan.
