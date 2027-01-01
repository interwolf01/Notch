//! Windows'ta çalan medyayı okur, düğme komutlarını iletir. Kendi iş parçacığındadır: yavaş oynatıcı arayüzü bekletmez.

use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::{Interface, HSTRING};
use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Oturum, GlobalSystemMediaTransportControlsSessionManager as Yonetici,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Hal,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{DeleteObject, HPALETTE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT};

/// Kare, ön çarpımlı BGRA
#[derive(PartialEq)]
pub struct Resim {
    pub px: Vec<u8>,
    pub n: u32,
    /// Resmin baskın rengi, siyahta okunacak kadar açılmış
    pub renk: u32,
}

#[derive(Clone, Default)]
pub struct Parca {
    pub baslik: String,
    pub sanatci: String,
    pub kapak: Option<Arc<Resim>>,
    pub simge: Option<Arc<Resim>>,
    pub oynuyor: bool,
    pub onceki: bool,
    pub sonraki: bool,
    /// Aynı anda birden çok uygulama medya açmış
    pub cok_kaynak: bool,
    /// Kaynağı Windows değil kullanıcı seçti
    pub sabit: bool,
    /// Saniye; bilinmiyorsa süre 0
    pub sure: f64,
    konum: f64,
    okundu: i64,
}

impl Parca {
    pub fn konum(&self) -> f64 {
        let gecen = if self.oynuyor && self.okundu > 0 { (saat() - self.okundu) as f64 / 1e7 } else { 0.0 };
        (self.konum + gecen).clamp(0.0, self.sure)
    }
    pub fn ornek(baslik: &str, sanatci: &str, sure: f64, kapak: Option<Arc<Resim>>) -> Self {
        Self { baslik: baslik.into(), sanatci: sanatci.into(), kapak, oynuyor: true, onceki: true, sonraki: true, sure, konum: sure * 0.38, ..Default::default() }
    }
    /// Kapak ya da simge içerikçe aynıysa eski `Arc`ı kullanır
    pub fn resimleri_koru(&mut self, eski: &Parca) {
        fn koru(yeni: &mut Option<Arc<Resim>>, eski: &Option<Arc<Resim>>) {
            if let (Some(y), Some(e)) = (yeni.as_mut(), eski.as_ref()) {
                if !Arc::ptr_eq(y, e) && **y == **e {
                    *y = Arc::clone(e);
                }
            }
        }
        koru(&mut self.kapak, &eski.kapak);
        koru(&mut self.simge, &eski.simge);
    }
}

/// 1601'den beri 100 ns; oynatıcının verdiği zamanla aynı birim
fn saat() -> i64 {
    let t = unsafe { GetSystemTimeAsFileTime() };
    ((t.dwHighDateTime as i64) << 32) | t.dwLowDateTime as i64
}

#[derive(Clone, Copy, PartialEq)]
pub enum Is {
    Oku,
    Zaman,
    Onceki,
    Oynat,
    Sonraki,
    /// Saniyeye sar
    Sar(f64),
    /// Sıradaki kaynağa geçip sabitle; tur bitince seçim yine Windows'ta
    Kaynak,
}

pub struct Medya {
    pub parca: Arc<Mutex<Option<Parca>>>,
    pub gonder: Sender<Is>,
}

