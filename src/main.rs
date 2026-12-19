/* main.rs
 *
 * Copyright 2026 Mission Center Developers
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

use application::MissionCenterApplication;
use config::{APP_ID, GETTEXT_PACKAGE, LOCALEDIR, PKGDATADIR};
use gettextrs::{bind_textdomain_codeset, bindtextdomain, textdomain};
use gtk::gio::Settings;
use gtk::{gio, glib, prelude::*};
use i18n::{i18n, i18n_f};

use std::cmp::PartialEq;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::{
    env,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};
use window::MissionCenterWindow;

use crate::i18n::ni18n_f;

mod about_system_dialog;
mod application;
mod apps_page;
mod first_run_dialog;
mod i18n;
mod magpie_client;
mod performance_page;
mod preferences;
mod services_page;
mod table_view;
mod widgets;
mod window;

#[macro_export]
macro_rules! glib_clone {
    ($var:expr) => {{
        unsafe { &*$var.as_ptr() }.clone()
    }};
}

mod config {
    include!(concat!(env!("BUILD_ROOT"), "/src/config.rs"));
}

fn user_home() -> &'static Path {
    static HOME: OnceLock<PathBuf> = OnceLock::new();

    HOME.get_or_init(|| {
        env::var_os("HOME")
            .or(env::var_os("USERPROFILE"))
            .map(|v| PathBuf::from(v))
            .unwrap_or(if cfg!(windows) {
                "C:\\Windows\\Temp".into()
            } else {
                "/tmp".into()
            })
    })
    .as_path()
}

fn flatpak_data_dir() -> &'static Path {
    static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

    DATA_DIR
        .get_or_init(|| {
            let path = user_home().join(".var/app/io.github.bulldozestore.CorujaTaskMonitor/data");
            std::fs::create_dir_all(&path).expect("Failed to create flatpak data directory");
            path
        })
        .as_path()
}

pub fn is_flatpak() -> bool {
    static IS_FLATPAK: OnceLock<bool> = OnceLock::new();
    *IS_FLATPAK.get_or_init(|| Path::new("/.flatpak-info").exists())
}

pub fn is_snap() -> bool {
    static IS_SNAP: OnceLock<bool> = OnceLock::new();
    *IS_SNAP.get_or_init(|| std::env::var_os("SNAP_CONTEXT").is_some())
}

// tysm gdu
pub fn to_long_human_readable_time(seconds: u64) -> String {
    const USEC_PER_YEAR: u64 = 60 * 60 * 6 * 1461; // ((60 * 60 * 24) as f32 * 365.25);
    const USEC_PER_MONTH: u64 = 60 * 30 * 1461; // ((60 * 60 * 24) as f32 * 365.25 / 12.0);
    const USEC_PER_DAY: u64 = 60 * 60 * 24;
    const USEC_PER_HOUR: u64 = 60 * 60;
    const USEC_PER_MINUTE: u64 = 60;

    pub fn years_to_string(time: u32) -> String {
        ni18n_f("{} year", "{} years", time, &[&time.to_string()])
    }

    pub fn months_to_string(time: u32) -> String {
        ni18n_f("{} month", "{} months", time, &[&time.to_string()])
    }

    pub fn days_to_string(time: u32) -> String {
        ni18n_f("{} day", "{} days", time, &[&time.to_string()])
    }

    pub fn hours_to_string(time: u32) -> String {
        ni18n_f("{} hour", "{} hours", time, &[&time.to_string()])
    }

    pub fn minutes_to_string(time: u32) -> String {
        ni18n_f("{} minute", "{} minutes", time, &[&time.to_string()])
    }

    pub fn seconds_to_string(time: u32) -> String {
        ni18n_f("{} second", "{} seconds", time, &[&time.to_string()])
    }

    let mut t = seconds;
    let years = t / USEC_PER_YEAR;
    t -= years * USEC_PER_YEAR;

    let months = t / USEC_PER_MONTH;
    t -= months * USEC_PER_MONTH;

    let days = t / USEC_PER_DAY;
    t -= days * USEC_PER_DAY;

    let hours = t / USEC_PER_HOUR;
    t -= hours * USEC_PER_HOUR;

    let minutes = t / USEC_PER_MINUTE;
    t -= minutes * USEC_PER_MINUTE;

    let seconds = t;

    let string3 = years_to_string(years as u32);
    let years_str = string3.as_str();
    let string2 = months_to_string(months as u32);
    let months_str = string2.as_str();
    let string1 = days_to_string(days as u32);
    let days_str = string1.as_str();
    let string = hours_to_string(hours as u32);
    let hours_str = string.as_str();
    let string4 = minutes_to_string(minutes as u32);
    let minutes_str = string4.as_str();
    let string5 = seconds_to_string(seconds as u32);
    let seconds_str = string5.as_str();

    if years > 0 {
        /* Translators: Used for duration greater than one year. First %s is number of years, second %s is months, third %s is days */
        if days != 0 {
            i18n_f("{}, {} and {}", &[years_str, months_str, days_str])
        } else {
            if months != 0 {
                i18n_f("{} and {}", &[years_str, months_str])
            } else {
                years_str.to_string()
            }
        }
    } else if months > 0 {
        /* Translators: Used for durations less than one year but greater than one month. First %s is number of months, second %s is days */
        if days != 0 {
            i18n_f("{} and {}", &[months_str, days_str])
        } else {
            months_str.to_string()
        }
    } else if days > 0 {
        /* Translators: Used for durations less than one month but greater than one day. First %s is number of days, second %s is hours */
        if hours != 0 {
            i18n_f("{} and {}", &[days_str, hours_str])
        } else {
            days_str.to_string()
        }
    } else if hours > 0 {
        /* Translators: Used for durations less than one day but greater than one hour. First %s is number of hours, second %s is minutes */
        if minutes != 0 {
            i18n_f("{} and {}", &[hours_str, minutes_str])
        } else {
            hours_str.to_string()
        }
    } else if minutes > 0 {
        String::from(minutes_str)
    } else if seconds == 0 {
        seconds_str.to_string()
    } else {
        i18n("Less than a minute")
    }
}

