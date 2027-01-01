//! Ses düzeyi, uygulama sesleri, parlaklık, pil ve ses aygıtı. Değişiklikler ana pencereye mesajla bildirilir.

use crate::medya::{kabuk_resmi, Resim};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use windows::core::{implement, w, Interface, Result, BSTR, GUID, PCWSTR, PWSTR, VARIANT};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, S_OK, WPARAM};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::System::Wmi::*;
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Mesajlar yalnızca numarayı taşır; pencere tutamacı iş parçacıkları arasında sayı olarak geçer
#[derive(Clone, Copy)]
pub struct Haber(pub isize, pub u32);
impl Haber {
    pub fn ver(self, a: usize, b: isize) {
        unsafe { let _ = PostMessageW(HWND(self.0 as *mut _), self.1, WPARAM(a), LPARAM(b)); }
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct SesOlayi(Haber);
impl IAudioEndpointVolumeCallback_Impl for SesOlayi_Impl {
    fn OnNotify(&self, v: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(v) = unsafe { v.as_ref() } {
            self.0.ver((v.fMasterVolume * 1000.0) as usize, v.bMuted.as_bool() as isize);
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct AygitOlayi(Haber);
impl IMMNotificationClient_Impl for AygitOlayi_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDefaultDeviceChanged(&self, akis: EDataFlow, rol: ERole, _: &PCWSTR) -> Result<()> {
        if akis == eRender && rol == eMultimedia { self.0.ver(0, 0) }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> { Ok(()) }
}

/// Kanal kimlikleri; uygulamalar bunlardan sonra gelir
pub const ANA_SES: u32 = 0;
pub const SISTEM_SESI: u32 = 1;

#[derive(Clone)]
pub struct Kanal {
    pub id: u32,
    pub ad: String,
    pub duzey: f32,
    pub sessiz: bool,
    /// Şu an ses çıkarıyor
    pub calan: bool,
    pub simge: Option<Arc<Resim>>,
    /// Listedeki görünürlüğü, 0-1
    pub gor: f32,
}

struct Aygit {
    dev: IMMDevice,
    ses: IAudioEndpointVolume,
    olay: IAudioEndpointVolumeCallback,
    olcer: IAudioMeterInformation,
}
impl Drop for Aygit {
    fn drop(&mut self) {
        unsafe { let _ = self.ses.UnregisterControlChangeNotify(&self.olay); }
    }
}

type GelenSimge = Arc<Mutex<Vec<(String, Option<Arc<Resim>>)>>>;

enum SesIsi {
    /// Sürüm numarası listeyle geri gelir
    Oku(u32),
    Ayarla(u32, f32),
    Sessiz(u32, bool),
}

pub struct Ses {
    liste: IMMDeviceEnumerator,
    _bildirim: IMMNotificationClient,
    haber: Haber,
    aygit: Option<Aygit>,
    is: Sender<SesIsi>,
    gelen: Arc<Mutex<Option<(u32, Vec<Kanal>)>>>,
    /// Her ses ayarında artar: ayardan önce okunan liste eski değeri geri getirmesin
    surum: u32,
    bekliyor: bool,
}

/// Uygulama sesleri. Listeyi okumak 3-6 ms sürer, 180 Hz'te bir kare eder: kendi iş parçacığında çalışır
struct Oturumlar {
    liste: IMMDeviceEnumerator,
    kanallar: Vec<(u32, Vec<ISimpleAudioVolume>)>,
    /// Görülen programların yolu; sırası kimliğini verir
    programlar: Vec<String>,
    simgeler: HashMap<String, Option<Arc<Resim>>>,
    simge_iste: Sender<String>,
    gelen_simgeler: GelenSimge,
}

impl Ses {
    /// `kanal`: istenen liste hazır; `simge`: yeni bir uygulama simgesi geldi
    pub fn yeni(ses: Haber, aygit: Haber, simge: Haber, kanal: Haber) -> Result<Self> {
        unsafe {
            let liste: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let bildirim: IMMNotificationClient = AygitOlayi(aygit).into();
            liste.RegisterEndpointNotificationCallback(&bildirim)?;
            let (is, al) = channel();
            let gelen = Arc::new(Mutex::new(None));
            let ver = gelen.clone();
            std::thread::spawn(move || {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let Ok(mut o) = Oturumlar::yeni(simge) else { return };
                for i in al {
                    match i {
                        SesIsi::Oku(surum) => {
                            let v = o.oku();
                            *ver.lock().unwrap() = Some((surum, v));
                            kanal.ver(0, 0);
                        }
                        SesIsi::Ayarla(id, d) => for k in o.uygulama(id) { let _ = k.SetMasterVolume(d, &GUID::zeroed()); },
                        SesIsi::Sessiz(id, sessiz) => for k in o.uygulama(id) { let _ = k.SetMute(sessiz, &GUID::zeroed()); },
                    }
                }
            });
            let mut s = Self { liste, _bildirim: bildirim, haber: ses, aygit: None, is, gelen, surum: 0, bekliyor: false };
            s.baglan();
            Ok(s)
        }
    }
    /// Varsayılan aygıta bağlanır
    pub fn baglan(&mut self) {
        self.aygit = (|| unsafe {
            let dev = self.liste.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let ses: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None)?;
            let olay: IAudioEndpointVolumeCallback = SesOlayi(self.haber).into();
            ses.RegisterControlChangeNotify(&olay)?;
            Result::Ok(Aygit { olcer: dev.Activate(CLSCTX_ALL, None)?, dev, ses, olay })
        })().ok();
        self.surum += 1;
    }
    /// "Kulaklık (WH-1000XM4)" -> "WH-1000XM4"
    pub fn aygit_adi(&self) -> Option<String> {
        let d = &self.aygit.as_ref()?.dev;
        let ad = unsafe { d.OpenPropertyStore(STGM_READ).ok()?.GetValue(&PKEY_Device_FriendlyName).ok()?.to_string() };
        Some(match ad.split_once('(') { Some((_, ic)) => ic.trim_end_matches(')').to_string(), None => ad })
    }
    /// Çalan sesin anlık tepe düzeyi, 0-1
    pub fn tepe(&self) -> f32 {
        self.aygit.as_ref().and_then(|a| unsafe { a.olcer.GetPeakValue().ok() }).unwrap_or(0.0).clamp(0.0, 1.0)
    }

    /// Uygulama seslerini arka planda okutur; liste hazır olunca haber gelir
    pub fn iste(&mut self) {
        if !std::mem::replace(&mut self.bekliyor, true) { let _ = self.is.send(SesIsi::Oku(self.surum)); }
    }
    /// Gelen liste; okunurken ses ayarlandıysa atılır, yeniden istenir
    pub fn al(&mut self) -> Option<Vec<Kanal>> {
        let (surum, v) = self.gelen.lock().unwrap().take()?;
        self.bekliyor = false;
        if surum != self.surum { self.iste(); return None }
        Some(v)
    }
    /// `ac`: sessizse sesi de açar
    pub fn ayarla(&mut self, id: u32, duzey: f32, ac: bool) {
        let d = duzey.clamp(0.0, 1.0);
        self.surum += 1;
        match self.aygit.as_ref().filter(|_| id == ANA_SES) {
            Some(a) => unsafe { let _ = a.ses.SetMasterVolumeLevelScalar(d, &GUID::zeroed()); },
            None => { let _ = self.is.send(SesIsi::Ayarla(id, d)); }
        }
        if ac { self.sessize_al(id, false) }
    }
    pub fn sessize_al(&mut self, id: u32, sessiz: bool) {
        self.surum += 1;
        match self.aygit.as_ref().filter(|_| id == ANA_SES) {
            Some(a) => unsafe { let _ = a.ses.SetMute(sessiz, &GUID::zeroed()); },
            None => { let _ = self.is.send(SesIsi::Sessiz(id, sessiz)); }
        }
    }
}

impl Oturumlar {
    fn yeni(simge: Haber) -> Result<Self> {
        unsafe {
            let liste: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let (simge_iste, al) = channel::<String>();
            let gelen_simgeler = GelenSimge::default();
            let ver = gelen_simgeler.clone();
            // Uygulama simgeleri kabuktan arka planda okunur: ilk açılışta arayüz takılmaz
            std::thread::spawn(move || {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                for yol in al {
                    let r = kabuk_resmi(&yol, 48, true).map(Arc::new);
                    ver.lock().unwrap().push((yol, r));
                    simge.ver(0, 0);
                }
            });
            Ok(Self { liste, kanallar: vec![], programlar: vec![], simgeler: HashMap::new(), simge_iste, gelen_simgeler })
        }
    }
    /// Ana ses, sonra ses oturumu olan her uygulama
    fn oku(&mut self) -> Vec<Kanal> {
        for (yol, r) in std::mem::take(&mut *self.gelen_simgeler.lock().unwrap()) {
            self.simgeler.insert(yol, r);
        }
        let Ok((dev, ana)) = (unsafe { self.liste.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| Ok((d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?, d))) }).map(|(a, d)| (d, a)) else { return vec![] };
        let mut v = unsafe { vec![Kanal { id: ANA_SES, ad: iki!("Ses", "Volume").into(), duzey: ana.GetMasterVolumeLevelScalar().unwrap_or(0.0), sessiz: ana.GetMute().is_ok_and(|m| m.as_bool()), calan: true, simge: None, gor: 1.0 }] };
        self.kanallar.clear();
        for o in unsafe { oturumlar(&dev) }.unwrap_or_default() {
            let (id, ad, simge) = match &o.yol {
                None => (SISTEM_SESI, iki!("Sistem sesleri", "System sounds").into(), None),
                Some(yol) => {
                    let i = self.programlar.iter().position(|p| p == yol).unwrap_or_else(|| { self.programlar.push(yol.clone()); self.programlar.len() - 1 });
                    // Simge arka planda bir kez okunur; ana iş parçacığını bekletmez
                    if o.calan && !self.simgeler.contains_key(yol) {
                        self.simgeler.insert(yol.clone(), None);
                        let _ = self.simge_iste.send(yol.clone());
                    }
                    let simge = self.simgeler.get(yol).cloned().flatten();
                    let ad = std::path::Path::new(yol).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                    let mut h = ad.chars();
                    (SISTEM_SESI + 1 + i as u32, h.next().map_or(String::new(), |c| c.to_uppercase().chain(h).collect()), simge)
                }
            };
            v.push(Kanal { id, ad, duzey: o.duzey, sessiz: o.sessiz, calan: o.calan, simge, gor: 1.0 });
            self.kanallar.push((id, o.ses));
        }
        v
    }
    fn uygulama(&self, id: u32) -> &[ISimpleAudioVolume] {
        self.kanallar.iter().find(|k| k.0 == id).map_or(&[], |k| &k.1)
    }
}

struct Oturum {
    /// Sistem seslerinde yok
    yol: Option<String>,
    ses: Vec<ISimpleAudioVolume>,
    duzey: f32,
    sessiz: bool,
    calan: bool,
}

unsafe fn oturumlar(d: &IMMDevice) -> Result<Vec<Oturum>> {
    let y: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
    let e = y.GetSessionEnumerator()?;
    let mut v: Vec<Oturum> = vec![];
    for i in 0..e.GetCount()? {
        // Okurken kapanan oturum ötekileri gizlemesin
        let _ = (|| {
            let o: IAudioSessionControl2 = e.GetSession(i)?.cast()?;
            let hal = o.GetState()?;
            if hal == AudioSessionStateExpired { return Ok(()) }
            let yol = if o.IsSystemSoundsSession() == S_OK { None } else {
                let Some(y) = o.GetProcessId().ok().and_then(|p| program(p)) else { return Ok(()) };
                Some(y)
            };
            let (k, olcer): (ISimpleAudioVolume, IAudioMeterInformation) = (o.cast()?, o.cast()?);
            let (duzey, sessiz) = (k.GetMasterVolume()?, k.GetMute()?.as_bool());
            // Kısılmış ya da susturulmuş uygulama çalmayı sürdürüyorsa da listelenir: sesi geri açılabilsin
            let calan = hal == AudioSessionStateActive && (sessiz || duzey == 0.0 || olcer.GetPeakValue()? > 0.001);
            // Tarayıcı gibi çok oturumlu programlar tek satırdır
            match v.iter_mut().find(|x| x.yol == yol) {
                Some(x) => {
                    x.ses.push(k);
                    (x.duzey, x.sessiz, x.calan) = (x.duzey.max(duzey), x.sessiz && sessiz, x.calan || calan);
                }
                None => v.push(Oturum { yol, ses: vec![k], duzey, sessiz, calan }),
            }
            Result::Ok(())
        })();
    }
    Ok(v)
}

fn program(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}

/// (yüzde, prize takılı); pilsiz bilgisayarda yok
pub fn pil() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}

unsafe fn wmi() -> Result<IWbemServices> {
    let l: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
    let b = BSTR::default();
    let s = l.ConnectServer(&BSTR::from("ROOT\\WMI"), &b, &b, &b, 0, &b, None)?;
    const WINNT: u32 = 10;
    CoSetProxyBlanket(&s, WINNT, 0, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
    Ok(s)
}
unsafe fn siradaki(e: &IEnumWbemClassObject) -> Result<IWbemClassObject> {
    let (mut o, mut n) = ([None], 0);
    e.Next(WBEM_INFINITE, &mut o, &mut n).ok()?;
    o[0].take().ok_or_else(windows::core::Error::empty)
}
unsafe fn deger(o: &IWbemClassObject, ad: PCWSTR) -> Result<VARIANT> {
    let mut v = VARIANT::default();
    o.Get(ad, 0, &mut v, None, None)?;
    Ok(v)
}
unsafe fn sorgu(s: &IWbemServices, m: &str) -> Result<IWbemClassObject> {
    siradaki(&s.ExecQuery(&BSTR::from("WQL"), &BSTR::from(m), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)?)
}

unsafe fn parlaklik_oku(s: &IWbemServices) -> Result<u32> {
    u32::try_from(&deger(&sorgu(s, "SELECT CurrentBrightness FROM WmiMonitorBrightness")?, w!("CurrentBrightness"))?)
}

/// Dizüstü ekranının parlaklığı değişince haber verir. Desteklemeyen bilgisayarda sessizce biter.
/// İlk haber (`b` = 1) şimdiki değerdir, değişiklik değil.
pub fn parlaklik_dinle(h: Haber) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = (|| -> Result<()> {
            let s = wmi()?;
            // İlk değer okunamasa da (kapak kapalı, dış ekran) değişiklikler dinlenir
            if let Ok(p) = parlaklik_oku(&s) { h.ver(p as usize, 1) }
            let e = s.ExecNotificationQuery(&BSTR::from("WQL"), &BSTR::from("SELECT * FROM WmiMonitorBrightnessEvent"), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)?;
            loop {
                if let Ok(p) = u32::try_from(&deger(&siradaki(&e)?, w!("Brightness"))?) { h.ver(p as usize, 0) }
            }
        })();
    });
}

