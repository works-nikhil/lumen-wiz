mod config;
mod i18n;
mod protocol;
mod scenes;
mod update;

use std::io::Write;
use std::net::Ipv4Addr;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use slint::{
    CloseRequestResponse, Color, ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel,
};

slint::include_modules!();

struct LiveBulb {
    ip: String,
    name: String,
    power: bool,
    online: bool,
    brightness: i32,
    scene_id: i32,
    r: i32,
    g: i32,
    b: i32,
    kelvin: i32,
    cold: i32,
    warm: i32,
    mac: String,
    rssi: i32,
    module_name: String,
    fw_version: String,
    home_id: String,
    room_id: String,
}

enum Pending {
    None,
    Rename(String),
    DeleteBulb(String),
    DeleteColor(i32),
    DeleteProfile,
}

struct AppState {
    config: config::Config,
    bulbs: Vec<LiveBulb>,
    query: String,
    tag: i32,
    pending: Pending,
    discovering: bool,
    status: String,
    path: std::path::PathBuf,
}

enum Command {
    Discover {
        known: Vec<Ipv4Addr>,
    },
    Probe(Ipv4Addr),
    Details(Ipv4Addr),
    Apply {
        ip: Ipv4Addr,
        params: serde_json::Value,
    },
}

enum UiEvent {
    Devices(Vec<protocol::Device>),
    Device(protocol::Device),
    Details {
        ip: String,
        system: protocol::SystemInfo,
    },
    Updated {
        ip: String,
        pilot: protocol::Pilot,
    },
    Failed(String),
    Status(String),
}

fn main() -> Result<(), slint::PlatformError> {
    set_dock_icon();
    let _lock = match exclusive_lock() {
        Some(file) => file,
        None => {
            let notice = AlreadyRunning::new()?;
            notice.run()?;
            return Ok(());
        }
    };

    let path = config::config_path();
    let loaded = config::load(&path);
    let mut bulbs = Vec::new();
    for saved in &loaded.bulbs {
        bulbs.push(placeholder(&saved.ip, &saved.name));
    }
    let state = Arc::new(Mutex::new(AppState {
        config: loaded,
        bulbs,
        query: String::new(),
        tag: 0,
        pending: Pending::None,
        discovering: false,
        status: String::new(),
        path,
    }));

    let (cmd_tx, cmd_rx) = mpsc::channel::<Command>();
    let (evt_tx, evt_rx) = mpsc::channel::<UiEvent>();
    let worker_tx = evt_tx.clone();
    thread::spawn(move || worker(worker_tx, cmd_rx));

    let ui = MainWindow::new()?;
    let tray = AppTray::new()?;
    {
        let guard = state.lock().expect("state");
        apply_language(&ui, &tray, &guard.config.language);
        ui.set_theme_index(if guard.config.theme == "light" { 1 } else { 0 });
        let _ = ui.invoke_apply_theme(guard.config.theme != "light");
        publish(&ui, &guard);
    }
    wire(&ui, &tray, &state, &cmd_tx, &evt_tx);

    let ui_weak = ui.as_weak();
    let state_timer = state.clone();
    let cmd_timer = cmd_tx.clone();
    let timer = Timer::default();
    timer.start(
        TimerMode::Repeated,
        std::time::Duration::from_millis(80),
        move || {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut follow_up: Option<Command> = None;
            while let Ok(event) = evt_rx.try_recv() {
                let mut guard = state_timer.lock().expect("state");
                follow_up = apply_event(&mut guard, event).or(follow_up);
                publish(&ui, &guard);
            }
            if let Some(command) = follow_up {
                let _ = cmd_timer.send(command);
            }
        },
    );

    {
        let mut guard = state.lock().expect("state");
        start_discover(&mut guard, &cmd_tx);
        publish(&ui, &guard);
    }

    let ui_close = ui.as_weak();
    ui.window().on_close_requested(move || {
        let _ = ui_close.upgrade();
        CloseRequestResponse::HideWindow
    });

    ui.show()?;
    tray.show()?;
    slint::run_event_loop()?;
    Ok(())
}

