use crate::capture::{Capture, PIPEWIRE_SOURCE_NAME};
use crate::encoding::VideoEncoding;
use gst::glib;
use gst_rtsp_server::prelude::*;
use gst_rtsp_server::{gst_rtsp::RTSPLowerTrans, RTSPMedia, RTSPMediaFactory, RTSPServer};
use std::net::{IpAddr, SocketAddr};
use std::os::fd::AsRawFd;
use std::sync::{Arc, OnceLock};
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
    gst::init().map_err(|e| format!("Không khởi tạo được GStreamer: {e}"))?;
    let capture = Arc::new(capture);
    let output = encoding.rtp_launch(fps, bitrate_kbps)?;
    let launch = format!(
        "( {} ! videorate ! video/x-raw,framerate={fps}/1 \
         ! queue name=capture_queue leaky=downstream max-size-buffers=2 max-size-time=0 max-size-bytes=0 \
         ! videoconvert ! videoscale add-borders=true ! {output} )",
        capture.source_launch()
    );
    // RTSP normally parses the launch description on the first DESCRIBE.
    // Report missing plugins and invalid properties before announcing the URL.
    gst::parse::launch(&launch).map_err(|e| format!("Pipeline GStreamer không hợp lệ: {e}"))?;

    let main_loop = glib::MainLoop::new(None, false);
    let failure = Arc::new(OnceLock::new());
    let factory = RTSPMediaFactory::new();
    factory.set_launch(&launch);
    factory.set_shared(true);
    factory.set_protocols(RTSPLowerTrans::UDP | RTSPLowerTrans::TCP);
    let stats = show_stats.then(|| Arc::new(crate::stats::Counters::default()));
    factory.connect_media_configure({
        let stats = stats.clone();
        let capture = capture.clone();
        let failure = failure.clone();
        let main_loop = main_loop.clone();
        move |_, media| {
            let result = configure_remote(&capture, media).and_then(|()| {
                if let Some(stats) = &stats {
                    stats.attach(media)?;
                }
                Ok(())
            });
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
        .ok_or("GStreamer không cung cấp điểm gắn RTSP")?
        .add_factory("/screen", factory);
    let pool = server.session_pool().ok_or("Không tạo được pool RTSP")?;
    let address = SocketAddr::new(bind, port);
    let listener = server
        .create_source(gst_rtsp_server::gio::Cancellable::NONE)
        .map_err(|e| format!("Không mở được RTSP tại {address}: {e}"))?;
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
                let _ = failure.set("Phiên chia sẻ màn hình đã đóng.".into());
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

fn configure_remote(capture: &Capture, media: &RTSPMedia) -> Result<(), String> {
    if let Some(remote) = capture.open_remote()? {
        let bin = media
            .element()
            .downcast::<gst::Bin>()
            .map_err(|_| "Pipeline RTSP thiếu bin nguồn")?;
        let source = bin
            .by_name(PIPEWIRE_SOURCE_NAME)
            .ok_or("Không tìm thấy nguồn PipeWire trong pipeline RTSP")?;
        source.set_property("fd", remote.as_raw_fd());
        // pipewiresrc borrows this fd, including across state changes.
        source.add_weak_ref_notify(move || drop(remote));
    }
    Ok(())
}
