//! WhatsApp, Discord, Steam ve telefon (KDE Connect) bildirimleri. Steam için görev çubuğu da izlenir.
//! Mesajlar yalnız bellekte durur; diske ve günlüğe yazılmaz.

use crate::ayar::Oz;
use crate::cizim::Bildirim;
use crate::ek::Ortak;
use crate::sistem::Haber;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use windows::core::{w, Result, HSTRING, PWSTR};
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
use windows::Win32::Foundation::{HWND, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SetForegroundWindow, ShowWindowAsync, SW_RESTORE};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum App { WhatsApp, Discord, Steam, Telefon, Claude, Codex }
impl App {
    pub fn ad(self) -> &'static str {
        match self { App::WhatsApp => "WhatsApp", App::Discord => "Discord", App::Steam => "Steam", App::Telefon => "Telefon", App::Claude => "Claude", App::Codex => "Codex" }
    }
    /// Mesaj değil, cevap bekleyen yapay zekâ (`bekliyor.rs`)
    pub fn ajan(self) -> bool { matches!(self, App::Claude | App::Codex) }
}

/// Tıklanınca gidilecek yer
#[derive(Clone, PartialEq, Debug)]
pub enum Yer { Kimlik(String), Pencere(isize) }

#[derive(Clone, PartialEq, Debug)]
pub struct Mesaj {
    pub app: App,
    pub gonderen: String,
    pub metin: String,
    pub yer: Yer,
    /// Görünen metin satırı; 0 ise metin gizli, yalnız gönderen yazar
    pub satir: u8,
}
impl Mesaj {
    pub fn steam(h: isize) -> Self {
        Self { app: App::Steam, gonderen: "Steam".into(), metin: String::new(), yer: Yer::Pencere(h), satir: 0 }
    }
    pub fn ayni_kisi(&self, b: &Self) -> bool {
        self.app == b.app && self.gonderen == b.gonderen
    }
    pub fn ac(&self) {
        match &self.yer {
            Yer::Kimlik(k) => crate::arama::kabuk::ac(&crate::arama::dizin::Is::Uygulama(k.clone()), false),
            Yer::Pencere(h) => unsafe {
                let h = HWND(*h as *mut _);
                if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); }
                let _ = SetForegroundWindow(h);
            },
        }
    }
}

pub const STEAM_KIMLIK: &str = r"{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\Steam\Steam.exe";

/// Telefon bildirimlerini Windows'a KDE Connect düşürür
const TELEFON_KIMLIK: &str = "kdeconnect.daemon";
/// Bilgisayarda zaten açık olan uygulamalar; telefondan gelenleri gösterilmez
const TELEFONDA_GIZLI: [&str; 2] = ["Discord", "Claude"];

/// KDE Connect başlığa uygulamanın adını, metne "gönderen: mesaj" yazar. Gizlenen uygulamada `None`
fn telefon(uygulama: &str, metin: &str) -> Option<(String, String)> {
    if TELEFONDA_GIZLI.iter().any(|g| uygulama.trim().eq_ignore_ascii_case(g)) { return None }
    Some(match metin.split_once(": ") {
        Some((g, m)) if !uygulama.is_empty() && g.chars().count() <= 60 => (format!("{g} · {uygulama}"), m.into()),
        _ => (uygulama.into(), metin.into()),
    })
}

/// Mağaza ve beta WhatsApp aynı yayıncıdan; Discord'un deneme sürümleri de aynı önekle başlar
fn uygulama(kimlik: &str) -> Option<App> {
    let k = kimlik.to_ascii_lowercase();
    if k.starts_with("5319275a.") { Some(App::WhatsApp) }
    else if k.starts_with("com.squirrel.discord") { Some(App::Discord) }
    else if kimlik.eq_ignore_ascii_case(STEAM_KIMLIK) { Some(App::Steam) }
    else if k == TELEFON_KIMLIK { Some(App::Telefon) }
    else { None }
}

/// Satır sonları ve art arda boşluklar teke iner
pub fn duzle(m: &str) -> String {
    m.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect()
}

