mod producer;
use crate::capture::Capture;
use crate::encoding::VideoEncoding;
use gst::glib;
use gst_rtsp_server::prelude::*;
use gst_rtsp_server::{gst_rtsp::RTSPLowerTrans, RTSPMediaFactory, RTSPServer};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

pub fn serve(
    capture: Capture,
    bind: IpAddr,
    port: u16,
    fps: u32,
    bitrate_kbps: u32,
    encoding: VideoEncoding,
    show_stats: bool,
) -> Result<(), String> {
    gst::init().map_err(|e| format!("Could not initialize GStreamer: {e}"))?;
    let capture = Arc::new(capture);
    let output = encoding.encoder_launch(fps, bitrate_kbps, capture.x11_size())?;
    let launch = format!(
        "{} ! videorate ! video/x-raw,framerate={fps}/1 \
         ! queue name=capture_queue leaky=downstream max-size-buffers=2 max-size-time=0 max-size-bytes=0 \
         ! videoconvert ! videoscale add-borders=true ! {output} ! appsink name=encoded sync=false",
        capture.source_launch()
    );
    // RTSP normally parses the launch description on the first DESCRIBE.
    // Report missing plugins and invalid properties before announcing the URL.
    gst::parse::launch(&launch).map_err(|e| format!("Invalid GStreamer pipeline: {e}"))?;

    let main_loop = glib::MainLoop::new(None, false);
    let failure = Arc::new(OnceLock::new());
    let factory = RTSPMediaFactory::new();
    let codec = encoding.codec.as_str();
    // GStreamer 1.20 can insert SPS/PPS between H.264 IDR slices at interval -1.
    let interval = if codec == "h264" { 1 } else { -1 };
    let transport = format!("( appsrc name=viewer ! identity single-segment=true name=timeline ! rtp{codec}pay name=pay0 pt=96 config-interval={interval} )");
    gst::parse::launch(&transport)
        .map_err(|e| format!("Could not create the RTP pipeline: {e}"))?;
    factory.set_launch(&transport);
    factory.set_protocols(RTSPLowerTrans::UDP | RTSPLowerTrans::TCP);
    let stats = show_stats.then(|| Arc::new(crate::stats::Counters::default()));
    factory.connect_media_configure({
        let stats = stats.clone();
        let capture = capture.clone();
        let failure = failure.clone();
        let main_loop = main_loop.clone();
        let active = Mutex::new(Weak::<producer::Producer>::new());
        move |_, media| {
            let result = (|| {
                let mut active = active.lock().unwrap();
                let source = match active.upgrade() {
                    Some(source) => source,
                    None => {
                        let source = Arc::new(producer::Producer::new(
                            &launch,
                            &capture,
                            stats.as_ref(),
                            main_loop.clone(),
                            failure.clone(),
                        )?);
                        *active = Arc::downgrade(&source);
                        source
                    }
                };
                source.connect(media)
            })();
            if let Err(error) = result {
                let _ = failure.set(error);
                main_loop.quit();
            }
        }
    });

    let server = RTSPServer::new();
    server.set_address(&bind.to_string());
    server.set_service(&port.to_string());
    server
        .mount_points()
        .ok_or("Missing RTSP mount points")?
        .add_factory("/screen", factory);
    let pool = server
        .session_pool()
        .ok_or("Could not create the RTSP session pool")?;
    let address = SocketAddr::new(bind, port);
    let listener = server
        .create_source(gst_rtsp_server::gio::Cancellable::NONE)
        .map_err(|e| format!("Could not listen for RTSP at {address}: {e}"))?;
    let listener_id = listener.attach(None);
    let cleanup = pool.create_watch(None, glib::Priority::DEFAULT, |pool| {
        pool.cleanup();
        glib::ControlFlow::Continue
    });
    let cleanup_id = cleanup.attach(None);
    let portal_watch = glib::timeout_add_local(Duration::from_millis(250), {
        let capture = capture.clone();
        let failure = failure.clone();
        let main_loop = main_loop.clone();
        move || {
            if capture.is_closed() {
                let _ = failure.set("The screen sharing session closed.".into());
                main_loop.quit();
            }
            glib::ControlFlow::Continue
        }
    });
    let signals = [libc::SIGINT, libc::SIGTERM].map(|signal| {
        let main_loop = main_loop.clone();
        glib::unix_signal_add_local(signal, move || {
            main_loop.quit();
            glib::ControlFlow::Continue
        })
    });

    println!("RTSP ready rtsp://{address}/screen");
    let monitor = stats.map(|s| s.report(server.clone()));
    main_loop.run();
    if let Some(timer) = monitor {
        timer.remove();
    }
    listener_id.remove();
    for client in server.client_filter(None) {
        client.close();
    }
    cleanup_id.remove();
    portal_watch.remove();
    for signal in signals {
        signal.remove();
    }
    if let Some(error) = failure.get() {
        return Err(error.clone());
    }
    Ok(())
}
