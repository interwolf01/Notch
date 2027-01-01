//! Ayna: kamera yalnızca Ayna sayfası açıkken çalışır. Görüntü kaydedilmez, bir yere gönderilmez.

use crate::sistem::Haber;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::Result;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Capture::Frames::{MediaFrameReader, MediaFrameReaderStartStatus, MediaFrameSourceKind};
use windows::Media::Capture::{MediaCapture, MediaCaptureInitializationSettings, MediaCaptureMemoryPreference, StreamingCaptureMode};
use windows::Storage::Streams::{Buffer, DataReader};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

/// Ön çarpımlı BGRA
pub struct Kare {
    pub px: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Default)]
pub enum Hal {
    #[default]
    Aciliyor,
    Var(Arc<Kare>),
    Yok,
}

pub struct Ayna {
    hal: Arc<Mutex<Hal>>,
    dur: Arc<AtomicBool>,
}

impl Ayna {
    pub fn ac(haber: Haber) -> Self {
        let a = Self { hal: Default::default(), dur: Default::default() };
        let (hal, dur) = (a.hal.clone(), a.dur.clone());
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            if calis(&hal, &dur, haber).is_err() {
                *hal.lock().unwrap() = Hal::Yok;
                haber.ver(0, 0);
            }
        });
        a
    }
    pub fn hal(&self) -> Hal {
        self.hal.lock().unwrap().clone()
    }
}
impl Drop for Ayna {
    fn drop(&mut self) {
        self.dur.store(true, Ordering::Relaxed);
    }
}

fn calis(hal: &Arc<Mutex<Hal>>, dur: &AtomicBool, haber: Haber) -> Result<()> {
    let m = MediaCapture::new()?;
    let a = MediaCaptureInitializationSettings::new()?;
    a.SetStreamingCaptureMode(StreamingCaptureMode::Video)?;
    a.SetMemoryPreference(MediaCaptureMemoryPreference::Cpu)?;
    m.InitializeWithSettingsAsync(&a)?.get()?;
    let r = oynat(&m, hal, dur, haber);
    // Hata olsa da kamera ışığı yanık kalmasın
    let _ = m.Close();
    r
}

fn oynat(m: &MediaCapture, hal: &Arc<Mutex<Hal>>, dur: &AtomicBool, haber: Haber) -> Result<()> {
    let kaynak = m.FrameSources()?.into_iter().map(|k| k.Value()).filter_map(|k| k.ok())
        .find(|k| k.Info().and_then(|i| i.SourceKind()).is_ok_and(|k| k == MediaFrameSourceKind::Color))
        .ok_or(windows::Win32::Foundation::E_FAIL)?;
    // Küçük bir görüntü için en yakın yeterli çözünürlük
    let bicim = kaynak.SupportedFormats()?.into_iter().filter_map(|f| Some((f.VideoFormat().ok()?.Width().ok()?, f))).filter(|x| x.0 >= 480).min_by_key(|x| x.0);
    if let Some((_, f)) = bicim { let _ = kaynak.SetFormatAsync(&f)?.get(); }
    let o: MediaFrameReader = m.CreateFrameReaderAsync(&kaynak)?.get()?;
    let h = hal.clone();
    o.FrameArrived(&TypedEventHandler::new(move |o: &Option<MediaFrameReader>, _| {
        if let Some(k) = o.as_ref().and_then(|o| kare(o).ok()) {
            *h.lock().unwrap() = Hal::Var(Arc::new(k));
            haber.ver(0, 0);
        }
        Ok(())
    }))?;
    if o.StartAsync()?.get()? != MediaFrameReaderStartStatus::Success {
        return Err(windows::Win32::Foundation::E_FAIL.into());
    }
    while !dur.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
    }
    o.StopAsync()?.get()
}

fn kare(o: &MediaFrameReader) -> Result<Kare> {
    let b = o.TryAcquireLatestFrame()?.VideoMediaFrame()?.SoftwareBitmap()?;
    let b = SoftwareBitmap::ConvertWithAlpha(&b, BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?;
    let (w, h) = (b.PixelWidth()? as u32, b.PixelHeight()? as u32);
    let t = Buffer::Create(w * h * 4)?;
    b.CopyToBuffer(&t)?;
    let mut px = vec![0u8; (w * h * 4) as usize];
    DataReader::FromBuffer(&t)?.ReadBytes(&mut px)?;
    Ok(Kare { px, w, h })
}
