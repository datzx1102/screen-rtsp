use crate::{
    capture,
    encoding::{Encoder, Resolution, VideoCodec},
    DEFAULT_BIND, DEFAULT_BITRATE, DEFAULT_FPS, DEFAULT_PORT,
};
use gtk::{accessible::Property, gio, prelude::*};
use std::{cell::RefCell, net::IpAddr};

const CODECS: [(VideoCodec, &str); 2] = [(VideoCodec::H264, "H.264"), (VideoCodec::H265, "H.265")];
const ENCODERS: [(Encoder, &str); 2] = [(Encoder::Cpu, "CPU"), (Encoder::Nvidia, "NVIDIA NVENC")];

pub(super) struct Form {
    pub grid: gtk::Grid,
    pub refresh: gtk::Button,
    pub wayland: bool,
    picker: gtk::DropDown,
    monitors: RefCell<Vec<capture::Monitor>>,
    bind: gtk::Entry,
    port: gtk::SpinButton,
    codec: gtk::DropDown,
    encoder: gtk::DropDown,
    resolution: gtk::DropDown,
    dimensions: gtk::Entry,
    fps: gtk::SpinButton,
    bitrate: gtk::SpinButton,
}

fn field(name: &str, input: &impl IsA<gtk::Widget>) -> gtk::Box {
    let label = gtk::Label::new(Some(name));
    label.set_halign(gtk::Align::Start);
    label.add_css_class("field-label");
    label.set_mnemonic_widget(Some(input));
    let group = gtk::Box::new(gtk::Orientation::Vertical, 6);
    group.append(&label);
    group.append(input);
    group
}

fn spin(max: u32, step: u32, default: u32) -> gtk::SpinButton {
    let input = gtk::SpinButton::with_range(1.0, f64::from(max), f64::from(step));
    input.set_value(f64::from(default));
    input.set_numeric(true);
    input.set_hexpand(true);
    input
}

fn encoding_picker<T: Default + Eq>(options: &[(T, &str)]) -> gtk::DropDown {
    let labels: Vec<_> = options.iter().map(|(_, label)| *label).collect();
    let picker = gtk::DropDown::from_strings(&labels);
    let default = options
        .iter()
        .position(|(value, _)| *value == T::default())
        .expect("default encoding option must be present");
    picker.set_selected(default as u32);
    picker
}

impl Form {
    pub fn new() -> Self {
        let wayland = capture::wayland_session();
        let grid = gtk::Grid::builder()
            .column_spacing(16)
            .row_spacing(16)
            .column_homogeneous(true)
            .build();
        let picker = gtk::DropDown::from_strings(&[]);
        picker.set_hexpand(true);
        picker.update_property(&[Property::Label("Monitor")]);
        let refresh = gtk::Button::from_icon_name("view-refresh-symbolic");
        refresh.set_tooltip_text(Some("Refresh monitors"));
        refresh.update_property(&[Property::Label("Refresh monitors")]);
        let source = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        if wayland {
            let note = gtk::Label::new(Some(
                "Choose a monitor in the desktop sharing dialog when you start streaming.",
            ));
            note.set_wrap(true);
            note.set_xalign(0.0);
            source.append(&gtk::Image::from_icon_name("video-display-symbolic"));
            source.append(&note);
        } else {
            source.append(&picker);
            source.append(&refresh);
        }
        grid.attach(&field("Monitor", &source), 0, 0, 2, 1);

        let bind = gtk::Entry::builder()
            .text(DEFAULT_BIND)
            .hexpand(true)
            .build();
        bind.set_tooltip_text(Some(
            "Enter this machine's LAN address to allow viewers on your network.",
        ));
        let port = spin(u16::MAX.into(), 1, DEFAULT_PORT.into());
        let codec = encoding_picker(&CODECS);
        let encoder = encoding_picker(&ENCODERS);
        let resolution = gtk::DropDown::from_strings(&["Original", "1080p", "720p", "Custom"]);
        let dimensions = gtk::Entry::builder().placeholder_text("2560x1080").build();
        let custom = field("Width × height (px)", &dimensions);
        custom.set_visible(false);
        resolution.connect_selected_notify({
            let custom = custom.clone();
            move |picker| custom.set_visible(picker.selected() == 3)
        });
        grid.attach(&custom, 1, 4, 1, 1);
        grid.attach(&field("Output resolution", &resolution), 0, 4, 1, 1);
        let fps = spin(120, 1, DEFAULT_FPS);
        let bitrate = spin(2_048_000, 100, DEFAULT_BITRATE);
        grid.attach(&field("IP address", &bind), 0, 1, 1, 1);
        grid.attach(&field("Port", &port), 1, 1, 1, 1);
        grid.attach(&field("Video codec", &codec), 0, 2, 1, 1);
        grid.attach(&field("Encoder", &encoder), 1, 2, 1, 1);
        grid.attach(&field("FPS", &fps), 0, 3, 1, 1);
        grid.attach(&field("Bitrate (kbit/s)", &bitrate), 1, 3, 1, 1);
        Self {
            grid,
            refresh,
            wayland,
            picker,
            monitors: RefCell::default(),
            bind,
            port,
            codec,
            encoder,
            resolution,
            dimensions,
            fps,
            bitrate,
        }
    }