fn wire(
    ui: &MainWindow,
    tray: &AppTray,
    state: &Arc<Mutex<AppState>>,
    cmd_tx: &Sender<Command>,
    evt_tx: &Sender<UiEvent>,
) {
    ui.set_version_text(env!("CARGO_PKG_VERSION").into());

    ui.on_select_bulb({
        let state = state.clone();
        let ui = ui.as_weak();
        let cmd_tx = cmd_tx.clone();
        move |ip| {
            let mut guard = state.lock().expect("state");
            guard.config.active_ip = Some(ip.to_string());
            persist(&guard);
            if let Some(ui) = ui.upgrade() {
                publish(&ui, &guard);
            }
            if let Ok(addr) = ip.parse() {
                let _ = cmd_tx.send(Command::Details(addr));
            }
        }
    });

    ui.on_toggle_bulb({
        let state = state.clone();
        let cmd_tx = cmd_tx.clone();
        move |ip| {
            let guard = state.lock().expect("state");
            send_toggle(&guard, &cmd_tx, &ip);
        }
    });

    tray.on_toggle_power({
        let state = state.clone();
        let cmd_tx = cmd_tx.clone();
        move || {
            let guard = state.lock().expect("state");
            if let Some(ip) = guard.config.active_ip.clone() {
                send_toggle(&guard, &cmd_tx, &ip);
            }
        }
    });

    ui.on_begin_rename({
        let state = state.clone();
        let ui = ui.as_weak();
        move |ip| {
            let mut guard = state.lock().expect("state");
            let name = guard
                .bulbs
                .iter()
                .find(|bulb| bulb.ip == ip.as_str())
                .map(|bulb| bulb.name.clone())
                .unwrap_or_default();
            guard.pending = Pending::Rename(ip.to_string());
            if let Some(ui) = ui.upgrade() {
                ui.set_draft(name.into());
                ui.set_dialog_error(SharedString::default());
                ui.set_dialog("rename".into());
            }
        }
    });

    ui.on_submit_rename({
        let state = state.clone();
        let ui = ui.as_weak();
        move |name| {
            let mut guard = state.lock().expect("state");
            let lang = guard.config.language.clone();
            let Pending::Rename(ip) = &guard.pending else {
                return;
            };
            let ip = ip.clone();
            let name = name.trim().to_string();
            if let Some(error) = validate_name(&name, 15, &lang) {
                if let Some(ui) = ui.upgrade() {
                    ui.set_dialog_error(error.into());
                }
                return;
            }
            if let Some(bulb) = guard.bulbs.iter_mut().find(|bulb| bulb.ip == ip) {
                bulb.name = name;
            }
            guard.pending = Pending::None;
            sync_saved(&mut guard);
            persist(&guard);
            if let Some(ui) = ui.upgrade() {
                ui.set_dialog(SharedString::default());
                publish(&ui, &guard);
            }
        }
    });

    ui.on_begin_delete({
        let state = state.clone();
        let ui = ui.as_weak();
        move |ip| {
            let mut guard = state.lock().expect("state");
            let lang = guard.config.language.clone();
            let name = guard
                .bulbs
                .iter()
                .find(|bulb| bulb.ip == ip.as_str())
                .map(|bulb| bulb.name.clone())
                .unwrap_or_else(|| ip.to_string());
            guard.pending = Pending::DeleteBulb(ip.to_string());
            if let Some(ui) = ui.upgrade() {
                ui.set_dialog_body(i18n::confirm_bulb(&lang, &name).into());
                ui.set_dialog("confirm".into());
            }
        }
    });

    ui.on_delete_color({
        let state = state.clone();
        let ui = ui.as_weak();
        move |id| {
            let mut guard = state.lock().expect("state");
            let lang = guard.config.language.clone();
            let name = guard
                .config
                .custom_colors
                .iter()
                .find(|color| color.id == id)
                .map(|color| color.name.clone())
                .unwrap_or_default();
            guard.pending = Pending::DeleteColor(id);
            if let Some(ui) = ui.upgrade() {
                ui.set_dialog_body(i18n::confirm_color(&lang, &name).into());
                ui.set_dialog("confirm".into());
            }
        }
    });

    ui.on_delete_profile({
        let state = state.clone();
        let ui = ui.as_weak();
        move || {
            let mut guard = state.lock().expect("state");
            let body = i18n::labels(&guard.config.language).delete_profile_body;
            guard.pending = Pending::DeleteProfile;
            if let Some(ui) = ui.upgrade() {
                ui.set_dialog_body(body.into());
                ui.set_dialog("confirm".into());
            }
        }
    });

    ui.on_confirm_delete({
        let state = state.clone();
        let ui = ui.as_weak();
        let cmd_tx = cmd_tx.clone();
        move || {
            let mut guard = state.lock().expect("state");
            match std::mem::replace(&mut guard.pending, Pending::None) {
                Pending::DeleteBulb(ip) => {
                    guard.bulbs.retain(|bulb| bulb.ip != ip);
                    if guard.config.active_ip.as_deref() == Some(ip.as_str()) {
                        guard.config.active_ip = guard.bulbs.first().map(|bulb| bulb.ip.clone());
                    }
                    sync_saved(&mut guard);
                    persist(&guard);
                }
                Pending::DeleteColor(id) => {
                    guard.config.custom_colors.retain(|color| color.id != id);
                    guard.config.favorite_ids.retain(|favorite| *favorite != id);
                    persist(&guard);
                }
                Pending::DeleteProfile => {
                    guard.config = config::Config::default();
                    guard.bulbs.clear();
                    guard.query.clear();
                    guard.tag = 0;
                    persist(&guard);
                    start_discover(&mut guard, &cmd_tx);
                }
                Pending::None | Pending::Rename(_) => {}
            }
            if let Some(ui) = ui.upgrade() {
                ui.set_dialog(SharedString::default());
                publish(&ui, &guard);
            }
        }
    });

    ui.on_submit_add({
        let state = state.clone();
        let ui = ui.as_weak();
        let cmd_tx = cmd_tx.clone();
        move |ip| {
            let guard = state.lock().expect("state");
            let lang = guard.config.language.clone();
            let Some(addr) = valid_ip(&ip) else {
                drop(guard);
                if let Some(ui) = ui.upgrade() {
                    ui.set_dialog_error(i18n::bad_ip(&lang).into());
                }
                return;
            };
            if guard.bulbs.iter().any(|bulb| bulb.ip == addr.to_string()) {
                drop(guard);
                if let Some(ui) = ui.upgrade() {
                    ui.set_dialog_error(i18n::duplicate(&lang).into());
                }
                return;
            }
            drop(guard);
            let _ = cmd_tx.send(Command::Probe(addr));
            if let Some(ui) = ui.upgrade() {
                ui.set_dialog(SharedString::default());
                ui.set_status(i18n::labels(&lang).searching.into());
            }
        }
    });

    ui.on_save_color({
        let state = state.clone();
        let ui = ui.as_weak();
        move |name, r, g, b, editing| {
            let mut guard = state.lock().expect("state");
            let lang = guard.config.language.clone();
            let name = name.trim().to_string();
            if let Some(error) = validate_name(&name, 10, &lang) {
                if let Some(ui) = ui.upgrade() {
                    ui.set_dialog_error(error.into());
                }
                return;
            }
            let (r, g, b) = (clamp_u8(r), clamp_u8(g), clamp_u8(b));
            if editing >= 0 {
                if let Some(color) = guard
                    .config
                    .custom_colors
                    .iter_mut()
                    .find(|color| color.id == editing)
                {
                    color.name = name;
                    color.r = r;
                    color.g = g;
                    color.b = b;
                }
            } else {
                let id = config::next_color_id(&guard.config.custom_colors);
                guard
                    .config
                    .custom_colors
                    .push(config::CustomColor { id, name, r, g, b });
            }
            persist(&guard);
            if let Some(ui) = ui.upgrade() {
                ui.set_dialog(SharedString::default());
                ui.set_dialog_error(SharedString::default());
                publish(&ui, &guard);
            }
        }
    });

    ui.on_preview({
        let ui = ui.as_weak();
        move |r, g, b| {
            if let Some(ui) = ui.upgrade() {
                ui.set_swatch(Color::from_rgb_u8(clamp_u8(r), clamp_u8(g), clamp_u8(b)));
            }
        }
    });

    ui.on_edit_color({
        let state = state.clone();
        let ui = ui.as_weak();
        move |id| {
            let guard = state.lock().expect("state");
            let Some(color) = guard
                .config
                .custom_colors
                .iter()
                .find(|color| color.id == id)
            else {
                return;
            };
            let (name, r, g, b) = (color.name.clone(), color.r, color.g, color.b);
            drop(guard);
            if let Some(ui) = ui.upgrade() {
                ui.set_editing_id(id);
                ui.set_draft(name.into());
                ui.set_pr(r as f32);
                ui.set_pg(g as f32);
                ui.set_pb(b as f32);
                ui.set_swatch(Color::from_rgb_u8(r, g, b));
                ui.set_dialog_error(SharedString::default());
                ui.set_dialog("color".into());
            }
        }
    });

    ui.on_search_changed({
        let state = state.clone();
        let ui = ui.as_weak();
        move |query| {
            let mut guard = state.lock().expect("state");
            guard.query = query.to_string();
            if let Some(ui) = ui.upgrade() {
                publish(&ui, &guard);
            }
        }
    });

    ui.on_tag_changed({
        let state = state.clone();
        let ui = ui.as_weak();
        move |tag| {
            let mut guard = state.lock().expect("state");
            guard.tag = tag;
            guard.query.clear();
            if let Some(ui) = ui.upgrade() {
                publish(&ui, &guard);
            }
        }
    });

    ui.on_retry_discovery({
        let state = state.clone();
        let ui = ui.as_weak();
        let cmd_tx = cmd_tx.clone();
        move || {
            let mut guard = state.lock().expect("state");
            if guard.discovering {
                return;
            }
            start_discover(&mut guard, &cmd_tx);
            if let Some(ui) = ui.upgrade() {
                publish(&ui, &guard);
            }
        }
    });

    ui.on_apply_scene({
        let state = state.clone();
        let cmd_tx = cmd_tx.clone();
        move |id| {
            let guard = state.lock().expect("state");
            send_active(
                &guard,
                &cmd_tx,
                serde_json::json!({"state": true, "sceneId": id}),
            );
        }
    });

    ui.on_apply_color({
        let state = state.clone();
        let cmd_tx = cmd_tx.clone();
        move |id| {
            let guard = state.lock().expect("state");
            let Some(color) = guard
                .config
                .custom_colors
                .iter()
                .find(|color| color.id == id)
            else {
                return;
            };
            let params = serde_json::json!({
                "state": true,
                "r": color.r,
                "g": color.g,
                "b": color.b
            });
            send_active(&guard, &cmd_tx, params);
        }
    });

    ui.on_apply_fav({
        let state = state.clone();
        let cmd_tx = cmd_tx.clone();
        move |id, custom| {
            let guard = state.lock().expect("state");
            if custom {
                let Some(color) = guard
                    .config
                    .custom_colors
                    .iter()
                    .find(|color| color.id == id)
                else {
                    return;
                };
                let params = serde_json::json!({
                    "state": true,
                    "r": color.r,
                    "g": color.g,
                    "b": color.b
                });
                send_active(&guard, &cmd_tx, params);
            } else {
                send_active(
                    &guard,
                    &cmd_tx,
                    serde_json::json!({"state": true, "sceneId": id}),
                );
            }
        }
    });

    ui.on_toggle_fav({
        let state = state.clone();
        let ui = ui.as_weak();
        move |id| {
            let mut guard = state.lock().expect("state");
            if let Some(index) = guard
                .config
                .favorite_ids
                .iter()
                .position(|favorite| *favorite == id)
            {
                guard.config.favorite_ids.remove(index);
            } else {
                guard.config.favorite_ids.push(id);
            }
            persist(&guard);
            if let Some(ui) = ui.upgrade() {
                publish(&ui, &guard);
            }
        }
    });

    ui.on_move_fav({
        let state = state.clone();
        let ui = ui.as_weak();
        move |id, delta| {
            let mut guard = state.lock().expect("state");
            let Some(index) = guard
                .config
                .favorite_ids
                .iter()
                .position(|favorite| *favorite == id)
            else {
                return;
            };
            let next = index as i32 + delta;
            if next < 0 || next as usize >= guard.config.favorite_ids.len() {
                return;
            }
            guard.config.favorite_ids.swap(index, next as usize);
            persist(&guard);
            if let Some(ui) = ui.upgrade() {
                publish(&ui, &guard);
            }
        }
    });

    ui.on_commit_brightness({
        let state = state.clone();
        let cmd_tx = cmd_tx.clone();
        move |value| {
            let guard = state.lock().expect("state");
            let level = value.round().clamp(1.0, 100.0) as i32;
            send_active(&guard, &cmd_tx, serde_json::json!({"dimming": level}));
        }
    });

    ui.on_refresh_active({
        let state = state.clone();
        let cmd_tx = cmd_tx.clone();
        move || {
            let guard = state.lock().expect("state");
            if let Some(addr) = active_addr(&guard) {
                let _ = cmd_tx.send(Command::Probe(addr));
            }
        }
    });

    ui.on_theme_changed({
        let state = state.clone();
        move |index| {
            let mut guard = state.lock().expect("state");
            guard.config.theme = if index == 0 { "dark" } else { "light" }.into();
            persist(&guard);
        }
    });

    ui.on_open_folder(move || open_dir(&config::app_dir()));

    ui.on_check_updates({
        let state = state.clone();
        let evt_tx = evt_tx.clone();
        move || {
            let lang = state.lock().expect("state").config.language.clone();
            let evt_tx = evt_tx.clone();
            thread::spawn(move || {
                let message = update::check(&lang);
                let _ = evt_tx.send(UiEvent::Status(message));
            });
        }
    });

    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
    tray.on_quit(|| {
        let _ = slint::quit_event_loop();
    });

    tray.on_show_window({
        let ui = ui.as_weak();
        move || {
            if let Some(ui) = ui.upgrade() {
                let _ = ui.show();
            }
        }
    });
}

