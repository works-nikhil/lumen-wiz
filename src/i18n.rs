pub struct Labels {
    pub nav_bulbs: &'static str,
    pub nav_scenes: &'static str,
    pub nav_info: &'static str,
    pub nav_settings: &'static str,
    pub nav_about: &'static str,
    pub nav_quit: &'static str,
    pub brightness: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    pub no_bulb: &'static str,
    pub bulbs_title: &'static str,
    pub bulbs_sub: &'static str,
    pub selected: &'static str,
    pub searching: &'static str,
    pub add_device: &'static str,
    pub retry: &'static str,
    pub scan: &'static str,
    pub empty: &'static str,
    pub rename: &'static str,
    pub delete: &'static str,
    pub offline: &'static str,
    pub scenes_title: &'static str,
    pub scenes_sub: &'static str,
    pub favorites: &'static str,
    pub no_favorites: &'static str,
    pub available: &'static str,
    pub search: &'static str,
    pub tag_all: &'static str,
    pub tag_static: &'static str,
    pub tag_dynamic: &'static str,
    pub tag_custom: &'static str,
    pub add_color: &'static str,
    pub apply: &'static str,
    pub favorite: &'static str,
    pub unfavorite: &'static str,
    pub info_title: &'static str,
    pub info_sub: &'static str,
    pub info_missing: &'static str,
    pub refresh: &'static str,
    pub module: &'static str,
    pub ip: &'static str,
    pub port: &'static str,
    pub mac: &'static str,
    pub state: &'static str,
    pub scene: &'static str,
    pub firmware: &'static str,
    pub home: &'static str,
    pub room: &'static str,
    pub signal: &'static str,
    pub settings_title: &'static str,
    pub theme: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub language: &'static str,
    pub delete_profile: &'static str,
    pub delete_profile_body: &'static str,
    pub open_folder: &'static str,
    pub updates: &'static str,
    pub close_hint: &'static str,
    pub about_title: &'static str,
    pub version: &'static str,
    pub disclaimer: &'static str,
    pub license: &'static str,
    pub save: &'static str,
    pub cancel: &'static str,
    pub add: &'static str,
    pub add_title: &'static str,
    pub ip_hint: &'static str,
    pub rename_title: &'static str,
    pub name_hint: &'static str,
    pub color_title: &'static str,
    pub color_name: &'static str,
    pub red: &'static str,
    pub green: &'static str,
    pub blue: &'static str,
    pub confirm_title: &'static str,
    pub tray_show: &'static str,
    pub tray_toggle: &'static str,
    pub tray_quit: &'static str,
}

pub fn labels(_lang: &str) -> Labels {
    english()
}

pub fn found(_lang: &str, count: usize) -> String {
    if count == 1 {
        "Found 1 bulb".into()
    } else {
        format!("Found {count} bulbs")
    }
}

pub fn none_found(_lang: &str) -> String {
    "No bulbs found on the network".into()
}

pub fn bad_ip(_lang: &str) -> String {
    "That does not look like a valid IP address".into()
}

pub fn duplicate(_lang: &str) -> String {
    "This bulb is already added".into()
}

pub fn empty_name(_lang: &str) -> String {
    "Name cannot be empty".into()
}

pub fn long_name(_lang: &str) -> String {
    "Name cannot be longer than 15 characters".into()
}

pub fn long_color(_lang: &str) -> String {
    "Name cannot be longer than 10 characters".into()
}

pub fn added(_lang: &str) -> String {
    "Bulb added".into()
}

pub fn connect_fail(_lang: &str) -> String {
    "Could not connect to the bulb".into()
}

pub fn confirm_bulb(_lang: &str, name: &str) -> String {
    format!("Remove {name} from Lumen WiZ?")
}

pub fn confirm_color(_lang: &str, name: &str) -> String {
    format!("Delete the custom color {name}?")
}

fn english() -> Labels {
    Labels {
        nav_bulbs: "Bulbs",
        nav_scenes: "Scenes",
        nav_info: "Information",
        nav_settings: "Settings",
        nav_about: "About",
        nav_quit: "Quit",
        brightness: "Brightness",
        on: "On",
        off: "Off",
        no_bulb: "No bulb selected",
        bulbs_title: "Bulbs",
        bulbs_sub: "Find bulbs and choose which one you are controlling",
        selected: "Selected bulb",
        searching: "Searching for bulbs…",
        add_device: "Add device",
        retry: "Retry",
        scan: "Search network",
        empty: "No bulbs yet. Search the network, or add one by IP address.",
        rename: "Rename",
        delete: "Delete",
        offline: "Offline",
        scenes_title: "Scenes",
        scenes_sub: "Scenes, favorites, and custom colors for the selected bulb",
        favorites: "Favorites",
        no_favorites: "No favorites yet. Star a scene to keep it here.",
        available: "Available",
        search: "Search scenes",
        tag_all: "All",
        tag_static: "Static",
        tag_dynamic: "Dynamic",
        tag_custom: "Custom",
        add_color: "Add color",
        apply: "Apply",
        favorite: "Favorite",
        unfavorite: "Unfavorite",
        info_title: "Information",
        info_sub: "Details reported by the selected bulb",
        info_missing: "Connect a bulb to see its details.",
        refresh: "Refresh",
        module: "Module",
        ip: "IP address",
        port: "Port",
        mac: "MAC address",
        state: "State",
        scene: "Scene",
        firmware: "Firmware",
        home: "Home ID",
        room: "Room ID",
        signal: "Signal",
        settings_title: "Settings",
        theme: "Theme",
        theme_dark: "Dark",
        theme_light: "Light",
        language: "Language",
        delete_profile: "Delete profile",
        delete_profile_body: "This removes saved bulbs, names, favorites, and custom colors from this computer.",
        open_folder: "Open data folder",
        updates: "Check for updates",
        close_hint: "Closing the window keeps Lumen WiZ in the menu bar. Quit exits the app.",
        about_title: "About Lumen WiZ",
        version: "Version",
        disclaimer: "Lumen WiZ is not affiliated with WiZ or Signify. It only talks to bulbs on your local network. No account and no cloud.",
        license: "Open source under GPL-3.0-or-later.",
        save: "Save",
        cancel: "Cancel",
        add: "Add",
        add_title: "Add device",
        ip_hint: "192.168.1.34",
        rename_title: "Rename bulb",
        name_hint: "Living room",
        color_title: "Custom color",
        color_name: "Name",
        red: "Red",
        green: "Green",
        blue: "Blue",
        confirm_title: "Are you sure?",
        tray_show: "Show",
        tray_toggle: "Toggle bulb",
        tray_quit: "Quit",
    }
}
