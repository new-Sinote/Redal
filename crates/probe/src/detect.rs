//! Step 5 game detection: event-driven, zero idle polling.
//!
//! Sources: a `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT)` message-pump
//! thread reports foreground changes; a one-shot process scan at startup catches games already
//! running; and each tracked game's *process handle* is waited on directly, so game exit is an
//! event, not a poll. The catalogue and blacklist are ported from WatchDog (GPL-2.0, see
//! NOTICE); genre data is dropped until the Phase 7 profile UI needs it.
#![allow(unsafe_op_in_unsafe_fn)] // the Win32 boundary

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_FAILED, WPARAM};
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Threading::{
    CreateEventW, OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, SetEvent, WaitForSingleObject,
};
use windows::Win32::UI::Accessibility::{
    HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent, WINEVENTPROC,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, MSG,
    PostThreadMessageW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_QUIT,
};
use windows::core::PWSTR;

/// `WaitForSingleObject`/`WaitForMultipleObjects` infinite timeout.
const INFINITE: u32 = u32::MAX;

/// Known game executables (lowercase basename -> display name), ported from WatchDog.
pub static GAMES: &[(&str, &str)] = &[
    ("valorant-win64-shipping.exe", "Valorant"),
    ("valorant.exe", "Valorant"),
    ("cs2.exe", "Counter-Strike 2"),
    ("csgo.exe", "Counter-Strike: Global Offensive"),
    ("overwatch.exe", "Overwatch 2"),
    ("r5apex.exe", "Apex Legends"),
    ("cod.exe", "Call of Duty"),
    ("modernwarfare.exe", "Call of Duty: Modern Warfare"),
    ("blackops6.exe", "Call of Duty: Black Ops 6"),
    ("fortniteclient-win64-shipping.exe", "Fortnite"),
    ("fortniteclient-win64-shipping_be.exe", "Fortnite"),
    ("rainbowsix.exe", "Rainbow Six Siege"),
    ("r6-siege.exe", "Rainbow Six Siege"),
    ("bf2042.exe", "Battlefield 2042"),
    ("bf1.exe", "Battlefield 1"),
    ("bfv.exe", "Battlefield V"),
    ("destiny2.exe", "Destiny 2"),
    ("escapefromtarkov.exe", "Escape from Tarkov"),
    ("haloinfinite.exe", "Halo Infinite"),
    ("pubg.exe", "PUBG"),
    ("tslgame.exe", "PUBG"),
    ("deadlock.exe", "Deadlock"),
    ("marvel_rivals.exe", "Marvel Rivals"),
    ("spectre_divide.exe", "Spectre Divide"),
    ("thefinals.exe", "The Finals"),
    ("xdefiant.exe", "XDefiant"),
    ("helldivers2.exe", "Helldivers 2"),
    ("paladins.exe", "Paladins"),
    ("tf2_win64.exe", "Team Fortress 2"),
    ("hl2.exe", "Half-Life 2"),
    ("warzone.exe", "Call of Duty: Warzone"),
    ("spellbreak.exe", "Spellbreak"),
    ("darwin_project.exe", "Darwin Project"),
    ("dota2.exe", "Dota 2"),
    ("smite.exe", "SMITE"),
    ("eldenring.exe", "Elden Ring"),
    ("darksoulsiii.exe", "Dark Souls III"),
    ("baldursgate3.exe", "Baldur's Gate 3"),
    ("bg3.exe", "Baldur's Gate 3"),
    ("cyberpunk2077.exe", "Cyberpunk 2077"),
    ("witcher3.exe", "The Witcher 3"),
    ("diablo4.exe", "Diablo IV"),
    ("pathofexile_x64.exe", "Path of Exile"),
    ("pathofexile2.exe", "Path of Exile 2"),
    ("gta5.exe", "Grand Theft Auto V"),
    ("rdr2.exe", "Red Dead Redemption 2"),
    ("starfield.exe", "Starfield"),
    ("hogwartslegacy.exe", "Hogwarts Legacy"),
    ("minecraft.exe", "Minecraft"),
    ("javaw.exe", "Minecraft (Java)"),
    ("rustclient.exe", "Rust"),
    ("valheim.exe", "Valheim"),
    ("palworld-win64-shipping.exe", "Palworld"),
    ("subnautica.exe", "Subnautica"),
    ("arkascended.exe", "ARK: Survival Ascended"),
    ("shootergame.exe", "ARK: Survival Evolved"),
    ("terraria.exe", "Terraria"),
    ("satisfactoryearliaccess-win64-shipping.exe", "Satisfactory"),
    ("civ6.exe", "Civilization VI"),
    ("civ7.exe", "Civilization VII"),
    ("stellaris.exe", "Stellaris"),
    ("totalwarhammer3.exe", "Total War: Warhammer III"),
    ("aoe2de_s.exe", "Age of Empires II: DE"),
    ("rocketleague.exe", "Rocket League"),
    ("forzamotorsport.exe", "Forza Motorsport"),
    ("nba2k25.exe", "NBA 2K25"),
    ("fc25.exe", "EA FC 25"),
    ("phasmophobia.exe", "Phasmophobia"),
    ("deadbydaylight-win64-shipping.exe", "Dead by Daylight"),
    ("contentwarning.exe", "Content Warning"),
    ("ffxiv_dx11.exe", "Final Fantasy XIV"),
    ("gw2-64.exe", "Guild Wars 2"),
    ("wow.exe", "World of Warcraft"),
    ("newworld.exe", "New World"),
    ("throneandliberty.exe", "Throne and Liberty"),
    ("streetfighter6.exe", "Street Fighter 6"),
    ("tekken8.exe", "Tekken 8"),
    ("fallguys_client.exe", "Fall Guys"),
    ("naraka-win64-shipping.exe", "NARAKA: BLADEPOINT"),
    ("genshinimpact.exe", "Genshin Impact"),
    ("zenlesszonezero.exe", "Zenless Zone Zero"),
    ("honkaistarrail.exe", "Honkai: Star Rail"),
    ("warframe.x64.exe", "Warframe"),
];

