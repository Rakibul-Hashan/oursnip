//! What this computer can do: the version and edition of Windows and the parts
//! that OurSnip needs from it. Shown under "About", and asked before a recording,
//! so that people get a reason instead of a code.

use serde::Serialize;

/// Facts about the computer, kept apart from the conclusions so those can be tested.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// "Windows 11 Pro 24H2"; empty on other systems.
    pub name: String,
    pub build: u32,
    /// The processor is ARM and runs the x64 app in emulation.
    pub arm: bool,
    /// Used over Remote Desktop.
    pub remote: bool,
    /// Media Foundation is there (not in "N" editions without the feature pack).
    pub media: bool,
    /// This build of the app has video recording.
    pub video: bool,
    pub sound: bool,
    /// Version of the WebView2 runtime.
    pub webview: String,
}

/// Windows builds that brought what we use.
const SCREEN_RECORDING: u32 = 18_362; // Windows 10 1903
const HIDE_WINDOWS: u32 = 19_041; // Windows 10 2004
const NO_BORDER: u32 = 22_000; // Windows 11

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Check {
    pub title: &'static str,
    /// "ok", "limited" or "missing".
    pub state: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub name: String,
    pub details: String,
    pub checks: Vec<Check>,
}

pub const NEEDS_MEDIA_PACK: &str = "Video needs Microsoft’s free Media Feature Pack, which this edition of Windows leaves out. \
Install it in Settings, Apps, Optional features, then restart. GIF recording works without it.";
pub const NEEDS_1903: &str = "Video needs Windows 10 version 1903 or newer. GIF recording works here.";

/// Why a video cannot be recorded, or None.
pub fn video_problem(f: &Facts) -> Option<&'static str> {
    if f.build != 0 && f.build < SCREEN_RECORDING {
        Some(NEEDS_1903)
    } else if !f.media {
        Some(NEEDS_MEDIA_PACK)
    } else {
        None
    }
}

pub fn report(f: &Facts) -> Report {
    let check = |title, state, text: &str| Check { title, state, text: text.to_string() };
    let mut checks = vec![check("Screenshots, GIFs and text from the screen", "ok", "Work on this computer.")];
    if f.video {
        checks.push(match video_problem(f) {
            Some(why) => check("Video recording", "missing", why),
            None => check("Video recording", "ok", "Works on this computer."),
        });
        checks.push(if f.build >= HIDE_WINDOWS {
            check("OurSnip’s own windows in recordings", "ok", "Toolbar and outline are left out.")
        } else {
            check(
                "OurSnip’s own windows in recordings",
                "limited",
                "Windows can only leave them out from Windows 10 version 2004. Here the outline is hidden where it would be recorded; collapse or hide the toolbar for a clean picture.",
            )
        });
        checks.push(if f.build >= NO_BORDER {
            check("Yellow border while recording", "ok", "Switched off.")
        } else {
            check("Yellow border while recording", "limited", "Windows 10 draws it on the screen, not in the video. It cannot be switched off.")
        });
        checks.push(if f.sound {
            check("Computer sound", "ok", "A speaker or headphones were found.")
        } else {
            check("Computer sound", "limited", "No speaker or headphones found, so videos have no computer sound.")
        });
    }
    if f.remote {
        checks.push(check("Remote Desktop", "limited", "Recordings show the remote screen and can be less smooth."));
    }
    if f.arm {
        checks.push(check("ARM processor", "limited", "OurSnip runs through Windows’ x64 emulation. Everything works, a little slower."));
    }
    let mut details = vec![];
    if f.build > 0 {
        details.push(format!("build {}", f.build));
    }
    if !f.webview.is_empty() {
        details.push(format!("WebView2 {}", f.webview));
    }
    Report { name: f.name.clone(), details: details.join(", "), checks }
}

/// Windows 11 still calls itself "Windows 10 …" in the registry.
#[cfg_attr(not(windows), allow(dead_code))]
fn product_name(registry: &str, build: u32, version: &str) -> String {
    let name = if build >= NO_BORDER && !registry.contains("Server") {
        registry.replacen("Windows 10", "Windows 11", 1)
    } else {
        registry.to_string()
    };
    format!("{name} {version}").trim().to_string()
}

