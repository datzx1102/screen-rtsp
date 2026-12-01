use gtk::prelude::*;

const FIELDS: [&str; 7] = [
    "Output size",
    "Uptime",
    "Total send rate",
    "Capture queue",
    "Encoding latency",
    "Process CPU",
    "NVENC",
];

pub struct Monitor {
    pub page: gtk::ScrolledWindow,
    pub summary: gtk::Label,
    pub clients: gtk::Label,
    values: Vec<gtk::Label>,
}

impl Monitor {
    pub fn new() -> Self {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
        content.add_css_class("monitor-panel");
        let summary = gtk::Label::builder()
            .label("Idle")
            .xalign(0.0)
            .wrap(true)
            .build();
        summary.add_css_class("field-label");
        content.append(&summary);
        let grid = gtk::Grid::builder()
            .column_homogeneous(true)
            .column_spacing(16)
            .row_spacing(8)
            .build();
        let mut values = Vec::new();
        for (index, name) in FIELDS.iter().enumerate() {
            let cell = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let caption = gtk::Label::builder().label(*name).xalign(0.0).build();
            caption.add_css_class("dim-label");
            let value = gtk::Label::builder()
                .xalign(0.0)
                .label("—")
                .wrap(true)
                .build();
            if *name == "Process CPU" {
                cell.set_tooltip_text(Some(
                    "CPU used by the streaming process as a share of total system CPU capacity (0–100%).",
                ));
            }
            cell.append(&caption);
            cell.append(&value);
            grid.attach(&cell, (index % 2) as i32, (index / 2) as i32, 1, 1);
            values.push(value);
        }
        content.append(&grid);
        content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let title = gtk::Label::builder()
            .label("RTSP clients")
            .xalign(0.0)
            .build();
        title.add_css_class("field-label");
        content.append(&title);
        let clients = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .selectable(true)
            .label("No clients connected")
            .build();
        content.append(&clients);
        let page = gtk::ScrolledWindow::builder()
            .min_content_height(360)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&content)
            .build();
        Self {
            page,
            summary,
            clients,
            values,
        }
    }

    pub fn update(&self, line: &str) {
        for field in line.split('\t') {
            if let Some((name, value)) = field.split_once(": ") {
                if let Some(index) = FIELDS.iter().position(|key| *key == name) {
                    self.values[index].set_text(value);
                }
            }
        }
    }

    pub fn clear(&self) {
        self.summary.set_text("Idle");
        self.clients.set_text("No clients connected");
        for value in &self.values {
            value.set_text("—");
        }
    }
}
