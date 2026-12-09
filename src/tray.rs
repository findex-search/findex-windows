//! The tray icon and its menu. Status is polled from the Agent every 2 s on a worker thread and
//! delivered to the UI thread as events; menu clicks send control commands the same way.

use std::time::Duration;

use tao::event::Event;
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::WindowExtWindows as _;
use tao::window::WindowBuilder;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder};

use findex_windows::settings::Settings;
use findex_windows::status::Status;

/// Events for the UI thread.
enum Ui {
    /// A status poll answered (`None`: the Agent isn't reachable).
    Status(Option<Status>),
    Menu(MenuEvent),
    /// The global shortcut was pressed.
    Hotkey,
}

/// A 32×32 icon: blue square with white list bars; grey when paused, amber while syncing.
fn icon(state: &str) -> anyhow::Result<Icon> {
    let (r, g, b) = match state {
        "paused" | "offline" => (0x6b, 0x72, 0x80),
        "syncing" => (0xd9, 0x77, 0x06),
        _ => (0x25, 0x63, 0xeb),
    };
    let mut px = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32u32 {
        for x in 0..32u32 {
            let inside = (2..30).contains(&x) && (2..30).contains(&y);
            let bar = (8..24).contains(&x) && [9, 15, 21].iter().any(|&t| (t..t + 3).contains(&y));
            px.extend_from_slice(&match (inside, bar) {
                (true, true) => [0xff, 0xff, 0xff, 0xff],
                (true, false) => [r, g, b, 0xff],
                _ => [0, 0, 0, 0],
            });
        }
    }
    Ok(Icon::from_rgba(px, 32, 32)?)
}

/// Sends one command to the Agent on a short-lived thread; the next poll shows the result.
fn command(pipe: &str, cmd: &'static str) {
    let pipe = pipe.to_owned();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        if let Ok(rt) = rt {
            let _ = rt.block_on(findex_agent::ipc::send(&pipe, cmd));
        }
    });
}

fn poll_forever(pipe: &str, proxy: &EventLoopProxy<Ui>) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    loop {
        let reply = rt.block_on(async {
            tokio::time::timeout(
                Duration::from_secs(3),
                findex_agent::ipc::send(pipe, "status"),
            )
            .await
        });
        let status = reply
            .ok()
            .and_then(Result::ok)
            .and_then(|l| Status::parse(&l));
        if proxy.send_event(Ui::Status(status)).is_err() {
            return; // the UI is gone
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Starts the native search window (`findex-search.exe` next to this program), telling it the
/// Server so the first login needs only user name and password. When the one this tray started
/// is still open, brings it to the front instead.
fn launch_search(running: &mut Option<std::process::Child>, server: Option<String>) {
    if let Some(child) = running
        && matches!(child.try_wait(), Ok(None))
        && crate::focus::bring_to_front(child.id())
    {
        return;
    }
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("findex-search.exe")));
    if let Some(exe) = exe {
        let mut cmd = std::process::Command::new(exe);
        if let Some(s) = server {
            cmd.arg("--server").arg(s);
        }
        *running = cmd.spawn().ok();
    }
}

