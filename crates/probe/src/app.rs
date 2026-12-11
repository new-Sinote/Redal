//! The single-process recorder: capture/encode on one thread, tray + hotkey + save machinery on
//! another, and a message loop that blocks instead of polling.
//!
//! Idle rule: the only timer-like activity is the capture cadence itself (the WGC tick). The
//! message loop sleeps inside `MsgWaitForMultipleObjects`, which returns on a message, the
//! external save event, or the test deadline. There is no periodic wakeup.
#![allow(unsafe_op_in_unsafe_fn)] // the Win32 boundary

use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT,
    POINT, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM,
};
use windows::Win32::Media::MediaFoundation::{
    MF_VERSION, MFSTARTUP_FULL, MFShutdown, MFStartup, MFVideoFormat_NV12,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, GetCurrentThread, OpenEventW, ResetEvent,
    SYNCHRONIZATION_ACCESS_RIGHTS, SetEvent, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    WaitForMultipleObjects,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW, Shell_NotifyIconW, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR};

use crate::capture;
use crate::encoder::{self, Codec, GpuEncoder};
use crate::gpu::{GpuContext, Nv12Converter};
use crate::ring::{PacketRing, RingConfig};
use crate::save::{self, SaveConfig, SavedClip};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Session-local names: one recorder per logged-in user session.
const LOCAL_MUTEX: &str = "Local\\RedalRecorder";
const LOCAL_SAVE: &str = "Local\\RedalSave";
const LOCAL_SAVE_DONE: &str = "Local\\RedalSaveDone";
const LOCAL_SAVE_FAILED: &str = "Local\\RedalSaveFailed";

const TRAY_ID: u32 = 1;
const WM_TRAY: u32 = WM_APP + 1;
const HOTKEY_ID: i32 = 1;

const MENU_SAVE: usize = 1;
const MENU_OPEN: usize = 2;
const MENU_STARTUP: usize = 3;
const MENU_QUIT: usize = 4;

/// How long an external `probe save` waits for the clip to be on disk.
const SAVE_ACK_MS: u32 = 60_000;
/// `WaitForSingleObject` needs this right, and windows-rs only exposes it as a file right.
const SYNCHRONIZE: u32 = 0x0010_0000;

pub struct Options {
    /// `None` or `Some("--monitor")` for the primary monitor, otherwise a window-title fragment.
    pub target: Option<String>,
    /// `Some(n)` stops after n seconds (benchmarks, `zero-copy`); `None` runs until Quit.
    pub seconds: Option<f64>,
    pub clip_seconds: u32,
    pub folder: PathBuf,
    /// First part of every clip file name.
    pub prefix: String,
    /// Free physical memory below which a save is refused.
    pub min_free_mb: u64,
    /// When set, one clip is written here at shutdown (the `zero-copy` regression probe).
    pub out: Option<PathBuf>,
    /// System loopback + microphone capture (Step 4). Off only via `--no-audio`.
    pub audio_enabled: bool,
    pub system_audio: bool,
    pub mic_audio: bool,
    /// Step 5: record only while a known game session is active (idle otherwise).
    /// `--manual` and the zero-copy probe disable detection and record unconditionally.
    pub detect_games: bool,
}

impl Default for Options {
    fn default() -> Self {
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        Self {
            target: None,
            seconds: None,
            clip_seconds: 30,
            folder: PathBuf::from(home).join("Videos").join("Redal"),
            prefix: "Redal".into(),
            min_free_mb: 512,
            out: None,
            audio_enabled: true,
            system_audio: true,
            mic_audio: true,
            detect_games: true,
        }
    }
}

struct KernelHandle(HANDLE);

// A kernel event handle is usable from any thread; the wrapper only adds drop semantics.
unsafe impl Send for KernelHandle {}
unsafe impl Sync for KernelHandle {}

impl Drop for KernelHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct Shared {
    hwnd: AtomicIsize,
    save_busy: AtomicBool,
    quitting: AtomicBool,
    ring: Mutex<PacketRing>,
    audio_ring: &'static Mutex<crate::audio::AudioRing>,
    session: std::sync::Arc<crate::detect::SessionState>,
    /// Median WGC frame pull-age (100 ns): how far behind its tick timestamp a captured
    /// frame's content actually is. Audio is shifted by this at save so both tracks
    /// describe the same instant (measured −22 ms flash/beep offset without it).
    audio_shift_100ns: std::sync::atomic::AtomicI64,
    save_done: KernelHandle,
    save_failed: KernelHandle,
    config: SaveConfig,
}

static SHARED: OnceLock<&'static Shared> = OnceLock::new();

fn shared() -> Option<&'static Shared> {
    SHARED.get().copied()
}