fn worker(tx: Sender<UiEvent>, rx: Receiver<Command>) {
    let client = match protocol::Client::new() {
        Ok(client) => client,
        Err(err) => {
            let _ = tx.send(UiEvent::Failed(err));
            return;
        }
    };
    while let Ok(command) = rx.recv() {
        match command {
            Command::Discover { known } => {
                let devices = client.discover(&known);
                let _ = tx.send(UiEvent::Devices(devices));
            }
            Command::Probe(ip) => match client.describe(ip) {
                Some(device) => {
                    let _ = tx.send(UiEvent::Device(device));
                }
                None => {
                    let _ = tx.send(UiEvent::Failed("offline".into()));
                }
            },
            Command::Details(ip) => {
                if let Ok(system) = client.system_of(ip) {
                    let _ = tx.send(UiEvent::Details {
                        ip: ip.to_string(),
                        system,
                    });
                }
            }
            Command::Apply { ip, params } => match client.set_pilot(ip, params) {
                Ok(pilot) => {
                    let _ = tx.send(UiEvent::Updated {
                        ip: ip.to_string(),
                        pilot,
                    });
                }
                Err(err) => {
                    note(&err);
                    let _ = tx.send(UiEvent::Failed(err));
                }
            },
        }
    }
}

fn apply_event(state: &mut AppState, event: UiEvent) -> Option<Command> {
    match event {
        UiEvent::Devices(devices) => {
            state.discovering = false;
            let mut seen = Vec::new();
            for device in devices {
                seen.push(device.ip.clone());
                upsert(state, device);
            }
            for bulb in &mut state.bulbs {
                bulb.online = seen.contains(&bulb.ip);
            }
            ensure_active(state);
            sync_saved(state);
            state.status = if seen.is_empty() {
                i18n::none_found(&state.config.language)
            } else {
                i18n::found(&state.config.language, seen.len())
            };
            persist(state);
            state
                .config
                .active_ip
                .as_ref()
                .and_then(|ip| ip.parse().ok())
                .map(Command::Details)
        }
        UiEvent::Device(device) => {
            let is_new = !state.bulbs.iter().any(|bulb| bulb.ip == device.ip);
            let lang = state.config.language.clone();
            if state.config.active_ip.is_none() {
                state.config.active_ip = Some(device.ip.clone());
            }
            upsert(state, device);
            ensure_active(state);
            sync_saved(state);
            if is_new {
                state.status = i18n::added(&lang);
            }
            persist(state);
            None
        }
        UiEvent::Details { ip, system } => {
            if let Some(bulb) = state.bulbs.iter_mut().find(|bulb| bulb.ip == ip) {
                bulb.module_name = system.module_name;
                bulb.fw_version = system.fw_version;
                bulb.home_id = system.home_id;
                bulb.room_id = system.room_id;
            }
            None
        }
        UiEvent::Updated { ip, pilot } => {
            if let Some(bulb) = state.bulbs.iter_mut().find(|bulb| bulb.ip == ip) {
                bulb.power = pilot.power;
                bulb.brightness = pilot.brightness;
                bulb.scene_id = pilot.scene_id;
                bulb.r = pilot.r;
                bulb.g = pilot.g;
                bulb.b = pilot.b;
                bulb.kelvin = pilot.kelvin;
                bulb.cold = pilot.cold;
                bulb.warm = pilot.warm;
                bulb.mac = pilot.mac;
                bulb.rssi = pilot.rssi;
                bulb.online = true;
            }
            None
        }
        UiEvent::Failed(message) => {
            note(&message);
            state.discovering = false;
            state.status = i18n::connect_fail(&state.config.language);
            None
        }
        UiEvent::Status(message) => {
            state.status = message;
            None
        }
    }
}