impl Medya {
    pub fn baslat(haber: impl Fn() + Send + 'static) -> Self {
        let (gonder, al) = channel();
        let parca = Arc::new(Mutex::new(None::<Parca>));
        let (hedef, olay) = (parca.clone(), gonder.clone());
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            // Oturum açılışında hizmet hazır olmayabilir
            let yonetici = loop {
                match Yonetici::RequestAsync().and_then(|i| i.get()) {
                    Ok(y) => break y,
                    Err(_) => std::thread::sleep(Duration::from_secs(5)),
                }
            };
            let o = olay.clone();
            let _ = yonetici.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
                let _ = o.send(Is::Oku);
                Ok(())
            }));
            let o = olay.clone();
            let _ = yonetici.SessionsChanged(&TypedEventHandler::new(move |_, _| {
                let _ = o.send(Is::Oku);
                Ok(())
            }));
            // Uygulaması kapanınca da unutulmaz: geri gelene dek Windows'un seçtiği gösterilir
            let mut sabit: Option<String> = None;
            let mut dinlenen: Option<Dinleyici> = None;
            let mut is = Is::Oku;
            loop {
                let kaynaklar = kaynaklar(&yonetici);
                let otomatik = yonetici.GetCurrentSession().ok();
                if is == Is::Kaynak {
                    let kimlikler: Vec<_> = kaynaklar.iter().map(|k| k.0.clone()).collect();
                    let su_anki = otomatik.as_ref().map(kimlik);
                    for _ in 0..kimlikler.len() {
                        sabit = siradaki(&kimlikler, sabit.as_deref(), su_anki.as_deref());
                        // Şarkı adı vermeyen kaynak gösterilemez, atlanır
                        if bul(&kaynaklar, &sabit).is_none_or(|s| oku(s).is_some()) { break }
                    }
                }
                let secili = bul(&kaynaklar, &sabit).cloned();
                let sabitli = secili.is_some();
                let oturum = secili.or(otomatik);
                if dinlenen.as_ref().map(|d| &d.oturum) != oturum.as_ref() {
                    dinlenen = oturum.clone().and_then(|s| Dinleyici::yeni(s, &olay));
                    is = if is == Is::Zaman { Is::Oku } else { is };
                }
                if let Some(s) = &oturum {
                    let _ = match is {
                        Is::Onceki => s.TrySkipPreviousAsync().and_then(|i| i.get()),
                        Is::Oynat => s.TryTogglePlayPauseAsync().and_then(|i| i.get()),
                        Is::Sonraki => s.TrySkipNextAsync().and_then(|i| i.get()),
                        Is::Sar(t) => s.TryChangePlaybackPositionAsync((t * 1e7) as i64).and_then(|i| i.get()),
                        _ => Ok(true),
                    };
                }
                if is == Is::Zaman {
                    // Oynatıcı geç yanıt verebilir: kilit o sırada tutulmaz, yoksa çizim de bekler
                    let parca = hedef.lock().ok().and_then(|p| p.clone());
                    if let (Some(s), Some(mut p)) = (&oturum, parca) {
                        zaman(s, &mut p);
                        (p.cok_kaynak, p.sabit) = (kaynaklar.len() > 1, sabitli);
                        if let Ok(mut h) = hedef.lock() { *h = Some(p) }
                    }
                } else {
                    let mut yeni = oturum.and_then(|s| oku(&s));
                    if let Some(y) = yeni.as_mut() { (y.cok_kaynak, y.sabit) = (kaynaklar.len() > 1, sabitli) }
                    if let Ok(mut p) = hedef.lock() {
                        if let (Some(y), Some(e)) = (yeni.as_mut(), p.as_ref()) {
                            y.resimleri_koru(e);
                        }
                        *p = yeni;
                    }
                }
                haber();
                let Ok(i) = al.recv() else { return };
                is = i;
                // Şarkı değişince olaylar art arda gelir: tek seferde okunur
                if matches!(is, Is::Oku | Is::Zaman) {
                    std::thread::sleep(Duration::from_millis(120));
                    while let Ok(i) = al.try_recv() {
                        if i != Is::Zaman { is = i }
                        if !matches!(i, Is::Oku | Is::Zaman) { break }
                    }
                }
            }
        });
        Self { parca, gonder }
    }
}

fn kimlik(s: &Oturum) -> String {
    s.SourceAppUserModelId().unwrap_or_default().to_string()
}

/// Medya açmış uygulamalar. Windows sırayı değiştirebildiği için ada göre dizilir.
/// shortcut: aynı uygulamanın iki oturumu tek kaynak sayılır, ayırmak gerekirse kimlik yetmez
fn kaynaklar(y: &Yonetici) -> Vec<(String, Oturum)> {
    let mut l: Vec<_> = y.GetSessions().map(|l| l.into_iter().map(|s| (kimlik(&s), s)).collect()).unwrap_or_default();
    l.sort_by(|a, b| a.0.cmp(&b.0));
    l.dedup_by(|a, b| a.0 == b.0);
    l
}

fn bul<'a>(kaynaklar: &'a [(String, Oturum)], sabit: &Option<String>) -> Option<&'a Oturum> {
    kaynaklar.iter().find(|k| Some(&k.0) == sabit.as_ref()).map(|k| &k.1)
}