#[derive(Default)]
struct RunStats {
    elapsed_s: f64,
    captured: u64,
    sent: u64,
    duplicates: u64,
    skipped: u64,
    packets: u64,
    keyframes: u64,
    max_gop: u64,
    bytes: u64,
    pts_span_s: f64,
    input_is_our_texture: bool,
    /// pump, pull, convert, submit, copy, ring (ms)
    timings: [f64; 6],
    idle_iters: u64,
    body_ms: f64,
}

pub fn run(settings: &encoder::Settings, options: Options) -> Result<()> {
    let _instance = SingleInstance::acquire(LOCAL_MUTEX)?;
    let request = KernelHandle(unsafe {
        CreateEventW(None, false, false, &HSTRING::from(LOCAL_SAVE))
            .map_err(|error| format!("CreateEventW({LOCAL_SAVE}): {error}"))?
    });
    let done = KernelHandle(unsafe {
        CreateEventW(None, false, false, &HSTRING::from(LOCAL_SAVE_DONE))
            .map_err(|error| format!("CreateEventW({LOCAL_SAVE_DONE}): {error}"))?
    });
    let failed = KernelHandle(unsafe {
        CreateEventW(None, false, false, &HSTRING::from(LOCAL_SAVE_FAILED))
            .map_err(|error| format!("CreateEventW({LOCAL_SAVE_FAILED}): {error}"))?
    });

    let ring_config = RingConfig::for_clip(
        settings.bitrate,
        settings.fps,
        options.clip_seconds,
        settings.gop_frames,
    );
    let audio_ring: &'static Mutex<crate::audio::AudioRing> = Box::leak(Box::new(Mutex::new(
        crate::audio::AudioRing::for_clip(options.clip_seconds),
    )));
    let session = std::sync::Arc::new(crate::detect::SessionState::new(!options.detect_games));
    let detection = if options.detect_games {
        Some(crate::detect::spawn_detection(std::sync::Arc::clone(
            &session,
        )))
    } else {
        None
    };
    let state: &'static Shared = Box::leak(Box::new(Shared {
        hwnd: AtomicIsize::new(0),
        save_busy: AtomicBool::new(false),
        quitting: AtomicBool::new(false),
        ring: Mutex::new(PacketRing::new(ring_config)),
        audio_ring,
        session,
        audio_shift_100ns: std::sync::atomic::AtomicI64::new(0),
        save_done: done,
        save_failed: failed,
        config: SaveConfig {
            folder: options.folder.clone(),
            prefix: options.prefix.clone(),
            width: settings.width,
            height: settings.height,
            fps: settings.fps,
            min_free_mb: options.min_free_mb,
        },
    }));
    SHARED
        .set(state)
        .map_err(|_| "app state was already installed")?;

    let hwnd = create_window()?;
    state.hwnd.store(hwnd.0 as isize, Ordering::SeqCst);
    let _tray = Tray::add(hwnd)?;
    // A hotkey collision must not kill the recorder: the tray item still saves clips.
    let _hotkey = match Hotkey::register(hwnd) {
        Ok(hotkey) => {
            println!("hotkey    : Ctrl+Alt+C");
            Some(hotkey)
        }
        Err(error) => {
            println!("hotkey    : NOT registered ({error}); use the tray 'Save clip now' item");
            notify(
                "Redal",
                &format!("Ctrl+Alt+C is taken by another app ({error}). Save from the tray menu."),
            );
            None
        }
    };

    println!(
        "budget    : clip {} s, ring {} MB / {} packets / {:.0} s, save floor {} MiB",
        options.clip_seconds,
        ring_config.max_bytes / (1024 * 1024),
        ring_config.max_packets,
        ring_config.max_duration_100ns as f64 / 10_000_000.0,
        state.config.min_free_mb
    );
    println!("folder    : {}", state.config.folder.display());

    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let worker = {
        let stop = std::sync::Arc::clone(&stop);
        let settings = *settings;
        let target = options.target.clone();
        let audio_enabled = options.audio_enabled;
        let system_audio = options.system_audio;
        let mic_audio = options.mic_audio;
        let manual = !options.detect_games;
        std::thread::Builder::new()
            .name("recorder".into())
            // Box<dyn Error> is not Send: flatten to a string at the thread boundary.
            .spawn(move || {
                capture::with_apartment(|| {
                    recorder_loop(
                        &settings,
                        target.as_deref(),
                        &stop,
                        audio_enabled,
                        system_audio,
                        mic_audio,
                        manual,
                    )
                })
                .map_err(|error| error.to_string())
            })?
    };

    message_loop(&request, options.seconds)?;

    // A save in flight must finish before the process exits, or the rename never happens and a
    // .tmp file is left behind. Bounded: a stuck save is not allowed to block shutdown.
    let drain = Instant::now() + Duration::from_secs(10);
    while state.save_busy.load(Ordering::SeqCst) && Instant::now() < drain {
        std::thread::sleep(Duration::from_millis(20));
    }

    // Shutdown order: stop capture, drain the encoder and release the device, then MFShutdown
    // (done inside recorder_loop), and only then touch the ring again.
    stop.store(true, Ordering::SeqCst);
    let stats = match worker.join() {
        Ok(Ok(stats)) => stats,
        Ok(Err(error)) => return Err(error.into()),
        Err(_) => return Err("the recorder thread panicked".into()),
    };
    report(&stats);

    if let Some(out) = options.out {
        let snapshot = state
            .ring
            .lock()
            .map_err(|_| "ring lock poisoned")?
            .snapshot();
        println!(
            "ring final: {} packets  {:.2} s  {} MB  generation {}",
            snapshot.packets.len(),
            snapshot.duration_100ns() as f64 / 10_000_000.0,
            snapshot.bytes / (1024 * 1024),
            snapshot.generation
        );
        let lease_id = snapshot.lease_id;
        let audio = crate::audio::lock_ring(state.audio_ring)
            .map(|guard| guard.snapshot())
            .unwrap_or_default();
        let clip_result = save::write_clip(
            snapshot,
            &audio,
            state.audio_shift_100ns.load(Ordering::SeqCst),
            &state.config,
            &out,
        );
        release_lease(state, lease_id);
        let clip = clip_result?;
        println!(
            "clip      : {}  {} packets  {:.3} s  {} bytes  keyframe-first={}",
            clip.path.display(),
            clip.packets,
            clip.duration_s,
            clip.bytes,
            clip.first_is_keyframe
        );
    }
    if let Some(detection) = detection {
        detection.shutdown();
    }
    Ok(())
}

