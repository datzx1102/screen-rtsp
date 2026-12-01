use gst::{glib, glib::translate::ToGlibPtr};
use gst_rtsp_server::{prelude::*, RTSPMedia, RTSPServer};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Counters {
    frames: AtomicU64,
    bytes: AtomicU64,
    dropped: AtomicU64,
}

impl Counters {
    pub fn attach(self: &Arc<Self>, media: &RTSPMedia) -> Result<(), String> {
        let bin = media
            .element()
            .downcast::<gst::Bin>()
            .map_err(|_| "Thiếu bin RTSP")?;
        let output = bin
            .by_name("encoder")
            .and_then(|encoder| encoder.static_pad("src"))
            .ok_or("Thiếu đầu ra encoder")?;
        let stats = self.clone();
        output.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
            if let Some(buffer) = info.buffer() {
                stats.frames.fetch_add(1, Relaxed);
                stats.bytes.fetch_add(buffer.size() as u64, Relaxed);
            }
            gst::PadProbeReturn::Ok
        });
        let queue = bin
            .by_name("capture_queue")
            .ok_or("Thiếu hàng đợi capture")?;
        let input = queue.static_pad("sink").ok_or("Thiếu đầu vào hàng đợi")?;
        let output = queue.static_pad("src").ok_or("Thiếu đầu ra hàng đợi")?;
        // Raw-video buffer offsets count frames. Number each input so that
        // a full-queue notification racing a dequeue cannot overcount drops.
        let sequence = AtomicU64::new(0);
        input.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
            if let Some(buffer) = info.buffer_mut() {
                let index = sequence.fetch_add(1, Relaxed);
                let buffer = buffer.make_mut();
                buffer.set_offset(index);
                buffer.set_offset_end(index + 1);
            }
            gst::PadProbeReturn::Ok
        });
        let stats = self.clone();
        let expected = AtomicU64::new(0);
        output.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
            if let Some(buffer) = info.buffer() {
                let index = buffer.offset();
                let previous = expected.swap(index + 1, Relaxed);
                stats
                    .dropped
                    .fetch_add(index.saturating_sub(previous), Relaxed);
            }
            gst::PadProbeReturn::Ok
        });
        Ok(())
    }

    pub fn report(self: Arc<Self>, server: RTSPServer) -> glib::SourceId {
        let mut last = Instant::now();
        glib::timeout_add_local(Duration::from_secs(1), move || {
            let now = Instant::now();
            let seconds = (now - last).as_secs_f64();
            last = now;
            let frames = self.frames.swap(0, Relaxed);
            let bytes = self.bytes.swap(0, Relaxed);
            let clients = server
                .client_filter(None)
                .iter()
                .filter(|client| {
                    client.session_filter(None).iter().any(|session| {
                        session.filter(None).iter().any(|media| {
                            // gst-rtsp-server 0.22 omits the safe getter for RTSPState.
                            // The owned session-media reference remains alive across the call.
                            (unsafe {
                                gst_rtsp_server::ffi::gst_rtsp_session_media_get_rtsp_state(
                                    media.to_glib_none().0,
                                )
                            }) == gst_rtsp_server::gst_rtsp::ffi::GST_RTSP_STATE_PLAYING
                        })
                    })
                })
                .count();
            println!(
                "RTSP stats {clients} client · {:.1} FPS · {:.0} kbit/s · {} khung bị bỏ",
                frames as f64 / seconds,
                bytes as f64 * 0.008 / seconds,
                self.dropped.load(Relaxed)
            );
            glib::ControlFlow::Continue
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_consumer_accounts_for_every_input_frame() {
        gst::init().unwrap();
        let pipeline = gst::parse::launch(
            "fakesrc num-buffers=100 sizetype=fixed sizemax=32 \
             ! queue name=capture_queue leaky=downstream max-size-buffers=2 \
             ! identity name=encoder sleep-time=20000 ! fakesink sync=false",
        )
        .unwrap()
        .downcast::<gst::Pipeline>()
        .unwrap();
        let stats = Arc::new(Counters::default());
        let media = RTSPMedia::new(pipeline.clone());
        stats.attach(&media).unwrap();
        pipeline.set_state(gst::State::Playing).unwrap();
        let end = pipeline
            .bus()
            .unwrap()
            .timed_pop_filtered(
                gst::ClockTime::from_seconds(5),
                &[gst::MessageType::Eos, gst::MessageType::Error],
            )
            .unwrap();
        pipeline.set_state(gst::State::Null).unwrap();
        assert_eq!(end.type_(), gst::MessageType::Eos);
        let frames = stats.frames.load(Relaxed);
        let dropped = stats.dropped.load(Relaxed);
        assert!(dropped > 0 && frames > 0);
        assert_eq!(frames + dropped, 100);
        assert_eq!(stats.bytes.load(Relaxed), frames * 32);
    }
}
