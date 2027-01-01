//! Windows'un Win+A panelindeki anahtarlar: uçak modu, etkin nokta, gece ışığı, enerji tasarrufu.
//! Hepsi sistem iş parçacığında çalışır; değiştirilemeyen anahtarın Windows ayar sayfası açılır.

use std::ffi::c_void;
use std::time::Duration;
use windows::core::{s, w, Error, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Foundation::PropertyValue;
use windows::Networking::Connectivity::NetworkInformation;
use windows::Networking::NetworkOperators::{NetworkOperatorTetheringManager, TetheringOperationStatus, TetheringOperationalState};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::*;

pub const SAYI: usize = 4;
const UCAK: usize = 0;
const NOKTA: usize = 1;
const GECE: usize = 2;

/// Uçak modu için belgeli bir yol yok; Windows'un kendi radyo yöneticisi kullanılır
#[windows_core::interface("db3afbfb-08e6-46c6-aa70-bf9a34c30ab7")]
unsafe trait IRadyoYoneticisi: windows_core::IUnknown {
    fn desteklenir(&self, var: *mut u32) -> HRESULT;
    fn radyolar(&self, liste: *mut *mut c_void) -> HRESULT;
    fn hal(&self, acik: *mut i32, b: *mut i32, c: *mut i32) -> HRESULT;
    fn ayarla(&self, acik: i32) -> HRESULT;
}

fn radyo_yoneticisi() -> Result<IRadyoYoneticisi> {
    unsafe { CoCreateInstance(&GUID::from_u128(0x581333f6_28db_41be_bc7a_ff201f12f3f6), None, CLSCTX_ALL) }
}
fn ucak() -> Option<bool> {
    let (mut acik, mut b, mut c) = (0, 0, 0);
    unsafe { radyo_yoneticisi().ok()?.hal(&mut acik, &mut b, &mut c).ok().ok()? };
    // Radyolar açıksa uçak modu kapalıdır
    Some(acik == 0)
}

/// İnternet bağlantısı yoksa paylaşılacak bir şey de yok
fn etkin_nokta() -> Result<NetworkOperatorTetheringManager> {
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&NetworkInformation::GetInternetConnectionProfile()?)
}

const GECE_YOLU: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate");
const KAYIT_BASI: [u8; 4] = [0x43, 0x42, 1, 0];

fn gece_oku() -> Option<Vec<u8>> {
    let (mut b, mut n) = (vec![0u8; 256], 256u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, GECE_YOLU, w!("Data"), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr().cast()), Some(&mut n)).ok().ok()? };
    b.truncate(n as usize);
    Some(b)
}
/// Açık kayıtta iç başlıktan sonra `10 00` bulunur; tanınmayan kayıtta boş
fn gece_hali(b: &[u8]) -> Option<bool> {
    let tanidik = b.len() >= 26 && b[..4] == KAYIT_BASI && b[19..23] == KAYIT_BASI;
    tanidik.then(|| b[23..25] == [0x10, 0])
}

/// Hiç kullanılmadıysa kaydı da yoktur: kapalı sayılır
fn gece_isigi() -> Option<bool> {
    gece_oku().map_or(Some(false), |b| gece_hali(&b))
}

fn enerji_tasarrufu() -> bool {
    let (mut v, mut n) = (0u32, 4u32);
    let kayit = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!("SYSTEM\\CurrentControlSet\\Control\\Power"), w!("EnergySaverState"), RRF_RT_REG_DWORD, None, Some((&mut v as *mut u32).cast()), Some(&mut n)) }.is_ok();
    let mut g = SYSTEM_POWER_STATUS::default();
    kayit && v == 1 || unsafe { GetSystemPowerStatus(&mut g).is_ok() } && g.SystemStatusFlag == 1
}

/// Windows Ayarlar'ın ve Win+A panelinin kullandığı anahtar (`SystemSettings.DataModel.ISettingItem`). Belgesizdir.
#[windows_core::interface("40c037cc-d8bf-489e-8697-d66baa3221bf")]
unsafe trait IAyarOgesi: windows_core::IUnknown {
    fn iid_listesi(&self, n: *mut u32, liste: *mut *mut GUID) -> HRESULT;
    fn sinif_adi(&self, ad: *mut *mut c_void) -> HRESULT;
    fn guven(&self, duzey: *mut i32) -> HRESULT;
    fn kimlik(&self, ad: *mut *mut c_void) -> HRESULT;
    fn tur(&self, tur: *mut i32) -> HRESULT;
    fn ilkeyle_kilitli(&self, v: *mut u8) -> HRESULT;
    fn etkin(&self, v: *mut u8) -> HRESULT;
    fn uygun(&self, v: *mut u8) -> HRESULT;
    fn aciklama(&self, ad: *mut *mut c_void) -> HRESULT;
    fn yenileniyor(&self, v: *mut u8) -> HRESULT;
    fn oku(&self, ad: *mut c_void, deger: *mut *mut c_void) -> HRESULT;
    fn yaz(&self, ad: *mut c_void, deger: *mut c_void) -> HRESULT;
}
type AyarGetir = unsafe extern "system" fn(*mut c_void, *mut *mut c_void, *mut c_void) -> HRESULT;

/// Çağrı süresince ödünç verilen metin tutamacı
fn ham(h: &HSTRING) -> *mut c_void {
    unsafe { std::mem::transmute_copy(h) }
}