fn report(stats: &RunStats) {
    let [pump, pull, convert, submit, copy, ring] = stats.timings;
    println!(
        "captured  : {} WGC frames in {:.2} s",
        stats.captured, stats.elapsed_s
    );
    println!(
        "submitted : {} (duplicate {}, dropped tick {})",
        stats.sent, stats.duplicates, stats.skipped
    );
    println!(
        "packets   : {}  keyframes {}  max GOP {} frames",
        stats.packets, stats.keyframes, stats.max_gop
    );
    if stats.packets > 1 {
        println!("pts span  : {:.3} s (encoder timestamps)", stats.pts_span_s);
    }
    println!(
        "bytes out : {} ({:.2} Mbit/s)",
        stats.bytes,
        stats.bytes as f64 * 8.0 / stats.elapsed_s.max(f64::EPSILON) / 1_000_000.0
    );
    println!(
        "verify    : input buffer wraps our NV12 texture = {}",
        stats.input_is_our_texture
    );
    println!(
        "time ms   : events {:.0}  pull {:.0}  convert {:.0}  submit {:.0}  copy {:.0}  ring {:.0}  (total {:.0})  idle iters {}  body {:.0}",
        pump - copy,
        pull,
        convert,
        submit,
        copy,
        ring,
        pump + pull + convert + submit + ring,
        stats.idle_iters,
        stats.body_ms
    );
}

/// Block on messages and the external save event. Returns when the user quits or the deadline
/// passes; it never spins.
fn message_loop(request: &KernelHandle, seconds: Option<f64>) -> Result<()> {
    let deadline = seconds.map(|value| Instant::now() + Duration::from_secs_f64(value));
    loop {
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            if message.message == WM_QUIT {
                if let Some(state) = shared() {
                    state.quitting.store(true, Ordering::SeqCst);
                }
            }
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        if shared().is_some_and(|state| state.quitting.load(Ordering::SeqCst)) {
            return Ok(());
        }

        let timeout = match deadline {
            None => u32::MAX,
            Some(at) => {
                let now = Instant::now();
                if now >= at {
                    return Ok(());
                }
                (at - now).as_millis().min(u32::MAX as u128) as u32
            }
        };
        let wait =
            unsafe { MsgWaitForMultipleObjects(Some(&[request.0]), false, timeout, QS_ALLINPUT) };
        if wait == WAIT_OBJECT_0 {
            request_save();
        } else if wait.0 != 1 && wait != WAIT_TIMEOUT {
            return Err(format!("MsgWaitForMultipleObjects failed: {}", wait.0).into());
        }
    }
}

