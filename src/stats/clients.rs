use gst::glib::{
    self,
    translate::{from_glib_none, ToGlibPtr},
};
use gst_rtsp_server::{gio, gst_rtsp::ffi as rtsp, prelude::*, RTSPClient, RTSPServer, RTSPStream};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    os::fd::{AsRawFd, BorrowedFd, OwnedFd},
    sync::{Arc, Mutex},
    time::Instant,
};

struct Peer {
    client: glib::WeakRef<RTSPClient>,
    socket: OwnedFd,
    address: String,
    since: Instant,
    last_bytes: u64,
}

pub(super) struct Clients {
    peers: Arc<Mutex<Vec<Peer>>>,
    udp_bytes: HashMap<usize, u64>,
}

fn tcp_bytes(socket: &OwnedFd) -> Option<u64> {
    // Linux UAPI struct tcp_info, tcpi_bytes_sent at offset 200.
    let mut info = [0u8; 208];
    let mut len = info.len() as libc::socklen_t;
    let ok = unsafe {
        libc::getsockopt(
            socket.as_raw_fd(),
            libc::IPPROTO_TCP,
            libc::TCP_INFO,
            info.as_mut_ptr().cast(),
            &mut len,
        )
    };
    (ok == 0 && len >= 208).then(|| u64::from_ne_bytes(info[200..208].try_into().unwrap()))
}

fn feedback(stream: &RTSPStream, endpoint: SocketAddr) -> Option<(f64, f64)> {
    let session = stream.rtpsession()?;
    let stats = session.property::<gst::Structure>("stats");
    let sources = stats.get::<glib::ValueArray>("source-stats").ok()?;
    for value in sources.iter() {
        let Ok(source) = value.get::<gst::Structure>() else {
            continue;
        };
        let Ok(addr) = source.get::<String>("rtcp-from") else {
            continue;
        };
        let Some((ip, port)) = addr.rsplit_once(':') else {
            continue;
        };
        if ip.trim_matches(['[', ']']).parse::<IpAddr>().ok() != Some(endpoint.ip())
            || port.parse::<u16>().ok() != Some(endpoint.port())
            || source.get::<bool>("have-rb") != Ok(true)
            || source.get::<u32>("rb-ssrc").ok() != Some(stream.ssrc())
        {
            continue;
        }
        let loss = source.get::<u32>("rb-fractionlost").ok()? as f64 * 100.0 / 256.0;
        // Both supported video payloaders use the 90 kHz RTP clock.
        let jitter = source.get::<u32>("rb-jitter").ok()? as f64 / 90.0;
        return Some((loss, jitter));
    }
    None
}

impl Clients {
    pub fn new(server: &RTSPServer) -> Self {
        let peers = Arc::new(Mutex::new(Vec::new()));
        let list = peers.clone();
        server.connect_client_connected(move |_, client| {
            // The server owns the connection during client-connected. Duplicate the socket descriptor so later samples never borrow a released RTSPConnection.
            let socket: Option<gio::Socket> = unsafe {
                let conn =
                    gst_rtsp_server::ffi::gst_rtsp_client_get_connection(client.to_glib_none().0);
                if conn.is_null() {
                    None
                } else {
                    from_glib_none(rtsp::gst_rtsp_connection_get_write_socket(conn))
                }
            };
            if let Some(socket) = socket {
                let address = socket
                    .remote_address()
                    .ok()
                    .and_then(|s| s.downcast::<gio::InetSocketAddress>().ok())
                    .map(|s| s.address().to_string().to_string())
                    .unwrap_or_else(|| "—".into());
                let Ok(socket) =
                    unsafe { BorrowedFd::borrow_raw(socket.as_raw_fd()) }.try_clone_to_owned()
                else {
                    return;
                };
                let last_bytes = tcp_bytes(&socket).unwrap_or(0);
                list.lock().unwrap().push(Peer {
                    client: client.downgrade(),
                    socket,
                    address,
                    since: Instant::now(),
                    last_bytes,
                });
            }
        });
        Self {
            peers,
            udp_bytes: HashMap::new(),
        }
    }

    pub fn sample(&mut self) -> (usize, u64, Vec<String>) {
        let mut playing = 0;
        let mut sent = 0;
        let mut rows = Vec::new();
        let mut pipelines = HashMap::new();
        self.peers.lock().unwrap().retain_mut(|peer| {
            let Some(client) = peer.client.upgrade() else {
                return false;
            };
            if let Some(bytes) = tcp_bytes(&peer.socket) {
                sent += bytes.saturating_sub(peer.last_bytes);
                peer.last_bytes = bytes;
            }
            let mut watching = false;
            let mut configured = false;
            for session in client.session_filter(None) {
                for media in session.filter(None) {
                    let Some(transport) = media.transport(0) else {
                        continue;
                    };
                    // Owned media and transport references live through these borrowed getters.
                    let state = unsafe {
                        gst_rtsp_server::ffi::gst_rtsp_session_media_get_rtsp_state(
                            media.to_glib_none().0,
                        )
                    };
                    let params = unsafe {
                        gst_rtsp_server::ffi::gst_rtsp_stream_transport_get_transport(
                            transport.to_glib_none().0,
                        )
                        .as_ref()
                    };
                    let Some(params) = params else { continue };
                    let tcp = params.lower_transport == rtsp::GST_RTSP_LOWER_TRANS_TCP;
                    let proto = if tcp { "TCP" } else { "UDP" };
                    let port = if tcp {
                        params.client_port.min
                    } else {
                        params.client_port.max
                    };
                    let metrics = peer
                        .address
                        .parse()
                        .ok()
                        .zip(u16::try_from(port).ok())
                        .and_then(|(ip, port)| {
                            feedback(&transport.stream()?, SocketAddr::new(ip, port))
                        });
                    let quality = metrics
                        .map(|(loss, jitter)| format!("mất {loss:.1}% · jitter {jitter:.1} ms"))
                        .unwrap_or_else(|| "chưa có RTCP".into());
                    let active = state == rtsp::GST_RTSP_STATE_PLAYING;
                    watching |= active;
                    configured = true;
                    let state = if active {
                        "Đang xem"
                    } else {
                        "Sẵn sàng / tạm dừng"
                    };
                    rows.push(format!(
                        "{} · {proto} · {state} · {} s · cổng {port} · {quality}",
                        peer.address,
                        peer.since.elapsed().as_secs()
                    ));
                    if !tcp {
                        if let Some(bin) = media
                            .media()
                            .and_then(|m| m.element().parent())
                            .and_then(|p| p.downcast::<gst::Bin>().ok())
                        {
                            pipelines.insert(bin.as_ptr() as usize, bin);
                        }
                    }
                }
            }
            if !configured {
                rows.push(format!(
                    "{} · RTSP · Đã kết nối · {} s",
                    peer.address,
                    peer.since.elapsed().as_secs()
                ));
            }
            playing += usize::from(watching);
            true
        });
        let mut next = HashMap::new();
        for bin in pipelines.into_values() {
            let _ = bin.iterate_recurse().foreach(|e| {
                if e.factory().is_some_and(|f| f.name() == "multiudpsink") {
                    let bytes = e.property::<u64>("bytes-served");
                    let id = e.as_ptr() as usize;
                    let old = self.udp_bytes.get(&id).copied().unwrap_or(bytes);
                    sent += bytes.saturating_sub(old);
                    next.insert(id, bytes);
                }
            });
        }
        self.udp_bytes = next;
        (playing, sent, rows)
    }
}
