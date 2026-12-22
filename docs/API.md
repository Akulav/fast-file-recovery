# API reference

Fast File Recovery is a desktop program with no server. Its interfaces are the **engine's library API**
(`ffr-core`, which the window uses and which is kept free of GUI, network and install code), the **files it writes**
for people and other tools (recovery reports, disk images with their bad-sector maps, saved scans), the **command
line**, the **environment variables**, the **`cargo xtask` commands** and the **update check**. This page documents
each: what it does, how and why. How scanning and carving work inside is in [ARCHITECTURE.md](ARCHITECTURE.md).

| Interface | Where |
|---|---|
| [Engine API](#engine-api-ffr-core) | `crates/ffr-core/src/lib.rs`, `scan/`, `recover/`, `image.rs`, `device/` |
| [Recovery output](#recovery-output) | `crates/ffr-core/src/recover/writer.rs` |
| [Disk images](#disk-images-img-and-imgffrmap) | `crates/ffr-core/src/image.rs` |
| [Command line](#command-line) and [environment variables](#environment-variables) | `crates/ffr-app/src/main.rs`, `elevate.rs`, `paths.rs`, `branding.rs` |
| [Files](#files) | `crates/ffr-app/src/paths.rs`, `settings.rs` |
| [`cargo xtask`](#cargo-xtask) | `crates/xtask/src/main.rs` |
| [Update check and release files](#update-check) | `crates/ffr-app/src/updater.rs`, `branding.rs`, `.github/workflows/release.yml` |

---

## Engine API (`ffr-core`)

The window talks to the engine only through three functions and the read-only device API. Each starts the work on
its own threads and returns at once with a **handle** (cancel, and for scans pause/resume) and a **channel of
events**, so the window never blocks and the engine never knows a window exists.

**Safety rule, enforced by the types:** nothing in the crate writes to a source device. `device::SourceHandle` exposes
reads only and every source is opened read-only (on Linux the device is also set read-only with `BLKROSET`).

### `start_scan(source: SourceSpec, opts: ScanOptions) -> (ScanHandle, Receiver<ScanEvent>)`

`SourceSpec` is a device or image file (`DeviceInfo`) and an optional byte range (one partition).

| `ScanOptions` field | Default | Meaning |
|---|---|---|
| `mode` | `Full` | `Quick` reads the file system's records of deleted files (NTFS, FAT, exFAT); `Deep` carves files by their content; `Full` does both |
| `enabled` | every default signature | Which file formats the deep scan looks for (signature ids) |
| `chunk_size` | 16 MiB | Read size |
| `queue_depth` | 0 (automatic) | Reader threads: 4 on SSD/NVMe, 1 on spinning or USB disks |
| `retries` | 2 | Retries of a failed read before the range is marked bad and stepped around |
| `cluster_aligned_only` | true | Only look for file starts at cluster boundaries (faster, fewer false hits) |
| `lock` | true | Lock the disk for the scan, so nothing writes to it meanwhile |
| `unmount` | false | Linux: also unmount its partitions (the user is asked first) |
| `checkpoint_dir`, `session_id` | none, a new `YYYYMMDD-HHMMSS-NNNN` | Where progress checkpoints are written and under which id |
| `resume` | none | A previous `Session`: its scanned ranges are skipped |

| `ScanEvent` | Meaning |
|---|---|
| `Phase(p)` | Preparing, Locking the disk, Reading file system records, Searching for file signatures, Finishing |
| `Locked(msg)` | The disk was locked |
| `Fingerprint(id)` | Model, serial, size and a hash of the first MiB, sent once, so a saved session can be checked against the disk before recovering from it |
| `Progress { bytes_done, bytes_total, bytes_per_sec, eta }` | At most 10 times a second |
| `Hits(HitsBatch)` | New files found: offset, length, kind, confidence flags, and for quick-scan hits their name, original path and metadata |
| `BadRange(range)` | An unreadable range |
| `SectorMap(cells)` | 4000 cells for the map view: 0 unread, 1 read, 2 has hits, 3 bad |
| `Warning(text)`, `Done(Summary)`, `Failed(error)` | `Summary`: hits, bytes scanned, time, bad sectors, cancelled, locked |

### `start_recovery(…, opts: RecoverOptions) -> (JobHandle, Receiver<RecoverEvent>)`

| `RecoverOptions` field | Meaning |
|---|---|
| `dest` | Destination folder; it must pass the destination checks below |
| `layout` | `ByType` (`FFR_<date>_<time>/<Category>/<ext>/`), `OriginalPaths` (quick-scan hits keep their folder tree, carved ones go to `_Carved/<ext>/`), `Flat` |
| `partial_policy` | `Suffix`: files with unreadable sectors get `.partial`; `ZeroFill`: written zero-filled and flagged only in the report |
| `write_timestamps` | Restore the original dates where the file system had them |
| `retries` | Read retries |
| `chown` | Linux, when elevated: give the recovered files to this user |
| `dest_rotational` | The destination is a spinning disk: 2 writers instead of 4 |

Events: `Progress { files_done, files_total, bytes_done, bytes_total, bytes_per_sec, current }`, then
`Done(RecoverSummary)` (recovered, partial, failed, bytes, folder, both report paths, time, cancelled) or `Failed`.

**Destination checks** (`DestCheck`): each item is OK or not, blocking or not, and a blocking failure disables
Recover. The folder must exist, must not be the image file being recovered from, must be on a **different disk** than
the source (a disk it can't place counts as the same, to be safe) and must be writable (checked with a probe file).
Why: writing recovered files onto the disk being recovered overwrites the very files still waiting to be recovered.

### `start_imaging(…, opts: ImageOptions)`

Copies a device (or a range) to an image file once, stepping around bad sectors, so a failing disk is read a single
time and then scanned from the image as often as needed. Events report progress and the finished paths.

## Recovery output

Every recovery creates a folder (`FFR_<date>_<time>`) with the files and two reports listing every file:

- `ffr-report.csv` with the header
  `name,source_offset,length,category,confidence,original_path,blake3,bad_sectors,status`.
  Text fields are quoted when needed, and fields starting with `=`, `+`, `-` or `@` get a leading `'` so a
  spreadsheet doesn't run them as formulas (a file name on a stranger's disk can be anything).
- `ffr-report.json`: the same rows as JSON.

`blake3` is the hash of what was written, so a copy can be checked later; `bad_sectors` and `status` say whether a
file is complete, partial or failed.

## Disk images (`.img` and `.img.ffrmap`)

`<name>.img` is a raw, dd-style copy: any tool that reads raw images can open it, and Fast File Recovery scans it like
a disk. Unreadable sectors are left zero-filled and listed in `<name>.img.ffrmap`:

```text
# Fast File Recovery bad-sector map
# source: <disk title> (<device id>)
# range: <start>-<end>
# unreadable byte ranges, relative to the image start:
<start>-<end>
```

## Command line

```text
fast-file-recovery [--version] [--here] [--portable] [--uninstall [--delete-data]]
```

| Option | Effect |
|---|---|
| `--version`, `-V` / `--help`, `-h` | Version / usage |
| `--here` | Run without installing or asking to install |
| `--portable` | Keep data next to the program and never offer to install (same as `FFR_PORTABLE`) |
| `--uninstall` | Remove the installed copy, keeping settings and saved scans |
| `--delete-data` | With `--uninstall`: also delete settings, saved scans and logs |
| `--elevated` | Internal: marks the copy started with admin rights (Linux `pkexec`) |

An unknown option prints the usage and exits with `2`. Windows release builds ask for administrator rights in their
manifest (raw disk access needs them); Linux asks through `pkexec` when a disk is opened.

## Environment variables

| Variable | Effect |
|---|---|
| `FFR_DATA_DIR` | Use this folder for all data (testing) |
| `FFR_PORTABLE` | Same as `--portable` |
| `FFR_ORIG_UID` | Internal: set for the elevated copy on Linux, so it uses the original user's folder and gives files back to that user |
| `FFR_START_SCREEN` | Open on `settings` or `about` (screenshots) |
| `FFR_RELEASE_BUILD=1` | **At build time**: only CI release builds set it, and only those builds update themselves; a local build never replaces itself with a download |
| `RUST_LOG` | Log filter for the log files (default `info`) |

## Files

All in the install folder (`paths.rs`), never `%APPDATA%` or `~/.config`:

| Path | Contents |
|---|---|
| `settings.toml` | `version`, `theme`, `chunk_mib`, `queue_depth`, `retries`, `cluster_aligned_only`, `default_mode`, `enabled_formats`, `layout`, `partial_policy`, `write_timestamps`, `auto_update`, `window` |
| `sessions/` | Saved and resumable scans: `<id>.ffrscan` (postcard + zstd) with the disk fingerprint, settings, scanned ranges, hits and bad ranges, written every 30 s and on pause or stop |
| `logs/` | Daily log files `ffr.<date>.log`, 7 kept |
| `update/` | A downloaded update while it is applied |
| `.ffr-install` | Marks the install folder and holds the installed version |

## `cargo xtask`

Build tooling in Rust (no npm, no shell scripts):

| Command | What it does |
|---|---|
| `bump patch\|minor\|major` | Sets the workspace version, updates `Cargo.lock` and turns `## [Unreleased]` into `## [X.Y.Z] - date` |
| `release [--no-push]` | Checks `Cargo.lock` carries the version for every crate, the changelog has the section, the tree is clean and the tag isn't on GitHub yet; then pushes `main`, tags `vX.Y.Z` and pushes the tag, which starts the release ([RELEASING.md](RELEASING.md)) |
| `icons`, `installer-images` | Regenerate the icons and the setup's pictures |
| `samples` | Regenerate the test sample files in `crates/ffr-core/tests/samples` |
| `dist` | Build this system's release file into `dist/` under its release name |
| `check` | The local equivalent of CI's checks |

## Update check

Only in CI release builds (`FFR_RELEASE_BUILD`) with `auto_update` on: `GET
https://api.github.com/repos/Akulav/fast-file-recovery/releases/latest`, the tag parsed as SemVer after dropping
`v`. The release must have this system's file and `fast-file-recovery-X.Y.Z-SHA256SUMS.txt`, both served from `https://github.com/` or
`https://objects.githubusercontent.com/` (anything else is ignored), and the file may not exceed 512 MiB. The
download must match its line in the release's checksums before the setup runs in update mode (Windows) or the program is
swapped (Linux).

### Release files

Their names are API: installed copies look for them. They never change.

| File | System |
|---|---|
| `fast-file-recovery-X.Y.Z-windows-x64-setup.exe` | Windows 10/11 x64: Inno Setup, installs and updates the same folder |
| `fast-file-recovery-X.Y.Z-linux-x64` | Linux x64 (glibc 2.35+): the program, installs itself |
| `fast-file-recovery-X.Y.Z-SHA256SUMS.txt` | SHA-256 of both and of the source archives (`fast-file-recovery-X.Y.Z.zip`, `.tar.gz`) |