fn request_save() {
    let Some(state) = shared() else { return };
    if state.save_busy.swap(true, Ordering::SeqCst) {
        notify("Redal", "A clip is still being saved");
        signal(state, false);
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("clip-save".into())
        .spawn(move || {
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
            }
            let started = Instant::now();
            let result = save_now(state);
            let elapsed = started.elapsed().as_millis() as u64;
            match &result {
                Ok(clip) => {
                    println!(
                        "[save] {elapsed} ms  {}  {} packets (+{} audio)  {:.2} s  {} bytes  keyframe-first={}  mux {} ms rename {} ms",
                        clip.path.display(),
                        clip.packets,
                        clip.audio_packets,
                        clip.duration_s,
                        clip.bytes,
                        clip.first_is_keyframe,
                        clip.mux_ms,
                        clip.rename_ms
                    );
                    notify(
                        "Redal",
                        &format!("Saved {} ({:.1} s)", file_name(&clip.path), clip.duration_s),
                    );
                }
                Err(error) => {
                    println!("[save] failed after {elapsed} ms: {error}");
                    notify("Redal", &format!("Clip not saved: {error}"));
                }
            }
            state.save_busy.store(false, Ordering::SeqCst);
            signal(state, result.is_ok());
        });
    if let Err(error) = spawned {
        // Never leave the busy flag set: the next request would be refused forever.
        println!("[save] could not start the save thread: {error}");
        state.save_busy.store(false, Ordering::SeqCst);
        signal(state, false);
    }
}

fn save_now(state: &'static Shared) -> Result<SavedClip> {
    if let Some(free) = save::free_mb() {
        if free < state.config.min_free_mb {
            return Err(format!(
                "only {free} MiB of free memory, the floor is {} MiB",
                state.config.min_free_mb
            )
            .into());
        }
    }
    // Take the snapshot and release the lock immediately: the mux runs on this thread only.
    let snapshot = state
        .ring
        .lock()
        .map_err(|_| "ring lock poisoned")?
        .snapshot();
    let lease_id = snapshot.lease_id;
    if snapshot.packets.is_empty() {
        release_lease(state, lease_id);
        return Err("the buffer is empty; give it a few seconds after startup".into());
    }
    let audio = crate::audio::lock_ring(state.audio_ring)
        .map(|guard| guard.snapshot())
        .unwrap_or_default();
    let result = save::save(
        snapshot,
        &audio,
        state.audio_shift_100ns.load(Ordering::SeqCst),
        &state.config,
    );
    release_lease(state, lease_id);
    result
}

/// Hand a finished save's lease back to the ring, on every exit path of the save.
fn release_lease(state: &Shared, lease_id: u64) {
    if let Ok(mut ring) = state.ring.lock() {
        ring.release_lease(lease_id);
    }
}

/// Tell a waiting `probe save` how the attempt ended: success and failure are different events,
/// so a script cannot mistake a refused save for a written clip.
fn signal(state: &Shared, ok: bool) {
    unsafe {
        let _ = SetEvent(if ok {
            state.save_done.0
        } else {
            state.save_failed.0
        });
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

// ---------------------------------------------------------------- Win32 plumbing

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_wide(destination: &mut [u16], text: &str) {
    let encoded: Vec<u16> = text
        .encode_utf16()
        .take(destination.len().saturating_sub(1))
        .collect();
    destination[..encoded.len()].copy_from_slice(&encoded);
    destination[encoded.len()] = 0;
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_TRAY => {
            match (lparam.0 as u32) & 0xFFFF {
                WM_RBUTTONUP | WM_CONTEXTMENU => unsafe { show_menu(hwnd) },
                WM_LBUTTONDBLCLK => request_save(),
                _ => {}
            }
            LRESULT(0)
        }
        // Registered with this window, so the hotkey arrives here rather than on the thread queue.
        WM_HOTKEY => {
            request_save();
            LRESULT(0)
        }
        WM_COMMAND => {
            handle_menu(wparam.0 & 0xFFFF);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn create_window() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = wide("RedalRecorderWindow");
        let window_class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: HINSTANCE(instance.0),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        if RegisterClassW(&window_class) == 0 {
            return Err("RegisterClassW failed".into());
        }
        let title = wide("Redal");
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class.as_ptr()),
            PCWSTR(title.as_ptr()),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(HINSTANCE(instance.0)),
            None,
        )?;
        Ok(hwnd)
    }
}

unsafe fn append(menu: HMENU, flags: MENU_ITEM_FLAGS, id: usize, text: &str) {
    let text = wide(text);
    let _ = AppendMenuW(menu, flags, id, PCWSTR(text.as_ptr()));
}

unsafe fn show_menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else { return };
    append(menu, MF_STRING, MENU_SAVE, "Save clip now");
    append(menu, MF_STRING, MENU_OPEN, "Open clips folder");
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let checked = if startup_enabled() {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    };
    append(menu, checked, MENU_STARTUP, "Start with Windows");
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    append(menu, MF_STRING, MENU_QUIT, "Quit");

    let mut point = POINT::default();
    let _ = GetCursorPos(&mut point);
    // Without this the menu does not dismiss when the user clicks elsewhere.
    let _ = SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        None,
        hwnd,
        None,
    );
    let _ = DestroyMenu(menu);
    if command.as_bool() {
        handle_menu(command.0 as usize);
    }
}

