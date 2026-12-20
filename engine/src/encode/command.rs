use super::{Encoder, Pass};
use crate::{
    acceleration::{download_format, GpuEncoder},
    media::{null_device, LOCAL_FORMATS},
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
        let hardware_format = decoder.and_then(|_| download_format(media));
        let hardware_frames = {
            #[cfg(windows)]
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
            #[cfg(not(any(windows, target_os = "macos")))]
            {
                let _ = (decoder, pass, hardware_format);
                false
            }
        };
        if let Some(decoder) = decoder {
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
            #[cfg(not(any(windows, target_os = "macos")))]
            {
                let _ = decoder;
            }
        }
        command
            .arg("-i")
            .arg(&media.path)
            .args(["-map", &format!("0:{}", media.video_index)]);
        #[cfg(windows)]
        if let Some(format) = hardware_format.filter(|_| !hardware_frames) {
            command
                .arg("-vf")
                .arg(format!("hwdownload,format={format}"));
        }
        #[cfg(target_os = "macos")]
        {
            // VideoToolbox frames stay on the GPU for the hardware encoder;
            // software encoders and 10 bit inputs let ffmpeg download them.
            let _ = hardware_format;
        }
        if !matches!(pass, Pass::Analysis) {
            if let Some(index) = media.audio_index {
                command.args([
                    "-map",
                    &format!("0:{index}"),
                    "-c:a",
                    "aac",
                    "-profile:a",
                    "aac_low",
                    "-b:a",
                    "160k",
                ]);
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
                command.args([
                "-c:v", "libx264", "-preset", "faster",
                "-profile:v", "high", "-level:v", self.level, "-pix_fmt", "yuv420p",
                "-keyint_min", "25", "-sc_threshold", "40", "-refs", "2", "-bf", "3",
                "-x264-params", "b-adapt=1:b-pyramid=2:rc-lookahead=20:mbtree=1:aq-mode=1:aq-strength=1.0:psy-rd=1.0,0.0",
                "-threads:v", &settings.threads.to_string(), "-pass", number, "-passlogfile",
            ]).arg(passlog);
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
