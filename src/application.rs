/* application.rs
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

use std::cell::{BorrowError, Cell, Ref, RefCell};
use std::collections::HashMap;
use std::process::Command;

use adw::glib::g_warning;
use adw::{prelude::*, subclass::prelude::*};
use gtk::{
    gio,
    glib::{self, g_critical, property::PropertySet, WeakRef},
    Image,
};

use magpie_types::apps::icon::Icon;

use crate::about_system_dialog::AboutSystemDialog;
use crate::first_run_dialog::FirstRunDialog;
use crate::table_view::cached_icon::{decode_icon, CachedIcon, DecodedIcon, IconApply, IconState};
use crate::{
    config::VERSION,
    i18n::i18n,
    magpie_client::{Readings, ScriptRunResult},
};

pub const INTERVAL_STEP: f64 = 0.05;
pub const BASE_INTERVAL: f64 = 1f64;

type PendingIcon = (WeakRef<gtk::Widget>, Box<dyn Fn(&gtk::Widget) -> IconApply>);

#[macro_export]
macro_rules! app {
    () => {{
        use ::gtk::glib::object::Cast;
        ::gtk::gio::Application::default()
            .and_then(|app| app.downcast::<$crate::MissionCenterApplication>().ok())
            .expect("Failed to get MissionCenterApplication instance")
    }};
}

#[macro_export]
macro_rules! settings {
    () => {
        $crate::app!().settings()
    };
}

mod imp {
    use super::*;
    use crate::setup_readable_settings_cache;

    pub struct MissionCenterApplication {
        pub settings: gio::Settings,
        pub sys_info: RefCell<Option<crate::magpie_client::MagpieClient>>,
        pub window: RefCell<Option<crate::MissionCenterWindow>>,

        pub apps_icons_cache: Cell<Option<HashMap<String, CachedIcon>>>,
        pub pending_icons: RefCell<Vec<PendingIcon>>,

        pub about_pending: Cell<bool>,
    }

    impl Default for MissionCenterApplication {
        fn default() -> Self {
            Self {
                settings: gio::Settings::new("io.github.bulldozestore.CorujaTaskMonitor"),
                sys_info: RefCell::new(None),
                window: RefCell::new(None),
                apps_icons_cache: Cell::new(None),
                pending_icons: RefCell::new(Vec::new()),

                about_pending: Cell::new(false),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for MissionCenterApplication {
        const NAME: &'static str = "MissioncenterApplication";
        type Type = super::MissionCenterApplication;
        type ParentType = adw::Application;
    }

    impl ObjectImpl for MissionCenterApplication {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();

            obj.set_default();

            obj.setup_gactions();
            obj.set_accels_for_action("app.quit", &["<primary>q"]);
        }
    }

    impl ApplicationImpl for MissionCenterApplication {
        fn activate(&self) {
            use gtk::glib::*;

            let application = self.obj();
            // Get the current window or create one if necessary
            let window = if let Some(window) = application.window() {
                window
            } else {
                let settings = &self.settings;

                let sys_info = crate::magpie_client::MagpieClient::new();

                let window = crate::MissionCenterWindow::new(&*application, &settings, &sys_info);

                setup_readable_settings_cache(&settings);

                window.connect_default_height_notify({
                    move |window| {
                        if window.imp().mini_mode_button.is_active() {
                            return;
                        }
                        let settings = settings!();
                        settings
                            .set_int("window-height", window.default_height())
                            .unwrap_or_else(|err| {
                                g_critical!(
                                    "CorujaTaskMonitor",
                                    "Failed to save window height: {}",
                                    err
                                );
                            });
                    }
                });
                window.connect_default_width_notify({
                    move |window| {
                        if window.imp().mini_mode_button.is_active() {
                            return;
                        }
                        let settings = settings!();
                        settings
                            .set_int("window-width", window.default_width())
                            .unwrap_or_else(|err| {
                                g_critical!(
                                    "CorujaTaskMonitor",
                                    "Failed to save window width: {}",
                                    err
                                );
                            });
                    }
                });

                if let Some(display) = gtk::gdk::Display::default() {
                    let icon_theme = gtk::IconTheme::for_display(&display);
                    let mut search_paths = vec![
                        std::path::PathBuf::from("/usr/share/icons"),
                        std::path::PathBuf::from("/usr/share/pixmaps"),
                        std::path::PathBuf::from("/run/host/share/icons"),
                        std::path::PathBuf::from("/run/host/share/pixmaps"),
                        std::path::PathBuf::from("/var/lib/flatpak/exports/share/icons"),
                    ];
                    if let Some(home) = std::env::var_os("HOME") {
                        let home = std::path::PathBuf::from(home);
                        search_paths.push(home.join(".local/share/icons"));
                        search_paths.push(home.join(".local/share/flatpak/exports/share/icons"));
                    }
                    for path in search_paths {
                        if path.is_dir() {
                            icon_theme.add_search_path(&path);
                        }
                    }
                }

                let (init_w, init_h) = crate::window::MissionCenterWindow::clamp_to_monitor(
                    settings.int("window-width").max(960),
                    settings.int("window-height").max(620),
                );
                window.set_default_size(init_w, init_h);

                window.connect_maximized_notify({
                    move |window| {
                        if window.imp().mini_mode_button.is_active() {
                            return;
                        }
                        let settings = settings!();
                        settings
                            .set_boolean("is-maximized", window.is_maximized())
                            .unwrap_or_else(|err| {
                                g_critical!(
                                    "CorujaTaskMonitor",
                                    "Failed to save window maximization: {}",
                                    err
                                );
                            });
                    }
                });

                window.set_maximized(settings.boolean("is-maximized"));

                sys_info.set_core_count_affects_percentages(
                    settings.boolean("apps-page-core-count-affects-percentages"),
                );

                settings.connect_changed(
                    Some("apps-page-core-count-affects-percentages"),
                    move |settings, _| {
                        let app = app!();
                        match app.sys_info() {
                            Ok(sys_info) => {
                                sys_info.set_core_count_affects_percentages(
                                    settings.boolean("apps-page-core-count-affects-percentages"),
                                );
                            }
                            Err(e) => {
                                g_critical!(
                                    "CorujaTaskMonitor",
                                    "Failed to get sys_info from MissionCenterApplication: {}",
                                    e
                                );
                            }
                        };
                    },
                );

                self.sys_info.set(Some(sys_info));

                let provider = gtk::CssProvider::new();
                provider.load_from_bytes(&Bytes::from_static(include_bytes!(
                    "../resources/ui/style.css"
                )));

                gtk::style_context_add_provider_for_display(
                    &gtk::gdk::Display::default().expect("Could not connect to a display."),
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );

                window.upcast()
            };

            window.present();

            self.window
                .set(window.downcast_ref::<crate::MissionCenterWindow>().cloned());
        }
    }

    impl GtkApplicationImpl for MissionCenterApplication {}

    impl AdwApplicationImpl for MissionCenterApplication {}
}

glib::wrapper! {
    pub struct MissionCenterApplication(ObjectSubclass<imp::MissionCenterApplication>)
        @extends gio::Application, gtk::Application, adw::Application,
        @implements gio::ActionGroup, gio::ActionMap;
}

impl MissionCenterApplication {
    pub fn apply_app_icon(&self, image: &Image, app_id: String, width: i32) -> IconApply {
        let this = self.imp();

        let Some(mut icons) = this.apps_icons_cache.take() else {
            CachedIcon::apply_blank(image);

            return IconApply::Pending;
        };

        let retval = match icons.get_mut(&app_id) {
            Some(CachedIcon::CachedData((bytes, caches))) => {
                let width = width * image.scale_factor().max(1);

                match caches.get(&width) {
                    Some(IconState::Ready(pixbuf)) => {
                        #[allow(deprecated)]
                        image.set_from_pixbuf(Some(pixbuf));

                        IconApply::Applied
                    }
                    Some(IconState::Failed) => {
                        if CachedIcon::set_icon_from_stringlike(image, &app_id) {
                            IconApply::Applied
                        } else {
                            IconApply::Unavailable
                        }
                    }
                    Some(IconState::Pending) => {
                        CachedIcon::apply_blank(image);

                        IconApply::Pending
                    }
                    None => {
                        caches.insert(width, IconState::Pending);
                        self.decode_app_icon(app_id.clone(), width, bytes.clone());
                        CachedIcon::apply_blank(image);

                        IconApply::Pending
                    }
                }
            }
            Some(icon) => {
                if icon.apply_to_image(image, width) {
                    IconApply::Applied
                } else {
                    IconApply::Unavailable
                }
            }
            None => {
                CachedIcon::apply_blank(image);

                IconApply::Pending
            }
        };

        this.apps_icons_cache.set(Some(icons));

        retval
    }

    fn decode_app_icon(&self, app_id: String, width: i32, bytes: glib::Bytes) {
        let imp = self.imp().downgrade();

        glib::spawn_future_local(async move {
            let Some(imp) = imp.upgrade() else {
                return;
            };

            let decoded = gio::spawn_blocking(move || decode_icon(&bytes, width))
                .await
                .ok()
                .flatten();

            let state = match decoded.and_then(DecodedIcon::into_pixbuf) {
                Some(pixbuf) => IconState::Ready(pixbuf),
                None => IconState::Failed,
            };

            if let Some(mut icons) = imp.apps_icons_cache.take() {
                if let Some(CachedIcon::CachedData((_, caches))) = icons.get_mut(&app_id) {
                    caches.insert(width, state);
                }

                imp.apps_icons_cache.set(Some(icons));
            }

            imp.obj().retry_pending_icons();
        });
    }

    fn retry_pending_icons(&self) {
        let mut waiting = self.imp().pending_icons.take();
        waiting.retain(|(widget, reapply)| {
            widget
                .upgrade()
                .is_some_and(|widget| reapply(&widget) == IconApply::Pending)
        });

        let mut pending_icons = self.imp().pending_icons.borrow_mut();
        waiting.retain(|(widget, _)| {
            let widget = widget.upgrade();
            !pending_icons
                .iter()
                .any(|(pending, _)| pending.upgrade() == widget)
        });
        pending_icons.append(&mut waiting);
    }

    pub fn register_pending_icon<W: IsA<gtk::Widget>>(
        &self,
        widget: &W,
        reapply: fn(&W) -> IconApply,
    ) {
        let widget = widget.upcast_ref::<gtk::Widget>();
        let mut pending_icons = self.imp().pending_icons.borrow_mut();

        if pending_icons
            .iter()
            .any(|(pending, _)| pending.upgrade().is_some_and(|pending| &pending == widget))
        {
            return;
        }

        let reapply = move |widget: &gtk::Widget| {
            widget
                .downcast_ref::<W>()
                .map_or(IconApply::Unavailable, reapply)
        };
        pending_icons.push((widget.downgrade(), Box::new(reapply)));
    }

    pub fn new(application_id: &str, flags: &gio::ApplicationFlags) -> Self {
        use glib::g_message;

        let this: Self = glib::Object::builder()
            .property("application-id", application_id)
            .property("flags", flags)
            .build();

        g_message!(
            "CorujaTaskMonitor::Application",
            "Starting Coruja Task Monitor v{}",
            VERSION
        );

        this
    }

    pub fn restart(&self) {
        #[cfg(unix)]
        use std::os::unix::process::CommandExt;

        let exe = std::env::current_exe().expect("Failed to get exe");

        #[cfg(unix)]
        {
            let _ = Command::new(exe).exec();
        }

        #[cfg(windows)]
        {
            Command::new(&exe)
                .spawn()
                .expect("Failed to spawn new process");

            std::process::exit(0);
        }
    }

    pub fn set_initial_readings(&self, readings: Readings) {
        use gtk::glib::*;

        let Some(window) = self.window() else {
            g_critical!(
                "CorujaTaskMonitor::Application",
                "No active window, when trying to refresh data"
            );
            return;
        };

        window.set_initial_readings(readings)
    }

    pub fn set_app_icons(&self, icons: HashMap<String, Icon>) {
        self.imp()
            .apps_icons_cache
            .set(Some(CachedIcon::convert_hash_map(icons)));

        self.retry_pending_icons();
    }

    pub fn merge_app_icons(&self, icons: HashMap<String, Icon>) {
        let old = self.imp().apps_icons_cache.take();

        let Some(mut old) = old else {
            self.set_app_icons(icons);
            return;
        };

        let icons = CachedIcon::convert_hash_map(icons);

        for (app_id, icon) in icons {
            old.insert(app_id, icon);
        }

        self.imp().apps_icons_cache.set(Some(old));

        self.retry_pending_icons();
    }

    pub fn setup_animations(&self) {
        use gtk::glib::*;

        let Some(window) = self.window() else {
            g_critical!(
                "CorujaTaskMonitor::Application",
                "No active window, when trying to refresh data"
            );
            return;
        };

        window.setup_animations()
    }

    pub fn refresh_readings(&self, readings: &mut Readings) -> bool {
        use gtk::glib::*;

        let Some(window) = self.window() else {
            g_critical!(
                "CorujaTaskMonitor::Application",
                "No active window, when trying to refresh data"
            );
            return false;
        };

        window.update_readings(readings)
    }

    pub fn settings(&self) -> gio::Settings {
        self.imp().settings.clone()
    }

    pub fn sys_info(&self) -> Result<Ref<'_, crate::magpie_client::MagpieClient>, BorrowError> {
        match self.imp().sys_info.try_borrow() {
            Ok(sys_info_ref) => Ok(Ref::map(sys_info_ref, |sys_info_opt| match sys_info_opt {
                Some(sys_info) => sys_info,
                None => {
                    panic!("CorujaTaskMonitor::Application::sys_info() called before sys_info was initialized");
                }
            })),
            Err(e) => Err(e),
        }
    }

    pub fn window(&self) -> Option<crate::MissionCenterWindow> {
        self.imp().window.borrow().clone()
    }

    fn setup_gactions(&self) {
        let quit_action = gio::ActionEntry::builder("quit")
            .activate(move |app: &Self, _, _| app.quit())
            .build();
        let preferences_action = gio::ActionEntry::builder("preferences")
            .activate(move |app: &Self, _, _| {
                app.show_preferences();
            })
            .build();
        let about_action = gio::ActionEntry::builder("about")
            .activate(move |app: &Self, _, _| app.show_about())
            .build();
        let about_system_action = gio::ActionEntry::builder("system-about")
            .activate(move |app: &Self, _, _| app.show_system_about())
            .build();
        let keyboard_shortcuts_action = gio::ActionEntry::builder("keyboard-shortcuts")
            .activate(move |app: &Self, _, _| app.show_keyboard_shortcuts())
            .build();
        let open_wiki_action = gio::ActionEntry::builder("open-wiki")
            .activate(move |app: &Self, _, _| {
                gtk::UriLauncher::new(
                    "https://gitlab.com/mission-center-devs/mission-center/-/wikis/home",
                )
                .launch(
                    app.window().as_ref(),
                    None::<&gio::Cancellable>,
                    |result| {
                        if let Err(e) = result {
                            g_critical!(
                                "CorujaTaskMonitor::Application",
                                "Failed to open Mission Center Wiki: {e}"
                            );
                        }
                    },
                );
            })
            .build();
        let first_run_dialog_action = gio::ActionEntry::builder("first-run-dialog")
            .activate(move |app: &Self, _, _| app.show_first_run_dialog())
            .build();

        self.add_action_entries([
            quit_action,
            preferences_action,
            about_action,
            about_system_action,
            keyboard_shortcuts_action,
            open_wiki_action,
            first_run_dialog_action,
        ]);

        self.set_accels_for_action("app.preferences", &["<Control>comma"]);
        self.set_accels_for_action("app.keyboard-shortcuts", &["<Control>question"]);
    }

    fn show_preferences(&self) {
        let Some(window) = self.window() else {
            g_critical!(
                "CorujaTaskMonitor::Application",
                "No active window, when trying to show preferences"
            );
            return;
        };

        let preferences = crate::preferences::PreferencesDialog::new();
        preferences.present(Some(&window));
    }

    fn show_keyboard_shortcuts(&self) {
        let Some(app_window) = self.window() else {
            return;
        };

        let builder = gtk::Builder::from_resource(
            "/io/github/bulldozestore/CorujaTaskMonitor/ui/keyboard_shortcuts.ui",
        );
        let dialog = builder
            .object::<adw::ShortcutsDialog>("keyboard_shortcuts")
            .expect("Failed to get shortcuts window");

        dialog.present(Some(&app_window));
    }

    fn show_system_about(&self) {
        let app = app!();
        let Ok(magpie) = app.sys_info() else {
            g_warning!("CorujaTaskMonitor::Disk", "Failed to get magpie client");
            return;
        };

        if self.imp().about_pending.replace(true) {
            return;
        }

        magpie.about_system(|about| {
            let app = app!();
            app.imp().about_pending.set(false);

            let Some(window) = app.window() else {
                g_critical!(
                    "CorujaTaskMonitor::Application",
                    "No active window, when trying to show about dialog"
                );
                return;
            };

            let dialog = AboutSystemDialog::new(about);
            dialog.present(Some(&window));
        });
    }

    pub fn show_first_run_dialog(&self) {
        FirstRunDialog::run()
    }

    pub fn setup_script_finished(&self, revert: bool, result: ScriptRunResult) {
        FirstRunDialog::script_finished(revert, result)
    }

    fn show_about(&self) {
        let Some(window) = self.window() else {
            g_critical!(
                "CorujaTaskMonitor::Application",
                "No active window, when trying to show about dialog"
            );
            return;
        };

        let about = adw::AboutDialog::builder()
            .application_name("Coruja Task Monitor")
            .application_icon("io.github.bulldozestore.CorujaTaskMonitor")
            .developer_name("bulldozestore")
            .developers(["bulldozestore https://github.com/bulldozestore"])
            .translator_credits(i18n("translator-credits"))
            .version(VERSION)
            .issue_url("https://github.com/bulldozestore/coruja-task-monitor/issues")
            .copyright("© 2026 bulldozestore\n© 2023-2026 Mission Center Developers")
            .license_type(gtk::License::Gpl30)
            .website("https://github.com/bulldozestore/coruja-task-monitor")
            .release_notes(
                r#"<p>Coruja Task Monitor:</p>
<ul>
<li>Permanent left sidebar with CPU, Memory, GPU, Disk, and Network monitors</li>
<li>Responsive Mini Mode, Graph/Bar quick switcher with traffic-light indicators</li>
<li>Clean flat Apps view with optional subprocesses and unified End Process action</li>
<li>Performance and stability improvements over the upstream base</li>
</ul>"#,
            )
            .build();

        about.add_credit_section(
            Some("Based on Mission Center (GPL-3.0-or-later)"),
            &[
                "Romeo Calota https://missioncenter.io",
                "QwertyChouskie",
                "jojo2357",
                "Jan Luca",
                "Mission Center Contributors",
            ],
        );

        about.add_credit_section(
            Some("Standing on the shoulders of giants"),
            &[
                "GTK https://www.gtk.org/",
                "GNOME https://www.gnome.org/",
                "Libadwaita https://gitlab.gnome.org/GNOME/libadwaita",
                "Blueprint Compiler https://jwestman.pages.gitlab.gnome.org/blueprint-compiler/",
                "NVTOP https://github.com/Syllo/nvtop",
                "Workbench https://github.com/sonnyp/Workbench",
            ],
        );

        about.present(Some(&window));
    }
}