pub fn to_short_human_readable_time(seconds: u32) -> String {
    let mins = seconds / 60;
    let seconds = seconds % 60;

    let seconds_string = ni18n_f("{} second", "{} seconds", seconds, &[&seconds.to_string()]);

    let mins_string = ni18n_f("{} minute", "{} minutes", mins, &[&(mins).to_string()]);

    if mins > 0 {
        format!(
            "{}{}",
            mins_string,
            if seconds != 0 {
                format!(" {}", seconds_string)
            } else {
                String::new()
            }
        )
    } else {
        format!("{}", seconds_string)
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
pub enum DataType {
    MemoryBytes,
    DriveBytes,
    DriveBytesPerSecond,
    NetworkBytes,
    NetworkBytesPerSecond,
    Hertz,
    Watts,
    Volts,
    WattHours,
}

impl DataType {
    const CACHABLE_TYPES: [DataType; 5] = [
        DataType::MemoryBytes,
        DataType::DriveBytes,
        DataType::DriveBytesPerSecond,
        DataType::NetworkBytes,
        DataType::NetworkBytesPerSecond,
    ];
}

// i would LOVE to use variables, but i dunno how to make this const (compile time concat)
const fn data_type_setting_byte_setting(data_type: &DataType) -> &'static str {
    match data_type {
        // because we biffed it. see https://gitlab.com/mission-center-devs/mission-center/-/issues/385
        DataType::MemoryBytes => &const { concat!("performance-page-", "memory2", "-use-bytes") },
        DataType::DriveBytes => &const { concat!("performance-page-", "drive", "-use-bytes") },
        DataType::DriveBytesPerSecond => {
            &const { concat!("performance-page-", "drive", "-use-bytes") }
        }
        DataType::NetworkBytes => &const { concat!("performance-page-", "network", "-use-bytes") },
        DataType::NetworkBytesPerSecond => {
            &const { concat!("performance-page-", "network", "-use-bytes") }
        }
        DataType::Hertz => {
            panic!("Hertz data type not supported yet");
        }
        DataType::Watts => {
            panic!("Watts data type not supported yet");
        }
        DataType::Volts => {
            panic!("Volts data type not supported yet");
        }
        DataType::WattHours => {
            panic!("WattHours data type not supported yet");
        }
    }
}

// i would LOVE to use variables, but i dunno how to make this const (compile time concat)
const fn data_type_setting_base_setting(data_type: &DataType) -> &'static str {
    match data_type {
        // because we biffed it. see https://gitlab.com/mission-center-devs/mission-center/-/issues/385
        DataType::MemoryBytes => &const { concat!("performance-page-", "memory2", "-use-base2") },
        DataType::DriveBytes => &const { concat!("performance-page-", "drive", "-use-base2") },
        DataType::DriveBytesPerSecond => {
            &const { concat!("performance-page-", "drive", "-use-base2") }
        }
        DataType::NetworkBytes => &const { concat!("performance-page-", "network", "-use-base2") },
        DataType::NetworkBytesPerSecond => {
            &const { concat!("performance-page-", "network", "-use-base2") }
        }
        DataType::Hertz => {
            panic!("Hertz data type not supported yet");
        }
        DataType::Watts => {
            panic!("Watts data type not supported yet");
        }
        DataType::Volts => {
            panic!("Volts data type not supported yet");
        }
        DataType::WattHours => {
            panic!("WattHours data type not supported yet");
        }
    }
}