unsafe fn parlaklik_yaz(v: u8) -> Result<()> {
    let s = wmi()?;
    let yol = BSTR::try_from(&deger(&sorgu(&s, "SELECT * FROM WmiMonitorBrightnessMethods")?, w!("__PATH"))?)?;
    let (mut c, mut g) = (None, None);
    let bos = windows::core::Error::empty;
    s.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), Default::default(), None, Some(&mut c), None)?;
    c.ok_or_else(bos)?.GetMethod(w!("WmiSetBrightness"), 0, &mut g, std::ptr::null_mut())?;
    let g = g.ok_or_else(bos)?.SpawnInstance(0)?;
    g.Put(w!("Timeout"), 0, &VARIANT::from(1i32), 0)?;
    g.Put(w!("Brightness"), 0, &VARIANT::from(v), 0)?;
    s.ExecMethod(&yol, &BSTR::from("WmiSetBrightness"), Default::default(), None, &g, None, None)
}
/// Çubuk çekilirken yalnız en son değer yazılır
pub fn parlaklik_yazici() -> Sender<u8> {
    let (g, al) = channel::<u8>();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        while let Ok(v) = al.recv() { let _ = parlaklik_yaz(al.try_iter().last().unwrap_or(v)); }
    });
    g
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Şimdiki parlaklığı yeniden yazar: yol denenir, ekran değişmez
    #[test]
    #[ignore]
    fn canli_parlaklik() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let oku = || parlaklik_oku(&wmi().unwrap()).unwrap();
            let once = oku();
            parlaklik_yaz(once as u8).unwrap();
            assert_eq!(oku(), once);
            println!("parlaklık %{once}");
        }
    }

    /// Ana iş parçacığını bekleten çağrıların süresi; ses listesinin arka plandan geldiği. Ekranda bir şey göstermez.
    #[test]
    #[ignore]
    fn canli_sureler() {
        use std::time::Instant;
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let olc = |ad: &str, n: usize, f: &mut dyn FnMut()| {
            let mut v: Vec<f32> = (0..n).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f32() * 1000.0 }).collect();
            let ilk = v[0];
            v.sort_by(f32::total_cmp);
            println!("{ad}: ilk {ilk:.2}, orta {:.3}, %99 {:.2}, en uzun {:.2} ms", v[n / 2], v[(n * 99 / 100).min(n - 1)], v[n - 1]);
        };
        let h = Haber(0, 0);
        let mut s = Ses::yeni(h, h, h, h).unwrap();
        olc("liste isteme", 60, &mut || s.iste());
        std::thread::sleep(std::time::Duration::from_millis(300));
        let v = s.al().expect("ses listesi gelmedi");
        assert_eq!(v[0].id, ANA_SES);
        assert!((v[0].duzey - unsafe { s.aygit.as_ref().unwrap().ses.GetMasterVolumeLevelScalar().unwrap() }).abs() < 0.001);
        println!("{} ses satırı", v.len());
        // Okunurken aygıt ya da ses değişirse eski liste atılır, yenisi istenir
        s.iste();
        s.surum += 1;
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(s.al().is_none());
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(s.al().is_some());
        olc("tepe", 500, &mut || { s.tepe(); });
        olc("aygit_adi", 20, &mut || { s.aygit_adi(); });
        olc("baglan", 20, &mut || s.baglan());
        olc("UISettings", 20, &mut || { let _ = windows::UI::ViewManagement::UISettings::new().and_then(|a| a.AdvancedEffectsEnabled()); });
    }
}
