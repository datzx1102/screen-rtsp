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
                    _ => Err("Enter WIDTHxHEIGHT, for example 2560x1080. Both dimensions must be even numbers from 2 to 32766.".into()),
                }
            }
        }
    }
}

impl Resolution {
    fn dimensions(self) -> Option<(u32, u32)> {
        match self {
            Self::Original => None,
            Self::FullHd => Some((1920, 1080)),
            Self::Hd => Some((1280, 720)),
            Self::Custom(w, h) => Some((w, h)),
        }
    }

    fn caps(self) -> String {
        let Some((w, h)) = self.dimensions() else {
            return "width=(int)[2,32766,2],height=(int)[2,32766,2]".into();
        };
        format!("width={w},height={h},pixel-aspect-ratio=1/1")
    }
}

#[derive(Args, Clone, Copy, Default)]
pub struct VideoEncoding {
    /// Output resolution: original, 1080p, 720p or WIDTHxHEIGHT (even dimensions, 2–32766).
    #[arg(long, default_value = "original")]
    pub resolution: Resolution,
    /// Video codec to stream over RTSP.
    #[arg(long, value_enum, default_value_t)]
    pub codec: VideoCodec,
    /// Encode on the CPU or an NVIDIA GPU with NVENC.
    #[arg(long, value_enum, default_value_t)]
    pub encoder: Encoder,
    /// Force limited CPU threads even for H.265 or high loads. May drop frames.
    #[arg(long)]
    pub low_cpu: bool,
}

impl VideoEncoding {
    pub fn validate(self, bitrate: u32) -> Result<(), String> {
        if self.low_cpu && self.encoder != Encoder::Cpu {
            return Err("--low-cpu requires --encoder cpu.".into());
        }
        if self.codec == VideoCodec::H265 && self.encoder == Encoder::Cpu && bitrate > 102_400 {
            return Err("H.265 on CPU supports a maximum bitrate of 102400 kbit/s.".into());
        }
        Ok(())
    }

    pub fn encoder_launch(
        self,
        fps: u32,
        bitrate: u32,
        x11_size: Option<(u32, u32)>,
    ) -> Result<String, String> {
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
                // A single x264 worker saves CPU on desktop video at up to 1080p30.
                // Leave larger or unknown workloads to the encoder's thread selection.
                let size = self.resolution.dimensions().or(x11_size);
                let single_thread = self.codec == VideoCodec::H264
                    && fps <= 30
                    && size.is_some_and(|(w, h)| w.max(h) <= 1920 && w.min(h) <= 1080);
                let encoder = match (self.codec, self.low_cpu || single_thread) {
                    (VideoCodec::H264, false) => encoder,
                    (VideoCodec::H264, true) => format!("{encoder} threads=1"),
                    (VideoCodec::H265, false) => format!("{encoder} option-string=open-gop=0"),
                    (VideoCodec::H265, true) => {
                        // x265 uses a pool for parallel processing of CTU rows.
                        let workers =
                            std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
                        format!("{encoder} option-string=open-gop=0:pools={workers}")
                    }
                };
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
                // Prefer X11's native BGRx layout. Older plugins may only
                // accept BGRA or NV12. PipeWire keeps the NV12 path.
                let format = if x11_size.is_some() && probe_nvenc(&encoder, fps, "BGRx").is_ok() {
                    "BGRx"
                } else if x11_size.is_some() && probe_nvenc(&encoder, fps, "BGRA").is_ok() {
                    "BGRA"
                } else {
                    probe_nvenc(&encoder, fps, "NV12").map_err(|cause| {
                        format!(
                            "Cannot encode {codec} with NVIDIA NVENC ({factory}): {cause}. \
                             Check the GPU, NVIDIA driver and nvcodec plugin."
                        )
                    })?;
                    "NV12"
                };
                (format, encoder)
            }
        };
        let dimensions = self.resolution.caps();
        Ok(format!(
            "video/x-raw,format={format},{dimensions} ! {encoder} name=encoder \
             ! {codec}parse config-interval=-1 ! video/x-{codec},stream-format=byte-stream,alignment=au"
        ))
    }
}

