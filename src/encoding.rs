use clap::{Args, ValueEnum};
use gst::prelude::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
pub enum VideoCodec {
    #[default]
    H264,
    H265,
}

impl VideoCodec {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::H264 => "h264",
            Self::H265 => "h265",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
pub enum Encoder {
    #[default]
    Cpu,
    Nvidia,
}

impl Encoder {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Nvidia => "nvidia",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Resolution {
    #[default]
    Original,
    FullHd,
    Hd,
    Custom(u32, u32),
}

impl std::str::FromStr for Resolution {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, String> {
        match value.trim() {
            "original" => Ok(Self::Original),
            "1080p" => Ok(Self::FullHd),
            "720p" => Ok(Self::Hd),
            value => {
                let dimensions = value.split_once(['x', 'X', '×']).and_then(|(w, h)| {
                    Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?))
                });
                match dimensions {
                    Some((w,h)) if [w,h].iter().all(|n| (2..=32766).contains(n) && n % 2 == 0) => Ok(Self::Custom(w,h)),
                    _ => Err("Nhập rộng × cao, ví dụ 2560x1080. Mỗi chiều phải là số chẵn từ 2 đến 32766.".into()),
                }
            }
        }
    }
}

impl Resolution {
    fn caps(self) -> String {
        let (w, h) = match self {
            Self::Original => return "width=(int)[2,32766,2],height=(int)[2,32766,2]".into(),
            Self::FullHd => (1920, 1080),
            Self::Hd => (1280, 720),
            Self::Custom(w, h) => (w, h),
        };
        format!("width={w},height={h},pixel-aspect-ratio=1/1")
    }
}

#[derive(Args, Clone, Copy, Default)]
pub struct VideoEncoding {
    /// Độ phân giải đầu ra: original, 1080p, 720p hoặc RỘNGxCAO.
    #[arg(long, default_value = "original")]
    pub resolution: Resolution,
    /// Chuẩn nén video truyền qua RTSP.
    #[arg(long, value_enum, default_value_t)]
    pub codec: VideoCodec,
    /// Mã hóa bằng CPU hoặc GPU NVIDIA có NVENC.
    #[arg(long, value_enum, default_value_t)]
    pub encoder: Encoder,
}

impl VideoEncoding {
    pub fn validate_bitrate(self, bitrate: u32) -> Result<(), String> {
        if self.codec == VideoCodec::H265 && self.encoder == Encoder::Cpu && bitrate > 102_400 {
            return Err("H.265 trên CPU hỗ trợ --bitrate tối đa 102400 kbit/s.".into());
        }
        Ok(())
    }

    pub fn rtp_launch(self, fps: u32, bitrate: u32) -> Result<String, String> {
        let codec = self.codec.as_str();
        let (format, encoder) = match self.encoder {
            Encoder::Cpu => {
                let factory = match self.codec {
                    VideoCodec::H264 => "x264enc",
                    VideoCodec::H265 => "x265enc",
                };
                let encoder = format!(
                    "{factory} tune=zerolatency speed-preset=ultrafast bitrate={bitrate} key-int-max={fps}"
                );
                ("I420", encoder)
            }
            Encoder::Nvidia => {
                // GStreamer 1.22–1.24 exposes the newer preset API separately
                // under nvcuda*, alongside the legacy nv* encoders.
                let cuda_factory = format!("nvcuda{codec}enc");
                let (factory, options) = if gst::ElementFactory::find(&cuda_factory).is_some() {
                    (cuda_factory, "zero-reorder-delay=true rate-control=cbr")
                } else {
                    (format!("nv{codec}enc"), "zerolatency=true rc-mode=cbr")
                };
                let encoder = format!("{factory} {options} bitrate={bitrate} gop-size={fps}");
                probe_nvenc(&encoder, fps).map_err(|cause| {
                    format!(
                        "Không thể mã hóa {codec} bằng NVIDIA NVENC ({factory}): {cause}. Kiểm tra GPU, driver NVIDIA và plugin nvcodec."
                    )
                })?;
                ("NV12", encoder)
            }
        };
        // GStreamer 1.20 inserts SPS/PPS before every IDR slice at -1.
        // Limit reinsertion to once per second so a multi-slice frame stays intact.
        let config_interval = match self.codec {
            VideoCodec::H264 => 1,
            VideoCodec::H265 => -1,
        };
        let dimensions = self.resolution.caps();
        Ok(format!(
            "video/x-raw,format={format},{dimensions} \
             ! {encoder} name=encoder ! rtp{codec}pay name=pay0 pt=96 config-interval={config_interval}"
        ))
    }
}

// A registered encoder can still fail to open a session with the installed
// driver. Encode one synthetic frame before advertising the RTSP listener.
fn probe_nvenc(encoder: &str, fps: u32) -> Result<(), String> {
    let probe = gst::parse::launch(&format!(
        "videotestsrc num-buffers=1 pattern=black \
         ! video/x-raw,format=NV12,width=320,height=240,framerate={fps}/1 \
         ! {encoder} ! fakesink sync=false"
    ))
    .map_err(|err| err.to_string())?;
    let bus = probe.bus().ok_or("Thiếu bus GStreamer")?;
    let started = probe.set_state(gst::State::Playing).is_ok();
    let timeout = gst::ClockTime::from_seconds(if started { 5 } else { 0 });
    let message =
        bus.timed_pop_filtered(timeout, &[gst::MessageType::Error, gst::MessageType::Eos]);
    let _ = probe.set_state(gst::State::Null);
    match message.as_ref().map(|msg| msg.view()) {
        Some(gst::MessageView::Eos(_)) => Ok(()),
        Some(gst::MessageView::Error(err)) => {
            let message = err.error();
            match err.debug().as_deref().and_then(|text| text.lines().last()) {
                Some(detail) => Err(format!("{message} ({detail})")),
                None => Err(message.to_string()),
            }
        }
        _ if !started => Err("Không khởi động được bộ mã hóa".into()),
        _ => Err("Hết thời gian chờ bộ mã hóa".into()),
    }
}
