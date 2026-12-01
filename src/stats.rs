mod clients;
mod system;
use gst::glib;
use gst_rtsp_server::{prelude::*, RTSPServer};
use std::collections::BTreeMap;
use std::{
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Counters {
    frames: AtomicU64,
    bytes: AtomicU64,
    dropped: AtomicU64,
    delay: Mutex<(u64, u64)>,
    queue: Mutex<glib::WeakRef<gst::Element>>,
    encoder: Mutex<glib::WeakRef<gst::Element>>,
}

fn running_time(pad: &gst::Pad, info: &gst::PadProbeInfo) -> Option<gst::ClockTime> {
    let pts = info.buffer()?.pts()?;
    pad.sticky_event::<gst::event::Segment>(0)?
        .segment()
        .downcast_ref::<gst::ClockTime>()?
        .to_running_time(pts)
}

impl Counters {
    pub fn attach(self: &Arc<Self>, bin: &gst::Bin) -> Result<(), String> {
        let encoder = bin.by_name("encoder").ok_or("Missing encoder")?;
        *self.encoder.lock().unwrap() = encoder.downgrade();
        let input = encoder
            .static_pad("sink")
            .ok_or("Missing encoder input pad")?;
        let output = encoder
            .static_pad("src")
            .ok_or("Missing encoder output pad")?;
        let pending = Arc::new(Mutex::new(BTreeMap::new()));
        let starts = pending.clone();
        input.add_probe(gst::PadProbeType::BUFFER, move |pad, info| {
            if let Some(time) = running_time(pad, info) {
                let mut starts = starts.lock().unwrap();
                if starts.len() >= 256 {
                    starts.pop_first();
                }
                starts.insert(time, Instant::now());
            }
            gst::PadProbeReturn::Ok
        });
        let stats = self.clone();
        output.add_probe(gst::PadProbeType::BUFFER, move |pad, info| {
            if let Some(start) =
                running_time(pad, info).and_then(|t| pending.lock().unwrap().remove(&t))
            {
                let mut delay = stats.delay.lock().unwrap();
                delay.0 += start.elapsed().as_micros() as u64;
                delay.1 += 1;
            }
            if let Some(buffer) = info.buffer() {
                stats.frames.fetch_add(1, Relaxed);
                stats.bytes.fetch_add(buffer.size() as u64, Relaxed);
            }
            gst::PadProbeReturn::Ok
        });
        let queue = bin
            .by_name("capture_queue")
            .ok_or("Missing capture queue")?;
        *self.queue.lock().unwrap() = queue.downgrade();
        let input = queue
            .static_pad("sink")
            .ok_or("Missing capture queue input pad")?;
        let output = queue
            .static_pad("src")
            .ok_or("Missing capture queue output pad")?;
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
        let started = Instant::now();
        let mut last = started;
        let mut cpu = system::ProcessCpu::new();
        let gpu = system::gpu_load();
        let mut peers = clients::Clients::new(&server);
        glib::timeout_add_local(Duration::from_secs(1), move || {
            let now = Instant::now();
            let elapsed = now - last;
            let seconds = elapsed.as_secs_f64();
            last = now;
            let frames = self.frames.swap(0, Relaxed);
            let bytes = self.bytes.swap(0, Relaxed);
            let (clients, sent, rows) = peers.sample();
            let load = cpu
                .sample(elapsed)
                .map(|percent| format!("{percent:.1}%"))
                .unwrap_or_else(|| "—".into());
            let dims = self
                .encoder
                .lock()
                .unwrap()
                .upgrade()
                .and_then(|e| e.static_pad("src")?.current_caps())
                .and_then(|caps| {
                    let s = caps.structure(0)?;
                    Some(format!(
                        "{} × {}",
                        s.get::<i32>("width").ok()?,
                        s.get::<i32>("height").ok()?
                    ))
                })
                .unwrap_or_else(|| "—".into());
            let queue = self
                .queue
                .lock()
                .unwrap()
                .upgrade()
                .map(|q| {
                    format!(
                        "{} / {} frames",
                        q.property::<u32>("current-level-buffers"),
                        q.property::<u32>("max-size-buffers")
                    )
                })
                .unwrap_or_else(|| "—".into());
            let (us, n) = std::mem::take(&mut *self.delay.lock().unwrap());
            let delay = if n > 0 {
                format!("{:.2} ms", us as f64 / n as f64 / 1000.0)
            } else {
                "—".into()
            };
            println!("RTSP monitor Output size: {dims}\tUptime: {} s\tTotal send rate: {:.1} kbit/s\tProcess CPU: {load}\tNVENC: {}\tEncoding latency: {delay}\tCapture queue: {queue}",started.elapsed().as_secs(),sent as f64 * 0.008/seconds, gpu.lock().unwrap());
            println!(
                "RTSP clients {}",
                if rows.is_empty() {
                    "No clients connected".into()
                } else {
                    rows.join("\t")
                }
            );
            println!(
                "RTSP stats Viewers: {clients} · {:.1} FPS · {:.0} kbit/s · Dropped frames: {}",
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
        stats.attach(pipeline.upcast_ref()).unwrap();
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
