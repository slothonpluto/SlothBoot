#![no_std]
#![no_main]

extern crate alloc;

mod iso9660;
mod live_iso;
mod zima;

use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::time::Duration;
use font8x8::legacy::BASIC_LEGACY;
use uefi::CString16;
use uefi::boot::LoadImageSource;
use uefi::proto::BootPolicy;
use uefi::proto::console::{
    gop::{BltOp, BltPixel, BltRegion, GraphicsOutput},
    pointer::Pointer,
    text::{Key, ScanCode},
};
use uefi::proto::device_path::{
    DevicePath, PoolDevicePath,
    build::{DevicePathBuilder, media::FilePath},
};
use uefi::proto::loaded_image::LoadedImage;
use uefi::proto::media::{
    file::{File, FileAttribute, FileMode, FileType},
    fs::SimpleFileSystem,
};
use uefi::{Handle, Status, boot, entry, helpers, system};

const PAGE_SIZE: usize = 4;
const ENTRY_LIMIT: usize = 40;
const CUSTOM_DIR: &str = r"\EFI\SlothBoot\Entries";
const KNOWN: &[(&str, &[&str])] = &[
    (
        "Windows Boot Manager",
        &[r"\EFI\Microsoft\Boot\bootmgfw.efi"],
    ),
    (
        "Ubuntu / Zorin",
        &[r"\EFI\ubuntu\shimx64.efi", r"\EFI\ubuntu\grubx64.efi"],
    ),
    (
        "Zorin OS",
        &[r"\EFI\Zorin\shimx64.efi", r"\EFI\Zorin\grubx64.efi"],
    ),
    (
        "Fedora",
        &[r"\EFI\fedora\shimx64.efi", r"\EFI\fedora\grubx64.efi"],
    ),
    (
        "Debian",
        &[r"\EFI\debian\shimx64.efi", r"\EFI\debian\grubx64.efi"],
    ),
    ("Linux Boot Manager", &[r"\EFI\systemd\systemd-bootx64.efi"]),
];

struct Entry {
    label: String,
    origin: String,
    volume: Handle,
    path: CString16,
    iso_name: Option<String>,
}

fn scan_entries() -> Vec<Entry> {
    let boot_volume = boot::open_protocol_exclusive::<LoadedImage>(boot::image_handle())
        .ok()
        .and_then(|info| info.device());
    let Ok(volumes) = boot::find_handles::<SimpleFileSystem>() else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    // Custom entries are only accepted from SlothBoot's own volume.
    if let Some(volume) = boot_volume
        && let Ok(mut fs) = boot::open_protocol_exclusive::<SimpleFileSystem>(volume)
        && let Ok(mut root) = fs.open_volume()
        && let Ok(path) = CString16::try_from(CUSTOM_DIR)
        && let Ok(handle) = root.open(&path, FileMode::Read, FileAttribute::empty())
        && let Ok(FileType::Dir(mut dir)) = handle.into_type()
    {
        while entries.len() < ENTRY_LIMIT / 2 {
            let Ok(Some(info)) = dir.read_entry_boxed() else {
                break;
            };
            let name = info.file_name().to_string();
            if !info.is_regular_file()
                || name.len() > 100
                || !name.to_ascii_lowercase().ends_with(".efi")
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b" ._-".contains(&c))
            {
                continue;
            }
            let Ok(path) = CString16::try_from(format!("{CUSTOM_DIR}\\{name}").as_str()) else {
                continue;
            };
            entries.push(Entry {
                label: name[..name.len() - 4].to_string(),
                origin: "SLOTHBOOT USB / EFI FILE".into(),
                volume,
                path,
                iso_name: None,
            });
        }
        entries.sort_by_key(|e| e.label.to_ascii_lowercase());
    }
    // ISO boot stays opt-in: only this folder on the SlothBoot device is scanned.
    if let Some(volume) = boot_volume
        && let Ok(mut fs) = boot::open_protocol_exclusive::<SimpleFileSystem>(volume)
        && let Ok(mut root) = fs.open_volume()
        && let Ok(dir_path) = CString16::try_from(live_iso::DIR)
        && let Ok(handle) = root.open(&dir_path, FileMode::Read, FileAttribute::empty())
        && let Ok(FileType::Dir(mut dir)) = handle.into_type()
    {
        let start = entries.len();
        // Cap the combined removable-media entries and directory work.
        for _ in 0..512 {
            if entries.len() == ENTRY_LIMIT / 2 {
                break;
            }
            let Ok(Some(info)) = dir.read_entry_boxed() else {
                break;
            };
            let name = info.file_name().to_string();
            if !info.is_regular_file() || !live_iso::valid_name(&name) {
                continue;
            }
            let Ok(path) = CString16::try_from(format!("{}\\{}", live_iso::DIR, name).as_str())
            else {
                continue;
            };
            entries.push(Entry {
                label: name[..name.len() - 4].to_string(),
                origin: "SLOTHBOOT USB / LINUX LIVE ISO".into(),
                volume,
                path,
                iso_name: Some(name),
            });
        }
        entries[start..].sort_by_key(|e| e.label.to_ascii_lowercase());
    }
    for (i, volume) in volumes.into_iter().enumerate() {
        if entries.len() == ENTRY_LIMIT {
            break;
        }
        let Ok(mut fs) = boot::open_protocol_exclusive::<SimpleFileSystem>(volume) else {
            continue;
        };
        let Ok(mut root) = fs.open_volume() else {
            continue;
        };
        for (label, paths) in KNOWN {
            if entries.len() == ENTRY_LIMIT {
                break;
            }
            for raw in *paths {
                let Ok(path) = CString16::try_from(*raw) else {
                    continue;
                };
                let Ok(file) = root.open(&path, FileMode::Read, FileAttribute::empty()) else {
                    continue;
                };
                if !file.is_regular_file().unwrap_or(false) {
                    continue;
                }
                let origin = if Some(volume) == boot_volume {
                    "SLOTHBOOT USB / OS LOADER".into()
                } else {
                    format!("DETECTED EFI VOLUME {}", i + 1)
                };
                entries.push(Entry {
                    label: (*label).into(),
                    origin,
                    volume,
                    path,
                    iso_name: None,
                });
                break;
            }
        }
    }
    entries
}