fn start_discover(state: &mut AppState, tx: &Sender<Command>) {
    state.discovering = true;
    state.status = i18n::labels(&state.config.language).searching.to_string();
    let known = state
        .bulbs
        .iter()
        .filter_map(|bulb| bulb.ip.parse().ok())
        .collect();
    let _ = tx.send(Command::Discover { known });
}

fn upsert(state: &mut AppState, device: protocol::Device) {
    if let Some(bulb) = state.bulbs.iter_mut().find(|bulb| bulb.ip == device.ip) {
        bulb.power = device.pilot.power;
        bulb.online = true;
        bulb.brightness = device.pilot.brightness;
        bulb.scene_id = device.pilot.scene_id;
        bulb.r = device.pilot.r;
        bulb.g = device.pilot.g;
        bulb.b = device.pilot.b;
        bulb.kelvin = device.pilot.kelvin;
        bulb.cold = device.pilot.cold;
        bulb.warm = device.pilot.warm;
        if !device.pilot.mac.is_empty() {
            bulb.mac = device.pilot.mac;
        }
        bulb.rssi = device.pilot.rssi;
        if !device.system.module_name.is_empty() {
            bulb.module_name = device.system.module_name;
            bulb.fw_version = device.system.fw_version;
            bulb.home_id = device.system.home_id;
            bulb.room_id = device.system.room_id;
        }
        return;
    }
    let saved = state
        .config
        .bulbs
        .iter()
        .find(|bulb| bulb.ip == device.ip)
        .map(|bulb| bulb.name.clone());
    let name = saved.filter(|name| !name.is_empty()).unwrap_or_else(|| {
        if device.system.module_name.is_empty() {
            device.ip.clone()
        } else {
            device.system.module_name.clone()
        }
    });
    state.bulbs.push(LiveBulb {
        ip: device.ip,
        name,
        power: device.pilot.power,
        online: true,
        brightness: device.pilot.brightness,
        scene_id: device.pilot.scene_id,
        r: device.pilot.r,
        g: device.pilot.g,
        b: device.pilot.b,
        kelvin: device.pilot.kelvin,
        cold: device.pilot.cold,
        warm: device.pilot.warm,
        mac: device.pilot.mac,
        rssi: device.pilot.rssi,
        module_name: device.system.module_name,
        fw_version: device.system.fw_version,
        home_id: device.system.home_id,
        room_id: device.system.room_id,
    });
}

