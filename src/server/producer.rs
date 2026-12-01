use crate::{
    capture::{Capture, PIPEWIRE_SOURCE_NAME},
    stats::Counters,
};
use gst::{glib, prelude::*};
use gst_rtsp_server::{prelude::*, RTSPMedia};
use gstreamer_app::{AppSink, AppSrc};
use gstreamer_utils::StreamProducer;
use std::{
    os::fd::AsRawFd,
    sync::{Arc, Mutex, OnceLock},
};

/// A single encoder serves all active viewers. Each viewer has its own RTP
/// payloader and starts on an independently decodable access unit.
pub(super) struct Producer {
    pipeline: gst::Pipeline,
    encoded: StreamProducer,
}

impl Producer {
    pub fn new(
        launch: &str,
        capture: &Capture,
        stats: Option<&Arc<Counters>>,
        main_loop: glib::MainLoop,
        failure: Arc<OnceLock<String>>,
    ) -> Result<Self, String> {
        let pipeline = gst::parse::launch(launch)
            .map_err(|e| e.to_string())?
            .downcast::<gst::Pipeline>()
            .map_err(|_| "Missing capture pipeline")?;
        if let Some(remote) = capture.open_remote()? {
            let source = pipeline
                .by_name(PIPEWIRE_SOURCE_NAME)
                .ok_or("Missing PipeWire source")?;
            source.set_property("fd", remote.as_raw_fd());
            source.add_weak_ref_notify(move || drop(remote));
        }
        if let Some(stats) = stats {
            stats.attach(pipeline.upcast_ref())?;
        }
        let sink = pipeline
            .by_name("encoded")
            .and_then(|s| s.downcast::<AppSink>().ok())
            .ok_or("Missing encoder appsink")?;
        let encoded = StreamProducer::from(&sink);
        pipeline
            .bus()
            .ok_or("Missing capture pipeline bus")?
            .set_sync_handler(move |_, message| {
                if let gst::MessageView::Error(error) = message.view() {
                    let _ = failure.set(format!("Capture or encoding failed: {}", error.error()));
                    main_loop.quit();
                }
                gst::BusSyncReply::Drop
            });
        Ok(Self { pipeline, encoded })
    }

    pub fn connect(self: &Arc<Self>, media: &RTSPMedia) -> Result<(), String> {
        let bin = media
            .element()
            .downcast::<gst::Bin>()
            .map_err(|_| "Missing RTSP bin")?;
        let viewer = bin
            .by_name("viewer")
            .and_then(|s| s.downcast::<AppSrc>().ok())
            .ok_or("Missing client video source")?;
        // identity single-segment converts codec timestamps to producer running time.
        // Each RTSP pipeline has a fresh clock origin, even when the encoder is old.
        let pad = bin
            .by_name("timeline")
            .and_then(|e| e.static_pad("src"))
            .ok_or("Missing timeline output")?;
        let first = OnceLock::new();
        pad.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
            if let Some(buffer) = info.buffer_mut() {
                if let Some(pts) = buffer.pts() {
                    let origin = *first.get_or_init(|| buffer.dts().unwrap_or(pts));
                    let buffer = buffer.make_mut();
                    buffer.set_pts(pts.saturating_sub(origin));
                    buffer.set_dts(buffer.dts().map(|t| t.saturating_sub(origin)));
                }
            }
            gst::PadProbeReturn::Ok
        });
        let link = self
            .encoded
            .add_consumer(&viewer)
            .map_err(|e| e.to_string())?;
        let lifetime = Mutex::new(Some((link, self.clone())));
        media.connect_unprepared(move |_| {
            lifetime.lock().unwrap().take();
        });
        self.pipeline
            .set_state(gst::State::Playing)
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

impl Drop for Producer {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}