/// Launchers, browsers, shells and tools that must never start a session, even when foregrounded.
pub static BLACKLIST: &[&str] = &[
    "explorer.exe",
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "opera.exe",
    "brave.exe",
    "discord.exe",
    "slack.exe",
    "teams.exe",
    "code.exe",
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "unrealcefsubprocess.exe",
    "origin.exe",
    "eadesktop.exe",
    "battle.net.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "leagueclient.exe",
    "leagueclientux.exe",
    "ubisoftconnect.exe",
    "upc.exe",
    "goggalaxy.exe",
    "overwolf.exe",
    "outplayed.exe",
    "spotify.exe",
    "obs64.exe",
    "devenv.exe",
    "rider64.exe",
    "idea64.exe",
    "windowsterminal.exe",
    "powershell.exe",
    "cmd.exe",
    "taskmgr.exe",
    "searchhost.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "applicationframehost.exe",
    "systemsettings.exe",
    "svchost.exe",
    "dwm.exe",
    "csrss.exe",
    "lsass.exe",
    "winlogon.exe",
    "nvcontainer.exe",
    "nvdisplay.container.exe",
    "msiafterburner.exe",
    "rtss.exe",
    "logioverlay.exe",
];

/// Basename, lowercased, with `.exe` guaranteed — the catalogue's key form.
pub fn normalize_exe(path_or_name: &str) -> String {
    let base = path_or_name
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(path_or_name);
    let lower = base.to_lowercase();
    if lower.ends_with(".exe") {
        lower
    } else {
        format!("{lower}.exe")
    }
}

/// Display name for a known game executable (any case/path), or `None`.
pub fn lookup_game(exe_path_or_name: &str) -> Option<&'static str> {
    let key = normalize_exe(exe_path_or_name);
    GAMES
        .iter()
        .find(|(exe, _)| *exe == key)
        .map(|(_, display)| *display)
}

