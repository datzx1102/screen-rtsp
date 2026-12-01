mod form;
mod monitor;
mod session;

use form::Form;
use gtk::{accessible::Property, gio, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

const APP_ID: &str = "io.github.screenrtsp.ScreenRTSP";

pub fn run() -> Result<(), String> {
    gtk::init().map_err(|e| {
        format!("Could not open GTK. Run the application in a desktop session: {e}")
    })?;
    glib::set_application_name("Screen RTSP");
    gtk::Window::set_default_icon_name(APP_ID);
    let app = gtk::Application::builder().application_id(APP_ID).build();
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
        } else {
            Panel::open(app);
        }
    });
    if app.run_with_args(&["screen-rtsp"]) != glib::ExitCode::SUCCESS {
        return Err("Could not start the Screen RTSP interface.".into());
    }
    Ok(())
}

struct Panel {
    window: glib::WeakRef<gtk::ApplicationWindow>,
    form: Form,
    action: gtk::Button,
    status: gtk::Label,
    link: gtk::Box,
    url: gtk::Label,
    monitor: monitor::Monitor,
    child: RefCell<Option<gio::Subprocess>>,
    stopping: Cell<bool>,
    closing: Cell<bool>,
}

impl Panel {
    fn open(app: &gtk::Application) {
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Screen RTSP")
            .default_width(540)
            .build();
        window.set_titlebar(Some(&gtk::HeaderBar::new()));
        let css = gtk::CssProvider::new();
        css.load_from_data(
            ".stream-panel { padding: 20px 22px; }
             .monitor-panel { padding: 14px 18px; }
             .field-label { font-weight: 600; }
             .stream-url { border-radius: 8px; padding: 6px 8px;
                 background-color: alpha(@theme_fg_color, 0.06); }
             .stream-url label { font-family: monospace; }
             .stream-status.error { color: @error_color; }
             .stream-status.live { font-weight: 700; }
             .stream-panel entry:disabled, .stream-panel spinbutton:disabled text,
             .stream-panel dropdown:disabled label { color: alpha(@theme_fg_color, 0.78); }",
        );
        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&window),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let column = gtk::Box::new(gtk::Orientation::Vertical, 16);
        column.add_css_class("stream-panel");
        window.set_child(Some(&column));
        let form = Form::new();
        let tabs = gtk::Notebook::new();
        let settings = gtk::Box::new(gtk::Orientation::Vertical, 8);
        settings.add_css_class("stream-panel");
        settings.append(&form.grid);
        tabs.append_page(&settings, Some(&gtk::Label::new(Some("Settings"))));
        let monitor = monitor::Monitor::new();
        tabs.append_page(&monitor.page, Some(&gtk::Label::new(Some("Monitoring"))));
        column.append(&tabs);
        column.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        let status = gtk::Label::builder()
            .label("Ready")
            .hexpand(true)
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .max_width_chars(38)
            .build();
        status.add_css_class("stream-status");
        let action = gtk::Button::with_label("Start streaming");
        action.add_css_class("suggested-action");
        action.set_valign(gtk::Align::Center);
        footer.append(&status);
        footer.append(&action);
        column.append(&footer);