/// Otomatikten başlar, bütün kaynakları gezer, en son Windows'un seçtiğini sabitler, sonra otomatiğe döner (`None`)
fn siradaki(kaynaklar: &[String], sabit: Option<&str>, otomatik: Option<&str>) -> Option<String> {
    let sabit = sabit.filter(|s| kaynaklar.iter().any(|k| k == s));
    if sabit.is_some() && sabit == otomatik {
        return None;
    }
    let i = kaynaklar.iter().position(|k| Some(k.as_str()) == sabit.or(otomatik)).map_or(0, |i| i + 1);
    kaynaklar.get(i % kaynaklar.len().max(1)).cloned()
}

struct Dinleyici {
    oturum: Oturum,
    ozellik: EventRegistrationToken,
    calma: EventRegistrationToken,
    zaman: EventRegistrationToken,
}
impl Dinleyici {
    fn yeni(oturum: Oturum, olay: &Sender<Is>) -> Option<Self> {
        let (a, b, c) = (olay.clone(), olay.clone(), olay.clone());
        let ozellik = oturum.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(Is::Oku); Ok(()) })).ok()?;
        let calma = oturum.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(Is::Oku); Ok(()) })).ok()?;
        let zaman = oturum.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = c.send(Is::Zaman); Ok(()) })).ok()?;
        Some(Self { oturum, ozellik, calma, zaman })
    }
}
impl Drop for Dinleyici {
    fn drop(&mut self) {
        let _ = self.oturum.RemoveMediaPropertiesChanged(self.ozellik);
        let _ = self.oturum.RemovePlaybackInfoChanged(self.calma);
        let _ = self.oturum.RemoveTimelinePropertiesChanged(self.zaman);
    }
}

fn zaman(s: &Oturum, p: &mut Parca) {
    let Ok(t) = s.GetTimelineProperties() else { return };
    let sn = |x: windows::core::Result<windows::Foundation::TimeSpan>| x.map_or(0.0, |x| x.Duration as f64 / 1e7);
    p.sure = (sn(t.EndTime()) - sn(t.StartTime())).max(0.0);
    p.konum = sn(t.Position());
    p.okundu = t.LastUpdatedTime().map_or(0, |t| t.UniversalTime);
}

fn oku(s: &Oturum) -> Option<Parca> {
    let o = s.TryGetMediaPropertiesAsync().and_then(|i| i.get()).ok()?;
    let baslik = o.Title().unwrap_or_default().to_string();
    if baslik.trim().is_empty() {
        return None;
    }
    let bilgi = s.GetPlaybackInfo().ok()?;
    let d = bilgi.Controls().ok();
    let mut p = Parca {
        baslik,
        sanatci: o.Artist().unwrap_or_default().to_string(),
        kapak: o.Thumbnail().ok().and_then(|t| baytlar(&t)).and_then(|b| kapak_coz(&b)).map(Arc::new),
        simge: s.SourceAppUserModelId().ok().and_then(|a| uygulama_simgesi(&a)).map(Arc::new),
        oynuyor: bilgi.PlaybackStatus() == Ok(Hal::Playing),
        onceki: d.as_ref().is_some_and(|d| d.IsPreviousEnabled().unwrap_or(false)),
        sonraki: d.as_ref().is_some_and(|d| d.IsNextEnabled().unwrap_or(false)),
        ..Default::default()
    };
    zaman(s, &mut p);
    Some(p)
}

fn baytlar(r: &IRandomAccessStreamReference) -> Option<Vec<u8>> {
    let akis = r.OpenReadAsync().and_then(|i| i.get()).ok()?;
    let n = akis.Size().ok()?;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let okuyucu = DataReader::CreateDataReader(&akis).ok()?;
    okuyucu.LoadAsync(n as u32).ok()?.get().ok()?;
    let mut b = vec![0u8; okuyucu.UnconsumedBufferLength().ok()? as usize];
    okuyucu.ReadBytes(&mut b).ok()?;
    Some(b)
}

/// Ortasından kare kırpar ve küçültür
pub fn kapak_coz(b: &[u8]) -> Option<Resim> {
    const N: u32 = 320;
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let akis = f.CreateStream().ok()?;
        akis.InitializeFromMemory(b).ok()?;
        let kare = f.CreateDecoderFromStream(&akis, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        kare.GetSize(&mut w, &mut h).ok()?;
        let k = w.min(h);
        if k == 0 {
            return None;
        }
        let kirp = f.CreateBitmapClipper().ok()?;
        kirp.Initialize(&kare, &WICRect { X: ((w - k) / 2) as i32, Y: ((h - k) / 2) as i32, Width: k as i32, Height: k as i32 }).ok()?;
        let olcek = f.CreateBitmapScaler().ok()?;
        olcek.Initialize(&kirp, N, N, WICBitmapInterpolationModeFant).ok()?;
        pikseller(&f, &olcek.cast().ok()?, N)
    }
}