/// Runs the tray app until Quit.
///
/// # Errors
/// The tray icon can't be created.
pub fn run() -> anyhow::Result<()> {
    let settings_path = Settings::path();
    let mut settings = Settings::load(&settings_path);
    let event_loop = EventLoopBuilder::<Ui>::with_user_event().build();
    // An invisible window: Windows sends shutdown requests to top-level windows only.
    let window = WindowBuilder::new()
        .with_visible(false)
        .with_title("findex")
        .build(&event_loop)?;
    let hwnd = window.hwnd();
    crate::shutdown::install(hwnd);

    let status_item = MenuItem::new("Starting…", false, None);
    let open = MenuItem::new("Search…", true, None);
    let web = MenuItem::new("Open web UI", false, None);
    let background = CheckMenuItem::new("Background sync", false, true, None);
    let sync_now = MenuItem::new("Sync now", false, None);
    let hold = CheckMenuItem::new(
        "Hold off shutdown while syncing",
        true,
        settings.hold_shutdown,
        None,
    );
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    menu.append_items(&[
        &status_item,
        &PredefinedMenuItem::separator(),
        &open,
        &web,
        &background,
        &sync_now,
        &PredefinedMenuItem::separator(),
        &hold,
        &quit,
    ])?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("findex")
        .with_icon(icon("offline")?)
        .build()?;

    let proxy = std::sync::Mutex::new(event_loop.create_proxy());
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e| {
        if let Ok(p) = proxy.lock() {
            let _ = p.send_event(Ui::Menu(e));
        }
    })));
    // The global shortcut (a bad or taken one is skipped: the menu still works).
    let hotkeys = global_hotkey::GlobalHotKeyManager::new().ok();
    let hotkey = settings
        .hotkey
        .parse::<global_hotkey::hotkey::HotKey>()
        .ok();
    if let (Some(m), Some(k)) = (&hotkeys, hotkey)
        && m.register(k).is_ok()
    {
        open.set_text(format!("Search…\t{}", settings.hotkey.replace("Key", "")));
        let proxy = std::sync::Mutex::new(event_loop.create_proxy());
        global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(
            move |e: global_hotkey::GlobalHotKeyEvent| {
                if e.state == global_hotkey::HotKeyState::Pressed
                    && let Ok(p) = proxy.lock()
                {
                    let _ = p.send_event(Ui::Hotkey);
                }
            },
        ));
    }
    let poller = event_loop.create_proxy();
    let pipe = settings.pipe.clone();
    std::thread::spawn(move || poll_forever(&pipe, &poller));

    let mut last: Option<Status> = None;
    let mut search: Option<std::process::Child> = None;
    event_loop.run(move |event, _, flow| {
        let _keep = &hotkeys; // unregisters the shortcut when the app exits
        *flow = ControlFlow::Wait;
        let Event::UserEvent(ev) = event else {
            return;
        };
        match ev {
            Ui::Status(s) => {
                let reachable = s.is_some();
                let s = s.unwrap_or_default();
                let summary = if reachable {
                    s.summary()
                } else {
                    "findex Agent not running".to_owned()
                };
                status_item.set_text(&summary);
                let _ = tray.set_tooltip(Some(format!("findex: {summary}")));
                let look = if reachable {
                    s.phase.as_str()
                } else {
                    "offline"
                };
                if (last.as_ref().is_none_or(|l| l.phase != s.phase) || !reachable)
                    && let Ok(i) = icon(look)
                {
                    let _ = tray.set_icon(Some(i));
                }
                web.set_enabled(s.web_url().is_some());
                background.set_enabled(reachable);
                background.set_checked(reachable && !s.paused);
                sync_now.set_enabled(reachable && s.phase != "syncing");
                let busy = reachable && s.busy && settings.hold_shutdown;
                let reason = if s.transfers > 0 {
                    "findex is sending files"
                } else {
                    "findex is finishing a sync"
                };
                crate::shutdown::set(hwnd, busy, settings.hold_max_secs, reason);
                last = reachable.then_some(s);
            }
            Ui::Hotkey => launch_search(&mut search, last.as_ref().and_then(Status::web_url)),
            Ui::Menu(e) => {
                if e.id == open.id() {
                    launch_search(&mut search, last.as_ref().and_then(Status::web_url));
                } else if e.id == web.id() {
                    if let Some(url) = last.as_ref().and_then(Status::web_url) {
                        let _ = std::process::Command::new("explorer").arg(url).spawn();
                    }
                } else if e.id == background.id() {
                    // The check mark already flipped: it now shows the wanted state.
                    command(
                        &settings.pipe,
                        if background.is_checked() {
                            "resume"
                        } else {
                            "pause"
                        },
                    );
                } else if e.id == sync_now.id() {
                    command(&settings.pipe, "sync-now");
                } else if e.id == hold.id() {
                    settings.hold_shutdown = hold.is_checked();
                    let _ = settings.save(&settings_path);
                    if !settings.hold_shutdown {
                        crate::shutdown::set(hwnd, false, settings.hold_max_secs, "");
                    }
                } else if e.id == quit.id() {
                    crate::shutdown::set(hwnd, false, settings.hold_max_secs, "");
                    *flow = ControlFlow::Exit;
                }
            }
        }
    });
}
