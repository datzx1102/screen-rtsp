mod capture;
mod encoding;
mod gui;
mod server;
mod stats;

use clap::{Parser, Subcommand};
use encoding::VideoEncoding;
use std::{net::IpAddr, process::ExitCode};

const DEFAULT_BIND: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 8554;
const DEFAULT_FPS: u32 = 30;
const DEFAULT_BITRATE: u32 = 4000;

#[derive(Parser)]
#[command(
    version,
    about = "Chia sẻ một màn hình Ubuntu Desktop qua RTSP với H.264 hoặc H.265"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    /// Mở cửa sổ chọn màn hình và điều khiển luồng (mặc định).
    Gui,
    /// Liệt kê màn hình X11 hoặc cách mở bộ chọn màn hình Wayland.
    List,
    /// Chọn màn hình và mở RTSP server tại đường dẫn /screen.
    Serve {
        /// Tên màn hình từ lệnh list (X11).
        #[arg(long, value_name = "TÊN")]
        monitor: Option<String>,
        /// Địa chỉ IP lắng nghe.
        #[arg(long, default_value = DEFAULT_BIND)]
        bind: IpAddr,
        /// Cổng RTSP (1–65535).
        #[arg(long, default_value_t = DEFAULT_PORT, value_parser = clap::value_parser!(u16).range(1..))]
        port: u16,
        /// Số khung hình mỗi giây (1–120).
        #[arg(long, default_value_t = DEFAULT_FPS, value_parser = clap::value_parser!(u32).range(1..=120))]
        fps: u32,
        /// Bitrate video mục tiêu, tính bằng kbit/s.
        #[arg(long = "bitrate", default_value_t = DEFAULT_BITRATE, value_parser = clap::value_parser!(u32).range(1..=2048000))]
        bitrate_kbps: u32,
        /// In thống kê luồng, hệ thống và từng client RTSP mỗi giây (như tab Giám sát).
        #[arg(long, visible_alias = "stat")]
        stats: bool,
        #[command(flatten)]
        encoding: VideoEncoding,
    },
}

fn run(command: Action) -> Result<(), String> {
    match command {
        Action::Gui => gui::run()?,
        Action::List => println!("{}", capture::list()?),
        Action::Serve {
            monitor,
            bind,
            port,
            fps,
            bitrate_kbps,
            stats,
            encoding,
        } => {
            encoding.validate_bitrate(bitrate_kbps)?;
            let capture = capture::select(monitor.as_deref())?;
            server::serve(capture, bind, port, fps, bitrate_kbps, encoding, stats)?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse().command.unwrap_or(Action::Gui)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encoding::{Encoder, Resolution, VideoCodec};

    #[test]
    fn serve_defaults_match_the_desktop_settings() {
        let cli = Cli::try_parse_from(["screen-rtsp", "serve"]).unwrap();
        let Some(Action::Serve {
            bind,
            port,
            fps,
            bitrate_kbps,
            stats,
            encoding,
            monitor,
        }) = cli.command
        else {
            panic!("expected serve")
        };
        assert_eq!(bind.to_string(), "127.0.0.1");
        assert_eq!((port, fps, bitrate_kbps), (8554, 30, 4000));
        assert!(!stats && monitor.is_none());
        assert_eq!(encoding.codec, VideoCodec::H264);
        assert_eq!(encoding.encoder, Encoder::Cpu);
        assert_eq!(encoding.resolution, Resolution::Original);
    }

    #[test]
    fn cli_rejects_invalid_network_encoding_and_rate_options() {
        for (flag, value) in [
            ("--bind", "localhost?"),
            ("--port", "65536"),
            ("--fps", "0"),
            ("--fps", "121"),
            ("--bitrate", "0"),
            ("--bitrate", "2048001"),
            ("--codec", "bad"),
            ("--encoder", "bad"),
            ("--resolution", "881x312"),
        ] {
            assert!(
                Cli::try_parse_from(["app", "serve", flag, value]).is_err(),
                "{flag} {value}"
            );
        }
        let cli = Cli::try_parse_from([
            "app", "serve", "--bind", "::1", "--port", "65535", "--fps", "120", "--stat",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Some(Action::Serve {
                stats: true,
                port: 65535,
                fps: 120,
                ..
            })
        ));
    }
}