#[cfg(all(windows, feature = "video-recording"))]
fn read() -> Facts {
    use windows::{
        core::{w, PCWSTR},
        Win32::{
            System::{
                Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
                SystemInformation::{IMAGE_FILE_MACHINE, IMAGE_FILE_MACHINE_ARM64},
                Threading::{GetCurrentProcess, IsWow64Process2},
            },
            UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION},
        },
    };
    let text = |name: PCWSTR| {
        let mut buf = [0u16; 128];
        let mut size = size_of_val(&buf) as u32;
        // SAFETY: the buffer and its size in bytes belong together; the value is terminated.
        let done = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                name,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&raw mut size),
            )
        };
        if done.is_err() {
            return String::new();
        }
        let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    };
    let build = text(w!("CurrentBuildNumber")).parse().unwrap_or(0);
    let version = match text(w!("DisplayVersion")) {
        v if v.is_empty() => text(w!("ReleaseId")), // before 20H2
        v => v,
    };
    let (mut process, mut machine) = (IMAGE_FILE_MACHINE::default(), IMAGE_FILE_MACHINE::default());
    // SAFETY: writes two values.
    let arm = unsafe { IsWow64Process2(GetCurrentProcess(), &raw mut process, Some(&raw mut machine)) }.is_ok()
        && machine == IMAGE_FILE_MACHINE_ARM64;
    Facts {
        name: product_name(&text(w!("ProductName")), build, &version),
        build,
        arm,
        // SAFETY: no arguments to get wrong.
        remote: unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0,
        media: oursnip_media::available(),
        video: true,
        sound: crate::video_rec::has_speaker(),
        webview: tauri::webview_version().unwrap_or_default(),
    }
}

#[cfg(not(all(windows, feature = "video-recording")))]
fn read() -> Facts {
    Facts { name: std::env::consts::OS.to_string(), webview: tauri::webview_version().unwrap_or_default(), ..Facts::default() }
}

/// Before a video starts.
pub fn check_video() -> Result<(), String> {
    video_problem(&read()).map_or(Ok(()), |why| Err(why.into()))
}

#[tauri::command]
pub async fn system_report() -> Report {
    report(&read())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(build: u32) -> Facts {
        Facts { name: "Windows".into(), build, media: true, video: true, sound: true, ..Facts::default() }
    }

    fn state(f: &Facts, title: &str) -> &'static str {
        report(f).checks.iter().find(|c| c.title.contains(title)).map_or("-", |c| c.state)
    }

    #[test]
    fn every_windows_gets_the_right_answer() {
        // (build, video, own windows left out, border)
        for (build, video, own, border) in [
            (17_763, "missing", "limited", "limited"), // 1809, LTSC 2019
            (18_363, "ok", "limited", "limited"),      // 1909
            (19_045, "ok", "ok", "limited"),           // 22H2
            (22_000, "ok", "ok", "ok"),                // Windows 11
            (26_100, "ok", "ok", "ok"),                // Windows 11 24H2
        ] {
            let f = pc(build);
            assert_eq!(
                (state(&f, "Video"), state(&f, "own windows"), state(&f, "border")),
                (video, own, border),
                "build {build}"
            );
        }
    }

    #[test]
    fn n_editions_are_told_what_to_install() {
        let f = Facts { media: false, ..pc(22_631) };
        assert_eq!(video_problem(&f), Some(NEEDS_MEDIA_PACK));
        assert_eq!(state(&f, "Screenshots"), "ok");
    }

    #[test]
    fn windows_11_gets_its_own_name() {
        assert_eq!(product_name("Windows 10 Pro", 26_100, "24H2"), "Windows 11 Pro 24H2");
        assert_eq!(product_name("Windows 10 Home N", 19_045, "22H2"), "Windows 10 Home N 22H2");
        assert_eq!(product_name("Windows Server 2022 Standard", 20_348, "21H2"), "Windows Server 2022 Standard 21H2");
        assert_eq!(product_name("Windows Server 2025 Standard", 26_100, "24H2"), "Windows Server 2025 Standard 24H2");
    }
}