fn ensure_active(state: &mut AppState) {
    let valid = state
        .config
        .active_ip
        .as_ref()
        .is_some_and(|ip| state.bulbs.iter().any(|bulb| &bulb.ip == ip));
    if !valid {
        state.config.active_ip = state
            .bulbs
            .iter()
            .find(|bulb| bulb.online)
            .or_else(|| state.bulbs.first())
            .map(|bulb| bulb.ip.clone());
    }
}

fn sync_saved(state: &mut AppState) {
    state.config.bulbs = state
        .bulbs
        .iter()
        .map(|bulb| config::SavedBulb {
            ip: bulb.ip.clone(),
            name: bulb.name.clone(),
        })
        .collect();
}

fn publish(ui: &MainWindow, state: &AppState) {
    let lang = &state.config.language;
    let labels = i18n::labels(lang);
    let active_ip = state.config.active_ip.clone();
    let bulbs = state
        .bulbs
        .iter()
        .map(|bulb| BulbItem {
            ip: bulb.ip.clone().into(),
            name: bulb.name.clone().into(),
            power: bulb.power,
            online: bulb.online,
            brightness: bulb.brightness,
            scene_id: bulb.scene_id,
            tint: bulb_tint(bulb),
            selected: active_ip.as_deref() == Some(bulb.ip.as_str()),
        })
        .collect();
    ui.set_bulbs(as_model(bulbs));

    let query = state.query.to_lowercase();
    let scenes = scenes::all()
        .into_iter()
        .filter(|scene| match state.tag {
            1 => !scene.dynamic,
            2 => scene.dynamic,
            3 => false,
            _ => true,
        })
        .map(|scene| {
            let name = scenes::name(scene.key, lang);
            (scene, name)
        })
        .filter(|(_, name)| query.is_empty() || name.to_lowercase().contains(&query))
        .map(|(scene, name)| SceneItem {
            id: scene.id,
            swatch: rgb(scenes::swatch(scene.id)),
            favorite: state.config.favorite_ids.contains(&scene.id),
            kind: if scene.dynamic {
                labels.tag_dynamic
            } else {
                labels.tag_static
            }
            .into(),
            name: name.into(),
        })
        .collect();
    ui.set_scenes(as_model(scenes));
    ui.set_show_scenes(state.tag != 3);

    let colors = state
        .config
        .custom_colors
        .iter()
        .filter(|_| state.tag == 0 || state.tag == 3)
        .filter(|color| query.is_empty() || color.name.to_lowercase().contains(&query))
        .map(|color| ColorItem {
            id: color.id,
            name: color.name.clone().into(),
            swatch: Color::from_rgb_u8(color.r, color.g, color.b),
            favorite: state.config.favorite_ids.contains(&color.id),
            r: color.r as i32,
            g: color.g as i32,
            b: color.b as i32,
        })
        .collect();
    ui.set_colors(as_model(colors));
    ui.set_show_colors(state.tag == 0 || state.tag == 3);

    let favorites = state
        .config
        .favorite_ids
        .iter()
        .filter_map(|id| {
            if let Some(scene) = scenes::all().into_iter().find(|scene| scene.id == *id) {
                return Some(FavItem {
                    id: scene.id,
                    name: scenes::name(scene.key, lang).into(),
                    custom: false,
                    swatch: rgb(scenes::swatch(scene.id)),
                });
            }
            state
                .config
                .custom_colors
                .iter()
                .find(|color| color.id == *id)
                .map(|color| FavItem {
                    id: color.id,
                    name: color.name.clone().into(),
                    custom: true,
                    swatch: Color::from_rgb_u8(color.r, color.g, color.b),
                })
        })
        .collect();
    ui.set_favorites(as_model(favorites));

    ui.set_discovering(state.discovering);
    ui.set_status(state.status.clone().into());
    ui.set_tag(state.tag);

    let active = state
        .bulbs
        .iter()
        .find(|bulb| active_ip.as_deref() == Some(bulb.ip.as_str()));
    ui.set_has_active(active.is_some());
    if let Some(bulb) = active {
        ui.set_active_name(bulb.name.clone().into());
        ui.set_active_ip(bulb.ip.clone().into());
        ui.set_active_power(bulb.power);
        ui.set_active_online(bulb.online);
        ui.set_brightness(bulb.brightness as f32);
        ui.set_active_tint(bulb_tint(bulb));
        ui.set_active_scene(bulb.scene_id);
        ui.set_active_rssi(bulb.rssi);
        ui.set_active_r(bulb.r);
        ui.set_active_g(bulb.g);
        ui.set_active_b(bulb.b);
        ui.set_info_name(bulb.name.clone().into());
        ui.set_info_module(shown(&bulb.module_name).into());
        ui.set_info_ip(bulb.ip.clone().into());
        ui.set_info_port(protocol::PORT.to_string().into());
        ui.set_info_mac(shown(&bulb.mac).into());
        ui.set_info_state((if bulb.power { labels.on } else { labels.off }).into());
        ui.set_info_scene(scenes::label_for_id(bulb.scene_id, lang).into());
        ui.set_info_fw(shown(&bulb.fw_version).into());
        ui.set_info_home(shown(&bulb.home_id).into());
        ui.set_info_room(shown(&bulb.room_id).into());
        ui.set_info_rssi(if bulb.rssi == 0 {
            "—".into()
        } else {
            format!("{} dBm", bulb.rssi).into()
        });
    } else {
        ui.set_active_name(SharedString::default());
        ui.set_active_ip(SharedString::default());
        ui.set_active_power(false);
        ui.set_active_online(false);
        ui.set_brightness(100.0);
        ui.set_active_tint(Color::from_rgb_u8(215, 226, 245));
        ui.set_active_scene(0);
        ui.set_active_rssi(0);
        ui.set_active_r(0);
        ui.set_active_g(0);
        ui.set_active_b(0);
    }
}