// A registered encoder can still fail to open a session with the installed
// driver. Encode one synthetic frame before advertising the RTSP listener.
fn probe_nvenc(encoder: &str, fps: u32, format: &str) -> Result<(), String> {
    let probe = gst::parse::launch(&format!(
        "videotestsrc num-buffers=1 pattern=black \
         ! video/x-raw,format={format},width=320,height=240,framerate={fps}/1 \
         ! {encoder} ! fakesink sync=false"
    ))
    .map_err(|err| err.to_string())?;
    let bus = probe.bus().ok_or("Missing GStreamer bus")?;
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
        _ if !started => Err("Could not start the encoder".into()),
        _ => Err("Timed out waiting for the encoder".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolution_supports_presets_portrait_ultrawide_and_even_boundaries() {
        for (input, expected) in [
            ("original", Resolution::Original),
            ("1080p", Resolution::FullHd),
            ("720p", Resolution::Hd),
            (" 1080 × 1920 ", Resolution::Custom(1080, 1920)),
            ("3440X1440", Resolution::Custom(3440, 1440)),
            ("2x32766", Resolution::Custom(2, 32766)),
        ] {
            assert_eq!(input.parse::<Resolution>(), Ok(expected));
        }
        for input in ["0x2", "7x8", "8x5", "32768x2", "2x", "4x4x4", "-2x4"] {
            assert!(input.parse::<Resolution>().is_err(), "{input}");
        }
    }

    #[test]
    fn automatic_x264_limit_uses_output_size_and_frame_rate() {
        use Resolution::*;
        for (resolution, input, fps, expected) in [
            (Original, Some((1920, 1080)), 30, true),
            (Original, Some((1080, 1920)), 30, true),
            (Original, Some((2560, 1080)), 30, false),
            (Original, None, 30, false),
            (FullHd, Some((3840, 2160)), 30, true),
            (Hd, None, 30, true),
            (FullHd, None, 31, false),
            (Custom(880, 312), None, 15, true),
            (Custom(1080, 1922), Some((640, 480)), 30, false),
        ] {
            let config = VideoEncoding {
                resolution,
                ..Default::default()
            };
            let launch = config.encoder_launch(fps, 4000, input).unwrap();
            assert_eq!(
                launch.contains("threads=1"),
                expected,
                "{resolution:?} {input:?} {fps}"
            );
        }
        let hevc = VideoEncoding {
            codec: VideoCodec::H265,
            ..Default::default()
        };
        let launch = hevc.encoder_launch(30, 4000, Some((1920, 1080))).unwrap();
        assert!(launch.contains("open-gop=0") && !launch.contains("pools="));
    }

    #[test]
    fn low_cpu_limits_parallelism_and_keeps_closed_hevc_gops() {
        for codec in [VideoCodec::H264, VideoCodec::H265] {
            let mut config = VideoEncoding {
                codec,
                ..Default::default()
            };
            let standard = config.encoder_launch(60, 4000, Some((1920, 1080))).unwrap();
            assert!(!standard.contains("threads=") && !standard.contains("pools="));
            config.low_cpu = true;
            let limited = config.encoder_launch(60, 4000, Some((1920, 1080))).unwrap();
            let option = match codec {
                VideoCodec::H264 => "threads=1",
                VideoCodec::H265 => "open-gop=0:pools=",
            };
            assert!(limited.contains(option));
        }
    }

    #[test]
    fn upper_bitrate_limit_is_specific_to_x265() {
        for codec in [VideoCodec::H264, VideoCodec::H265] {
            for encoder in [Encoder::Cpu, Encoder::Nvidia] {
                let encoding = VideoEncoding {
                    codec,
                    encoder,
                    ..Default::default()
                };
                assert!(encoding.validate(102_400).is_ok());
                assert_eq!(
                    encoding.validate(102_401).is_err(),
                    codec == VideoCodec::H265 && encoder == Encoder::Cpu
                );
            }
        }
    }
}