fn handle_menu(id: usize) {
    match id {
        MENU_SAVE => request_save(),
        MENU_OPEN => {
            if let Some(state) = shared() {
                let _ = std::fs::create_dir_all(&state.config.folder);
                let folder = wide(&state.config.folder.to_string_lossy());
                let operation = wide("open");
                unsafe {
                    let _ = ShellExecuteW(
                        None,
                        PCWSTR(operation.as_ptr()),
                        PCWSTR(folder.as_ptr()),
                        PCWSTR::null(),
                        PCWSTR::null(),
                        SW_SHOWNORMAL,
                    );
                }
            }
        }
        MENU_STARTUP => {
            let enable = !startup_enabled();
            match set_startup(enable) {
                Ok(()) => notify(
                    "Redal",
                    if enable {
                        "Will start with Windows"
                    } else {
                        "Will not start with Windows"
                    },
                ),
                Err(error) => notify("Redal", &format!("Startup setting failed: {error}")),
            }
        }
        MENU_QUIT => {
            if let Some(state) = shared() {
                state.quitting.store(true, Ordering::SeqCst);
            }
        }
        _ => {}
    }
}

fn notify(title: &str, text: &str) {
    let Some(state) = shared() else { return };
    let raw = state.hwnd.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: HWND(raw as *mut _),
            uID: TRAY_ID,
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_INFO,
            ..Default::default()
        };
        copy_wide(&mut data.szInfoTitle, title);
        copy_wide(&mut data.szInfo, text);
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

struct Tray(HWND);

impl Tray {
    fn add(hwnd: HWND) -> Result<Self> {
        unsafe {
            let icon = LoadIconW(None, IDI_APPLICATION)
                .map_err(|error| format!("LoadIconW(IDI_APPLICATION): {error}"))?;
            let mut data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_ID,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY,
                hIcon: icon,
                ..Default::default()
            };
            copy_wide(&mut data.szTip, "Redal - recording (Ctrl+Alt+C to save)");
            if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                return Err("Shell_NotifyIconW(NIM_ADD) failed".into());
            }
            Ok(Self(hwnd))
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.0,
                uID: TRAY_ID,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        }
    }
}

struct Hotkey(HWND);

impl Hotkey {
    fn register(hwnd: HWND) -> Result<Self> {
        unsafe {
            RegisterHotKey(
                Some(hwnd),
                HOTKEY_ID,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                'C' as u32,
            )
            .map_err(|error| format!("RegisterHotKey(Ctrl+Alt+C): {error}"))?;
            Ok(Self(hwnd))
        }
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        unsafe {
            let _ = UnregisterHotKey(Some(self.0), HOTKEY_ID);
        }
    }
}

struct SingleInstance {
    // Held only so the named mutex stays owned for the process lifetime.
    _mutex: KernelHandle,
}

impl SingleInstance {
    fn acquire(name: &str) -> Result<Self> {
        unsafe {
            let handle = CreateMutexW(None, true, &HSTRING::from(name))
                .map_err(|error| format!("CreateMutexW({name}): {error}"))?;
            // Read the last error immediately: it is the only signal that the name was taken.
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return Err("another Redal recorder is already running in this session".into());
            }
            Ok(Self {
                _mutex: KernelHandle(handle),
            })
        }
    }
}

// ---------------------------------------------------------------- start with Windows

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Redal";