fn file_device_path(item: &Entry) -> Result<PoolDevicePath, Status> {
    // Pass the full device path so the child can locate its volume and dependencies.
    let base = boot::open_protocol_exclusive::<DevicePath>(item.volume).map_err(|e| e.status())?;
    let mut scratch = Vec::new();
    let tail = DevicePathBuilder::with_vec(&mut scratch)
        .push(&FilePath {
            path_name: &item.path,
        })
        .and_then(|builder| builder.finalize())
        .map_err(|_| Status::INVALID_PARAMETER)?;
    let file_node = tail.node_iter().next().ok_or(Status::NOT_FOUND)?;
    base.append_node(file_node).map_err(|_| Status::UNSUPPORTED)
}

fn launch(item: &Entry) -> Result<(), Status> {
    if let Some(name) = &item.iso_name {
        return live_iso::launch(item, name);
    }
    let full_path = file_device_path(item)?;
    let image = boot::load_image(
        boot::image_handle(),
        LoadImageSource::FromDevicePath {
            device_path: &full_path,
            boot_policy: BootPolicy::ExactMatch,
        },
    )
    .map_err(|e| e.status())?;
    // UEFI releases a started application when it returns. A firmware error is shown
    // to the user; no alternate unsigned loader, Secure Boot setting or disk is used.
    boot::start_image(image).map_err(|e| e.status())
}

const BG: BltPixel = BltPixel::new(8, 17, 19);
const BAR: BltPixel = BltPixel::new(12, 27, 30);
const CARD: BltPixel = BltPixel::new(16, 37, 39);
const SELECTED: BltPixel = BltPixel::new(24, 61, 52);
const LINE: BltPixel = BltPixel::new(43, 74, 73);
const GREEN: BltPixel = BltPixel::new(88, 245, 170);
const WHITE: BltPixel = BltPixel::new(226, 246, 238);
const MUTED: BltPixel = BltPixel::new(166, 199, 192);
const AMBER: BltPixel = BltPixel::new(255, 208, 127);

