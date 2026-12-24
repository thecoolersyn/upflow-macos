use super::{Encoder, Pass};
use crate::{
    acceleration::{download_format, GpuEncoder},
    media::{null_device, AAC_BITRATE_KBPS, LOCAL_FORMATS},
    process,
};
use std::path::Path;
use tokio::process::Command;

impl Encoder<'_> {
    pub(super) fn command(
        &self,
        pass: Pass,
        decoder: Option<&str>,
        passlog: &Path,
        output: &Path,
    ) -> Command {
        let media = self.media;
        let settings = &self.job.settings;
        let mut command = process::command(&self.job.tools.ffmpeg);
        command.args([
            "-hide_banner",
            "-loglevel",
            "info",
            "-nostdin",
            "-y",
            "-xerror",
            "-nostats",
            "-stats_period",
            "0.25",
            "-progress",
            "pipe:1",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            LOCAL_FORMATS,
            "-noautorotate",
        ]);
        let vaapi_output = matches!(pass, Pass::GpuOutput(encoder) if encoder.uses_vaapi());
        if decoder == Some("vaapi") || vaapi_output {
            // The AppImage's libva defaults to the build distro's DRI directory.
            // Keep explicit driver paths and external FFmpeg installs untouched.
            #[cfg(target_os = "linux")]
            if std::env::var_os("LIBVA_DRIVERS_PATH").is_none()
                && std::env::var_os("APPDIR")
                    .is_some_and(|dir| !dir.is_empty() && self.job.tools.ffmpeg.starts_with(dir))
            {
                command.env(
                    "LIBVA_DRIVERS_PATH",
                    "/usr/lib/x86_64-linux-gnu/dri:/usr/lib64/dri:/usr/lib/dri:/run/opengl-driver/lib/dri",
                );
            }
            // Share a device between the decoder and upload/conversion filters.
            command.args(["-init_hw_device", "vaapi=va", "-filter_hw_device", "va"]);
            if decoder == Some("vaapi") {
                command
                    .arg(format!("-hwaccel_device:{}", media.video_index))
                    .arg("va");
            }
        }
        let hardware_format = decoder.and_then(|_| download_format(media));
        let hardware_frames = {
            #[cfg(windows)]
            {
                decoder == Some("cuda")
                    && matches!(pass, Pass::GpuOutput(GpuEncoder::Nvenc))
                    && hardware_format == Some("nv12")
            }
            #[cfg(target_os = "linux")]
            {
                decoder == Some("cuda")
                    && matches!(pass, Pass::GpuOutput(GpuEncoder::Nvenc))
                    && hardware_format == Some("nv12")
            }
            #[cfg(target_os = "macos")]
            {
                decoder == Some("videotoolbox")
                    && matches!(pass, Pass::GpuOutput(GpuEncoder::VideoToolbox))
                    && hardware_format == Some("nv12")
            }
            #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
            {
                let _ = (decoder, pass, hardware_format);
                false
            }
        };
        if let Some(decoder) = decoder {
            if decoder == "cuda" {
                // FFmpeg allocates extra NVDEC surfaces per frame thread. Auto
                // threading can exceed the driver's 32-surface limit at 4K.
                command
                    .arg(format!("-threads:{}", media.video_index))
                    .arg("1");
            }
            #[cfg(windows)]
            {
                let surface = if decoder == "cuda" { "cuda" } else { "d3d11" };
                command.args([
                    format!("-hwaccel:{}", media.video_index),
                    decoder.to_owned(),
                    format!("-hwaccel_output_format:{}", media.video_index),
                    surface.to_owned(),
                ]);
            }
            #[cfg(target_os = "linux")]
            {
                let surface = match decoder {
                    "cuda" => "cuda",
                    "vaapi" => "vaapi",
                    _ => "d3d11",
                };
                command.args([
                    format!("-hwaccel:{}", media.video_index),
                    decoder.to_owned(),
                    format!("-hwaccel_output_format:{}", media.video_index),
                    surface.to_owned(),
                ]);
            }
            #[cfg(target_os = "macos")]
            {
                command.args([
                    format!("-hwaccel:{}", media.video_index),
                    decoder.to_owned(),
                ]);
                if hardware_frames {
                    command.args([
                        format!("-hwaccel_output_format:{}", media.video_index),
                        "videotoolbox_vld".to_owned(),
                    ]);
                }
            }
            #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
            {
                let _ = decoder;
            }
        }
        command
            .arg("-i")
            .arg(&media.path)
            .args(["-map", &format!("0:{}", media.video_index)]);
        let filter: Option<String> = {
            #[cfg(target_os = "macos")]
            {
                // VideoToolbox frames stay on the GPU for the hardware encoder;
                // software encoders and 10 bit inputs let ffmpeg download them.
                let _ = (vaapi_output, hardware_format);
                None
            }
            #[cfg(not(target_os = "macos"))]
            {
                match (vaapi_output, decoder, hardware_format) {
                    // H.264 High needs 8-bit frames even for 10-bit HEVC or AV1 input.
                    (true, Some("vaapi"), Some("p010le")) => Some("scale_vaapi=format=nv12".into()),
                    (true, Some("vaapi"), _) => None,
                    (true, _, Some(format)) => {
                        Some(format!("hwdownload,format={format},format=nv12,hwupload"))
                    }
                    (true, _, None) => Some("format=nv12,hwupload".into()),
                    (false, _, Some(format)) if !hardware_frames => {
                        Some(format!("hwdownload,format={format}"))
                    }
                    _ => None,
                }
            }
        };
        if let Some(filter) = filter {
            command.args(["-vf", &filter]);
        }
        if !matches!(pass, Pass::Analysis) {
            if let Some(index) = media.audio_index {
                command.args(["-map", &format!("0:{index}")]);
                if media.can_copy_audio {
                    command.args(["-c:a", "copy"]);
                } else {
                    command.args([
                        "-c:a",
                        "aac",
                        "-profile:a",
                        "aac_low",
                        "-ar",
                        "48000",
                        "-ac",
                        "2",
                        "-b:a",
                        &format!("{AAC_BITRATE_KBPS}k"),
                    ]);
                }
            }
        }
        command.args([
            "-map_chapters",
            "-1",
            "-b:v",
            &format!("{}k", settings.video_bitrate_kbps),
            "-fps_mode:v",
            "passthrough",
            "-enc_time_base:v",
            self.time_base,
            "-g",
            "250",
        ]);
        match pass {
            Pass::GpuOutput(encoder) => {
                encoder.configure(&mut command, self.gpu_level, hardware_frames)
            }
            Pass::Analysis | Pass::SoftwareOutput => {
                let number = if matches!(pass, Pass::Analysis) {
                    "1"
                } else {
                    "2"
                };
                command
                    .args(["-c:v", "libx264", "-preset", "faster", "-profile:v", "high"])
                    .args(["-level:v", self.level, "-pix_fmt", "yuv420p"])
                    .args(["-keyint_min", "25", "-sc_threshold", "40", "-refs", "2", "-bf", "3"])
                    .args(["-x264-params", "b-adapt=1:b-pyramid=2:rc-lookahead=20:mbtree=1:aq-mode=1:aq-strength=1.0:psy-rd=1.0,0.0"])
                    .args(["-threads:v", &settings.threads.to_string(), "-pass", number, "-passlogfile"])
                    .arg(passlog);
            }
        }
        if matches!(pass, Pass::Analysis) {
            command.args(["-an", "-f", "null", null_device()]);
        } else {
            let reserve = moov_reserve(media);
            command
                .args(["-moov_size", &reserve.to_string(), "-f", "mp4"])
                .arg(output);
        }
        command
    }
}

// hold the index at the front of the file without a second pass over every media byte
fn moov_reserve(media: &crate::Media) -> u64 {
    let seconds = media.duration.max(0.0);
    let estimated_frames = (seconds * media.max_fps.max(1.0)).ceil() as u64;
    let video_samples = media
        .frames
        .map_or(estimated_frames, |frames| frames.max(estimated_frames));
    let audio_samples = if media.audio_index.is_some() {
        let sample_rate = u64::from(media.sample_rate.unwrap_or(48_000).max(48_000));
        (seconds * sample_rate as f64 / 1024.0).ceil() as u64 + 4
    } else {
        0
    };
    // four byte sizes per sample plus the chunk and timing tables, with headroom
    let needed = (video_samples + audio_samples) * 6 + 512 * 1024;
    needed.clamp(256 * 1024, 512 * 1024 * 1024)
}