fn startup_enabled() -> bool {
    std::process::Command::new("reg")
        .args(["query", RUN_KEY, "/v", RUN_VALUE])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn set_startup(enable: bool) -> Result<()> {
    let status = if enable {
        let exe = std::env::current_exe()?;
        let command = format!("\"{}\" record", exe.display());
        std::process::Command::new("reg")
            .args(["add", RUN_KEY, "/v", RUN_VALUE, "/t", "REG_SZ", "/d"])
            .arg(command)
            .arg("/f")
            .status()?
    } else {
        std::process::Command::new("reg")
            .args(["delete", RUN_KEY, "/v", RUN_VALUE, "/f"])
            .status()?
    };
    if !status.success() {
        return Err(format!("reg.exe exited with {status}").into());
    }
    Ok(())
}

/// `probe startup [on|off]`: the same code the tray menu calls, so the setting is testable
/// without clicking a tray icon.
pub fn startup_command(argument: Option<&str>) -> Result<()> {
    match argument {
        None => {
            println!("start with Windows: {}", startup_enabled());
            Ok(())
        }
        Some("on") => {
            set_startup(true)?;
            println!("start with Windows: enabled");
            Ok(())
        }
        Some("off") => {
            set_startup(false)?;
            println!("start with Windows: disabled");
            Ok(())
        }
        Some(other) => Err(format!("startup expects on or off, not {other}").into()),
    }
}

// ---------------------------------------------------------------- external save trigger

/// `probe save`: hand the running recorder a save request and wait for the file to land.
pub fn request_save_externally() -> Result<()> {
    unsafe {
        let request = OpenEventW(
            SYNCHRONIZATION_ACCESS_RIGHTS(EVENT_MODIFY_STATE.0 | SYNCHRONIZE),
            false,
            &HSTRING::from(LOCAL_SAVE),
        )
        .map_err(|_| "no recorder is running in this session")?;
        let request = KernelHandle(request);
        let done = KernelHandle(
            OpenEventW(
                SYNCHRONIZATION_ACCESS_RIGHTS(EVENT_MODIFY_STATE.0 | SYNCHRONIZE),
                false,
                &HSTRING::from(LOCAL_SAVE_DONE),
            )
            .map_err(|_| "the recorder is running but its save channel is missing")?,
        );
        let failed = KernelHandle(
            OpenEventW(
                SYNCHRONIZATION_ACCESS_RIGHTS(EVENT_MODIFY_STATE.0 | SYNCHRONIZE),
                false,
                &HSTRING::from(LOCAL_SAVE_FAILED),
            )
            .map_err(|_| "the recorder is running but its save channel is missing")?,
        );
        // A result left over from an earlier save (hotkey, tray click) would be read as this save
        // finishing instantly. Clear both before asking, so the wait measures this save only.
        let _ = ResetEvent(done.0);
        let _ = ResetEvent(failed.0);
        let started = Instant::now();
        SetEvent(request.0)?;
        let events = [done.0, failed.0];
        let waited = WaitForMultipleObjects(&events, false, SAVE_ACK_MS);
        if waited.0 == WAIT_OBJECT_0.0 + 1 {
            return Err("the recorder refused the save (see its log: memory floor, empty buffer or a mux error)".into());
        }
        if waited != WAIT_OBJECT_0 {
            return Err(
                format!("the recorder did not finish the save within {SAVE_ACK_MS} ms").into(),
            );
        }
        println!("saved in  : {} ms", started.elapsed().as_millis());
        Ok(())
    }
}

// ---------------------------------------------------------------- the recorder thread

fn recorder_loop(
    settings: &encoder::Settings,
    target: Option<&str>,
    stop: &AtomicBool,
    audio_enabled: bool,
    system_audio: bool,
    mic_audio: bool,
    manual: bool,
) -> Result<RunStats> {
    unsafe {
        // Without this the device manager cannot hand the device to the MFT.
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
    }
    let outcome = record(
        settings,
        target,
        stop,
        audio_enabled,
        system_audio,
        mic_audio,
        manual,
    );
    // The encoder, converter and device are dropped before this point, inside `record`.
    unsafe {
        let _ = MFShutdown();
    }
    outcome
}

/// Session loop: wait for a game session, record it, tear down, repeat. In manual mode
/// the session is permanently active and exactly one session runs (preserving the
/// zero-copy probe's semantics). Session errors rebuild the pipeline from scratch —
/// device loss and resolution changes are control flow here, not failures — and bump
/// the ring generation so a dead stream's packets can never mix into a new clip.
fn record(
    settings: &encoder::Settings,
    target: Option<&str>,
    stop: &AtomicBool,
    audio_enabled: bool,
    system_audio: bool,
    mic_audio: bool,
    manual: bool,
) -> Result<RunStats> {
    let state = shared().ok_or("app state not initialised")?;
    let mut total = RunStats::default();
    let mut failures = 0u32;
    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        state.session.wait_until_active(stop);
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let (_, pid, display) = state.session.snapshot();
        if let Ok(mut ring) = state.ring.lock() {
            ring.bump_generation();
        }
        if let Some(mut audio_ring) = crate::audio::lock_ring(state.audio_ring) {
            audio_ring.clear();
        }
        if !manual {
            println!("session   : \"{display}\" (pid {pid}) — recording");
        }
        let process_pid = if pid != 0 { Some(pid) } else { None };
        match record_session(
            settings,
            target,
            stop,
            audio_enabled,
            system_audio,
            mic_audio,
            manual,
            process_pid,
        ) {
            Ok(stats) => {
                failures = 0;
                merge_stats(&mut total, stats);
            }
            Err(error) => {
                if manual {
                    return Err(error);
                }
                failures += 1;
                println!("session   : rebuild after error #{failures}: {error}");
                if failures >= 10 {
                    return Err(error);
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
        if manual {
            break;
        }
    }
    Ok(total)
}

fn merge_stats(into: &mut RunStats, from: RunStats) {
    into.elapsed_s += from.elapsed_s;
    into.captured += from.captured;
    into.sent += from.sent;
    into.duplicates += from.duplicates;
    into.skipped += from.skipped;
    into.packets += from.packets;
    into.keyframes += from.keyframes;
    into.max_gop = into.max_gop.max(from.max_gop);
    into.bytes += from.bytes;
    into.pts_span_s = into.pts_span_s.max(from.pts_span_s);
    into.input_is_our_texture = from.input_is_our_texture;
    for (dst, src) in into.timings.iter_mut().zip(from.timings.iter()) {
        *dst += *src;
    }
    into.idle_iters += from.idle_iters;
    into.body_ms += from.body_ms;
}

// All eight are the session's fixed configuration, threaded through unchanged from
// `record`; bundling them into a struct would not add information.
#[allow(clippy::too_many_arguments)]
fn record_session(
    settings: &encoder::Settings,
    target: Option<&str>,
    stop: &AtomicBool,
    audio_enabled: bool,
    system_audio: bool,
    mic_audio: bool,
    manual: bool,
    process_pid: Option<u32>,
) -> Result<RunStats> {
    let gpu = GpuContext::new()?;
    let source = crate::capture::start_capture_source(&gpu.device, target.or(Some("--monitor")))?;
    let converter = Nv12Converter::new(
        &gpu,
        source.width().max(1) as u32,
        source.height().max(1) as u32,
        settings.width,
        settings.height,
        settings.fps,
        4,
    )?;
    converter.assert_nv12()?;
    let mut encoder = GpuEncoder::new(&gpu, settings, &MFVideoFormat_NV12, Codec::H264)?;

    println!(
        "capture   : {} ({}x{})",
        source.label(),
        source.width(),
        source.height()
    );
    println!("encoder   : {}", encoder.name);
    println!("compliance: {}", encoder.compliance.summary());
    println!(
        "d3d11 mft : aware+manager={}  input accepted={}",
        encoder.d3d11_aware, encoder.gpu_input
    );
    println!("nv12 slots: {}", converter.slots());
    if !encoder.gpu_input {
        return Err("MFT rejected the D3D11 input type: zero-copy is not available".into());
    }

    let state = shared().ok_or("app state not initialised")?;
    // Two sets of counters so the encoder callback and the capture loop never borrow the same
    // struct: the callback owns `pushed`, the loop owns `busy`, and they merge at the end.
    // Audio shares this T0 with the video tick below (video pts start at 0 at loop start;
    // audio pts are QPC buffer times minus T0), which is what keeps the tracks in sync.
    let audio_stop = std::sync::Arc::new(AtomicBool::new(false));
    let audio_handles = if audio_enabled {
        let t0 = crate::audio::qpc_100ns();
        Some(crate::audio::spawn_audio(
            t0,
            std::sync::Arc::clone(&audio_stop),
            state.audio_ring,
            system_audio,
            mic_audio,
            process_pid,
        ))
    } else {
        None
    };

    let mut pushed = RunStats::default();
    let mut busy = RunStats::default();
    let mut first_pts = i64::MIN;
    let mut last_pts = 0i64;
    let mut since_key = 0u64;

    {
        let mut sink = |packet: encoder::EncodedPacket| {
            if first_pts == i64::MIN {
                first_pts = packet.pts_100ns;
            }
            last_pts = packet.pts_100ns;
            pushed.bytes += packet.data.len() as u64;
            since_key += 1;
            if packet.keyframe {
                pushed.keyframes += 1;
                pushed.max_gop = pushed.max_gop.max(since_key);
                since_key = 0;
            }
            pushed.packets += 1;
            let entry = crate::ring::Packet::new(
                packet.data,
                packet.pts_100ns,
                packet.duration_100ns,
                packet.keyframe,
            );
            let started = Instant::now();
            if let Ok(mut ring) = state.ring.lock() {
                ring.push(entry);
            }
            pushed.timings[5] += started.elapsed().as_secs_f64() * 1000.0;
        };

        let frame_duration = 10_000_000 / settings.fps as i64;
        // 1e9 ns per second / fps. A 60 Hz tick is 16_666_666 ns.
        let tick = Duration::from_nanos(1_000_000_000 / settings.fps as u64);
        let started = Instant::now();
        let mut next_tick = Instant::now();
        let mut next_heartbeat = Instant::now() + Duration::from_secs(60);
        let mut pts = 0i64;
        let mut slot = 0usize;
        let mut last_slot = None;
        let mut age_sum = 0i64;
        let mut age_samples = 0i64;

        while !stop.load(Ordering::SeqCst) && (manual || state.session.is_active()) {
            let body = Instant::now();
            let phase = Instant::now();
            let pump = encoder.pump(&mut sink)?;
            busy.timings[0] += phase.elapsed().as_secs_f64() * 1000.0;
            busy.timings[4] += pump.copy_100ns as f64 / 10_000.0;

            let now = Instant::now();
            if now >= next_tick {
                if encoder.wants_input() {
                    let phase = Instant::now();
                    let next_frame = source.try_next()?;
                    busy.timings[1] += phase.elapsed().as_secs_f64() * 1000.0;
                    match next_frame {
                        Some((texture, compositor_time)) => {
                            // Pull-age calibration (flashes/beeps measured −22 ms without
                            // it): the frame's content is this old when the tick pulls it.
                            // Average the first 120 after a 2-frame startup warmup, then freeze.
                            if busy.captured >= 2 && age_samples < 120 {
                                // Out-of-range ages (zero/stale first-frame timestamps from
                                // some sources) must not poison the calibration average.
                                let age = crate::audio::qpc_100ns() - compositor_time;
                                if (0..10_000_000).contains(&age) {
                                    age_sum += age;
                                    age_samples += 1;
                                    state
                                        .audio_shift_100ns
                                        .store(age_sum / age_samples, Ordering::SeqCst);
                                }
                            }
                            busy.captured += 1;
                            slot = (slot + 1) % converter.slots();
                            let phase = Instant::now();
                            converter
                                .convert(&texture, slot)
                                .map_err(|error| format!("video-processor blit: {error}"))?;
                            busy.timings[2] += phase.elapsed().as_secs_f64() * 1000.0;
                            let phase = Instant::now();
                            encoder
                                .submit(converter.output(slot), pts)
                                .map_err(|error| format!("MFT ProcessInput: {error}"))?;
                            busy.timings[3] += phase.elapsed().as_secs_f64() * 1000.0;
                            last_slot = Some(slot);
                            busy.sent += 1;
                        }
                        None => match last_slot {
                            // Static scene: re-submit the last NV12 texture so the cadence, the
                            // timestamps and the GOP stay bounded in wall-clock time.
                            Some(previous) => {
                                let phase = Instant::now();
                                encoder.submit(converter.output(previous), pts)?;
                                busy.timings[3] += phase.elapsed().as_secs_f64() * 1000.0;
                                busy.duplicates += 1;
                                busy.sent += 1;
                            }
                            None => busy.skipped += 1,
                        },
                    }
                } else {
                    busy.skipped += 1;
                }
                // PTS advances with wall-clock time even when a frame is dropped.
                pts += frame_duration;
                next_tick += tick;
                if next_tick <= now {
                    next_tick = now + tick;
                }
            } else {
                // Sleep to the next tick: never drain the pool here (that discards frames the
                // next tick wanted), and never wake faster than the capture cadence.
                std::thread::sleep(next_tick.saturating_duration_since(Instant::now()));
                busy.idle_iters += 1;
            }
            busy.body_ms += body.elapsed().as_secs_f64() * 1000.0;

            if Instant::now() >= next_heartbeat {
                next_heartbeat += Duration::from_secs(60);
                let summary = state.ring.lock().ok().map(|ring| ring.stats());
                if let Some(summary) = summary {
                    println!(
                        "[{}s] ring {:.1} MB  {} packets  {} GOPs  {:.1} s chain  dropped {} GOPs  gen {}  leased {:.1} MB ({} active)",
                        started.elapsed().as_secs(),
                        summary.bytes as f64 / 1_000_000.0,
                        summary.packets,
                        summary.gops,
                        summary.duration_100ns as f64 / 10_000_000.0,
                        summary.dropped_gops,
                        summary.generation,
                        summary.leased_bytes as f64 / 1_000_000.0,
                        summary.active_leases
                    );
                }
            }
        }

        encoder.drain(&mut sink)?;
        busy.elapsed_s = started.elapsed().as_secs_f64();
    }

    // Audio threads end on their own latch plus channel close; join them before MFShutdown
    // in recorder_loop so the pipeline's MFStartup/MFShutdown refcount stays nested.
    if let Some((system, mic, pipeline)) = audio_handles {
        audio_stop.store(true, Ordering::SeqCst);
        if let Some(system) = system {
            let _ = system.join();
        }
        if let Some(mic) = mic {
            let _ = mic.join();
        }
        let _ = pipeline.join();
        println!(
            "audio       : pull-age shift {:.1} ms",
            state.audio_shift_100ns.load(Ordering::SeqCst) as f64 / 10_000.0
        );
        if let Some((bytes, packets)) =
            crate::audio::lock_ring(state.audio_ring).map(|guard| guard.stats())
        {
            println!(
                "audio       : {} AAC packets, {:.1} MB in ring at stop",
                packets,
                bytes as f64 / 1_000_000.0
            );
        }
    }

    source.close()?;
    let input_is_our_texture = encoder.input_is_our_texture;
    drop(encoder);
    drop(converter);
    drop(gpu);

    let mut stats = busy;
    stats.packets = pushed.packets;
    stats.keyframes = pushed.keyframes;
    stats.max_gop = pushed.max_gop;
    stats.bytes = pushed.bytes;
    stats.timings[5] = pushed.timings[5];
    stats.input_is_our_texture = input_is_our_texture;
    stats.pts_span_s = if first_pts == i64::MIN {
        0.0
    } else {
        (last_pts - first_pts) as f64 / 10_000_000.0
    };
    Ok(stats)
}