pub fn to_human_readable_adv_str(
    value_bytes: f32,
    use_bytes: bool,
    use_binary: bool,
    per_second: bool,
    unit_label: &str,
    min_exponent: isize,
) -> String {
    const UNITS: [&'static str; 9] = ["", "K", "M", "G", "T", "P", "E", "Z", "Y"];

    let divisor = if use_binary { 1024. } else { 1000. };

    let (mut value, label) = if use_bytes {
        (value_bytes, if per_second { "/s" } else { "" })
    } else {
        (value_bytes * 8., if per_second { "ps" } else { "" })
    };

    let mut exponent: usize = 0;

    // Only display bit/byte values in the given range or higher, not individual bits/bytes
    // This sacrifices some precision for the sake of readability
    while (exponent as isize) < min_exponent {
        value /= divisor;
        exponent += 1;
    }

    while value >= divisor && exponent < UNITS.len() - 1 {
        value /= divisor;
        exponent += 1;
    }

    // Calculate number of decimals to display
    // Only display fractional values for bit/byte numbers in the defined range and bigger
    // This sacrifices some precision for the sake of readability
    let dec_to_display = if exponent as isize > min_exponent {
        if value.abs() < 10.0 {
            2
        } else if value.abs() < 100.0 {
            1
        } else {
            0
        }
    } else {
        0
    };

    format!(
        "{0:.1$} {2}{3}{4}{5}",
        value,
        dec_to_display,
        UNITS[exponent],
        if use_binary { "i" } else { "" },
        unit_label,
        label
    )
}

static BOOLEAN_DICT_CACHE: LazyLock<Mutex<HashMap<String, bool>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn setup_readable_settings_cache(settings: &Settings) {
    for data_type in DataType::CACHABLE_TYPES {
        let byte_key = data_type_setting_byte_setting(&data_type);

        settings.connect_changed(Some(byte_key), |settings, _| {
            let Ok(mut hm) = BOOLEAN_DICT_CACHE.lock() else {
                return;
            };

            hm.insert(byte_key.to_string(), settings.boolean(byte_key));
        });
        let base_key = data_type_setting_base_setting(&data_type);

        settings.connect_changed(Some(base_key), |settings, _| {
            let Ok(mut hm) = BOOLEAN_DICT_CACHE.lock() else {
                return;
            };

            hm.insert(base_key.to_string(), settings.boolean(base_key));
        });
    }
}

pub fn to_human_readable_nice(value_bytes: f32, data_type: &DataType) -> String {
    let (label, min_dec) = match data_type {
        DataType::Hertz => ("Hz", 0),
        DataType::Watts => ("W", -1),
        DataType::Volts => ("V", -1),
        DataType::WattHours => ("Wh", -1),
        _ => {
            let dict_lock = BOOLEAN_DICT_CACHE.lock();

            let byte_key = data_type_setting_byte_setting(data_type);
            let base_key = data_type_setting_base_setting(data_type);

            let (bytes, bases) = if let Ok(mut dict) = dict_lock {
                let bytes = if let Some(b) = dict.get(byte_key) {
                    *b
                } else {
                    let b = settings!().boolean(byte_key);

                    dict.insert(byte_key.to_string(), b);

                    b
                };

                let bases = if let Some(b) = dict.get(base_key) {
                    *b
                } else {
                    let b = settings!().boolean(base_key);

                    dict.insert(base_key.to_string(), b);

                    b
                };

                (bytes, bases)
            } else {
                let settings = settings!();
                (settings.boolean(byte_key), settings.boolean(base_key))
            };

            return to_human_readable_adv_str(
                value_bytes,
                bytes,
                bases,
                *data_type == DataType::NetworkBytesPerSecond
                    || *data_type == DataType::DriveBytesPerSecond,
                if bytes { "B" } else { "b" },
                1,
            );
        }
    };

    to_human_readable_adv_str(value_bytes, true, false, false, label, min_dec)
}

pub fn show_error_dialog_and_exit(message: &str) -> ! {
    use crate::i18n::*;
    use adw::prelude::*;

    let message = Arc::<str>::from(message);
    gtk::glib::idle_add_once(move || {
        let app_window = app!().window();

        let error_dialog =
            adw::AlertDialog::new(Some("A fatal error has occurred"), Some(message.as_ref()));
        error_dialog.add_responses(&[("close", &i18n("_Quit"))]);
        error_dialog.set_response_appearance("close", adw::ResponseAppearance::Destructive);
        error_dialog.connect_response(None, |dialog, _| {
            dialog.close();
            std::process::exit(-1);
        });
        error_dialog.present(app_window.as_ref());
    });

    loop {
        std::thread::park();
    }
}

fn app_id(fallback: String) -> String {
    let mut custom_id: Option<String> = None;
    let mut prev_arg = String::new();
    for mut arg in env::args() {
        if prev_arg == "--app-id" || prev_arg == "-a" {
            custom_id = Some(arg);
            break;
        }

        if let Some(id) = arg.strip_prefix("--app-id=") {
            custom_id = Some(id.to_owned());
            break;
        }

        std::mem::swap(&mut prev_arg, &mut arg);
    }

    let app_id = custom_id.unwrap_or_else(|| fallback);

    if !gio::Application::id_is_valid(&app_id) {
        eprintln!(
            "Error: '{app_id}' is not a valid application ID.\n\
             A valid ID must only contain ASCII characters and at least one period (e.g. 'my.appid').\n\
             See https://docs.gtk.org/gio/type_func.Application.id_is_valid.html for details.",
        );
        std::process::exit(1);
    }

    app_id
}

fn parse_ini_key_value(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('#')
        || trimmed.starts_with(';')
        || trimmed.starts_with('[')
    {
        return None;
    }
    let (key, val) = line.split_once('=')?;
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    Some((key, val))
}

fn extract_ini_group_entries(content: &str, group_header: &str) -> Vec<(String, String)> {
    let mut collecting = false;
    let mut out = Vec::new();
    let mut seen_keys = std::collections::HashSet::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if collecting {
                break;
            }
            if trimmed == group_header {
                collecting = true;
            }
            continue;
        }
        if collecting {
            if let Some((key, _)) = parse_ini_key_value(line) {
                if seen_keys.insert(key.to_owned()) {
                    out.push((key.to_owned(), line.to_owned()));
                }
            }
        }
    }
    out
}