pub fn is_blacklisted(exe_path_or_name: &str) -> bool {
    // Blacklist wins over the catalogue (a launcher sharing a game-ish name never records).
    BLACKLIST.contains(&normalize_exe(exe_path_or_name).as_str())
}

// --------------------------------------------------------------------- session state

struct SessionInner {
    active: bool,
    pid: u32,
    display: String,
}

/// Shared session state between the detection threads and the recorder loop.
pub struct SessionState {
    inner: Mutex<SessionInner>,
    changed: Condvar,
    active_atomic: AtomicBool,
}

impl SessionState {
    /// `manual_active`: when true the session is permanently active (no detection;
    /// the `record --manual` / zero-copy path).
    pub fn new(manual_active: bool) -> Self {
        Self {
            inner: Mutex::new(SessionInner {
                active: manual_active,
                pid: 0,
                display: String::new(),
            }),
            changed: Condvar::new(),
            active_atomic: AtomicBool::new(manual_active),
        }
    }

    pub fn is_active(&self) -> bool {
        self.active_atomic.load(Ordering::SeqCst)
    }

    pub fn snapshot(&self) -> (bool, u32, String) {
        let inner = self.inner.lock().expect("session lock poisoned");
        (inner.active, inner.pid, inner.display.clone())
    }

    /// Block until a session is active or `stop` is set.
    pub fn wait_until_active(&self, stop: &AtomicBool) {
        let mut inner = self.inner.lock().expect("session lock poisoned");
        while !inner.active && !stop.load(Ordering::SeqCst) {
            let (guard, _) = self
                .changed
                .wait_timeout(inner, Duration::from_millis(100))
                .expect("session lock poisoned");
            inner = guard;
        }
    }

    fn activate(&self, pid: u32, display: &str) {
        let mut inner = self.inner.lock().expect("session lock poisoned");
        inner.active = true;
        inner.pid = pid;
        inner.display = display.to_string();
        self.active_atomic.store(true, Ordering::SeqCst);
        self.changed.notify_all();
    }

    fn deactivate(&self, pid: u32) {
        let mut inner = self.inner.lock().expect("session lock poisoned");
        if inner.pid == pid {
            inner.active = false;
            inner.pid = 0;
            inner.display.clear();
            self.active_atomic.store(false, Ordering::SeqCst);
            self.changed.notify_all();
        }
    }
}

// ----------------------------------------------------------------------- detection

