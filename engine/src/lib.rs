mod acceleration;
mod checkpoint;
mod encode;
mod level;
mod media;
mod mp4;
mod output;
mod process;
mod progress;
mod settings;
mod timing;

pub use checkpoint::PassCheckpoint;
pub use encode::{convert, convert_with_retry, Conversion};
pub use media::{inspect, FrameSize, Media};
pub use output::{plan_outputs, AudioPatch, Output};
pub use progress::Event;
pub use settings::{Settings, Theme};

use serde::Serialize;
use std::{io, path::PathBuf};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Error {
    pub code: &'static str,
    pub message: &'static str,
    pub detail: String,
}

impl Error {
    pub fn new(code: &'static str, message: &'static str, detail: impl ToString) -> Self {
        Self {
            code,
            message,
            detail: detail.to_string(),
        }
    }

    pub fn io(error: io::Error, code: &'static str, message: &'static str) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull => {
                Self::new("diskFull", "There is not enough disk space.", error)
            }
            io::ErrorKind::PermissionDenied => Self::new(
                "permissionDenied",
                "Access was denied. Check the file or folder permissions.",
                error,
            ),
            _ => Self::new(code, message, error),
        }
    }

    pub fn cancelled() -> Self {
        Self::new("cancelled", "Conversion cancelled.", "")
    }
}

#[derive(Clone)]
pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

impl Tools {
    pub fn locate(settings: &Settings) -> Result<Self, Error> {
        let executable = std::env::current_exe()
            .map_err(|e| Error::io(e, "missingTool", "Could not locate the video tools."))?;
        let executable_directory = executable.parent().expect("executable has a parent");
        let suffix = std::env::consts::EXE_SUFFIX;
        let ffmpeg_name = format!("ffmpeg{suffix}");
        let ffprobe_name = format!("ffprobe{suffix}");
        let directories = || {
            let mut directories = vec![executable_directory.to_owned()];
            #[cfg(target_os = "macos")]
            {
                if let Some(contents) = executable_directory.parent() {
                    directories.push(contents.join("Resources"));
                }
                if let Some(path) = std::env::var_os("PATH") {
                    directories.extend(std::env::split_paths(&path));
                }
                for directory in ["/opt/homebrew/bin", "/usr/local/bin"] {
                    directories.push(PathBuf::from(directory));
                }
            }
            directories
        };

        let (ffmpeg, ffprobe) = if let Some(ffmpeg) = settings.ffmpeg_path.clone() {
            if !is_executable(&ffmpeg) {
                return Err(Error::new(
                    "missingTool",
                    "Choose a valid FFmpeg executable.",
                    ffmpeg.display(),
                ));
            }
            let search = directories();
            let ffprobe = locate_ffprobe(&ffmpeg, &ffprobe_name, &search).ok_or_else(|| {
                Error::new(
                    "missingTool",
                    "FFmpeg or FFprobe is missing. Keep both tools beside upflow.",
                    "",
                )
            })?;
            (ffmpeg, ffprobe)
        } else {
            let search = directories();
            let ffmpeg = search
                .iter()
                .map(|directory| directory.join(&ffmpeg_name))
                .find(|path| is_executable(path))
                .ok_or_else(|| {
                    Error::new(
                        "missingTool",
                        "FFmpeg or FFprobe is missing. Keep both tools beside upflow.",
                        "",
                    )
                })?;
            let ffprobe = locate_ffprobe(&ffmpeg, &ffprobe_name, &search).ok_or_else(|| {
                Error::new(
                    "missingTool",
                    "FFmpeg or FFprobe is missing. Keep both tools beside upflow.",
                    ffmpeg.display(),
                )
            })?;
            (ffmpeg, ffprobe)
        };
        Ok(Self { ffmpeg, ffprobe })
    }
}

fn locate_ffprobe(
    ffmpeg: &std::path::Path,
    name: &str,
    directories: &[PathBuf],
) -> Option<PathBuf> {
    let sibling = ffmpeg.with_file_name(name);
    if is_executable(&sibling) {
        return Some(sibling);
    }
    directories
        .iter()
        .map(|directory| directory.join(name))
        .find(|path| is_executable(path))
}

fn is_executable(path: &std::path::Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}