fn merge_ini_group(
    existing: &str,
    group_header: &str,
    legacy_entries: &[(String, String)],
) -> Option<String> {
    if legacy_entries.is_empty() {
        return None;
    }

    let mut lines: Vec<String> = existing.lines().map(ToOwned::to_owned).collect();
    let mut group_start: Option<usize> = None;
    let mut group_end: usize = lines.len();
    let mut existing_keys = std::collections::HashSet::new();

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if group_start.is_some() {
                group_end = idx;
                break;
            }
            if trimmed == group_header {
                group_start = Some(idx);
            }
            continue;
        }
        if group_start.is_some() {
            if let Some((key, _)) = parse_ini_key_value(line) {
                existing_keys.insert(key.to_owned());
            }
        }
    }

    let missing: Vec<String> = legacy_entries
        .iter()
        .filter(|(k, _)| !existing_keys.contains(k))
        .map(|(_, full_line)| full_line.clone())
        .collect();

    if missing.is_empty() {
        return None;
    }

    match group_start {
        Some(_) => {
            let mut insert_at = group_end;
            while insert_at > 0 && lines[insert_at - 1].trim().is_empty() {
                insert_at -= 1;
            }
            lines.splice(insert_at..insert_at, missing);
        }
        None => {
            if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(group_header.to_owned());
            lines.extend(missing);
        }
    }

    let mut result = lines.join("\n");
    result.push('\n');
    Some(result)
}