fn apply_language(ui: &MainWindow, tray: &AppTray, lang: &str) {
    let labels = i18n::labels(lang);
    ui.set_tr(Strings {
        nav_bulbs: labels.nav_bulbs.into(),
        nav_scenes: labels.nav_scenes.into(),
        nav_info: labels.nav_info.into(),
        nav_settings: labels.nav_settings.into(),
        nav_about: labels.nav_about.into(),
        nav_quit: labels.nav_quit.into(),
        brightness: labels.brightness.into(),
        on: labels.on.into(),
        off: labels.off.into(),
        no_bulb: labels.no_bulb.into(),
        bulbs_title: labels.bulbs_title.into(),
        bulbs_sub: labels.bulbs_sub.into(),
        selected: labels.selected.into(),
        searching: labels.searching.into(),
        add_device: labels.add_device.into(),
        retry: labels.retry.into(),
        scan: labels.scan.into(),
        empty: labels.empty.into(),
        rename: labels.rename.into(),
        delete: labels.delete.into(),
        offline: labels.offline.into(),
        scenes_title: labels.scenes_title.into(),
        scenes_sub: labels.scenes_sub.into(),
        favorites: labels.favorites.into(),
        no_favorites: labels.no_favorites.into(),
        available: labels.available.into(),
        search: labels.search.into(),
        tag_all: labels.tag_all.into(),
        tag_static: labels.tag_static.into(),
        tag_dynamic: labels.tag_dynamic.into(),
        tag_custom: labels.tag_custom.into(),
        add_color: labels.add_color.into(),
        apply: labels.apply.into(),
        favorite: labels.favorite.into(),
        unfavorite: labels.unfavorite.into(),
        info_title: labels.info_title.into(),
        info_sub: labels.info_sub.into(),
        info_missing: labels.info_missing.into(),
        refresh: labels.refresh.into(),
        module: labels.module.into(),
        ip: labels.ip.into(),
        port: labels.port.into(),
        mac: labels.mac.into(),
        state: labels.state.into(),
        scene: labels.scene.into(),
        firmware: labels.firmware.into(),
        home: labels.home.into(),
        room: labels.room.into(),
        signal: labels.signal.into(),
        settings_title: labels.settings_title.into(),
        theme: labels.theme.into(),
        theme_dark: labels.theme_dark.into(),
        theme_light: labels.theme_light.into(),
        language: labels.language.into(),
        delete_profile: labels.delete_profile.into(),
        delete_profile_body: labels.delete_profile_body.into(),
        open_folder: labels.open_folder.into(),
        updates: labels.updates.into(),
        close_hint: labels.close_hint.into(),
        about_title: labels.about_title.into(),
        version: labels.version.into(),
        disclaimer: labels.disclaimer.into(),
        license: labels.license.into(),
        save: labels.save.into(),
        cancel: labels.cancel.into(),
        add: labels.add.into(),
        add_title: labels.add_title.into(),
        ip_hint: labels.ip_hint.into(),
        rename_title: labels.rename_title.into(),
        name_hint: labels.name_hint.into(),
        color_title: labels.color_title.into(),
        color_name: labels.color_name.into(),
        red: labels.red.into(),
        green: labels.green.into(),
        blue: labels.blue.into(),
        confirm_title: labels.confirm_title.into(),
        tray_show: labels.tray_show.into(),
        tray_toggle: labels.tray_toggle.into(),
        tray_quit: labels.tray_quit.into(),
    });
    ui.set_theme_labels(as_model(vec![
        labels.theme_dark.into(),
        labels.theme_light.into(),
    ]));
    tray.set_show_label(labels.tray_show.into());
    tray.set_toggle_label(labels.tray_toggle.into());
    tray.set_quit_label(labels.tray_quit.into());
}