    pub async fn reload(&self) -> Result<(), String> {
        self.refresh.set_sensitive(false);
        let result = gio::spawn_blocking(capture::monitors).await;
        self.refresh.set_sensitive(true);
        let previous = self.selected_name();
        self.monitors.borrow_mut().clear();
        let model = gtk::StringList::new(&[]);
        self.picker.set_model(Some(&model));
        let monitors = result.map_err(|_| "Could not read the X11 monitor list.")??;
        for monitor in &monitors {
            model.append(&format!(
                "{} · {} × {}",
                monitor.name, monitor.width, monitor.height
            ));
        }
        let selected = monitors
            .iter()
            .position(|m| Some(&m.name) == previous.as_ref())
            .unwrap_or(0);
        self.picker.set_selected(selected as u32);
        self.monitors.replace(monitors);
        Ok(())
    }

    pub fn set_inputs_sensitive(&self, sensitive: bool) {
        for picker in [&self.picker, &self.codec, &self.encoder, &self.resolution] {
            picker.set_sensitive(sensitive);
        }
        self.refresh.set_sensitive(sensitive);
        self.bind.set_sensitive(sensitive);
        self.dimensions.set_sensitive(sensitive);
        for spin in [&self.port, &self.fps, &self.bitrate] {
            spin.set_sensitive(sensitive);
        }
    }

    fn selected_name(&self) -> Option<String> {
        self.monitors
            .borrow()
            .get(self.picker.selected() as usize)
            .map(|monitor| monitor.name.clone())
    }

    pub fn serve_args(&self) -> Result<Vec<String>, String> {
        let ip: IpAddr = self.bind.text().trim().parse().map_err(|_| {
            self.bind.grab_focus();
            "Invalid IP address. Enter an IPv4 or IPv6 address assigned to this machine."
        })?;
        // Commit text still being edited when Start is activated by keyboard.
        for spin in [&self.port, &self.fps, &self.bitrate] {
            spin.update();
        }
        let (codec, _) = CODECS
            .get(self.codec.selected() as usize)
            .ok_or("Select a video codec.")?;
        let (encoder, _) = ENCODERS
            .get(self.encoder.selected() as usize)
            .ok_or("Select an encoder.")?;
        let resolution = match self.resolution.selected() {
            0 => "original".into(),
            1 => "1080p".into(),
            2 => "720p".into(),
            _ => {
                let text = self.dimensions.text();
                if !matches!(text.parse::<Resolution>()?, Resolution::Custom(_, _)) {
                    return Err("Enter a resolution such as 2560x1080.".into());
                }
                text.to_string()
            }
        };
        let mut args = vec![
            "serve".into(),
            "--stats".into(),
            "--resolution".into(),
            resolution,
            "--bind".into(),
            ip.to_string(),
            "--port".into(),
            self.port.value_as_int().to_string(),
            "--codec".into(),
            codec.as_str().into(),
            "--encoder".into(),
            encoder.as_str().into(),
            "--fps".into(),
            self.fps.value_as_int().to_string(),
            "--bitrate".into(),
            self.bitrate.value_as_int().to_string(),
        ];
        if !self.wayland {
            let monitor = self.selected_name().ok_or("Select an X11 monitor.")?;
            args.extend(["--monitor".into(), monitor]);
        }
        Ok(args)
    }
}