fn write_atomic_file(path: &std::path::Path, content: &str) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "keyfile".to_owned());
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}", std::process::id()));
    if let Err(e) = std::fs::write(&tmp_path, content) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

/// Migrates GSettings from `[io/missioncenter/MissionCenter]` into
/// `[io/github/bulldozestore/CorujaTaskMonitor]` in keyfile-backed environments
/// (Flatpak and native `GSETTINGS_BACKEND=keyfile`). Native `dconf` databases
/// are intentionally not modified here.
fn migrate_keyfile_at(new_keyfile: &std::path::Path, candidate_sources: &[PathBuf]) {
    const NEW_GROUP: &str = "[io/github/bulldozestore/CorujaTaskMonitor]";
    const OLD_GROUP: &str = "[io/missioncenter/MissionCenter]";

    let existing_new = match std::fs::read_to_string(new_keyfile) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            eprintln!(
                "Failed to read settings file {}: {}",
                new_keyfile.display(),
                e
            );
            return;
        }
    };

    let mut legacy_entries = Vec::new();
    let mut seen_legacy_keys = std::collections::HashSet::new();
    for source in candidate_sources {
        let Ok(content) = std::fs::read_to_string(source) else {
            continue;
        };
        for (k, line) in extract_ini_group_entries(&content, OLD_GROUP) {
            if seen_legacy_keys.insert(k.clone()) {
                legacy_entries.push((k, line));
            }
        }
    }

    let Some(updated) = merge_ini_group(&existing_new, NEW_GROUP, &legacy_entries) else {
        return;
    };

    if let Err(e) = write_atomic_file(new_keyfile, &updated) {
        eprintln!(
            "Failed to migrate legacy settings to {}: {}",
            new_keyfile.display(),
            e
        );
    }
}

fn migrate_legacy_settings() {
    let config_root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let Some(config_root) = config_root else {
        return;
    };
    let new_keyfile = config_root.join("glib-2.0/settings/keyfile");

    let mut sources = Vec::new();
    if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
        sources.push(
            home.join(".var/app/io.missioncenter.MissionCenter/config/glib-2.0/settings/keyfile"),
        );
        sources.push(home.join(".config/glib-2.0/settings/keyfile"));
    }
    if new_keyfile.exists() {
        sources.push(new_keyfile.clone());
    }

    migrate_keyfile_at(&new_keyfile, &sources);
}