#[cfg(target_os = "macos")]
fn set_dock_icon() {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let bytes: &[u8] = include_bytes!("../assets/icon.png");
    let data = NSData::with_bytes(bytes);
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    unsafe { app.setApplicationIconImage(Some(&image)) };
}

#[cfg(not(target_os = "macos"))]
fn set_dock_icon() {}

fn send_toggle(state: &AppState, tx: &Sender<Command>, ip: &str) {
    let Some(bulb) = state.bulbs.iter().find(|bulb| bulb.ip == ip) else {
        return;
    };
    let Ok(addr) = bulb.ip.parse() else {
        return;
    };
    let _ = tx.send(Command::Apply {
        ip: addr,
        params: serde_json::json!({"state": !bulb.power}),
    });
}

fn send_active(state: &AppState, tx: &Sender<Command>, params: serde_json::Value) {
    let Some(addr) = active_addr(state) else {
        return;
    };
    let _ = tx.send(Command::Apply { ip: addr, params });
}

fn active_addr(state: &AppState) -> Option<Ipv4Addr> {
    state.config.active_ip.as_ref()?.parse().ok()
}

fn placeholder(ip: &str, name: &str) -> LiveBulb {
    LiveBulb {
        ip: ip.to_string(),
        name: name.to_string(),
        power: false,
        online: false,
        brightness: 100,
        scene_id: 0,
        r: 0,
        g: 0,
        b: 0,
        kelvin: 0,
        cold: 0,
        warm: 0,
        mac: String::new(),
        rssi: 0,
        module_name: String::new(),
        fw_version: String::new(),
        home_id: String::new(),
        room_id: String::new(),
    }
}