struct KernelEvent(HANDLE);
unsafe impl Send for KernelEvent {}
unsafe impl Sync for KernelEvent {}
impl Drop for KernelEvent {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

struct OwnedHandle(HANDLE);
unsafe impl Send for OwnedHandle {}
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

static FG_PID: AtomicU32 = AtomicU32::new(0);
static WAKE_EVENT: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn on_foreground(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_thread: u32,
    _ms: u32,
) {
    if hwnd.0.is_null() {
        return;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid != 0 {
        FG_PID.store(pid, Ordering::SeqCst);
        let wake = WAKE_EVENT.load(Ordering::SeqCst);
        if wake != 0 {
            let _ = SetEvent(HANDLE(wake as *mut core::ffi::c_void));
        }
    }
}

fn exe_name_of(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        Some(String::from_utf16_lossy(&buffer[..size as usize]))
    }
}

pub struct DetectionHandle {
    // Both events must outlive their threads: dropping the wake event at spawn time
    // closed the handle the detection thread waits on (measured: foreground events
    // fired, detection never woke).
    // Held for its lifetime only; the threads use the raw handle value.
    #[allow(dead_code)]
    wake_event: KernelEvent,
    stop_event: KernelEvent,
    stop_flag: Arc<AtomicBool>,
    hook_thread_id: Arc<AtomicU32>,
    detection_thread: Option<std::thread::JoinHandle<()>>,
    hook_thread: Option<std::thread::JoinHandle<()>>,
}

impl DetectionHandle {
    pub fn shutdown(mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        unsafe {
            let _ = SetEvent(self.stop_event.0);
        }
        let thread_id = self.hook_thread_id.load(Ordering::SeqCst);
        if thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(thread) = self.detection_thread.take() {
            let _ = thread.join();
        }
        if let Some(thread) = self.hook_thread.take() {
            let _ = thread.join();
        }
    }
}

/// Start the foreground-hook thread and the detection thread for `state`.
pub fn spawn_detection(state: Arc<SessionState>) -> DetectionHandle {
    let stop_flag = Arc::new(AtomicBool::new(false));
    let wake_event = KernelEvent(unsafe {
        CreateEventW(None, false, false, windows::core::PCWSTR::null())
            .expect("detection wake event")
    });
    let stop_event = KernelEvent(unsafe {
        CreateEventW(None, true, false, windows::core::PCWSTR::null())
            .expect("detection stop event")
    });
    WAKE_EVENT.store(wake_event.0.0 as usize, Ordering::SeqCst);

    let hook_thread_id = Arc::new(AtomicU32::new(0));
    let hook_thread = {
        let hook_thread_id = Arc::clone(&hook_thread_id);
        std::thread::Builder::new()
            .name("detect-hook".into())
            .spawn(move || unsafe {
                hook_thread_id.store(
                    windows::Win32::System::Threading::GetCurrentThreadId(),
                    Ordering::SeqCst,
                );
                let proc: WINEVENTPROC = Some(on_foreground);
                let hook = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    proc,
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                );
                if hook.0.is_null() {
                    eprintln!("detect        : foreground hook FAILED (detection degraded)");
                    return;
                }
                // Seed the initial foreground pid (the hook only fires on changes).
                let hwnd = GetForegroundWindow();
                if !hwnd.0.is_null() {
                    let mut pid = 0u32;
                    GetWindowThreadProcessId(hwnd, Some(&mut pid));
                    if pid != 0 {
                        FG_PID.store(pid, Ordering::SeqCst);
                    }
                }
                let wake = WAKE_EVENT.load(Ordering::SeqCst);
                if wake != 0 {
                    let _ = SetEvent(HANDLE(wake as *mut core::ffi::c_void));
                }
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = windows::Win32::UI::WindowsAndMessaging::TranslateMessage(&msg);
                    let _ = windows::Win32::UI::WindowsAndMessaging::DispatchMessageW(&msg);
                }
                let _ = UnhookWinEvent(hook);
            })
            .expect("spawn hook thread")
    };

    let detection_thread = {
        let state = Arc::clone(&state);
        let stop_flag = Arc::clone(&stop_flag);
        let wake_raw = wake_event.0.0 as usize;
        let stop_raw = stop_event.0.0 as usize;
        std::thread::Builder::new()
            .name("detect".into())
            .spawn(move || unsafe {
                detection_loop(state, stop_flag, wake_raw, stop_raw);
            })
            .expect("spawn detection thread")
    };

    DetectionHandle {
        wake_event,
        stop_event,
        stop_flag,
        hook_thread_id,
        detection_thread: Some(detection_thread),
        hook_thread: Some(hook_thread),
    }
}

unsafe fn detection_loop(
    state: Arc<SessionState>,
    stop_flag: Arc<AtomicBool>,
    wake_raw: usize,
    stop_raw: usize,
) {
    let wake_event = HANDLE(wake_raw as *mut core::ffi::c_void);
    let stop_event = HANDLE(stop_raw as *mut core::ffi::c_void);
    let mut tracked_pid = 0u32;

    // One-shot scan: a game may already be running when the recorder starts.
    let mut buffer = vec![0u32; 8192];
    let mut needed = 0u32;
    if EnumProcesses(buffer.as_mut_ptr(), (buffer.len() * 4) as u32, &mut needed).is_ok() {
        let count = (needed as usize / 4).min(buffer.len());
        for pid in &buffer[..count] {
            if *pid == 0 {
                continue;
            }
            if let Some(pid) = maybe_activate(&state, *pid, wake_raw) {
                tracked_pid = pid;
                break;
            }
        }
    }

    let handles = [wake_event, stop_event];
    loop {
        if stop_flag.load(Ordering::SeqCst) {
            break;
        }
        let waited =
            windows::Win32::System::Threading::WaitForMultipleObjects(&handles, false, INFINITE);
        if waited == WAIT_FAILED || stop_flag.load(Ordering::SeqCst) {
            break;
        }
        // Drain to the latest foreground pid (auto-reset wake coalesces bursts).
        let pid = FG_PID.load(Ordering::SeqCst);
        if pid != 0 && pid != tracked_pid {
            if let Some(activated) = maybe_activate(&state, pid, wake_raw) {
                tracked_pid = activated;
            }
        }
    }
}