fn main() {
    migrate_legacy_settings();

    bindtextdomain(GETTEXT_PACKAGE, LOCALEDIR).expect("Unable to bind the text domain");
    bind_textdomain_codeset(GETTEXT_PACKAGE, "UTF-8")
        .expect("Unable to set the text domain encoding");
    textdomain(GETTEXT_PACKAGE).expect("Unable to switch to the text domain");

    let gresource_dir = if let Ok(gresource_dir) = std::env::var("MC_RESOURCE_DIR") {
        gresource_dir
    } else {
        PKGDATADIR.to_owned()
    };

    let resources = gio::Resource::load(&format!("{gresource_dir}/coruja-task-monitor.gresource"))
        .expect("Could not load resources");
    gio::resources_register(&resources);

    let app_id = app_id(APP_ID.to_owned());
    let app = MissionCenterApplication::new(&app_id, &gio::ApplicationFlags::empty());
    // Keep the resource base path fixed so that icons bundled in the
    // GResource file are still found when a custom app-id is used.
    app.set_resource_base_path(Some("/io/github/bulldozestore/CorujaTaskMonitor"));
    app.add_main_option(
        "app-id",
        glib::Char::from(b'a'),
        glib::OptionFlags::IN_MAIN,
        glib::OptionArg::String,
        "Set a custom application ID",
        Some("ID"),
    );

    gtk::Application::set_default(app.upcast_ref::<gtk::Application>());

    let exit_code = app.run();
    std::process::exit(exit_code.get() as _);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "coruja_gsettings_test_{label}_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn migrates_when_new_file_missing_and_merges_partially_filled() {
        let dir = temp_dir("merge");
        let flatpak_src = dir.join("flatpak_keyfile");
        let native_src = dir.join("native_keyfile");
        let new_kf = dir.join("sub/keyfile");

        std::fs::write(
            &flatpak_src,
            "[io/missioncenter/MissionCenter]\nwindow-width=1200\nwindow-height=800\nperformance-selected-page='cpu'\n",
        )
        .unwrap();
        std::fs::write(
            &native_src,
            "[io/missioncenter/MissionCenter]\napps-page-hide-is-zero=true\n",
        )
        .unwrap();

        // 1. New file nonexistent -> creates with all legacy keys
        migrate_keyfile_at(&new_kf, &[flatpak_src.clone(), native_src.clone()]);
        let c1 = std::fs::read_to_string(&new_kf).unwrap();
        assert!(c1.contains("[io/github/bulldozestore/CorujaTaskMonitor]"));
        assert!(c1.contains("window-width=1200"));
        assert!(c1.contains("apps-page-hide-is-zero=true"));

        // 2. Partially filled group with user-modified value + another group + comments
        std::fs::write(
            &new_kf,
            "# keep comment\n[org/gtk/Settings]\nfont-name='Sans 10'\n\n[io/github/bulldozestore/CorujaTaskMonitor]\nwindow-width=999\n",
        )
        .unwrap();
        migrate_keyfile_at(&new_kf, &[flatpak_src.clone(), native_src.clone()]);
        let c2 = std::fs::read_to_string(&new_kf).unwrap();
        assert!(c2.contains("# keep comment"));
        assert!(c2.contains("[org/gtk/Settings]\nfont-name='Sans 10'"));
        assert!(c2.contains("window-width=999"));
        assert!(!c2.contains("window-width=1200"));
        assert!(c2.contains("window-height=800"));
        assert!(c2.contains("performance-selected-page='cpu'"));
        assert!(c2.contains("apps-page-hide-is-zero=true"));

        // 3. Repeated run is idempotent and leaves no .tmp files
        migrate_keyfile_at(&new_kf, &[flatpak_src, native_src]);
        let c3 = std::fs::read_to_string(&new_kf).unwrap();
        assert_eq!(c2, c3);
        let has_tmp = std::fs::read_dir(new_kf.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains(".tmp."));
        assert!(!has_tmp);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn handles_unreadable_or_unwritable_destination_gracefully() {
        let dir = temp_dir("perm");
        let src = dir.join("src_keyfile");
        std::fs::write(
            &src,
            "[io/missioncenter/MissionCenter]\nwindow-width=1100\n",
        )
        .unwrap();
        // Passing a directory path as new_keyfile triggers read error without panic
        migrate_keyfile_at(&dir, &[src]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
