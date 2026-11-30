mod capture;
mod server;

use clap::{Parser, Subcommand};
use std::{net::IpAddr, process::ExitCode};

#[derive(Parser)]
#[command(version, about = "Chia sẻ một màn hình Ubuntu Desktop qua RTSP/H.264")]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Liệt kê màn hình X11 hoặc cách mở bộ chọn màn hình Wayland.
    List,
    /// Chọn màn hình và mở RTSP server tại đường dẫn /screen.
    Serve {
        /// Tên màn hình từ lệnh list (X11).
        #[arg(long, value_name = "TÊN")]
        monitor: Option<String>,
        /// Địa chỉ IP lắng nghe.
        #[arg(long, default_value = "127.0.0.1")]
        bind: IpAddr,
        /// Cổng RTSP (1–65535).
        #[arg(long, default_value_t = 8554, value_parser = clap::value_parser!(u16).range(1..))]
        port: u16,
        /// Số khung hình mỗi giây (1–120).
        #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u32).range(1..=120))]
        fps: u32,
        /// Bitrate video mục tiêu, tính bằng kbit/s.
        #[arg(long = "bitrate", default_value_t = 4000, value_parser = clap::value_parser!(u32).range(1..=2048000))]
        bitrate_kbps: u32,
    },
}

fn run(command: Action) -> Result<(), String> {
    match command {
        Action::List => println!("{}", capture::list()?),
        Action::Serve {
            monitor,
            bind,
            port,
            fps,
            bitrate_kbps,
        } => {
            let capture = capture::select(monitor.as_deref())?;
            server::serve(capture, bind, port, fps, bitrate_kbps)?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