/// If `pid` is a known, non-blacklisted game, activate the session and watch its handle.
/// Returns the activated pid.
unsafe fn maybe_activate(state: &Arc<SessionState>, pid: u32, wake_raw: usize) -> Option<u32> {
    let exe_path = exe_name_of(pid)?;
    if is_blacklisted(&exe_path) {
        return None;
    }
    let display = lookup_game(&exe_path)?;
    let handle = OpenProcess(PROCESS_SYNCHRONIZE, false, pid).ok()?;
    state.activate(pid, display);
    println!("detect        : game session \"{display}\" (pid {pid})");
    let waiter_state = Arc::clone(state);
    let owned = OwnedHandle(handle);
    // Capturing the tuple whole forces the closure to take `owned` (Send) rather than
    // disjoint-capturing its raw HANDLE field (not Send).
    let payload = (owned, waiter_state, pid, display, wake_raw);
    std::thread::Builder::new()
        .name("detect-exit".into())
        .spawn(move || unsafe {
            let (owned, waiter_state, pid, display, wake_raw) = payload;
            let _ = WaitForSingleObject(owned.0, INFINITE);
            waiter_state.deactivate(pid);
            println!("detect        : game session \"{display}\" ended");
            let wake = HANDLE(wake_raw as *mut core::ffi::c_void);
            let _ = SetEvent(wake);
        })
        .ok()?;
    Some(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_handles_paths_and_case() {
        assert_eq!(normalize_exe(r"C:\Games\CS2\cs2.EXE"), "cs2.exe");
        assert_eq!(normalize_exe("CS2"), "cs2.exe");
        assert_eq!(
            normalize_exe("valorant-win64-shipping.exe"),
            "valorant-win64-shipping.exe"
        );
    }

    #[test]
    fn catalogue_lookup_and_blacklist_precedence() {
        assert_eq!(lookup_game(r"D:\Steam\cs2.exe"), Some("Counter-Strike 2"));
        assert_eq!(lookup_game("VALORANT-WIN64-SHIPPING.EXE"), Some("Valorant"));
        assert_eq!(lookup_game("notagame.exe"), None);
        assert!(is_blacklisted("C:\\Windows\\explorer.exe"));
        assert!(is_blacklisted("steam.exe"));
        assert!(!is_blacklisted("cs2.exe"));
    }

    #[test]
    fn catalogue_is_well_formed() {
        assert!(
            GAMES.len() >= 80,
            "catalogue looks truncated: {}",
            GAMES.len()
        );
        for (exe, display) in GAMES {
            assert!(exe.ends_with(".exe"), "{exe} must end in .exe");
            assert!(
                !exe.contains('/') && !exe.contains('\\'),
                "{exe} must be a basename"
            );
            assert_eq!(*exe, exe.to_lowercase(), "{exe} must be lowercase");
            assert!(!display.is_empty());
        }
        for exe in BLACKLIST {
            assert!(exe.ends_with(".exe"), "{exe} must end in .exe");
        }
    }

    #[test]
    fn session_state_transitions_and_manual_mode() {
        let state = SessionState::new(false);
        assert!(!state.is_active());
        state.activate(42, "Counter-Strike 2");
        assert!(state.is_active());
        assert_eq!(state.snapshot(), (true, 42, "Counter-Strike 2".to_string()));
        state.deactivate(7); // stale pid must not clear the session
        assert!(state.is_active());
        state.deactivate(42);
        assert!(!state.is_active());

        let manual = SessionState::new(true);
        assert!(manual.is_active());
    }
}