        let link = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        link.add_css_class("stream-url");
        let url = gtk::Label::builder()
            .selectable(true)
            .hexpand(true)
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::Char)
            .max_width_chars(48)
            .build();
        let copy = gtk::Button::from_icon_name("edit-copy-symbolic");
        copy.add_css_class("flat");
        copy.set_tooltip_text(Some("Copy URL"));
        copy.update_property(&[Property::Label("Copy URL")]);
        copy.connect_clicked({
            let url = url.clone();
            move |button| button.clipboard().set_text(&url.text())
        });
        link.append(&url);
        link.append(&copy);
        link.set_visible(false);
        column.append(&link);

        let panel = Rc::new(Self {
            window: window.downgrade(),
            form,
            action,
            status,
            link,
            url,
            monitor,
            child: RefCell::default(),
            stopping: Cell::new(false),
            closing: Cell::new(false),
        });
        panel.action.connect_clicked({
            let panel = Rc::downgrade(&panel);
            move |_| {
                if let Some(panel) = panel.upgrade() {
                    if panel.child.borrow().is_some() {
                        panel.stop();
                    } else if let Err(e) = panel.start() {
                        panel.message(&e, true);
                    }
                }
            }
        });
        panel.form.refresh.connect_clicked({
            let panel = Rc::downgrade(&panel);
            move |_| {
                if let Some(panel) = panel.upgrade() {
                    panel.reload();
                }
            }
        });
        if !panel.form.wayland {
            panel.reload();
        }
        window.connect_close_request(move |_| {
            if panel.child.borrow().is_some() {
                panel.closing.set(true);
                panel.stop();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        window.present();
    }

    fn message(&self, text: &str, error: bool) {
        self.status.remove_css_class("live");
        if error {
            self.status.add_css_class("error");
        } else {
            self.status.remove_css_class("error");
        }
        self.status.set_text(text);
    }

    fn reload(self: &Rc<Self>) {
        self.action.set_sensitive(false);
        self.message("Looking for monitors…", false);
        let panel = self.clone();
        glib::spawn_future_local(async move {
            match panel.form.reload().await {
                Ok(()) => {
                    panel.action.set_sensitive(true);
                    panel.message("Ready", false);
                }
                Err(error) => panel.message(&error, true),
            }
        });
    }

    fn start(self: &Rc<Self>) -> Result<(), String> {
        let child = session::spawn(self.form.serve_args()?)?;
        self.child.replace(Some(child.clone()));
        self.action.grab_focus();
        self.form.set_inputs_sensitive(false);
        self.action.set_label("Stop streaming");
        self.action.remove_css_class("suggested-action");
        self.action.add_css_class("destructive-action");
        self.message(
            if self.form.wayland {
                "Waiting for monitor selection…"
            } else {
                "Starting stream…"
            },
            false,
        );
        let panel = self.clone();
        glib::spawn_future_local(async move { panel.follow(child).await });
        Ok(())
    }

    async fn follow(&self, child: gio::Subprocess) {
        let output =
            gio::DataInputStream::new(&child.stdout_pipe().expect("requested STDOUT_PIPE"));
        let mut last_message = String::new();
        loop {
            match output.read_line_utf8_future(glib::Priority::DEFAULT).await {
                Ok(Some(line)) => {
                    if let Some((url, wildcard)) = session::viewer_url(&line) {
                        if !self.stopping.get() {
                            self.message(
                                if wildcard {
                                    "Streaming · URL for this machine"
                                } else {
                                    "Streaming"
                                },
                                false,
                            );
                            self.status.add_css_class("live");
                            self.url.set_text(&url);
                            self.link.set_visible(true);
                        }
                    } else if let Some(text) = line.strip_prefix("RTSP stats ") {
                        if self.link.is_visible() && !self.stopping.get() {
                            self.monitor.summary.set_text(text);
                        }
                    } else if let Some(text) = line.strip_prefix("RTSP monitor ") {
                        if !self.stopping.get() {
                            self.monitor.update(text);
                        }
                    } else if let Some(text) = line.strip_prefix("RTSP clients ") {
                        if !self.stopping.get() {
                            self.monitor.clients.set_text(&text.replace('\t', "\n"));
                        }
                    } else if !line.trim().is_empty() {
                        last_message = line.trim().chars().take(500).collect();
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    last_message = err.to_string();
                    child.force_exit();
                    break;
                }
            }
        }
        let finished = child.wait_future().await;
        self.child.take();
        self.link.set_visible(false);
        self.monitor.clear();
        self.form.set_inputs_sensitive(true);
        self.action.set_sensitive(true);
        self.action.set_label("Start streaming");
        self.action.remove_css_class("destructive-action");
        self.action.add_css_class("suggested-action");
        if self.stopping.replace(false) || (finished.is_ok() && child.is_successful()) {
            self.message("Stopped", false);
        } else {
            self.message(
                if last_message.is_empty() {
                    "The streaming process exited unexpectedly."
                } else {
                    &last_message
                },
                true,
            );
        }
        if self.closing.get() {
            if let Some(window) = self.window.upgrade() {
                window.close();
            }
        }
    }

    fn stop(&self) {
        let Some(child) = self.child.borrow().clone() else {
            return;
        };
        if self.stopping.replace(true) {
            return;
        }
        self.action.set_sensitive(false);
        self.link.set_visible(false);
        self.monitor.clear();
        self.message("Stopping…", false);
        child.send_signal(libc::SIGTERM);
        glib::timeout_add_local_once(Duration::from_secs(2), move || {
            if child.identifier().is_some() {
                child.force_exit();
            }
        });
    }
}