fn simdi() -> i64 {
    let t = unsafe { GetSystemTimeAsFileTime() };
    (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64
}

/// Bazı bildirimler ekranda görünür ama Windows listesinde kalmaz.
/// Her uygulamanın saatini ayrı tut. Başlangıçta eski bildirimleri gösterme.
unsafe fn saatler(k: HKEY) -> HashMap<String, i64> {
    let mut son = HashMap::new();
    for i in 0.. {
        let (mut ad, mut n) = ([0u16; 256], 256);
        if RegEnumKeyExW(k, i, PWSTR(ad.as_mut_ptr()), &mut n, None, PWSTR::null(), None, None).is_err() { break }
        let ad = String::from_utf16_lossy(&ad[..n as usize]);
        if uygulama(&ad).is_none() { continue }
        let (mut v, mut boy) = (0i64, 8u32);
        if RegGetValueW(k, &HSTRING::from(ad.as_str()), w!("LastNotificationAddedTime"), RRF_RT_REG_QWORD, None, Some((&mut v as *mut i64).cast()), Some(&mut boy)).is_ok() { son.insert(ad, v); }
    }
    son
}

fn eksikler(once: &HashMap<String, i64>, sonra: &HashMap<String, i64>, basla: i64, gelen: &HashSet<String>) -> Vec<Mesaj> {
    sonra.iter().filter_map(|(k, &saat)| {
        if saat <= basla || saat <= once.get(k).copied().unwrap_or(0) || gelen.contains(&k.to_ascii_lowercase()) { return None }
        // Telefonda hangi uygulama olduğu bilinmeden gösterilmez: gizlenenlerden olabilir
        let app = uygulama(k).filter(|a| *a != App::Telefon)?;
        Some(icerik(app, k.clone(), String::new(), String::new()))
    }).collect()
}

fn mesaj(n: &UserNotification) -> Result<Option<Mesaj>> {
    let kimlik = n.AppInfo()?.AppUserModelId()?.to_string();
    let Some(app) = uygulama(&kimlik) else { return Ok(None) };
    // Metin bağlaması olmayan bir bildirimde en azından uygulama adı görünür.
    let (mut gonderen, mut metin) = metinler(n).unwrap_or_default();
    if app == App::Telefon {
        let Some(t) = telefon(&gonderen, &metin) else { return Ok(None) };
        (gonderen, metin) = t;
    }
    Ok(Some(icerik(app, kimlik, gonderen, metin)))
}

fn metinler(n: &UserNotification) -> Result<(String, String)> {
    let yazi = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?;
    let al = |i: u32| yazi.GetAt(i).and_then(|t| t.Text()).map(|t| duzle(&t.to_string())).unwrap_or_default();
    Ok((al(0), al(1)))
}

fn icerik(app: App, kimlik: String, mut gonderen: String, metin: String) -> Mesaj {
    if gonderen.is_empty() { gonderen = app.ad().into() }
    Mesaj { app, gonderen, metin, yer: Yer::Kimlik(kimlik), satir: 0 }
}

/// Listedeki, `basla`dan sonra gelen ve daha önce verilmemiş mesajlar; eskiden yeniye
fn yeniler(basla: i64, gorulen: &mut HashSet<(u32, i64)>) -> Result<Vec<Mesaj>> {
    let l = UserNotificationListener::Current()?;
    if l.RequestAccessAsync()?.get()? != UserNotificationListenerAccessStatus::Allowed { return Ok(vec![]) }
    let (mut v, mut duran) = (vec![], HashSet::new());
    for n in l.GetNotificationsAsync(NotificationKinds::Toast)?.get()? {
        let (Ok(id), Ok(saat)) = (n.Id(), n.CreationTime()) else { continue };
        let a = (id, saat.UniversalTime);
        if a.1 <= basla { continue }
        if gorulen.contains(&a) { duran.insert(a); continue }
        // Okunamayan sonraki denemede yeniden okunur
        let Ok(m) = mesaj(&n) else { continue };
        duran.insert(a);
        if let Some(m) = m { v.push((a.1, m)) }
    }
    *gorulen = duran;
    v.sort_by_key(|x| x.0);
    Ok(v.into_iter().map(|x| x.1).collect())
}

/// Yeni bildirimi kayıt defterinden bekler. Windows'un hazır olayı (`NotificationChanged`) paketsiz uygulamada çalışmıyor
pub fn dinle(o: Arc<Mutex<Ortak>>, h: Haber) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings"), 0, KEY_READ, &mut k).is_err() { return }
        let Ok(olay) = CreateEventW(None, false, false, None) else { return };
        let mut basla = simdi();
        let mut once = saatler(k);
        let mut gelen = HashSet::new();
        let mut gorulen = HashSet::new();
        loop {
            if RegNotifyChangeKeyValue(k, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, olay, true).is_err() { return }
            // Değişiklikten hemen sonra, liste geç güncellenirse kısa aralıklarla tekrar oku.
            const SON: u32 = 1300;
            for bekle in [0, 180, 550, SON, INFINITE] {
                match WaitForSingleObject(olay, bekle) {
                    WAIT_OBJECT_0 => break,
                    WAIT_TIMEOUT => (),
                    _ => return,
                }
                if !Oz::Mesaj.acik() {
                    basla = simdi();
                    gelen.clear();
                    continue;
                }
                let mut v = yeniler(basla, &mut gorulen).unwrap_or_default();
                for m in &v {
                    if let Yer::Kimlik(k) = &m.yer { gelen.insert(k.to_ascii_lowercase()); }
                }
                if bekle == SON {
                    let sonra = saatler(k);
                    v.extend(eksikler(&once, &sonra, basla, &gelen));
                    once = sonra;
                    gelen.clear();
                }
                if !v.is_empty() {
                    o.lock().unwrap().bildirimler.extend(v.into_iter().map(Bildirim::Mesaj));
                    h.ver(0, 0);
                }
            }
        }
    });
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn yalniz_istenen_uygulamalar() {
        assert_eq!(uygulama("5319275A.51895FA4EA97F_cv1g1gvanyjgm!App"), Some(App::WhatsApp));
        assert_eq!(uygulama("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"), Some(App::WhatsApp));
        assert_eq!(uygulama("com.squirrel.Discord.Discord"), Some(App::Discord));
        assert_eq!(uygulama("com.squirrel.discord.Discord"), Some(App::Discord));
        assert_eq!(uygulama(STEAM_KIMLIK), Some(App::Steam));
        assert_eq!(uygulama("com.squirrel.WeMod.WeMod"), None);
        assert_eq!(uygulama("Claude_pzs8sxrjxfjjc!Claude"), None);
    }

    #[test]
    fn listeden_kaybolan_bildirim_uygulama_basina_bir_kez_gelir() {
        let wa = "5319275A.51895FA4EA97F_cv1g1gvanyjgm!App".to_string();
        let dc = "com.squirrel.Discord.Discord".to_string();
        let once = HashMap::from([(wa.clone(), 18), (dc.clone(), 10)]);
        let sonra = HashMap::from([(wa.clone(), 20), (dc.clone(), 17)]);
        let gelen = HashSet::from([wa.to_ascii_lowercase()]);
        let v = eksikler(&once, &sonra, 15, &gelen);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].app, App::Discord);
        assert!(eksikler(&sonra, &sonra, 15, &HashSet::new()).is_empty());
        assert!(eksikler(&once, &sonra, 20, &HashSet::new()).is_empty());
    }

    #[test]
    fn telefonda_yalniz_discord_ve_claude_gizlenir() {
        assert_eq!(uygulama("kdeconnect.daemon"), Some(App::Telefon));
        assert_eq!(telefon("Discord", "can: selam"), None);
        assert_eq!(telefon("Claude", "Yanıt hazır"), None);
        assert_eq!(telefon("Instagram", "Ayşe: saat 8: olur mu"), Some(("Ayşe · Instagram".into(), "saat 8: olur mu".into())));
        assert_eq!(telefon("Telefon", "Cevapsız arama"), Some(("Telefon".into(), "Cevapsız arama".into())));
        // Türü bilinmeyen telefon bildirimi yedek yoldan çıkmaz
        let sonra = HashMap::from([(TELEFON_KIMLIK.to_string(), 20)]);
        assert!(eksikler(&HashMap::new(), &sonra, 15, &HashSet::new()).is_empty());
    }

    #[test]
    fn metinsiz_bildirim_uygulama_adiyla_gelir() {
        let k = "com.squirrel.Discord.Discord".to_owned();
        let m = icerik(App::Discord, k.clone(), String::new(), String::new());
        assert_eq!(m.gonderen, "Discord");
        assert_eq!(m.yer, Yer::Kimlik(k));
    }

    #[test]
    fn metin_tek_satira_iner() {
        assert_eq!(duzle(" selam\r\n\r\n naber  "), "selam naber");
        assert_eq!(duzle(&"ş".repeat(900)).chars().count(), 400);
    }

    /// Gerçek listeyi okur; mesajları yazdırmaz, yalnız sayar
    #[test]
    #[ignore]
    fn gercek_liste_okunur() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut g = HashSet::new();
        let v = yeniler(0, &mut g).unwrap();
        for a in [App::WhatsApp, App::Discord, App::Telefon] {
            let n = v.iter().filter(|m| m.app == a);
            println!("{}: {} mesaj, {} tanesinde metin var", a.ad(), n.clone().count(), n.filter(|m| !m.metin.is_empty()).count());
        }
        println!("listede toplam {}", g.len());
        assert!(yeniler(0, &mut g).unwrap().is_empty(), "aynı mesaj ikinci kez verilmez");
    }
}