/// 100 ms arayla en çok 3 saniye bekler
fn bekle(mut oldu: impl FnMut() -> bool) -> bool {
    (0..30).any(|_| oldu() || { std::thread::sleep(Duration::from_millis(100)); false })
}

/// Windows'un kendi anahtarını çevirir; `hal` istenen değeri gösterene kadar bekler
fn ayari_cevir(kitaplik: PCWSTR, ad: &str, hedef: bool, hal: impl Fn() -> Option<bool>) -> Result<bool> {
    unsafe {
        // Kitaplık bir kez yüklenir ve bırakılmaz: içinde kendi iş parçacıkları çalışabilir
        let k = LoadLibraryExW(kitaplik, None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let getir: AyarGetir = std::mem::transmute(GetProcAddress(k, s!("GetSetting")).ok_or_else(Error::from_win32)?);
        let mut p = std::ptr::null_mut();
        getir(ham(&HSTRING::from(ad)), &mut p, std::ptr::null_mut()).ok()?;
        if p.is_null() { return Ok(false) }
        let a = IAyarOgesi::from_raw(p);
        // Anahtar arka planda hazırlanır; hazır olmadan yazılan değer kaybolur
        let hazir = bekle(|| {
            let (mut etkin, mut uygun) = (0, 0);
            a.etkin(&mut etkin).is_ok() && a.uygun(&mut uygun).is_ok() && etkin != 0 && uygun != 0
        });
        if !hazir { return Ok(false) }
        let deger = PropertyValue::CreateBoolean(hedef)?;
        a.yaz(ham(&HSTRING::from("Value")), deger.as_raw()).ok()?;
        Ok(bekle(|| hal() == Some(hedef)))
    }
}

/// Uçak modu, etkin nokta, gece ışığı, enerji tasarrufu; kullanılamayan boş
pub fn haller() -> [Option<bool>; SAYI] {
    let nokta = etkin_nokta().and_then(|n| n.TetheringOperationalState()).ok().map(|h| h == TetheringOperationalState::On);
    [ucak(), nokta, gece_isigi(), crate::sistem::pil().map(|_| enerji_tasarrufu())]
}

pub fn cevir(i: usize) {
    let oldu = match i {
        UCAK => ucak().zip(radyo_yoneticisi().ok()).is_some_and(|(acik, y)| unsafe { y.ayarla(acik as i32) }.is_ok()),
        NOKTA => (|| {
            let n = etkin_nokta()?;
            let is = if n.TetheringOperationalState()? == TetheringOperationalState::On { n.StopTetheringAsync()? } else { n.StartTetheringAsync()? };
            Result::Ok(is.get()?.Status()? == TetheringOperationStatus::Success)
        })().unwrap_or(false),
        GECE => {
            ayari_cevir(w!("SettingsHandlers_Display.dll"), "SystemSettings_Display_BlueLight_ManualToggleQuickAction", gece_isigi() != Some(true), gece_isigi).unwrap_or(false)
        }
        _ => ayari_cevir(w!("SettingsHandlers_OneCore_BatterySaver.dll"), "SystemSettings_BatterySaver_LandingPage_OverrideControl", !enerji_tasarrufu(), || Some(enerji_tasarrufu())).unwrap_or(false),
    };
    if !oldu {
        let sayfa = ["ms-settings:network-airplanemode", "ms-settings:network-mobilehotspot", "ms-settings:nightlight", "ms-settings:batterysaver"];
        crate::raf::ac(std::path::Path::new(sayfa[i]));
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Bu bilgisayardaki gerçek kayıt (gece ışığı kapalıyken)
    const KAPALI: [u8; 38] = [0x43, 0x42, 1, 0, 0x0A, 2, 1, 0, 0x2A, 6, 0xE5, 0xC9, 0xBD, 0xD9, 6, 0x2A, 0x2B, 0x0E, 0x10, 0x43, 0x42, 1, 0, 0xC6, 0x14, 0x88, 0xF6, 0xFF, 0xC9, 0xE1, 0xA0, 0xE5, 0xEE, 1, 0, 0, 0, 0];

    #[test]
    fn gece_isigi_kaydi() {
        assert_eq!(gece_hali(&KAPALI), Some(false));
        // Windows'un açarken yazdığı kayıt
        let acik = [&KAPALI[..18], &[0x15, 0x43, 0x42, 1, 0, 0x10, 0, 0xD0, 0x0A, 2], &KAPALI[23..]].concat();
        assert_eq!(gece_hali(&acik), Some(true));
        let mut bozuk = KAPALI;
        bozuk[19] = 0;
        assert!(gece_hali(&bozuk).is_none() && gece_hali(&KAPALI[..20]).is_none() && gece_hali(&[]).is_none());
    }

    /// Yalnız okur, bir şey değiştirmez
    #[test]
    #[ignore]
    fn canli_haller() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        println!("uçak, etkin nokta, gece, tasarruf: {:?}", haller());
    }

    /// Gece ışığını ve enerji tasarrufunu ikişer kez çevirir; ekran bir an değişir, sonunda eski hâline döner
    #[test]
    #[ignore]
    fn canli_cevir() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        println!("başta {:?}", haller());
        for i in [GECE, 3] {
            for _ in 0..2 {
                let t = std::time::Instant::now();
                cevir(i);
                println!("{i}: {:?} sonra {:?}", t.elapsed(), haller());
                std::thread::sleep(Duration::from_secs(3));
            }
        }
    }
}
