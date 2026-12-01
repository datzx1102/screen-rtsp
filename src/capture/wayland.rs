use std::{os::fd::OwnedFd, pin::Pin, sync::Mutex};

use super::PIPEWIRE_SOURCE_NAME;
use ashpd::{
    desktop::{
        screencast::{CursorMode, PersistMode, Screencast, SourceType},
        ResponseError, Session,
    },
    WindowIdentifier,
};
use futures_lite::{future, Stream, StreamExt};

pub(super) struct Portal {
    proxy: Screencast<'static>,
    session: Session<'static>,
    node: u32,
    closed: Mutex<Pin<Box<dyn Stream<Item = ()> + Send>>>,
}

impl Portal {
    pub(super) async fn select() -> Result<Self, String> {
        let proxy = Screencast::new().await.map_err(portal_error)?;
        let session = proxy.create_session().await.map_err(portal_error)?;
        let closed = session.receive_closed().await.map_err(portal_error)?;
        let modes = proxy.available_cursor_modes().await.map_err(portal_error)?;
        let cursor = [
            CursorMode::Embedded,
            CursorMode::Hidden,
            CursorMode::Metadata,
        ]
        .into_iter()
        .find(|mode| modes.contains(*mode))
        .ok_or("The desktop portal offers no compatible cursor mode.")?;
        proxy
            .select_sources(
                &session,
                cursor,
                SourceType::Monitor.into(),
                false,
                None,
                PersistMode::DoNot,
            )
            .await
            .map_err(portal_error)?
            .response()
            .map_err(portal_error)?;
        let selection = proxy
            .start(&session, &WindowIdentifier::default())
            .await
            .map_err(portal_error)?
            .response()
            .map_err(portal_error)?;
        let [stream] = selection.streams() else {
            return Err("The desktop portal must return exactly one monitor.".into());
        };
        if stream
            .source_type()
            .is_some_and(|kind| kind != SourceType::Monitor)
        {
            return Err("The source returned by the desktop portal is not a monitor.".into());
        }
        Ok(Self {
            proxy,
            session,
            node: stream.pipe_wire_node_id(),
            closed: Mutex::new(Box::pin(closed.map(|_| ()))),
        })
    }

    pub(super) fn source_launch(&self) -> String {
        // The factory replaces the invalid fd with a fresh restricted remote
        // before preparation. An unset fd (-1) connects to the default daemon.
        format!("pipewiresrc name={PIPEWIRE_SOURCE_NAME} path={} fd={} keepalive-time=250 always-copy=true do-timestamp=true", self.node, i32::MAX)
    }

    pub(super) fn open_remote(&self) -> Result<OwnedFd, String> {
        async_io::block_on(self.proxy.open_pipe_wire_remote(&self.session)).map_err(portal_error)
    }

    pub(super) fn is_closed(&self) -> bool {
        let Ok(mut stream) = self.closed.lock() else {
            return true;
        };
        // Poll once on the server's timer. A signal or loss of the D-Bus
        // connection ends sharing, including while the RTSP server is idle.
        future::block_on(future::poll_once(stream.next())).is_some()
    }
}

impl Drop for Portal {
    fn drop(&mut self) {
        let _ = async_io::block_on(self.session.close());
    }
}

fn portal_error(err: ashpd::Error) -> String {
    if matches!(err, ashpd::Error::Response(ResponseError::Cancelled)) {
        "Screen sharing was cancelled in the desktop portal.".into()
    } else {
        format!("The desktop portal could not share the monitor ({err}). Check PipeWire and the ScreenCast portal in your Wayland session.")
    }
}