struct Screen {
    pixels: Vec<BltPixel>,
    w: usize,
    h: usize,
}
impl Screen {
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: BltPixel) {
        if x >= self.w || y >= self.h {
            return;
        }
        let end_x = (x + w).min(self.w);
        for row in y..(y + h).min(self.h) {
            self.pixels[(row * self.w + x)..(row * self.w + end_x)].fill(color);
        }
    }
    fn text(&mut self, x: usize, y: usize, max: usize, size: usize, text: &str, color: BltPixel) {
        for (i, c) in text.chars().take(max / (8 * size)).enumerate() {
            let glyph = if c.is_ascii() {
                c as usize
            } else {
                b'?' as usize
            };
            for (row, bits) in BASIC_LEGACY[glyph].iter().enumerate() {
                for bit in 0..8 {
                    if bits & (1 << bit) != 0 {
                        self.rect(
                            x + i * 8 * size + bit * size,
                            y + row * size,
                            size,
                            size,
                            color,
                        );
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Layout {
    w: usize,
    h: usize,
    margin: usize,
    wide: usize,
    card_w: usize,
    card_h: usize,
}
#[derive(Clone, Copy)]
struct Rect(usize, usize, usize, usize);
impl Rect {
    fn contains(self, (x, y): (usize, usize)) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
}
impl Layout {
    fn new(w: usize, h: usize) -> Option<Self> {
        if w < 640 || h < 400 || w > 2560 || h > 1600 {
            return None;
        }
        let margin = (w / 22).max(26);
        let wide = w - margin * 2;
        Some(Self {
            w,
            h,
            margin,
            wide,
            card_w: (wide - 16) / 2,
            card_h: ((h - 285 - 16) / 2).min(126),
        })
    }
    fn card(self, ix: usize) -> Rect {
        Rect(
            self.margin + (ix % 2) * (self.card_w + 16),
            163 + (ix / 2) * (self.card_h + 16),
            self.card_w,
            self.card_h,
        )
    }
    fn boot(self) -> Rect {
        Rect(self.w - self.margin - 112, self.h - 94, 112, 30)
    }
}

fn draw(
    entries: &[Entry],
    selected: usize,
    message: &str,
    cursor: Option<(usize, usize)>,
) -> Result<Layout, Status> {
    let handle = boot::get_handle_for_protocol::<GraphicsOutput>().map_err(|e| e.status())?;
    let mut gop =
        boot::open_protocol_exclusive::<GraphicsOutput>(handle).map_err(|e| e.status())?;
    let (w, h) = gop.current_mode_info().resolution();
    let layout = Layout::new(w, h).ok_or(Status::UNSUPPORTED)?;
    let mut s = Screen {
        pixels: vec![BG; w * h],
        w,
        h,
    };
    let (margin, wide) = (layout.margin, layout.wide);
    let title_size = if w >= 800 { 4 } else { 3 };
    s.rect(0, 0, w, 4, GREEN);
    s.rect(0, 4, w, 82, BAR);
    s.rect(margin, 23, 46, 44, SELECTED);
    s.text(margin + 9, 34, 29, 3, "S", GREEN);
    s.text(margin + 61, 25, wide - 61, title_size, "SlothBoot", WHITE);
    s.text(margin, 105, wide, 2, "Choose what to boot", WHITE);
    s.text(
        margin,
        130,
        wide,
        1,
        "NATIVE UEFI BOOT MANAGER  /  X64 PREVIEW",
        MUTED,
    );

    let page = selected / PAGE_SIZE;
    if entries.is_empty() {
        s.rect(margin, 164, wide, 104, CARD);
        s.text(
            margin + 16,
            187,
            wide - 32,
            2,
            "No boot entries found",
            WHITE,
        );
        s.text(
            margin + 16,
            221,
            wide - 32,
            1,
            r"Add EFI apps to \EFI\SlothBoot\Entries on this USB.",
            MUTED,
        );
    }
    for (ix, item) in entries
        .iter()
        .skip(page * PAGE_SIZE)
        .take(PAGE_SIZE)
        .enumerate()
    {
        let Rect(x, y, card_w, card_h) = layout.card(ix);
        let active = page * PAGE_SIZE + ix == selected;
        let accent = if active { GREEN } else { LINE };
        s.rect(x, y, card_w, card_h, accent);
        s.rect(
            x + 2,
            y + 2,
            card_w - 4,
            card_h - 4,
            if active { SELECTED } else { CARD },
        );
        s.rect(x + 14, y + 14, 27, 26, if active { GREEN } else { BAR });
        s.text(
            x + 22,
            y + 23,
            9,
            1,
            &format!("{}", ix + 1),
            if active { BG } else { MUTED },
        );
        let label_size = if card_h >= 70 && item.label.len() <= (card_w - 62) / 16 {
            2
        } else {
            1
        };
        s.text(x + 50, y + 18, card_w - 62, label_size, &item.label, WHITE);
        s.text(x + 15, y + card_h - 20, card_w - 29, 1, &item.origin, MUTED);
    }
    if !entries.is_empty() {
        let Rect(x, y, bw, bh) = layout.boot();
        s.rect(x, y, bw, bh, GREEN);
        s.text(x + 31, y + 7, 76, 2, "BOOT", BG);
    }
    if let Some((x, y)) = cursor {
        for row in 0..14 {
            s.rect(x, y + row, (row / 2 + 3).min(10), 1, BG);
            s.rect(x + 1, y + row + 1, (row / 2 + 1).min(8), 1, WHITE);
        }
    }
    s.rect(0, h - 53, w, 1, LINE);
    if !message.is_empty() {
        s.text(margin, h - 41, wide, 1, message, AMBER);
    }
    let page_text = format!(
        "{} / {}",
        page + 1,
        entries.len().div_ceil(PAGE_SIZE).max(1)
    );
    s.text(
        margin,
        h - 20,
        wide - 45,
        1,
        "ARROWS / 1-4: Select    ENTER: Boot    R: Rescan    ESC: Firmware",
        GREEN,
    );
    s.text(w - margin - 46, h - 20, 46, 1, &page_text, MUTED);
    gop.blt(BltOp::BufferToVideo {
        buffer: &s.pixels,
        src: BltRegion::Full,
        dest: (0, 0),
        dims: (w, h),
    })
    .map_err(|e| e.status())?;
    Ok(layout)
}

fn set_graphics_mode() {
    let Ok(handle) = boot::get_handle_for_protocol::<GraphicsOutput>() else {
        return;
    };
    let Ok(mut gop) = boot::open_protocol_exclusive::<GraphicsOutput>(handle) else {
        return;
    };
    let (w, h) = gop.current_mode_info().resolution();
    if (1024..=1920).contains(&w) && (600..=1200).contains(&h) {
        return;
    }
    if let Some(mode) = gop
        .modes()
        .filter(|m| {
            let (w, h) = m.info().resolution();
            (640..=1920).contains(&w) && (480..=1200).contains(&h)
        })
        .min_by_key(|m| {
            let (w, h) = m.info().resolution();
            w.abs_diff(1024) + h.abs_diff(768)
        })
    {
        let _ = gop.set_mode(&mode);
    }
}

fn fallback(entries: &[Entry], selected: usize, message: &str) {
    system::with_stdout(|out| {
        let _ = out.clear();
    });
    uefi::println!("SlothBoot | Arrow keys: Select | Enter: Boot | R: Rescan | Esc: Exit");
    for (ix, e) in entries
        .iter()
        .enumerate()
        .skip(selected / PAGE_SIZE * PAGE_SIZE)
        .take(PAGE_SIZE)
    {
        uefi::println!(
            "{} {} [{}]",
            if ix == selected { ">" } else { " " },
            e.label,
            e.origin
        );
    }
    if entries.is_empty() {
        uefi::println!("No boot entries found.");
    }
    if !message.is_empty() {
        uefi::println!("{message}");
    }
}

fn open_pointer() -> Option<Handle> {
    boot::get_handle_for_protocol::<Pointer>().ok()
}

#[derive(Default)]
struct Cursor {
    position: Option<(usize, usize)>,
    held: bool,
}
impl Cursor {
    fn read(&mut self, handle: Handle, layout: Layout) -> Option<bool> {
        let mut protocol = boot::open_protocol_exclusive::<Pointer>(handle).ok()?;
        let st = protocol.read_state().ok()??;
        let mode = protocol.mode();
        let delta = |movement: i32, res: u64| -> i64 {
            let raw = i64::from(movement);
            let scaled = raw * 12 / (res.clamp(1, i64::MAX as u64) as i64);
            if scaled == 0 { raw.signum() } else { scaled }
        };
        let (x, y) = self.position.unwrap_or((layout.w / 2, layout.h / 2));
        self.position = Some((
            (x as i64 + delta(st.relative_movement_x, mode.resolution_x))
                .clamp(0, layout.w as i64 - 1) as usize,
            (y as i64 + delta(st.relative_movement_y, mode.resolution_y))
                .clamp(0, layout.h as i64 - 1) as usize,
        ));
        let held = bool::from(st.left_button);
        let click = held && !self.held;
        self.held = held;
        Some(click)
    }
}

fn try_boot(entries: &[Entry], selected: usize) -> String {
    let iso = entries[selected].iso_name.is_some();
    let message = match launch(&entries[selected]) {
        Ok(()) => format!("{} returned to SlothBoot.", entries[selected].label),
        Err(Status::SECURITY_VIOLATION | Status::ACCESS_DENIED) if iso => {
            "ISO boot blocked by firmware policy. Try the preview in a test VM.".into()
        }
        Err(Status::UNSUPPORTED) if iso => {
            "Unsupported ISO. Use a supported Ubuntu or ZimaOS ISO.".into()
        }
        Err(Status::SECURITY_VIOLATION | Status::ACCESS_DENIED) => {
            "Firmware rejected the image. Use EFI files trusted by this PC.".into()
        }
        Err(status) => format!("Could not start {}: {status:?}", entries[selected].label),
    };
    set_graphics_mode();
    message
}

#[entry]
fn main() -> Status {
    if let Err(e) = helpers::init() {
        return e.status();
    }
    set_graphics_mode();
    let mut entries = scan_entries();
    let mut selected = 0;
    let mut message = String::new();
    let mut redraw = true;
    let mut layout = None;
    let mut pointer = open_pointer();
    let mut cursor = Cursor::default();
    loop {
        if redraw {
            layout = draw(&entries, selected, &message, cursor.position).ok();
            if layout.is_none() {
                fallback(&entries, selected, &message);
            }
            redraw = false;
        }
        let count = entries.len();
        if let (Some(handle), Some(geometry)) = (pointer, layout)
            && let Some(click) = cursor.read(handle, geometry)
        {
            if click
                && let Some(position) = cursor.position
                && count > 0
            {
                if geometry.boot().contains(position) {
                    message = try_boot(&entries, selected);
                    pointer = open_pointer();
                    cursor = Cursor::default();
                } else {
                    let first = selected / PAGE_SIZE * PAGE_SIZE;
                    for n in 0..PAGE_SIZE.min(count - first) {
                        if geometry.card(n).contains(position) {
                            selected = first + n;
                            break;
                        }
                    }
                }
            }
            redraw = true;
        }
        let key = match system::with_stdin(|input| input.read_key()) {
            Ok(Some(key)) => key,
            _ => {
                boot::stall(Duration::from_millis(20));
                continue;
            }
        };
        if key == Key::Special(ScanCode::ESCAPE) {
            return Status::SUCCESS;
        }
        match key {
            Key::Special(ScanCode::LEFT) if count > 0 => selected = (selected + count - 1) % count,
            Key::Special(ScanCode::RIGHT) if count > 0 => selected = (selected + 1) % count,
            Key::Special(ScanCode::UP) if count > 0 => selected = selected.saturating_sub(2),
            Key::Special(ScanCode::DOWN) if count > 0 => selected = (selected + 2).min(count - 1),
            Key::Special(ScanCode::PAGE_UP) if count > 0 => {
                selected = selected.saturating_sub(PAGE_SIZE)
            }
            Key::Special(ScanCode::PAGE_DOWN) if count > 0 => {
                selected = (selected + PAGE_SIZE).min(count - 1)
            }
            Key::Printable(c) => match char::from(c) {
                'r' | 'R' => {
                    entries = scan_entries();
                    selected = 0;
                    message.clear();
                    pointer = open_pointer();
                }
                '1'..='4' => {
                    let ix =
                        selected / PAGE_SIZE * PAGE_SIZE + (char::from(c) as usize - '1' as usize);
                    if ix < count {
                        selected = ix;
                    }
                }
                '\r' if count > 0 => {
                    message = try_boot(&entries, selected);
                    pointer = open_pointer();
                    cursor = Cursor::default();
                }
                _ => {}
            },
            _ => {}
        }
        redraw = true;
    }
}