unsafe fn pikseller(f: &IWICImagingFactory, k: &IWICBitmapSource, n: u32) -> Option<Resim> {
    let c = f.CreateFormatConverter().ok()?;
    c.Initialize(k, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
    let mut px = vec![0u8; (n * n * 4) as usize];
    c.CopyPixels(std::ptr::null(), n * 4, &mut px).ok()?;
    let renk = baskin(&px);
    Some(Resim { px, n, renk })
}

/// Doygun pikseller ağır basar; gri kapakta beyaza yakın kalır
fn baskin(px: &[u8]) -> u32 {
    let (mut t, mut top) = ([0f32; 3], 0f32);
    for p in px.chunks_exact(4).step_by(7) {
        let c = [p[2] as f32, p[1] as f32, p[0] as f32];
        let (en, az) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let a = (en - az) * en / 65025.0 + 0.002;
        for i in 0..3 { t[i] += c[i] * a }
        top += a;
    }
    let mut c = t.map(|x| x / top.max(1e-6));
    let en = c[0].max(c[1]).max(c[2]).max(1.0);
    c = c.map(|x| x * 255.0 / en);
    // Koyu mavi gibi renkler siyahta kaybolmasın
    let isik = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255.0;
    let k = ((0.55 - isik) / (1.0 - isik)).max(0.0);
    c = c.map(|x| x + (255.0 - x) * k);
    0xFF00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}

/// Başlat menüsündeki simge; uygulama orada kayıtlı değilse yok
fn uygulama_simgesi(aumid: &HSTRING) -> Option<Resim> {
    kabuk_resmi(&format!("shell:AppsFolder\\{aumid}"), 64, true)
}

/// Dosyanın küçük resmi ya da simgesi; kareye ortalanır
pub fn kabuk_resmi(yol: &str, n: u32, yalniz_simge: bool) -> Option<Resim> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(yol), None).ok()?;
        let b = f.GetImage(SIZE { cx: n as i32, cy: n as i32 }, if yalniz_simge { SIIGBF_ICONONLY } else { SIIGBF_RESIZETOFIT }).ok()?;
        let w: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let r = w.CreateBitmapFromHBITMAP(b, HPALETTE::default(), WICBitmapUsePremultipliedAlpha);
        let _ = DeleteObject(b);
        let r = r.ok()?;
        let (mut en, mut boy) = (0, 0);
        r.GetSize(&mut en, &mut boy).ok()?;
        if en == 0 || boy == 0 || en > n || boy > n {
            return None;
        }
        let mut ham = vec![0u8; (en * boy * 4) as usize];
        r.CopyPixels(std::ptr::null(), en * 4, &mut ham).ok()?;
        carp(&mut ham);
        let mut px = vec![0u8; (n * n * 4) as usize];
        let (sx, sy) = ((n - en) / 2, (n - boy) / 2);
        for y in 0..boy {
            let (a, k) = (((y + sy) * n + sx) as usize * 4, (y * en) as usize * 4);
            px[a..a + en as usize * 4].copy_from_slice(&ham[k..k + en as usize * 4]);
        }
        Some(Resim { px, n, renk: METIN_RENGI })
    }
}
const METIN_RENGI: u32 = 0xFFFF_FFFF;

/// Ön çarpımlı kareyi tek seferde, bütün pikselleri tartarak küçültür
pub fn kucult(px: &[u8], n: u32, yeni: u32) -> Option<Vec<u8>> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let b = f.CreateBitmapFromMemory(n, n, &GUID_WICPixelFormat32bppPBGRA, n * 4, px).ok()?;
        let o = f.CreateBitmapScaler().ok()?;
        o.Initialize(&b, yeni, yeni, WICBitmapInterpolationModeFant).ok()?;
        let mut c = vec![0u8; (yeni * yeni * 4) as usize];
        o.CopyPixels(std::ptr::null(), yeni * 4, &mut c).ok()?;
        Some(c)
    }
}