fn rgb(parts: (u8, u8, u8)) -> Color {
    Color::from_rgb_u8(parts.0, parts.1, parts.2)
}

fn bulb_tint(bulb: &LiveBulb) -> Color {
    if bulb.r + bulb.g + bulb.b > 0 {
        return Color::from_rgb_u8(bulb.r as u8, bulb.g as u8, bulb.b as u8);
    }
    if bulb.kelvin > 0 {
        return rgb(kelvin_rgb(bulb.kelvin));
    }
    if bulb.cold + bulb.warm > 0 {
        return rgb(mix_white(bulb.cold, bulb.warm));
    }
    if bulb.scene_id > 0 {
        return rgb(scenes::swatch(bulb.scene_id));
    }
    Color::from_rgb_u8(215, 226, 245)
}

fn kelvin_rgb(kelvin: i32) -> (u8, u8, u8) {
    let t = (kelvin.clamp(1000, 40000) as f32) / 100.0;
    let red = if t <= 66.0 {
        255.0
    } else {
        329.698727446 * (t - 60.0).powf(-0.1332047592)
    };
    let green = if t <= 66.0 {
        99.4708025861 * t.ln() - 161.1195681661
    } else {
        288.1221695283 * (t - 60.0).powf(-0.0755148492)
    };
    let blue = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.5177312231 * (t - 10.0).ln() - 305.0447927307
    };
    (
        red.clamp(0.0, 255.0) as u8,
        green.clamp(0.0, 255.0) as u8,
        blue.clamp(0.0, 255.0) as u8,
    )
}

fn mix_white(cold: i32, warm: i32) -> (u8, u8, u8) {
    let cool = cold.max(0) as f32;
    let amber = warm.max(0) as f32;
    let share = cool / (cool + amber).max(1.0);
    let mix = |warm_channel: f32, cool_channel: f32| {
        (warm_channel + (cool_channel - warm_channel) * share).round() as u8
    };
    (mix(255.0, 214.0), mix(214.0, 228.0), mix(163.0, 255.0))
}

fn as_model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn persist(state: &AppState) {
    if let Err(err) = config::save(&state.path, &state.config) {
        note(&format!("could not save config: {err}"));
    }
}

fn validate_name(name: &str, max: usize, lang: &str) -> Option<String> {
    if name.is_empty() {
        return Some(i18n::empty_name(lang));
    }
    if name.chars().count() > max {
        return Some(if max <= 10 {
            i18n::long_color(lang)
        } else {
            i18n::long_name(lang)
        });
    }
    None
}

fn valid_ip(value: &str) -> Option<Ipv4Addr> {
    let ip: Ipv4Addr = value.trim().parse().ok()?;
    if ip.is_unspecified() || ip.is_broadcast() || ip.is_multicast() {
        return None;
    }
    Some(ip)
}

fn clamp_u8(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

fn shown(value: &str) -> String {
    if value.is_empty() {
        "—".into()
    } else {
        value.to_string()
    }
}

fn exclusive_lock() -> Option<std::fs::File> {
    let path = config::app_dir().join("lumen.lock");
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .open(path)
        .ok()?;
    fs4::fs_std::FileExt::try_lock_exclusive(&file).ok()?;
    Some(file)
}

fn open_dir(path: &std::path::Path) {
    let result = {
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open").arg(path).spawn()
        }
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("explorer").arg(path).spawn()
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            std::process::Command::new("xdg-open").arg(path).spawn()
        }
    };
    if let Err(err) = result {
        note(&format!("could not open folder: {err}"));
    }
}

fn note(message: &str) {
    eprintln!("lumen: {message}");
    let path = config::app_dir().join("lumen.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{message}");
    }
}
