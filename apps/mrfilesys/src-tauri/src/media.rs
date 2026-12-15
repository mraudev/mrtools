//! Image size and play time of media files, read from the Windows property system (what Explorer
//! shows in its columns).

use rayon::prelude::*;
use serde::Serialize;

#[derive(Serialize, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    /// Pixels, 0 if unknown.
    width: u32,
    height: u32,
    /// 0 if unknown or not a video/audio file.
    duration_ms: u64,
}

#[cfg(windows)]
mod imp {
    use super::Media;
    use std::cell::Cell;
    use windows::core::{GUID, HSTRING};
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::StructuredStorage::{PropVariantToUInt32, PropVariantToUInt64};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreFromParsingName, GPS_DEFAULT};

    const fn key(data1: u32, pid: u32) -> PROPERTYKEY {
        PROPERTYKEY {
            fmtid: GUID::from_values(data1, 0x4C8B, 0x11D1, [0x8B, 0x70, 0x08, 0x00, 0x36, 0xB1, 0x1A, 0x03]),
            pid,
        }
    }
    const IMAGE_WIDTH: PROPERTYKEY = key(0x6444_048F, 3);
    const IMAGE_HEIGHT: PROPERTYKEY = key(0x6444_048F, 4);
    const VIDEO_WIDTH: PROPERTYKEY = key(0x6444_0491, 3);
    const VIDEO_HEIGHT: PROPERTYKEY = key(0x6444_0491, 4);
    /// In 100 ns steps.
    const DURATION: PROPERTYKEY = key(0x6444_0490, 3);

    thread_local! {
        static COM: Cell<bool> = const { Cell::new(false) };
    }

    pub fn read(path: &str) -> Option<Media> {
        COM.with(|done| {
            if !done.get() {
                // SAFETY: once per thread; a thread already set up differently keeps its setup.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                done.set(true);
            }
        });
        // SAFETY: COM calls on an initialized thread; the store is released when dropped.
        unsafe {
            let store: IPropertyStore = SHGetPropertyStoreFromParsingName(&HSTRING::from(path), None, GPS_DEFAULT).ok()?;
            let u32_of = |key: &PROPERTYKEY| store.GetValue(key).ok().and_then(|v| PropVariantToUInt32(&v).ok()).unwrap_or(0);
            let width = u32_of(&IMAGE_WIDTH).max(u32_of(&VIDEO_WIDTH));
            let height = u32_of(&IMAGE_HEIGHT).max(u32_of(&VIDEO_HEIGHT));
            let ticks = store.GetValue(&DURATION).ok().and_then(|v| PropVariantToUInt64(&v).ok()).unwrap_or(0);
            Some(Media { width, height, duration_ms: ticks / 10_000 })
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn read(_: &str) -> Option<super::Media> {
        None
    }
}

/// For each path: size and play time, `None` if the file cannot be read.
#[tauri::command]
pub async fn media_info(paths: Vec<String>) -> Result<Vec<Option<Media>>, String> {
    tauri::async_runtime::spawn_blocking(move || paths.par_iter().map(|p| imp::read(p)).collect())
        .await
        .map_err(|e| e.to_string())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn reads_the_size_of_an_image() {
        let path = std::env::temp_dir().join(format!("mrfilesys-media-{}.png", std::process::id()));
        let file = std::fs::File::create(&path).unwrap();
        let mut encoder = png::Encoder::new(file, 37, 21);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&vec![0u8; 37 * 21 * 3]).unwrap();
        let media = imp::read(&path.to_string_lossy()).unwrap();
        assert_eq!((media.width, media.height, media.duration_ms), (37, 21, 0));
        std::fs::remove_file(path).unwrap();
    }
}