/// Kabuktan gelen BGRA pikselleri ön çarpımlı yapar
pub fn carp(px: &mut [u8]) {
    // Saydamlık bilgisi olmayan resim bütünüyle saydam görünür
    if px.chunks_exact(4).all(|p| p[3] == 0) { px.chunks_exact_mut(4).for_each(|p| p[3] = 255) }
    // Kabuk çoğu simgeyi çarpılmamış verir; öyle çizilirse yumuşak kenarlar beyaz noktalar gibi parlar
    if px.chunks_exact(4).any(|p| p[..3].iter().any(|c| *c > p[3])) {
        for p in px.chunks_exact_mut(4) { for k in 0..3 { p[k] = (p[k] as u32 * p[3] as u32 / 255) as u8 } }
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    #[test]
    fn baskin_renk_siyahta_okunur() {
        let mavi = [120u8, 10, 10, 255].repeat(100);
        let c = baskin(&mavi);
        let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
        assert!(b > r && r > 60, "{c:x}");
        let gri = [90u8, 90, 90, 255].repeat(100);
        assert_eq!(baskin(&gri), 0xFFFF_FFFF);
        assert_ne!(baskin(&[]) >> 24, 0);
        let _ = g;
    }
    #[test]
    fn kaynaklar_sirayla_gezilir() {
        let k = ["a", "b", "c"].map(String::from);
        let mut s: Option<String> = None;
        let mut tur = vec![];
        for _ in 0..4 {
            s = siradaki(&k, s.as_deref(), Some("b"));
            tur.push(s.clone());
        }
        assert_eq!(tur, [Some("c".into()), Some("a".into()), Some("b".into()), None]);
        // Sabitlenen uygulama kapanmışsa otomatikten devam edilir
        assert_eq!(siradaki(&k[..2], Some("c"), Some("a")), Some("b".into()));
        assert_eq!(siradaki(&[], None, None), None);
    }
    /// Oturum her soruşta yeni nesneyle gelirse dinleyici durmadan yeniden kurulur
    #[test]
    #[ignore = "çalan bir uygulama ister"]
    fn gercek_oturum_ayni_nesne() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let y = Yonetici::RequestAsync().unwrap().get().unwrap();
        let (a, b) = (kaynaklar(&y), kaynaklar(&y));
        println!("{:?}", a.iter().map(|k| &k.0).collect::<Vec<_>>());
        assert!(!a.is_empty() && a == b);
        let o = y.GetCurrentSession().unwrap();
        assert!(o == y.GetCurrentSession().unwrap() && a.iter().any(|k| k.0 == kimlik(&o)));
    }
    #[test]
    fn simge_kenari_parlamaz() {
        let mut p = [255, 255, 255, 51, 0, 0, 0, 0];
        carp(&mut p);
        assert_eq!(p, [51, 51, 51, 51, 0, 0, 0, 0]);
        carp(&mut p);
        assert_eq!(p[0], 51, "ikinci kez çarpılmaz");
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        for y in ["C:\\Windows\\explorer.exe", "C:\\Windows\\notepad.exe", "C:\\Windows"] {
            let r = kabuk_resmi(y, 128, true).unwrap();
            assert!(r.px.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3])), "{y}");
        }
    }

    #[test]
    fn ayni_resimde_eski_arc_korunur() {
        let resim = |v: u8| Arc::new(Resim { px: vec![v; 16], n: 2, renk: 0xFFFF_FFFF });
        let (eski_kapak, eski_simge) = (resim(1), resim(2));
        let eski = Parca { kapak: Some(Arc::clone(&eski_kapak)), simge: Some(Arc::clone(&eski_simge)), ..Default::default() };

        let mut ayni = Parca { kapak: Some(resim(1)), simge: Some(resim(2)), ..Default::default() };
        ayni.resimleri_koru(&eski);
        assert!(Arc::ptr_eq(ayni.kapak.as_ref().unwrap(), &eski_kapak));
        assert!(Arc::ptr_eq(ayni.simge.as_ref().unwrap(), &eski_simge));

        let yeni_kapak = resim(3);
        let mut farkli = Parca { kapak: Some(Arc::clone(&yeni_kapak)), simge: None, ..Default::default() };
        farkli.resimleri_koru(&eski);
        assert!(Arc::ptr_eq(farkli.kapak.as_ref().unwrap(), &yeni_kapak));
        assert!(farkli.simge.is_none());
    }
}
