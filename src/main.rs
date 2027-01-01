//! Notch: ekranın üst ortasında duran canlı ada. Müzik, ses, dosya rafı, pano, odak sayacı ve kota.
#![windows_subsystem = "windows"]

#[macro_use]
mod dil;
mod arama;
mod ayar;
mod ayna;
mod bekliyor;
mod bildirim;
mod cizim;
mod duzen;
mod ek;
mod guncelle;
mod hizli;
mod kota;
mod medya;
mod mesaj;
mod argus;
mod mikser;
mod notlar;
mod pano;
mod raf;
mod sistem;
mod tema;
mod yay;

use ayar::Oz;
use cizim::{bosluk, en_cok_kayma, pencere_boyu, sayfa_genisligi, sayfa_yuksekligi, sayfalar, Alan, Bildirim, Cizer, Hedef, KotaHali, Odak, Sahne, Sayfa, Tarih};
use medya::{Is, Medya, Parca, Resim};
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tema::*;
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{IDropTarget, OleInitialize, RegisterDragDrop};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentThread, SetThreadInformation, SetThreadPriority, ThreadPowerThrottling, THREAD_POWER_THROTTLING_CURRENT_VERSION, THREAD_POWER_THROTTLING_EXECUTION_SPEED, THREAD_POWER_THROTTLING_STATE, THREAD_PRIORITY_HIGHEST};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, GetCapture, RegisterHotKey, SetFocus, UnregisterHotKey, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_CONTROL, VK_SHIFT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VIRTUAL_KEY, VK_D, VK_K, VK_P, VK_SPACE, VK_LWIN, GetKeyState, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::Input::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use yay::Yay;

const WM_MEDYA: u32 = WM_APP + 1;
const WM_KOTA: u32 = WM_APP + 2;
const WM_TEPSI: u32 = WM_APP + 3;
const WM_SES: u32 = WM_APP + 4;
const WM_AYGIT: u32 = WM_APP + 5;
const WM_PARLAK: u32 = WM_APP + 6;
const WM_RAF: u32 = WM_APP + 7;
const WM_EK: u32 = WM_APP + 8;
const WM_AYNA: u32 = WM_APP + 9;
const WM_SES_SIMGE: u32 = WM_APP + 10;
const WM_ARKA: u32 = WM_APP + 11;
const WM_PANO: u32 = WM_APP + 12;
const WM_SES_LISTE: u32 = WM_APP + 13;
const WM_SURUM: u32 = WM_APP + 14;
/// `WM_SURUM` alan pencere
static SURUM_PENCERESI: AtomicIsize = AtomicIsize::new(0);
const WM_ARAMA: u32 = WM_APP + 41;
/// Ctrl+Boşluk; 0-8 sayfaların kısayolları
const K_ARAMA: i32 = 100;
const Z_AC: usize = 1;
const Z_KAPA: usize = 2;
const Z_SANIYE: usize = 3;
const Z_BILDIRIM: usize = 4;
const Z_KOPYA: usize = 5;
const Z_BASKI: usize = 6;
const Z_EKRAN: usize = 7;
const Z_SES: usize = 8;
const Z_ODAK: usize = 9;
const Z_PANO: usize = 10;
const Z_KILIT: usize = 11;
const Z_KART: usize = 12;
/// `HSHELL_FLASH`: görev çubuğundaki bir pencere yanıp söndü
const YANDI: usize = 0x8006;
/// Kısayolla açılan arama odağı alamazsa bu aralıkla, en çok bu kadar kez dener
const ODAK_MS: u32 = 60;
const ODAK_DENEME: u8 = 10;

enum Olay {
    Fare(f32, f32),
    FareCikti,
    /// Basıldı mı, nerede. Konum tıklamanın kendisinden gelir: araya giren FareCikti tıklamayı düşürmesin
    Bas(bool, f32, f32),
    /// Basılıyken fare başka pencereye geçti (menü, kilit ekranı): bırakma iletisi gelmez
    KapmaGitti,
    /// Diş sayısı, Shift basılı
    Teker(f32, bool),
    Zaman(usize),
    Medya,
    Kota,
    Ekran,
    Menu,
    Ses(f32, bool),
    Aygit,
    /// Değer; `true` ise açılıştaki ilk okuma
    Parlaklik(f32, bool),
    Pil,
    Pano,
    /// Arka planda okunan fotoğraf geldi ya da (true) karttaki fotoğraf panoya yazıldı
    PanoFoto(bool),
    RafResmi,
    Birakma(raf::Birakma),
    Ek,
    Ayna,
    SesSimge,
    /// İstenen ses listesi okundu
    SesListe,
    /// Cam için ekran görüntüsü hazır
    Arka,
    Karakter(u16),
    /// Yazarken başka pencereye geçildi
    OdakGitti,
    Kisayol(usize),
    Tus(u16, bool, bool),
    /// Aramaya simge ya da yeni dosya listesi geldi
    Arama,
    /// Fare yukarı itildi; yalnızca imleç üst kenardayken dinlenir
    Itme(i32),
    /// Herhangi bir yere tıklandı; yalnızca arama odak beklerken işe yarar
    Tiklandi,
    /// Caps, Num ya da Scroll Lock'a basıldı
    KilitTusu(u16),
    /// Odessa güç modunu değiştirdi: eski ve yeni, `GUC_MODLARI` sırası
    GucModu(usize, usize),
    /// Bir pencere görev çubuğunda yanıp söndü
    Yandi(isize),
    SteamBildirimi,
    /// Güncellemenin durumu değişti
    Surum,
    /// Yapay zekâ izin ya da cevap bekliyor
    Bekliyor(mesaj::Mesaj),
    /// Arama açıksa yalnız onu kapatır, değilse çıkar
    Kapat,
    Cik,
}

thread_local!(static OLAYLAR: RefCell<Vec<Olay>> = const { RefCell::new(Vec::new()) });
static GEZGIN_KURULDU: AtomicU32 = AtomicU32::new(0);
static GUC_MODU: AtomicU32 = AtomicU32::new(0);
static KABUK: AtomicU32 = AtomicU32::new(0);

/// Pencere işlevi yalnızca olayı kaydeder; iş ana döngüde yapılır. Böylece iç içe çağrı durumu bozamaz.
unsafe extern "system" fn pencere(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (lp.0 as i16 as f32, (lp.0 >> 16) as i16 as f32);
    let olay = match m {
        WM_MOUSEMOVE => {
            let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            Olay::Fare(x, y)
        }
        WM_MOUSELEAVE => Olay::FareCikti,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => Olay::Bas(true, x, y),
        WM_LBUTTONUP => Olay::Bas(false, x, y),
        WM_CAPTURECHANGED => Olay::KapmaGitti,
        WM_RBUTTONUP => Olay::Menu,
        WM_MOUSEWHEEL => Olay::Teker((wp.0 >> 16) as i16 as f32 / 120.0, wp.0 & 4 != 0),
        WM_TIMER => Olay::Zaman(wp.0),
        WM_SES => Olay::Ses(wp.0 as f32 / 1000.0, lp.0 != 0),
        WM_AYGIT => Olay::Aygit,
        WM_PARLAK => Olay::Parlaklik(wp.0 as f32 / 100.0, lp.0 != 0),
        WM_RAF => Olay::RafResmi,
        WM_EK => Olay::Ek,
        WM_AYNA => Olay::Ayna,
        WM_SES_SIMGE => Olay::SesSimge,
        WM_SES_LISTE => Olay::SesListe,
        WM_ARKA => Olay::Arka,
        WM_SURUM => Olay::Surum,
        WM_PANO => Olay::PanoFoto(wp.0 == 1),
        WM_CHAR => Olay::Karakter(wp.0 as u16),
        WM_KEYDOWN => Olay::Tus(wp.0 as u16, GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0),
        WM_ARAMA => Olay::Arama,
        WM_KILLFOCUS => Olay::OdakGitti,
        WM_INPUT => {
            if let Some(y) = ham_girdi(lp) { OLAYLAR.with(|o| o.borrow_mut().push(y)) }
            return DefWindowProcW(h, m, wp, lp);
        }
        WM_HOTKEY => Olay::Kisayol(wp.0),
        WM_CLIPBOARDUPDATE => Olay::Pano,
        // 1: gösterilecek. Gönderen (Sohbet) başka yanıtta kendi bildirimini çıkarır
        WM_COPYDATA => match bekliyor::al(lp) {
            Some(m) if Oz::Ajan.acik() => {
                OLAYLAR.with(|o| o.borrow_mut().push(Olay::Bekliyor(m)));
                return LRESULT(1);
            }
            _ => return LRESULT(0),
        },
        WM_POWERBROADCAST => {
            OLAYLAR.with(|o| o.borrow_mut().push(Olay::Pil));
            return LRESULT(1);
        }
        WM_MEDYA => Olay::Medya,
        WM_KOTA => Olay::Kota,
        WM_TEPSI => match lp.0 as u32 {
            WM_LBUTTONUP | WM_RBUTTONUP => Olay::Menu,
            _ => return LRESULT(0),
        },
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => Olay::Ekran,
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // Alt+F4 de (SC_CLOSE) buraya WM_CLOSE olarak gelir
        WM_CLOSE => Olay::Kapat,
        WM_DESTROY => Olay::Cik,
        // Kapatma iptal edildiyse (wParam == 0) uygulama açık kalır
        WM_ENDSESSION => if oturum_bitiyor(m, wp.0) { Olay::Cik } else { return LRESULT(0) },
        _ if m != 0 && m == GEZGIN_KURULDU.load(Ordering::Relaxed) => {
            // İleti iki pencereye de gelir; simge yalnız çizilen (tıklama geçirgen) pencerenindir
            if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 { tepsi(h, NIM_ADD) }
            return LRESULT(0);
        }
        _ if m != 0 && m == GUC_MODU.load(Ordering::Relaxed) => {
            // Bu da iki pencereye gelir. Sayılar dışarıdan: tanınmayan mod yok sayılır
            let sira = |n: usize| cizim::GUC_MODLARI.iter().position(|g| g.0 == n);
            match (sira(lp.0 as usize), sira(wp.0)) {
                (Some(e), Some(y)) if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 => Olay::GucModu(e, y),
                _ => return LRESULT(0),
            }
        }
        // Her pencere değişiminde gelir: yalnız yanıp sönme alınır
        _ if m != 0 && m == KABUK.load(Ordering::Relaxed) => if wp.0 == YANDI { Olay::Yandi(lp.0) } else { return LRESULT(0) },
        _ => return DefWindowProcW(h, m, wp, lp),
    };
    OLAYLAR.with(|o| {
        let mut o = o.borrow_mut();
        // Hızlı farede bir kareye birçok hareket düşer: yalnız sonuncusu işlenir
        if matches!((&olay, o.last()), (Olay::Fare(..), Some(Olay::Fare(..)))) { o.pop(); }
        o.push(olay);
    });
    LRESULT(0)
}

unsafe fn ham_girdi(lp: LPARAM) -> Option<Olay> {
    let (mut r, mut n) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
    if GetRawInputData(HRAWINPUT(lp.0 as *mut _), RID_INPUT, Some((&mut r as *mut RAWINPUT).cast()), &mut n, size_of::<RAWINPUTHEADER>() as u32) == u32::MAX { return None }
    if r.header.dwType == RIM_TYPEKEYBOARD.0 {
        // Yalnız kilit tuşlarının basılışı; öbür tuşlara bakılmaz
        let k = r.data.keyboard;
        return (k.Flags & 1 == 0 && [VK_CAPITAL.0, VK_NUMLOCK.0, VK_SCROLL.0].contains(&k.VKey)).then_some(Olay::KilitTusu(k.VKey));
    }
    let f = r.data.mouse;
    if r.header.dwType != RIM_TYPEMOUSE.0 { return None }
    if f.Anonymous.Anonymous.usButtonFlags as u32 & (RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_RIGHT_BUTTON_DOWN | RI_MOUSE_MIDDLE_BUTTON_DOWN) != 0 { return Some(Olay::Tiklandi) }
    (f.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0 == 0 && f.lLastY < 0).then_some(Olay::Itme(-f.lLastY))
}

/// Ham fare: imleç kenarda dursa da itişi, başka pencerede olsa da tıklamayı bildirir
fn fareyi_dinle(h: HWND, ac: bool) {
    ham_dinle(h, 2, ac);
}
/// `aygit`: 2 fare, 6 klavye
fn ham_dinle(h: HWND, aygit: u16, ac: bool) {
    let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: aygit, dwFlags: if ac { RIDEV_INPUTSINK } else { RIDEV_REMOVE }, hwndTarget: if ac { h } else { HWND::default() } };
    unsafe { let _ = RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32); }
}

// Steam masaüstü uyarısının başlığında yalnız bildirim numarası var.
fn steam_uyarisi(ad: &str) -> bool {
    ad.strip_prefix("notificationtoasts_").and_then(|x| x.strip_suffix("_desktop"))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

unsafe extern "system" fn pencere_gorundu(_: HWINEVENTHOOK, _: u32, h: HWND, nesne: i32, alt: i32, _: u32, _: u32) {
    if nesne != 0 || alt != 0 || h.is_invalid() || !Oz::Mesaj.acik() { return }
    if GetAncestor(h, GA_ROOT) != h || !steam_mi(h) { return }
    let mut ad = [0u16; 80];
    let n = GetWindowTextW(h, &mut ad) as usize;
    if steam_uyarisi(&String::from_utf16_lossy(&ad[..n])) {
        OLAYLAR.with(|o| o.borrow_mut().push(Olay::SteamBildirimi));
    }
}

fn steam_mi(h: HWND) -> bool {
    unsafe { arama::kabuk::surec_izi(h) }.is_some_and(|(_, exe)| matches!(exe.to_lowercase().rsplit('\\').next(), Some("steam.exe" | "steamwebhelper.exe")))
}

/// Kilit açık mı. Yeni iş parçacığı güncel durumu okur; odaksız pencereninki eski kalabilir
fn kilit_acik(tus: u16) -> bool {
    std::thread::spawn(move || unsafe { GetKeyState(tus as i32) & 1 != 0 }).join().unwrap_or(false)
}

#[derive(Debug, PartialEq)]
enum OdakKarari { Alindi, Dene, Bekle, Kapat }

/// `bekleyen`: odak hiç alınamadıysa kaç kez denendi, bir kez alındıysa None. `degisti`: öndeki pencere açılıştaki değil
fn odak_karari(bizde: bool, degisti: bool, bekleyen: Option<u8>) -> OdakKarari {
    match bekleyen {
        _ if bizde => OdakKarari::Alindi,
        Some(n) if !degisti => if n < ODAK_DENEME { OdakKarari::Dene } else { OdakKarari::Bekle },
        _ => OdakKarari::Kapat,
    }
}

/// Aynı alana yeniden tıklanırsa yazılan metni korur; yeni açılan not alanını taslakla başlatır
fn yazmayi_baslat(yazan: &mut Option<(Alan, String)>, taslak: &mut notlar::Taslak, a: Alan) {
    if yazan.as_ref().is_some_and(|y| y.0 == a) { return }
    if let Some((Alan::Not, m)) = yazan.take() { taslak.birak(m) }
    let metin = if a == Alan::Not { taslak.al() } else { String::new() };
    *yazan = Some((a, metin));
}

/// Saniyelik kontrolde yeniden çizim gerekip gerekmediği; çizer düştüyse kapalıyken de yenilenir
fn yeniden_ciz(acik: bool, dakika_degisti: bool, cizer_yok: bool) -> bool {
    acik || dakika_degisti || cizer_yok
}

/// Oturum gerçekten kapanıyor mu; kapatma iptal edilince Windows `wParam = 0` gönderir
fn oturum_bitiyor(m: u32, wp: usize) -> bool {
    m == WM_ENDSESSION && wp != 0
}

struct Uygulama {
    gorunen: HWND,
    girdi: HWND,
    olcek: f32,
    cizer: Option<Cizer>,
    medya: Medya,
    ses: Option<sistem::Ses>,
    mikser: mikser::Mikser,
    /// Beklenen ses listesinin satırları kaymadan, hazır gelsin
    ses_aninda: bool,
    /// Tekerleğin tam puana ulaşmamış payı ve ait olduğu satır
    teker: (u32, f32),
    raf: raf::Raf,
    raf_resimleri: Receiver<raf::Bilgi>,
    pano: pano::Pano,
    /// Pano meşguldü: kaç kez daha denenecek
    pano_deneme: u8,
    pano_foto: Arc<Mutex<Vec<pano::Foto>>>,
    kopyalanan: Option<usize>,
    kotalar: Arc<Mutex<[KotaHali; kota::SAYI]>>,
    yenile: Sender<()>,
    parca: Option<Parca>,
    eski_kapak: Option<Arc<Resim>>,
    odak: Odak,
    pil: Option<(u8, bool)>,
    dakika: u16,
    acik: bool,
    gizli: bool,
    /// Öndeki pencere tam ekran (oyun, video)
    tam: bool,
    suruklenen: bool,
    hareketli: bool,
    /// Windows'ta saydamlık efektleri açık mı
    saydam: bool,
    arka: Option<Arc<ayna::Kare>>,
    yeni_arka: Arc<Mutex<Option<Arc<ayna::Kare>>>>,
    /// Z_AC kurulu: fare kıpırdadıkça açılma ertelenmez
    acilacak: bool,
    /// Gövdenin sol üstüne göre
    fare: Option<(f32, f32)>,
    /// Basılan öğe ve basıldığı yer
    basilan: Option<(Hedef, (f32, f32))>,
    sayfa: Sayfa,
    eski_sayfa: Sayfa,
    bildirim: Option<Bildirim>,
    bildirim_acik: bool,
    /// Aynı Steam uyarısı hem pencere açabilir hem görev çubuğunda yanıp sönebilir.
    steam_yandi: Option<Instant>,
    /// Fare mesaj bildiriminin üstünde
    mesaj_ustunde: bool,
    w: Yay,
    h: Yay,
    p: Yay,
    calan: Yay,
    muzik: Yay,
    gecis: Yay,
    sayfa_t: Yay,
    bildirim_t: Yay,
    kilit_t: Yay,
    kilit_tus: u16,
    guc_t: Yay,
    guc_halka: Yay,
    sekme: Yay,
    belir: Yay,
    seviye: Yay,
    bas: Option<(Hedef, Yay)>,
    kaydir: Yay,
    isik: Vec<(Hedef, Yay)>,
    cubuk: [f32; 5],
    /// Son sıradaki en yüksek ses; çubuklar buna göre ölçeklenir ki kısık seste de oynasın
    tepe: f32,
    basla: Instant,
    kirli: bool,
    ek: ek::Ek,
    ayna: Option<ayna::Ayna>,
    notlar: notlar::Notlar,
    /// Odak gidince kaybolmasın diye saklanan yarım not
    taslak: notlar::Taslak,
    /// Yazılan alan ve metin; yazarken Notch kapanmaz
    yazan: Option<(Alan, String)>,
    /// Yazma bitince geri dönülecek pencere
    onceki: HWND,
    soz: Option<String>,
    uyanik: bool,
    /// Notch açıkken, gizliyken ya da başka kalıcı bildirim görünürken bekleyenler
    bekleyen: bildirim::Sira,
    cikik: Yay,
    /// Kenara itiş dinleniyor mu, şimdiye dek ne kadar itildi, son itiş
    itis: Option<(i32, Instant)>,
    /// Fare: pencerenin üst ortasına göre
    fare_orta: Option<(f32, f32)>,
    /// Sayfa kısalınca fare dışarıda kalmasın diye korunan eski boy
    tutulan: (f32, f32),
    son_girdi: (f32, f32),
    arama: arama::Arama,
    /// Aramadan önceki sayfa; Notch fareyle açılınca o gelir
    aramadan_once: Sayfa,
    /// Arama farenin altında kapandı: fare çentikten bir kez ayrılmadan Notch kendiliğinden açılmaz
    fare_beklesin: bool,
    /// Ctrl+Boşluk başka programda: saniyede bir yeniden istenir
    kisayol_bekliyor: bool,
    /// `--dene-arama`: arama odak almadan açılır, odak yok diye kapanmaz
    odaksiz: bool,
    /// Arama açık ama odak hiç alınamadı: kaç kez denendi
    odak_bekleyen: Option<u8>,
    duzen: duzen::Duzen,
    /// Sistem sayfası düzenleniyor
    sistem_duzen: bool,
    /// Ekran parlaklığı, 0-1; ayarlanamıyorsa yok
    parlak: Option<f32>,
    parlak_yaz: Sender<u8>,
    /// Parlaklığı en son Notch'un değiştirdiği an
    parlak_an: Option<Instant>,
    /// Ayarlar'da açık bölüm
    ayar_bolum: usize,
    ustunde_widget: Option<duzen::Widget>,
    ayrinti: Option<usize>,
    /// Argus kartı: görünürlüğü, seçili kutunun yeri, içerik geçişi; son ölçüm kapanırken de durur
    kart: Yay,
    kart_yer: Yay,
    kart_ic: Yay,
    kart_tur: usize,
    kart_sayfada: bool,
    kart_eski: Option<(usize, Arc<argus::Veri>)>,
    /// Ayarlarda sürükleme başladıysa bırakınca aç/kapa çalışmaz
    surukle_tasindi: bool,
    /// `girdi` penceresinin sol kenarı, ekran ortasına göre (nokta)
    girdi_sol: f32,
    /// `girdi` penceresinin son yeri (x, y, en, boy) ve bölgesi (soldan, sağa); bölge yoksa boş
    girdi_yeri: Option<GirdiYeri>,
    /// Ekranın tazeleme hızı; bilinmiyorsa 0
    hz: f32,
}

type GirdiYeri = ((i32, i32, i32, i32), Vec<(i32, i32, i32)>);

/// Win ile birlikte tuşa basılmış gibi yapar
fn win_tusu(t: VIRTUAL_KEY) {
    for (t, b) in [(VK_LWIN, 0), (t, 0), (t, KEYEVENTF_KEYUP.0), (VK_LWIN, KEYEVENTF_KEYUP.0)] { unsafe { keybd_event(t.0 as u8, 0, KEYBD_EVENT_FLAGS(b), 0) } }
}

impl Uygulama {
    fn sahne(&self) -> Sahne {
        let simdi = kota::simdi();
        let mut kotalar = *self.kotalar.lock().unwrap();
        for k in &mut kotalar {
            if let KotaHali::Var(k) = k { k.guncelle(simdi) }
        }
        let o = self.ek.ortak.lock().unwrap();
        // Kapalıyken sayfalar görünmez: listeleri her karede kopyalanmaz
        let acik = self.p.x > 0.0;
        Sahne {
            parca: self.parca.clone(), eski_kapak: self.eski_kapak.clone(), kotalar, simdi, tarih: tarih(),
            w: self.w.x, h: self.h.x, acik: self.p.x, calan: self.calan.x, muzik: self.muzik.x, gecis: self.gecis.x,
            sayfa: self.sayfa, eski_sayfa: self.eski_sayfa, sayfa_t: self.sayfa_t.x, sekme: self.sekme.x, belir: self.belir.x, seviye: self.seviye.x,
            kirp: (self.w.x - self.w.hedef).abs() > 0.5 || (self.h.x - self.h.hedef).abs() > 0.5, bas: self.bas.map(|(h, y)| (h, y.x)),
            bildirim: self.bildirim.clone(), bildirim_t: self.bildirim_t.x, kilit_t: self.kilit_t.x, guc_t: self.guc_t.x, guc_halka: self.guc_halka.x,
            cubuk: self.cubuk, isik: self.isik.iter().map(|(h, y)| (*h, y.x)).collect(), basili: self.basilan.map(|b| b.0),
            kanallar: if acik { self.mikser.0.iter().map(|s| sistem::Kanal { gor: s.gor.x, ..s.k.clone() }).collect() } else { vec![] }, raf: if acik { self.raf.ogeler.clone() } else { vec![] }, pano: if acik { self.pano.0.clone() } else { Default::default() }, kopyalanan: self.kopyalanan,
            kaydir: self.kaydir.x, odak: self.odak, suruklenen: self.suruklenen,
            ayar: ayar::maske(), arka: self.arka.clone(), cikik: self.cikik.x, soz: self.soz.clone(), yazan: self.yazan.clone(), notlar: if acik { self.notlar.0.clone() } else { vec![] }, hava: if acik || self.duzen.gorunen().contains(&duzen::Widget::Hava) { o.hava.clone() } else { Default::default() }, olcum: o.olcum, argus: o.argus.clone(), kart: cizim::KartHali { tur: self.kart_tur, sayfada: self.kart_sayfada, g: self.kart.x, yer: self.kart_yer.x, ic: self.kart_ic.x, eski: self.kart_eski.clone() },
            denetim: [o.anahtar[0], o.anahtar[1], o.anahtar[2], Some(self.uyanik), o.anahtar[3], o.anahtar[4], o.anahtar[5], o.anahtar[6]], parlak: self.parlak, ajanlar: if acik { o.ajanlar.clone() } else { vec![] }, ayna: self.ayna.as_ref().map(|a| a.hal()).unwrap_or_default(),
            arama: if acik && [self.sayfa, self.eski_sayfa].contains(&Sayfa::Arama) { self.arama.gorunus() } else { Default::default() },
            duzen: self.duzen.clone(), pil: self.pil, ses: self.mikser.0.first().map(|s| (s.k.duzey, s.k.sessiz)),
            bekleyen_not: self.notlar.0.iter().filter(|n| !n.bitti).count(), calisan_ajan: o.ajanlar.iter().filter(|a| a.calisiyor).count(), ustunde_widget: self.ustunde_widget,
            sistem_duzen: self.sistem_duzen, ayar_bolum: self.ayar_bolum, guncelleme: guncelle::durum(),
            suruklenen_ayar: self.surukle_tasindi.then(|| self.basilan.map(|b| b.0)).flatten(),
        }
    }

    fn metin_olc(&self, m: &str) -> f32 {
        self.cizer.as_ref().map_or_else(|| m.chars().count() as f32 * 7.2, |c| c.yazi_olc(m))
    }

    /// Gövdenin varacağı boy
    fn boy(&self) -> (f32, f32) {
        if self.araniyor() { return self.arama.boy() }
        if self.acik {
            let ajan = !self.ek.ortak.lock().unwrap().ajanlar.is_empty();
            if self.sayfa == Sayfa::Sistem {
                let y = cizim::sayfalar::SistemYeri::yeni(&self.duzen, self.sistem_duzen);
                return (y.w, y.h);
            }
            return (sayfa_genisligi(self.sayfa, self.parca.is_some(), ayar::maske(), &self.duzen, ajan), sayfa_yuksekligi(self.sayfa));
        }
        if let (Some(b), true) = (&self.bildirim, self.bildirim_acik) { return b.boy() }
        let w = match () {
            _ if self.odak.surer() && self.calan.hedef > 0.5 => KAPALI_SAYACLI,
            _ if self.soz.is_some() && !self.odak.surer() => SOZ_W,
            _ if !self.odak.surer() && self.duzen.yer == duzen::Yer::Icinde => {
                let s = self.sahne();
                cizim::widget::ic_yerlesim(&self.duzen, &s, self.ustunde_widget, |m| self.metin_olc(m)).1
            }
            _ => KAPALI.0,
        };
        (w, KAPALI.1)
    }

    /// "Üste bastırınca çık" açıkken boşta saklı durur
    fn sakli(&self) -> bool {
        Oz::Bastir.acik() && !self.acik && !self.bildirim_acik
    }

    /// Fareyi alan alan: açıkken sayfa çubuğunu da kapsar
    fn girdi_boyu(&self) -> (f32, f32) {
        let (w, h) = self.asil_girdi_boyu();
        if self.acik { (w.max(self.tutulan.0), h.max(self.tutulan.1)) } else { (w, h) }
    }

    fn asil_girdi_boyu(&self) -> (f32, f32) {
        if self.sakli() { return (0.0, 0.0) }
        let (w, h) = self.boy();
        // Hap ayarında üstteki boşluk da fareyi alır: imleci kenara dayamak yetsin
        let h = h + bosluk(ayar::maske());
        if self.araniyor() { return (w, h) }
        if self.acik { (w.max(sayfalar(ayar::maske(), &self.duzen).count() as f32 * SEKME_W + 90.0), h + SEKME_ARA + SEKME_H + 6.0) } else { (w, h) }
    }

    /// Windows "hep üstte" pencereyi de sıradan pencerelerin altına düşürebiliyor; yeniden istemek geri çıkarır
    fn one_al(&self) {
        for h in [self.girdi, self.gorunen] { unsafe { let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER); } }
    }

    fn karti_hedefle(&mut self) {
        // Sistem sayfasında kutuların sırası kullanıcının düzenindedir
        let hedef = self.ayrinti.and_then(|i| match self.acik {
            false => Some((i, i)),
            true if self.sayfa == Sayfa::Sistem && !self.sistem_duzen => cizim::sayfalar::SistemYeri::olcum_sirasi(&self.duzen, i).map(|sira| (i, sira)),
            true => None,
        });
        if let Some((i, sira)) = hedef {
            if self.kart.x < 0.02 || self.kart_sayfada != self.acik {
                self.kart_sayfada = self.acik;
                self.kart = Yay::yeni(0.0);
                (self.kart_yer, self.kart_ic) = (Yay::yeni(sira as f32), Yay::yeni(1.0));
                self.kart_eski = None;
            } else if i != self.kart_tur {
                self.kart_eski = Some((self.kart_tur, self.ek.ortak.lock().unwrap().argus.clone()));
                self.kart_ic = Yay::yeni(0.0);
                self.kart_ic.git(1.0, YUMUSAK);
            }
            self.kart_tur = i;
            self.kart_yer.git(sira as f32, SEKME);
        }
        self.kart.git(hedef.is_some() as u8 as f32, if hedef.is_some() { AC } else { YUMUSAK });
    }

    fn hedefle(&mut self) {
        self.karti_hedefle();
        let var = self.parca.is_some();
        let calan = self.parca.as_ref().is_some_and(|p| p.oynuyor);
        self.calan.git(calan as u8 as f32, YUMUSAK);
        self.muzik.git(var as u8 as f32, YUMUSAK);
        self.bildirim_t.git((self.bildirim_acik && !self.acik) as u8 as f32, YUMUSAK);
        let (en, boy, p) = if self.acik || self.bildirim_acik { (AC, AC_BOY, AC) } else { (KAPA_EN, KAPA, KAPA) };
        let (w, h) = self.boy();
        self.w.git(w, en);
        self.h.git(h, boy);
        self.p.git(self.acik as u8 as f32, p);
        if let Some(i) = sayfalar(ayar::maske(), &self.duzen).position(|x| x.0 == self.sayfa) {
            self.sekme.git(i as f32, SEKME);
            if self.p.x < 0.05 { self.sekme.otur() }
        }
        self.cikik.git(!self.sakli() as u8 as f32, YUMUSAK);
        // Uygulama sesleri yalnızca liste görünürken okunur
        unsafe { if self.mikser_gorunur() { SetTimer(self.gorunen, Z_SES, SES_BAK_MS, None); } else { let _ = KillTimer(self.gorunen, Z_SES); } }
        // Kamera yalnızca ayna görünürken açık
        let ayna = self.acik && self.sayfa == Sayfa::Ayna && !self.gizli;
        if ayna != self.ayna.is_some() {
            self.ayna = ayna.then(|| ayna::Ayna::ac(sistem::Haber(self.gorunen.0 as isize, WM_AYNA)));
        }
        // Kota yalnız sayfası ya da görünür widget'ı açıkken arka planda okunur
        let kota = duzen::okunacak_kotalar(Oz::Kota.acik(), &self.duzen);
        if kota & !KOTA_GEREKLI.swap(kota, Ordering::Relaxed) != 0 {
            let _ = self.yenile.send(());
        }
        let gorunen = self.duzen.gorunen();
        ek::AJAN_WIDGETI.store(gorunen.contains(&duzen::Widget::Ajan), Ordering::Relaxed);
        // Ses listesi yalnız sayfası açılınca okunur; widget'a ve Sistem sayfasına ilk değer buradan gelir, değişimi `Olay::Ses` bildirir
        if self.mikser.0.is_empty() && (gorunen.contains(&duzen::Widget::Ses) || self.acik && self.sayfa == Sayfa::Sistem) {
            self.ses_aninda = true;
            if let Some(s) = &mut self.ses { s.iste() }
        }
        // Fareyi alan görünmez pencere gövdeyle aynı boydadır; dışındaki tıklama alttaki programa gider
        let onceki = self.tutulan;
        let asil = self.asil_girdi_boyu();
        self.tutulan = match self.fare_orta {
            Some((x, y)) if self.acik && !self.araniyor() && (x.abs() * 2.0 > asil.0 || y > asil.1) => (onceki.0.max(self.son_girdi.0), onceki.1.max(self.son_girdi.1)),
            _ => (0.0, 0.0),
        };
        let (gw, gh) = self.girdi_boyu();
        self.son_girdi = (gw, gh);
        let kart_var = self.kart.hedef > 0.5;
        let (haplar, kart) = if !self.acik && !self.sakli() && self.duzen.yer != duzen::Yer::Kapali || kart_var {
            let mut s = self.sahne();
            s.w = w;
            s.kart.yer = self.kart_yer.hedef;
            (if self.acik { vec![] } else { cizim::widget::yan_yerlesim(&self.duzen, &s, self.ustunde_widget, |m| self.metin_olc(m)) },
                kart_var.then(|| cizim::widget::kart_yeri(&self.duzen, &s, |m| self.metin_olc(m))).flatten().map(|k| k.0))
        } else { (vec![], None) };
        if let Some((bas, son)) = cizim::widget::yan_sinir(&self.duzen, &haplar).or(kart.map(|_| (0.0, gw))) {
            let (r, o) = secili_ekran();
            let orta = (r.left + r.right) / 2;
            // Widget'lar solda da sağda da olabilir: pencere ikisini birden kapsar
            let tasma = (-bas).max(0.0);
            let sol = -gw / 2.0 - tasma;
            self.girdi_sol = sol;
            let px = orta + (sol * o).floor() as i32;
            let pw = ((tasma + son.max(gw)) * o).ceil() as i32;
            let ph = (gh * o).ceil() as i32;
            let mut bolge = vec![((tasma * o).floor() as i32, ((tasma + gw) * o).ceil() as i32, ph)];
            // Açıkken fare alanı sekmeler yüzünden gövdeden geniş olabilir
            let kart = kart.map(|(x, y, en)| (x + (gw - w) / 2.0, en, ((y + IZ_BOY - KAPALI.1 - 5.0 + bosluk(ayar::maske())) * o).ceil() as i32));
            for (x, en, boy) in haplar.iter().map(|h| (h.2, h.3, ph)).chain(kart) {
                bolge.push((((tasma+x)*o).floor() as i32, ((tasma+x+en)*o).ceil() as i32, boy));
            }
            let ph = bolge.iter().map(|b| b.2).max().unwrap_or(ph);
            self.girdiyi_koy(((px, r.top, pw, ph), bolge));
        } else {
            self.girdi_sol = -gw / 2.0;
            let (px, py, pw, _) = self.yer(gw);
            self.girdiyi_koy(((px, py, pw, (gh * self.olcek) as i32), vec![]));
        }
        if let Some((x, y)) = self.fare_orta { self.fare = Some((x + self.boy().0 / 2.0, y - bosluk(ayar::maske()))) }
        self.kirli = true;
    }

    /// Fareyi alan pencereyi taşır. Boy ve bölge değişimi 1-8 ms sürer, 180 Hz'te kare düşürür: yalnız gerçekten değişince yapılır
    fn girdiyi_koy(&mut self, yeni: GirdiYeri) {
        if self.girdi_yeri.as_ref() == Some(&yeni) { return }
        let ((x, y, w, h), bolge) = &yeni;
        unsafe {
            if self.girdi_yeri.as_ref().is_none_or(|e| e.1 != *bolge || !bolge.is_empty() && e.0.3 != *h) {
                let rgn = if bolge.is_empty() { HRGN::default() } else { CreateRectRgn(0, 0, 0, 0) };
                for (sol, sag, boy) in bolge {
                    let pr = CreateRectRgn(*sol, 0, *sag, *boy);
                    CombineRgn(rgn, rgn, pr, RGN_OR);
                    let _ = DeleteObject(pr);
                }
                let _ = SetWindowRgn(self.girdi, rgn, false);
            }
            let _ = SetWindowPos(self.girdi, HWND_TOPMOST, *x, *y, *w, *h, SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            let _ = SetWindowPos(self.gorunen, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
        self.girdi_yeri = Some(yeni);
    }

    /// Gövde, sayfa ve bildirim yerinde: araya giren iş göze batmaz
    fn duruyor(&self) -> bool {
        [&self.w, &self.h, &self.p, &self.sayfa_t, &self.bildirim_t].iter().all(|y| y.x == y.hedef)
    }

    /// Notch boştayken farenin bulunduğu ekrana geçer
    fn ekrani_sec(&mut self) {
        if self.acik || self.bildirim_acik || self.basilan.is_some() || self.suruklenen { return }
        let yeni = if Oz::Ekranlar.acik() {
            let mut p = POINT::default();
            unsafe { if GetCursorPos(&mut p).is_err() { return } MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST).0 as isize }
        } else { 0 };
        if EKRAN.swap(yeni, Ordering::Relaxed) == yeni { return }
        // Yeni ekranda yukarıdan iner
        self.cikik = Yay::yeni(0.0);
        self.yerlestir();
    }

    /// Seçili ekranın üst ortasında `w` noktalık yer: x, y, genişlik (piksel), ölçek
    fn yer(&self, w: f32) -> (i32, i32, i32, f32) {
        let (r, o) = secili_ekran();
        let pw = (w * o).ceil() as i32;
        ((r.left + r.right - pw) / 2, r.top, pw, o)
    }

    fn yerlestir(&mut self) {
        let (w, h) = pencere_boyu();
        let (x, y, pw, o) = self.yer(w);
        if o != self.olcek {
            self.olcek = o;
            // Ekran kartı nesnesini baştan kurmak 60-140 ms dondurur; olmazsa `goster` yine kurar
            if self.cizer.as_mut().is_some_and(|c| c.olcekle(o).is_err()) { self.cizer = None }
        }
        unsafe {
            let _ = SetWindowPos(self.gorunen, HWND_TOPMOST, x, y, pw, (h * o).ceil() as i32, SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            let mut acik = BOOL(1);
            let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&mut acik as *mut BOOL).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            self.hareketli = acik.as_bool();
            self.hz = tazeleme();
            self.girdi_yeri = None;
            self.saydam = windows::UI::ViewManagement::UISettings::new().and_then(|a| a.AdvancedEffectsEnabled()).unwrap_or(false);
        }
        self.hedefle();
    }

    /// Pencere pikselinden gövde noktasına
    fn konum(&mut self, x: f32, y: f32) -> (f32, f32) {
        let o = (x / self.olcek + self.girdi_sol, y / self.olcek);
        self.fare_orta = Some(o);
        // Fare asıl alana döndü: korunan boş alan alttaki pencereye geri verilir
        let a = self.asil_girdi_boyu();
        if self.tutulan.1 > 0.0 && o.0.abs() * 2.0 <= a.0 && o.1 <= a.1 { self.hedefle() }
        (o.0 + self.boy().0 / 2.0, o.1 - bosluk(ayar::maske()))
    }

    fn kutu(&self, h: Hedef) -> Option<cizim::Kutu> {
        self.cizer.as_ref()?.hedefler.iter().find(|x| x.1 == h).map(|x| x.0)
    }

    fn alttaki(&self) -> Option<Hedef> {
        let (x, y) = self.fare?;
        // Kapanmakta olan kart altındaki düğmelerin önünü kesmez
        let kart = self.kart.hedef > 0.5;
        let hedefler = self.cizer.as_ref()?.hedefler.iter().filter(|(_, h)| kart || !matches!(h, Hedef::ArgusKart | Hedef::ArgusAc));
        if self.acik && self.p.x > 0.6 {
            hedefler.rev().find(|(k, _)| x >= k.0 && x < k.0 + k.2 && y >= k.1 && y < k.1 + k.3).map(|x| x.1)
        } else if !self.acik && self.p.x < 0.2 {
            hedefler.rev().find(|(k, h)| matches!(h, Hedef::Widget(_) | Hedef::Olcum(_) | Hedef::ArgusKart | Hedef::ArgusAc) && x >= k.0 && x < k.0 + k.2 && y >= k.1 && y < k.1 + k.3).map(|x| x.1)
        } else {
            None
        }
    }

    fn isiklari_guncelle(&mut self) {
        let u = self.basilan.map(|b| b.0).or(self.alttaki());
        for (h, y) in &mut self.isik { y.git((Some(*h) == u) as u8 as f32, YUMUSAK) }
        if let Some(h) = u.filter(|h| !self.isik.iter().any(|x| x.0 == *h)) {
            let mut y = Yay::yeni(0.0);
            y.git(1.0, YUMUSAK);
            self.isik.push((h, y));
        }
        match (self.basilan.map(|b| b.0), &mut self.bas) {
            (Some(h), Some((eski, y))) if *eski == h => y.git(1.0, BAS),
            (Some(h), bas) => { let mut y = Yay::yeni(0.0); y.git(1.0, BAS); *bas = Some((h, y)) }
            (None, Some((_, y))) => y.git(0.0, BIRAK),
            _ => {}
        }
        self.kirli = true;
    }

    fn sayfaya(&mut self, s: Sayfa) {
        if s == self.sayfa { return }
        self.yazmayi_birak();
        if self.araniyor() { self.odagi_geri_ver() }
        let arama = s == Sayfa::Arama || self.sayfa == Sayfa::Arama;
        if s == Sayfa::Sistem { self.sistem_duzen = false }
        let once = std::mem::replace(&mut self.sayfa, s);
        let t = self.sayfa_t.x.clamp(0.0, 1.0);
        if self.p.x < 0.05 {
            // Kapalıyken sayfa görünmez: çentik doğrudan yenisine açılır
            (self.eski_sayfa, self.sayfa_t) = (s, Yay::yeni(1.0));
        } else if s == self.eski_sayfa {
            self.eski_sayfa = once;
            self.sayfa_t.cevir();
        } else if arama || t >= 0.5 {
            // Yarım belirmiş sayfa görünürlüğünü koruyarak gider
            self.eski_sayfa = once;
            self.sayfa_t = Yay::yeni(if s == Sayfa::Arama { 0.0 } else { 1.0 - t });
        }
        // Aradaki sayfa daha belirmediyse geçiş ondan değil, asıl görünenden sürer
        self.sayfa_t.git(1.0, SAYFA);
        self.kaydir = Yay::yeni(0.0);
        self.hedefle();
    }

    fn yeni_steam_uyarisi(&mut self) -> bool {
        let simdi = Instant::now();
        self.steam_yandi.replace(simdi).is_none_or(|t| simdi.duration_since(t) > Duration::from_secs(3))
    }

    fn bildir(&mut self, b: Bildirim) {
        let izin = match b {
            Bildirim::Ses(..) | Bildirim::Parlaklik(_) => Oz::Ses.acik(),
            Bildirim::Pil(..) => Oz::Pil.acik(),
            Bildirim::Aygit(_) => Oz::Aygit.acik(),
            Bildirim::Sarki => Oz::Sarki.acik(),
            Bildirim::Kilit(..) => Oz::Kilit.acik(),
            Bildirim::Guc(..) => Oz::Guc.acik(),
            Bildirim::Mesaj(ref m) if m.app.ajan() => Oz::Ajan.acik(),
            Bildirim::Mesaj(_) => Oz::Mesaj.acik(),
            _ => true,
        };
        if !izin { return }
        if self.gizli || self.acik {
            self.bekleyen.ekle(b, Instant::now());
            return;
        }
        // Aynı kişi üst üste yazarsa ekrandaki bildirim yenilenir
        if let (Bildirim::Mesaj(y), Some(e)) = (&b, self.mesaj()) {
            if e.ayni_kisi(y) {
                self.bildirim = Some(b);
                return self.mesaji_goster(self.mesaj_ustunde);
            }
        }
        if bildirim::kalici(&b) && self.bildirim_acik && self.bildirim.as_ref().is_some_and(bildirim::kalici) {
            self.bekleyen.ekle(b, Instant::now());
            return;
        }
        if let Bildirim::Kilit(ad, acik) = b {
            let hedef = acik as u8 as f32;
            // Aynı kilit ekrandaysa olduğu yerden döner; yeni bildirimde eski hâlinden başlar ki hareket görünsün
            if !(self.bildirim_acik && matches!(self.bildirim, Some(Bildirim::Kilit(once, _)) if once == ad)) { self.kilit_t = Yay::yeni(1.0 - hedef) }
            self.kilit_t.git(hedef, KILIT);
        }
        // Aynı bildirim yenilenirse olduğu yerden sürer, başkası gelirse içerik kendini yeniden gösterir
        let ayni = self.bildirim_t.x > 0.05 && matches!(b, Bildirim::Ses(..) | Bildirim::Parlaklik(_) | Bildirim::Kilit(..) | Bildirim::Guc(..) | Bildirim::Sarki)
            && self.bildirim.as_ref().is_some_and(|e| std::mem::discriminant(e) == std::mem::discriminant(&b));
        if let Bildirim::Ses(v, _) | Bildirim::Parlaklik(v) = b {
            if !ayni { self.seviye = Yay::yeni(v) }
            self.seviye.git(v, DUZEY);
        }
        if !ayni {
            self.belir = Yay::yeni(0.0);
            self.belir.git(1.0, BELIR);
            if self.bildirim_t.x > 0.5 { self.bildirim_t = Yay::yeni(0.5) }
        }
        let sure = if matches!(b, Bildirim::Ses(..) | Bildirim::Parlaklik(_)) { BILDIRIM_MS } else { UZUN_BILDIRIM_MS };
        self.bildirim = Some(b);
        self.bildirim_acik = true;
        // Fare zaten üstündeyse ilk kıpırtıda metin açılır
        self.mesaj_ustunde = false;
        unsafe { SetTimer(self.gorunen, Z_BILDIRIM, sure, None); }
        self.hedefle();
    }

    /// Ekrandaki mesaj bildirimi
    fn mesaj(&self) -> Option<&mesaj::Mesaj> {
        match &self.bildirim { Some(Bildirim::Mesaj(m)) if self.bildirim_acik && !self.acik => Some(m), _ => None }
    }

    /// Üstüne gelinince metin açılır ve bildirim bekler; çekilince kapanır, süresi baştan başlar
    fn mesaji_goster(&mut self, goster: bool) {
        let Some(m) = self.mesaj() else { return };
        // Metni olmayan (Steam) da üstündeyken gitmez
        let satir = if goster && !m.app.ajan() { self.cizer.as_ref().map_or(1, |c| c.mesaj_satiri(&m.metin)) } else { 0 };
        if let Some(Bildirim::Mesaj(m)) = &mut self.bildirim { m.satir = satir }
        unsafe { if goster { let _ = KillTimer(self.gorunen, Z_BILDIRIM); } else { SetTimer(self.gorunen, Z_BILDIRIM, UZUN_BILDIRIM_MS, None); } }
        self.hedefle();
    }

    fn sonraki_bildir(&mut self) -> bool {
        if self.gizli || self.acik || self.bildirim_acik { return false }
        let Some(b) = self.bekleyen.sonraki(Instant::now()) else { return false };
        self.bildir(b);
        true
    }

    fn ac(&mut self, ac: bool) {
        // Arama yalnız kısayolla gelir; Notch başka yoldan açılınca önceki sayfa görünür
        if ac && !self.acik && self.sayfa == Sayfa::Arama { self.sayfaya(self.aramadan_once) }
        self.acilisi_degistir(ac);
    }

    fn acilisi_degistir(&mut self, ac: bool) {
        // Kapanışı bitmemişse Notch kendi görüntüsünü alırdı; eldeki kalır
        if ac && !self.acik && self.p.x < 0.05 { self.arkayi_iste() }
        let araniyordu = self.araniyor();
        if ac && !self.acik { self.sistem_duzen = false }
        self.acik = ac;
        if ac {
            self.ayrinti = None;
            self.ustunde_widget = None;
            self.bildirim_acik = false;
            unsafe { let _ = KillTimer(self.gorunen, Z_BILDIRIM); }
            if self.sayfa == Sayfa::Ana { self.kaydir = Yay::yeni(0.0) }
            self.kanallari_oku(true);
            self.olc();
        } else {
            self.yazmayi_birak();
            if araniyordu { self.odagi_geri_ver() }
        }
        self.hedefle();
        self.fare_beklesin = araniyordu && !ac && self.fare_ustunde();
        if !ac { self.sonraki_bildir(); }
    }

    /// Görüntü, cam belirmeye başlamadan arka plandan gelir; açılma onu beklemez
    fn arkayi_iste(&mut self) {
        self.arka = None;
        let mut r = RECT::default();
        if !self.saydam || !Oz::Cam.acik() || unsafe { GetWindowRect(self.gorunen, &mut r) }.is_err() { return }
        let (hedef, haber) = (self.yeni_arka.clone(), haberci(self.gorunen, WM_ARKA));
        std::thread::spawn(move || {
            let k = arkayi_al(r);
            *hedef.lock().unwrap() = k;
            haber();
        });
    }

    fn acmayi_kur(&mut self, kur: bool) {
        if kur == self.acilacak { return }
        self.acilacak = kur;
        unsafe { if kur { SetTimer(self.gorunen, Z_AC, ACILMA_GECIKMESI_MS, None); } else { let _ = KillTimer(self.gorunen, Z_AC); } }
    }

    /// Argus'tan ölçüm ister; ne widget ne Sistem sayfası görünüyorsa bağlantıyı kapattırır
    fn argus_oku(&self) {
        // Widget seçiliyken çentik açılsa da sürer: kapanınca grafik baştan başlamasın
        let gorunur = !self.gizli && (self.acik && self.sayfa == Sayfa::Sistem || !self.sakli() && self.duzen.gorunen().contains(&duzen::Widget::Argus));
        let _ = self.ek.argus.send(gorunur.then_some(self.ayrinti.unwrap_or(4)));
    }

    fn olc(&self) {
        self.argus_oku();
        if self.acik && self.sayfa == Sayfa::Sistem { let _ = self.ek.sistem.send(ek::Emir::Olc); }
    }

    fn yazmaya_basla(&mut self, a: Alan) {
        unsafe {
            if self.yazan.is_none() { self.onceki = GetForegroundWindow() }
            let _ = SetForegroundWindow(self.girdi);
            let _ = SetFocus(self.girdi);
        }
        yazmayi_baslat(&mut self.yazan, &mut self.taslak, a);
    }

    fn yazmayi_birak(&mut self) {
        let Some((alan, m)) = self.yazan.take() else { return };
        if alan == Alan::Not { self.taslak.birak(m) }
        self.odagi_geri_ver();
        self.kirli = true;
    }

    /// Aramaya odağı ister; Windows vermediyse zamanlayıcı yeniden dener
    fn odagi_al(&mut self) {
        let alindi = unsafe {
            let oldu = SetForegroundWindow(self.girdi).as_bool() && GetForegroundWindow() == self.girdi;
            if oldu { let _ = SetFocus(self.girdi); }
            oldu
        };
        self.odak_bekle(if alindi { None } else { Some(self.odak_bekleyen.unwrap_or(0).saturating_add(1)) });
    }

    fn odak_bekle(&mut self, n: Option<u8>) {
        let degisti = n.is_some() != self.odak_bekleyen.is_some();
        self.odak_bekleyen = n;
        unsafe { if n.is_some() { SetTimer(self.gorunen, Z_ODAK, ODAK_MS, None); } else { let _ = KillTimer(self.gorunen, Z_ODAK); } }
        // Odak yokken dışarı tıklama yalnızca ham fareden duyulur
        if degisti { self.fare_dinlemesini_kur() }
    }

    fn odagi_yokla(&mut self) {
        if !self.araniyor() || self.odaksiz { return }
        let f = unsafe { GetForegroundWindow() };
        // Pencere geçişi sırasında öndeki pencere kısa süre boş olabilir
        let degisti = !f.is_invalid() && !self.onceki.is_invalid() && f != self.onceki;
        match odak_karari(f == self.girdi, degisti, self.odak_bekleyen) {
            OdakKarari::Alindi => self.odak_bekle(None),
            OdakKarari::Dene => self.odagi_al(),
            OdakKarari::Bekle => unsafe { let _ = KillTimer(self.gorunen, Z_ODAK); },
            OdakKarari::Kapat => self.ac(false),
        }
    }

    fn odagi_geri_ver(&mut self) {
        self.odak_bekle(None);
        unsafe {
            // Kullanıcı kendisi başka pencereye geçtiyse karışma
            if GetForegroundWindow() == self.girdi { let _ = SetForegroundWindow(self.onceki); }
        }
    }

    /// İmleç Notch'un fare alan penceresinde mi; o pencere yeni boyunu animasyonsuz alır
    fn fare_ustunde(&self) -> bool {
        let (mut p, mut r) = (POINT::default(), RECT::default());
        unsafe { GetCursorPos(&mut p).is_ok() && GetWindowRect(self.girdi, &mut r).is_ok() && PtInRect(&r, p).as_bool() }
    }

    fn araniyor(&self) -> bool {
        self.acik && self.sayfa == Sayfa::Arama
    }

    /// Çentik arama çubuğuna dönüşür; ikinci basış geri kapatır
    fn aramayi_ac(&mut self) {
        if self.araniyor() { return self.ac(false) }
        // Tam ekran oyunun odağı çalınmaz
        if self.gizli || unsafe { SHQueryUserNotificationState() }.is_ok_and(|d| d == QUNS_RUNNING_D3D_FULL_SCREEN) { return }
        // Odak zaten Notch'ta: önceki pencereye gidip gelmesin
        if let Some((Alan::Not, m)) = self.yazan.take() { self.taslak.birak(m) }
        // Odak ilk iş istenir: öne geçme hakkı sonraki tuşla (Ctrl'nin bırakılması) öndeki programa dönebilir
        if !self.odaksiz {
            let f = unsafe { GetForegroundWindow() };
            if f != self.girdi { self.onceki = f }
            self.odagi_al();
        }
        // Kapanırken yeniden açılan arama yazısını seçili tutar, içerik birden silinmez
        if self.sayfa == Sayfa::Arama && self.p.x > 0.05 { self.arama.hepsini_sec() } else { self.arama.ac(self.olcek) }
        if self.sayfa != Sayfa::Arama { self.aramadan_once = self.sayfa }
        self.sayfaya(Sayfa::Arama);
        if !self.acik { self.acilisi_degistir(true) }
        unsafe { let _ = KillTimer(self.gorunen, Z_KAPA); }
        self.acmayi_kur(false);
    }

    fn aramadan(&mut self, s: arama::Sonra) {
        match s {
            arama::Sonra::Kal => {}
            arama::Sonra::Kapat => return self.ac(false),
            arama::Sonra::Ac => {
                // Öne açılan program geçecek; eski pencere araya girmesin
                self.onceki = self.girdi;
                return self.ac(false);
            }
            arama::Sonra::Kopyala(m) => {
                pano::yaz(self.gorunen, &m);
                return self.ac(false);
            }
            arama::Sonra::Yapistir => if let Some(m) = pano::oku(self.gorunen) { self.arama.yaz(&m) },
        }
        self.hedefle();
    }

    fn karakter(&mut self, c: u16) {
        let Some((alan, m)) = &mut self.yazan else { return };
        let alan = *alan;
        match c {
            8 => { m.pop(); }
            // Ctrl+Backspace
            127 => { let n = m.trim_end().rfind(' ').map_or(0, |i| i + 1); m.truncate(n); }
            22 => if let Some(p) = pano::oku(self.gorunen) { m.extend(p.chars().map(|c| if c.is_control() { ' ' } else { c }).take(500)) },
            13 => {
                let m = std::mem::take(m);
                match alan {
                    Alan::Not => {
                        self.notlar.ekle(&m);
                        self.kaydir.git(0.0, YUMUSAK);
                    }
                    Alan::Sehir => {
                        self.yazmayi_birak();
                        let m = m.trim().to_string();
                        if !m.is_empty() {
                            ayar::yaz("sehir.txt", &m);
                            let _ = self.ek.sehir.send(m);
                        }
                    }
                }
            }
            27 => {
                self.yazmayi_birak();
                if alan == Alan::Not { self.taslak.sil() }
            }
            // shortcut: emoji gibi iki parçalı karakterler yazılamaz, yapıştırılabilir
            _ => if let Some(c) = char::from_u32(c as u32).filter(|c| !c.is_control() && m.chars().count() < 500) { m.push(c) },
        }
        self.kirli = true;
    }

    fn sozu_iste(&self) {
        if let Some(p) = self.parca.as_ref().filter(|p| Oz::Sozler.acik() && !p.baslik.is_empty()) {
            // Apple Music albümü de ekler: "Sanatçı — Albüm"
            let sanatci = p.sanatci.split(" — ").next().unwrap_or_default().to_string();
            let _ = self.ek.sarki.send((p.baslik.clone(), sanatci, p.sure));
        }
    }

    fn sozu_guncelle(&mut self) {
        let yeni = self.parca.as_ref().filter(|p| p.oynuyor && Oz::Sozler.acik()).and_then(|p| {
            let o = self.ek.ortak.lock().unwrap();
            ek::soz_satiri(&o.sozler.1, p.konum()).filter(|_| o.sozler.0 == p.baslik).map(String::from)
        });
        if yeni != self.soz {
            let boy = yeni.is_some() != self.soz.is_some();
            self.soz = yeni;
            self.kirli = true;
            if boy { self.hedefle() }
        }
    }

    fn kisayollari_kur(&self) {
        for i in 0..9 {
            unsafe {
                let _ = UnregisterHotKey(self.gorunen, i);
                if Oz::Kisayol.acik() { let _ = RegisterHotKey(self.gorunen, i, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 0x31 + i as u32); }
            }
        }
    }

    fn arama_kisayolunu_kur(&mut self) {
        self.kisayol_bekliyor = unsafe { RegisterHotKey(self.gorunen, K_ARAMA, MOD_CONTROL | MOD_NOREPEAT, VK_SPACE.0 as u32) }.is_err();
    }

    fn ayar_degisti(&mut self, o: Oz) {
        ayar::degistir(o);
        match o {
            Oz::Kisayol => self.kisayollari_kur(),
            Oz::Cam if !o.acik() => self.arka = None,
            Oz::Bastir => self.baskiyi_kur(),
            Oz::Kilit => ham_dinle(self.gorunen, 6, o.acik()),
            Oz::Pano if !o.acik() => self.pano.0.clear(),
            Oz::Sozler => self.sozu_iste(),
            Oz::Hava if o.acik() => { let _ = self.ek.sehir.send(ayar::oku("sehir.txt").trim().into()); }
            _ => {}
        }
        self.hedefle();
    }

    /// İmleç üst kenarda, adanın hizasında mı bakar; öyleyse itişi dinlemeye başlar
    fn kenara_bak(&mut self) {
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        let (x, y, w, _) = self.yer(KAPALI.0);
        let kenarda = self.sakli() && !self.gizli && p.y <= y && p.x >= x && p.x < x + w;
        if kenarda != self.itis.is_some() {
            self.itis = kenarda.then(|| (0, Instant::now()));
            self.fare_dinlemesini_kur();
        }
    }

    fn fare_dinlemesini_kur(&self) {
        fareyi_dinle(self.gorunen, self.itis.is_some() || self.odak_bekleyen.is_some());
    }

    fn itildi(&mut self, n: i32) {
        let Some((top, son)) = &mut self.itis else { return };
        // Ara verilen itişler birikmesin
        if son.elapsed() > Duration::from_millis(400) { *top = 0 }
        (*top, *son) = (*top + n, Instant::now());
        if *top >= BASKI {
            self.ac(true);
            self.kenara_bak();
            // Fare üstüne gelmezse kapanır
            unsafe { SetTimer(self.gorunen, Z_KAPA, 1500, None); }
        }
    }

    fn baskiyi_kur(&mut self) {
        unsafe {
            if Oz::Bastir.acik() { SetTimer(self.gorunen, Z_BASKI, 60, None); } else { let _ = KillTimer(self.gorunen, Z_BASKI); }
        }
        self.kenara_bak();
    }

    fn denetim(&mut self, i: usize) {
        unsafe {
            match i {
                0..=2 => { let _ = self.ek.sistem.send(ek::Emir::Cevir(i)); }
                3 => {
                    self.uyanik = !self.uyanik;
                    SetThreadExecutionState(if self.uyanik { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS });
                }
                4 => {
                    // Notch görüntüye girmesin
                    self.ac(false);
                    raf::ac(std::path::Path::new("ms-screenclip:"));
                }
                5 => raf::ac(std::path::Path::new("livecaptions.exe")),
                6 => win_tusu(VK_D),
                8..=11 => { let _ = self.ek.sistem.send(ek::Emir::Cevir(i - 5)); }
                12 | 13 => {
                    // Windows'un kendi paneli açılır; Notch önünde durmasın
                    self.ac(false);
                    win_tusu(if i == 12 { VK_K } else { VK_P });
                }
                _ => { let _ = LockWorkStation(); }
            }
        }
    }

    fn parlakligi_ayarla(&mut self, v: f32) {
        let v = (v.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        if self.parlak.is_none_or(|p| p == v) { return }
        (self.parlak, self.parlak_an) = (Some(v), Some(Instant::now()));
        let _ = self.parlak_yaz.send((v * 100.0).round() as u8);
        self.kirli = true;
    }

    fn mikser_gorunur(&self) -> bool {
        self.acik && !self.gizli && self.sayfa == Sayfa::Ana && Oz::Mikser.acik()
    }

    /// `aninda`: liste yeni göründü, satırlar kayarak gelmesin
    fn kanallari_oku(&mut self, aninda: bool) {
        if !self.mikser_gorunur() || matches!(self.basilan, Some((Hedef::Kanal(_) | Hedef::Sessiz(_), _))) { return }
        self.ses_aninda |= aninda;
        if let Some(s) = &mut self.ses { s.iste() }
    }

    fn kanallar_geldi(&mut self) {
        let Some(v) = self.ses.as_mut().and_then(|s| s.al()) else { return };
        if matches!(self.basilan, Some((Hedef::Kanal(_) | Hedef::Sessiz(_), _))) { return }
        let ustunde = matches!(self.alttaki(), Some(Hedef::Kanal(_) | Hedef::Sessiz(_) | Hedef::Mikser));
        let bos = self.mikser.0.is_empty();
        self.mikser.yenile(v, Instant::now(), ustunde, std::mem::take(&mut self.ses_aninda));
        if self.mikser_gorunur() { self.kaymayi_sinirla() }
        // Kapalı çentikteki ses widget'ı ilk değerini şimdi aldı
        if bos && !self.mikser.0.is_empty() && !self.acik { self.hedefle() }
        self.kirli = true;
    }

    fn sesi_cevir(&mut self, id: u32, t: f32) {
        if self.teker.0 != id { self.teker = (id, 0.0) }
        let n = mikser::teker_puani(&mut self.teker.1, t);
        let (true, Some(s), Some(k)) = (n != 0, &mut self.ses, self.mikser.dokunuldu(id, Instant::now())) else { return };
        let v = ((k.duzey * 100.0).round() + n as f32).clamp(0.0, 100.0) / 100.0;
        s.ayarla(id, v, n > 0);
        (k.duzey, k.sessiz) = (v, k.sessiz && n < 0);
        self.kirli = true;
    }

    /// Basılı tutulan kaydırıcıyı fareye götürür
    fn cek(&mut self) {
        let (Some((h, bas)), Some(f)) = (self.basilan, self.fare) else { return };
        match h {
            Hedef::Kanal(i) => {
                let Some(k) = self.kutu(h) else { return };
                let v = ((f.0 - k.0) / k.2).clamp(0.0, 1.0);
                if let (Some(s), Some(k)) = (&mut self.ses, self.mikser.dokunuldu(i, Instant::now())) {
                    s.ayarla(i, v, true);
                    (k.duzey, k.sessiz) = (v, false);
                }
            }
            Hedef::Parlaklik => if let Some(k) = self.kutu(h) { self.parlakligi_ayarla((f.0 - k.0) / k.2) },
            Hedef::RafOge(i) if (f.0 - bas.0).hypot(f.1 - bas.1) > 6.0 => {
                self.basilan = None;
                if let Some(o) = self.raf.ogeler.get(i) {
                    unsafe { let _ = ReleaseCapture(); }
                    raf::surukle(self.girdi, &o.yol);
                }
                self.isle(Olay::FareCikti);
            }
            Hedef::Ayar(oz) if self.surukle_tasindi || (f.1 - bas.1).abs() > 5.0 => {
                if let Some(sayfa) = duzen::oz_sayfasi(oz) {
                    self.surukle_tasindi = true;
                    let hedef_i = ((f.1 - AYAR_LISTE_Y) / AYAR_SATIR).floor().clamp(0.0, (self.duzen.sekmeler.len().saturating_sub(1)) as f32) as usize;
                    if let Some(eski_i) = self.duzen.sekmeler.iter().position(|s| *s == sayfa) {
                        if eski_i != hedef_i {
                            duzen::tasi(&mut self.duzen.sekmeler, eski_i, hedef_i);
                            self.kirli = true;
                        }
                    }
                }
            }
            Hedef::WidgetAyar(w) if self.surukle_tasindi || (f.1 - bas.1).abs() > 5.0 => {
                self.surukle_tasindi = true;
                let hedef_i = ((f.1 - WIDGET_LISTE_Y) / WIDGET_SATIR).floor().clamp(0.0, (self.duzen.widgetler.len().saturating_sub(1)) as f32) as usize;
                if let Some(eski_i) = self.duzen.widgetler.iter().position(|x| x.0 == w) {
                    if eski_i != hedef_i {
                        duzen::tasi(&mut self.duzen.widgetler, eski_i, hedef_i);
                        self.kirli = true;
                    }
                }
            }
            Hedef::KotaAyar(k) if self.surukle_tasindi || (f.1 - bas.1).abs() > 5.0 => {
                self.surukle_tasindi = true;
                let v = &mut self.duzen.yapayzeka;
                let hedef_i = ((f.1 - AYAR_LISTE_Y) / AYAR_SATIR).floor().clamp(0.0, (v.len() - 1) as f32) as usize;
                if let Some(eski_i) = v.iter().position(|x| x.0 == k) { duzen::tasi(v, eski_i, hedef_i) }
                self.kirli = true;
            }
            Hedef::SistemOge(o) if self.surukle_tasindi || (f.0 - bas.0).hypot(f.1 - bas.1) > 5.0 => {
                self.surukle_tasindi = true;
                // Ayarlar'da alt alta, Sistem sayfasında yan yana durur
                let hedef_i = if self.sayfa == Sayfa::Ayarlar { cizim::sayfalar::sistem_ayar_sirasi(o, f) } else { cizim::sayfalar::SistemYeri::yeni(&self.duzen, true).sira(o, f) };
                let (v, eski_i) = self.duzen.sistem_ogesi(o);
                duzen::tasi(v, eski_i, hedef_i);
                self.kirli = true;
            }
            _ => {}
        }
    }

    fn yap(&mut self, h: Hedef) {
        match h {
            Hedef::Sekme(s) => {
                self.sayfaya(s);
                self.kanallari_oku(true);
                self.olc();
            }
            Hedef::Onceki => { let _ = self.medya.gonder.send(Is::Onceki); }
            Hedef::Oynat => { let _ = self.medya.gonder.send(Is::Oynat); }
            Hedef::Sonraki => { let _ = self.medya.gonder.send(Is::Sonraki); }
            Hedef::Kaynak => { let _ = self.medya.gonder.send(Is::Kaynak); }
            Hedef::Sar => {
                if let (Some(k), Some(f), Some(p)) = (self.kutu(h), self.fare, &self.parca) {
                    let _ = self.medya.gonder.send(Is::Sar(((f.0 - k.0) / k.2).clamp(0.0, 1.0) as f64 * p.sure));
                }
            }
            Hedef::Kanal(_) | Hedef::Mikser | Hedef::Parlaklik => {}
            Hedef::Sessiz(i) => if let (Some(s), Some(k)) = (&mut self.ses, self.mikser.dokunuldu(i, Instant::now())) {
                k.sessiz = !k.sessiz;
                s.sessize_al(i, k.sessiz);
            },
            Hedef::RafOge(i) => if let Some(o) = self.raf.ogeler.get(i) { arama::dosyayi_ac(&o.yol) },
            Hedef::RafSil(i) => {
                self.raf.cikar(i);
                self.kaymayi_sinirla();
            }
            Hedef::RafTemizle => {
                self.raf.temizle();
                self.kaymayi_sinirla();
            }
            Hedef::RafZip => {
                let t = tarih();
                let ad = format!("{} {}-{:02}-{:02} {:02}.{:02}.zip", iki!("Raf", "Shelf"), t.yil, t.ay, t.gun, t.saat, t.dakika);
                self.ek.ziple(self.raf.ogeler.iter().map(|o| o.yol.clone()).collect(), ad);
            }
            Hedef::Yaz(a) => self.yazmaya_basla(a),
            Hedef::Not(i) => self.notlar.cevir(i),
            Hedef::NotSil(i) => {
                self.notlar.sil(i);
                self.kaymayi_sinirla();
            }
            Hedef::Denetim(i) => self.denetim(i),
            Hedef::SistemDuzenle => {
                self.sistem_duzen = !self.sistem_duzen;
                self.hedefle();
            }
            Hedef::SistemOge(o) => {
                let (v, i) = self.duzen.sistem_ogesi(o);
                v[i].1 = !v[i].1;
                self.duzen.kaydet();
            }
            Hedef::Ayar(o) => self.ayar_degisti(o),
            Hedef::AyarBolum(i) => self.ayar_bolum = i,
            Hedef::Surum => match guncelle::durum() {
                guncelle::Durum::Var(_) | guncelle::Durum::Hata(_) => guncelle::kur(surum_haberi),
                _ => guncelle::denetle(surum_haberi),
            },
            Hedef::Sonuc(i) => { let s = self.arama.tikla(i); self.aramadan(s) }
            Hedef::ArgusAc => {
                let _ = std::process::Command::new(argus::ARGUS).spawn();
            }
            Hedef::ArgusKart => {}
            Hedef::Olcum(_) if self.acik => {}
            Hedef::Olcum(_) => self.yap(Hedef::Widget(duzen::Widget::Argus)),
            Hedef::Widget(w) => {
                self.ustunde_widget = None;
                let hedef = w.sayfa();
                let s = if duzen::sayfa_ozu(hedef).is_none_or(|o| o.acik()) { hedef } else { Sayfa::Ana };
                self.sayfaya(s);
                self.ac(true);
            }
            Hedef::KotaAyar(k) => {
                if let Some(x) = self.duzen.yapayzeka.iter_mut().find(|x| x.0 == k) { x.1 = !x.1 }
                self.duzen.kaydet();
                self.hedefle();
            }
            Hedef::WidgetYer(y) => {
                if self.duzen.yer != y {
                    self.duzen.yer = y;
                    self.duzen.kaydet();
                    self.hedefle();
                }
            }
            Hedef::WidgetSec(x) => {
                self.duzen.sec(x);
                self.duzen.kaydet();
                self.hedefle();
            }
            Hedef::WidgetAyar(w) => {
                if let Some(x) = self.duzen.widgetler.iter_mut().find(|x| x.0 == w) {
                    x.1 = !x.1;
                    self.duzen.kaydet();
                    self.hedefle();
                }
            }
            Hedef::PanoOge(i) => {
                match self.pano.0.get(i).cloned() {
                    Some(pano::Oge::Yazi(m)) => if pano::yaz(self.gorunen, &m) {
                        self.pano.basa(i);
                        self.kopyalandi();
                    },
                    Some(pano::Oge::Foto(f)) => {
                        self.pano.basa(i);
                        let h = self.gorunen.0 as isize;
                        std::thread::spawn(move || {
                            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
                            if pano::foto_yaz(HWND(h as *mut _), &f) { sistem::Haber(h, WM_PANO).ver(1, 0) }
                        });
                    }
                    None => {}
                }
            }
            Hedef::PanoTemizle => {
                self.pano.0.clear();
                self.kaymayi_sinirla();
            }
            Hedef::Sure(dk) => self.odak = Odak { toplam: dk * 60, kalan: dk as f32 * 60.0, calisiyor: false },
            Hedef::OdakBasla => self.odak.calisiyor = !self.odak.calisiyor,
            Hedef::OdakSifirla => self.odak = Odak { kalan: self.odak.toplam as f32, calisiyor: false, ..self.odak },
        }
        self.kirli = true;
    }

    /// Başa geçen kartta "Kopyalandı" görünür
    fn kopyalandi(&mut self) {
        self.kopyalanan = Some(0);
        self.kaydir.git(0.0, YUMUSAK);
        unsafe { SetTimer(self.gorunen, Z_KOPYA, 1400, None); }
    }

    fn panoyu_oku(&mut self) {
        if !Oz::Pano.acik() { return }
        match pano::gecmise(self.gorunen) {
            pano::Okunan::Yazi(m) => self.pano.ekle(pano::Oge::Yazi(m.into())),
            pano::Okunan::Foto => {
                let (liste, h) = (self.pano_foto.clone(), sistem::Haber(self.gorunen.0 as isize, WM_PANO));
                std::thread::spawn(move || {
                    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
                    let f = pano::foto_oku();
                    if !f.is_empty() {
                        liste.lock().unwrap().extend(f);
                        h.ver(0, 0);
                    }
                });
            }
            pano::Okunan::Yok => {}
            // Başka program panoyu tutuyor: kopyalanan kaybolmasın
            pano::Okunan::Mesgul => if self.pano_deneme > 0 {
                self.pano_deneme -= 1;
                unsafe { SetTimer(self.gorunen, Z_PANO, 150, None); }
            },
        }
        self.kirli = true;
    }

    fn kaymayi_sinirla(&mut self) {
        let n = match self.sayfa { Sayfa::Raf => self.raf.ogeler.len(), Sayfa::Notlar => self.notlar.0.len(), Sayfa::Ana => self.mikser.uygulama(), _ => self.pano.0.len() };
        self.kaydir.git(self.kaydir.hedef.clamp(0.0, en_cok_kayma(self.sayfa, n)), YUMUSAK);
    }

    /// Çıkılacaksa false
    fn isle(&mut self, o: Olay) -> bool {
        unsafe {
            match o {
                Olay::Fare(x, y) => {
                    let olcumdeydi = matches!(self.alttaki(), Some(Hedef::Olcum(_)));
                    self.fare = Some(self.konum(x, y));
                    let _ = KillTimer(self.gorunen, Z_KAPA);
                    // İçindeki widget çentiğin ortasını kaplar: üstüne gelmek çentiği açar, ayrıntı yalnız yandakinde. Argus kartı ikisinde de açılır
                    let once = self.ayrinti;
                    self.ayrinti = match self.alttaki() {
                        // Sayfada ilk kart biraz bekler (`Z_KART`), açıkken öbürüne hemen geçer
                        Some(Hedef::Olcum(_)) if self.acik && once.is_none() => {
                            if !olcumdeydi { SetTimer(self.gorunen, Z_KART, KART_GECIKMESI_MS, None); }
                            None
                        }
                        Some(Hedef::Olcum(i)) => Some(i),
                        Some(Hedef::ArgusKart | Hedef::ArgusAc) => once,
                        _ => None,
                    };
                    let w_alt = match self.alttaki() {
                        Some(Hedef::Olcum(_) | Hedef::ArgusKart | Hedef::ArgusAc) => Some(duzen::Widget::Argus),
                        Some(Hedef::Widget(w)) if self.duzen.yer == duzen::Yer::Yaninda => Some(w), _ => None };
                    if !self.acik {
                        let mesajda = w_alt.is_none() && self.mesaj().is_some();
                        self.acmayi_kur(w_alt.is_none() && !self.fare_beklesin && !mesajda);
                        if mesajda && !self.mesaj_ustunde { self.mesaj_ustunde = true; self.mesaji_goster(true) }
                        if once != self.ayrinti { self.argus_oku() }
                        if once != self.ayrinti || self.ustunde_widget != w_alt {
                            self.ustunde_widget = w_alt;
                            self.hedefle();
                        }
                    } else if once != self.ayrinti { self.argus_oku(); self.hedefle() }
                    self.cek();
                    if self.araniyor() { self.arama.fare(match self.alttaki() { Some(Hedef::Sonuc(i)) => Some(i), _ => None }) }
                    self.isiklari_guncelle();
                }
                Olay::FareCikti => {
                    // Kaydırıcı çekilirken fare dışarı taşabilir
                    if self.basilan.is_some() { return true }
                    self.fare = None;
                    self.fare_orta = None;
                    self.fare_beklesin = false;
                    if std::mem::take(&mut self.mesaj_ustunde) { self.mesaji_goster(false) }
                    let kart = self.ayrinti.take().is_some();
                    if self.ustunde_widget.take().is_some() && !self.acik || kart { self.hedefle() }
                    self.acmayi_kur(false);
                    if self.acik && !self.suruklenen && self.yazan.is_none() && !self.araniyor() { SetTimer(self.gorunen, Z_KAPA, KAPANMA_GECIKMESI_MS, None); }
                    self.isiklari_guncelle();
                }
                Olay::Bas(true, x, y) => {
                    self.fare = Some(self.konum(x, y));
                    self.surukle_tasindi = false;
                    let w_tik = !self.acik && self.alttaki().is_some();
                    if let Some(m) = self.mesaj().filter(|_| !w_tik) {
                        m.ac();
                        // Fare çekilene dek çentik kendiliğinden açılmaz
                        (self.fare_beklesin, self.mesaj_ustunde) = (true, false);
                        return self.isle(Olay::Zaman(Z_BILDIRIM));
                    }
                    if !self.acik && !w_tik { self.isle(Olay::Zaman(Z_AC)); }
                    // Tıklama Notch'a öne geçme hakkı verir
                    if self.odak_bekleyen.is_some() { self.odagi_al() }
                    self.basilan = self.alttaki().zip(self.fare);
                    if self.basilan.is_some() { SetCapture(self.girdi); }
                    self.cek();
                    self.isiklari_guncelle();
                }
                Olay::Bas(false, x, y) => {
                    self.fare = Some(self.konum(x, y));
                    let _ = ReleaseCapture();
                    let tasindi = std::mem::take(&mut self.surukle_tasindi);
                    if let Some((h, _)) = self.basilan.take() {
                        if tasindi {
                            self.duzen.kaydet();
                            self.hedefle();
                        } else if self.alttaki() == Some(h) {
                            self.yap(h);
                        }
                    }
                    if !self.fare_ustunde() { self.isle(Olay::FareCikti); }
                    self.isiklari_guncelle();
                }
                Olay::KapmaGitti => if self.basilan.is_some() && GetCapture() != self.girdi {
                    self.basilan = None;
                    if std::mem::take(&mut self.surukle_tasindi) {
                        self.duzen.kaydet();
                        self.hedefle();
                    }
                    if !self.fare_ustunde() { self.isle(Olay::FareCikti); }
                    self.isiklari_guncelle();
                },
                Olay::Teker(t, shift) => {
                    // Çubuğun üstünde sesi, sağdaki düğmelerin üstünde ya da Shift ile listeyi oynatır
                    match self.alttaki() {
                        Some(Hedef::Kanal(i)) if !shift => self.sesi_cevir(i, t),
                        Some(Hedef::Parlaklik) => {
                            const NO: u32 = u32::MAX;
                            if self.teker.0 != NO { self.teker = (NO, 0.0) }
                            let n = mikser::teker_puani(&mut self.teker.1, t);
                            if let Some(p) = self.parlak { self.parlakligi_ayarla(p + n as f32 / 100.0) }
                        }
                        Some(Hedef::Kanal(_) | Hedef::Sessiz(_) | Hedef::Mikser) => {
                            self.kaydir.hedef -= t * SES_ADIM;
                            self.kaymayi_sinirla();
                        }
                        _ => {}
                    }
                    if self.acik && matches!(self.sayfa, Sayfa::Raf | Sayfa::Pano | Sayfa::Notlar) {
                        self.kaydir.hedef -= t * match self.sayfa { Sayfa::Raf => 8.0 + RAF_KART, Sayfa::Notlar => 2.0 * NOT_H, _ => 8.0 + PANO_KART };
                        self.kaymayi_sinirla();
                    }
                }
                Olay::Zaman(Z_SANIYE) => self.saniye(),
                // Geçiş sırasında liste değişmesin, sonraki turda okunur
                Olay::Zaman(Z_SES) => if self.p.x == self.p.hedef && self.sayfa_t.x == self.sayfa_t.hedef { self.kanallari_oku(false) },
                Olay::Zaman(Z_BASKI) => self.kenara_bak(),
                Olay::Zaman(Z_EKRAN) => self.ekrani_sec(),
                Olay::Zaman(Z_ODAK) => self.odagi_yokla(),
                Olay::Zaman(Z_KART) => {
                    let _ = KillTimer(self.gorunen, Z_KART);
                    if let Some(Hedef::Olcum(i)) = self.alttaki().filter(|_| self.acik && self.basilan.is_none()) {
                        self.ayrinti = Some(i);
                        self.argus_oku();
                        self.hedefle();
                    }
                }
                Olay::Itme(n) => self.itildi(n),
                // Windows kilidi bu iletiden hemen sonra değiştirir
                Olay::GucModu(eski, yeni) => {
                    if !self.gizli && !self.acik && Oz::Guc.acik() {
                        (self.guc_t, self.guc_halka) = (Yay::yeni(0.0), Yay::yeni(0.0));
                        self.guc_t.git(1.0, GUC);
                        self.guc_halka.git(1.0, GUC_HALKA);
                        self.bildir(Bildirim::Guc(eski, yeni));
                    }
                }
                // Zaten o pencereye bakıyorsa haber gerekmez
                Olay::Bekliyor(m) => if m.yer != mesaj::Yer::Pencere(GetForegroundWindow().0 as isize) { self.bildir(Bildirim::Mesaj(m)) },
                Olay::SteamBildirimi => if Oz::Mesaj.acik() {
                    // Kısa ömürlü uyarı penceresi yerine Steam'in kendisini aç.
                    if self.yeni_steam_uyarisi() {
                        self.bildir(Bildirim::Mesaj(mesaj::Mesaj {
                            app: mesaj::App::Steam, gonderen: "Steam".into(), metin: String::new(),
                            yer: mesaj::Yer::Kimlik(mesaj::STEAM_KIMLIK.into()), satir: 0,
                        }));
                    }
                }
                Olay::Yandi(h) => if Oz::Mesaj.acik() && steam_mi(HWND(h as *mut _)) {
                    // Her yanışta ileti gelir: ara vermeden sürenler tek mesajdır
                    if self.yeni_steam_uyarisi() { self.bildir(Bildirim::Mesaj(mesaj::Mesaj::steam(h))) }
                }
                Olay::KilitTusu(t) => {
                    self.kilit_tus = t;
                    SetTimer(self.gorunen, Z_KILIT, 40, None);
                }
                Olay::Tiklandi => if self.odak_bekleyen.is_some() && self.araniyor() && !self.fare_ustunde() { self.ac(false) },
                Olay::Zaman(z) => {
                    let _ = KillTimer(self.gorunen, z);
                    if z == Z_AC { self.acilacak = false }
                    match z {
                        // Aramadan önce kurulmuş, sırada bekleyen zamanlayıcı
                        Z_AC | Z_KAPA if self.araniyor() => {}
                        Z_AC | Z_KAPA => self.ac(z == Z_AC),
                        Z_KOPYA => self.kopyalanan = None,
                        Z_PANO => self.panoyu_oku(),
                        Z_KILIT => {
                            let ad = match self.kilit_tus { t if t == VK_CAPITAL.0 => "Caps Lock", t if t == VK_NUMLOCK.0 => "Num Lock", _ => "Scroll Lock" };
                            self.bildir(Bildirim::Kilit(ad, kilit_acik(self.kilit_tus)));
                        }
                        _ => {
                            self.bildirim_acik = false;
                            if !self.sonraki_bildir() { self.hedefle() }
                        }
                    }
                    self.kirli = true;
                }
                Olay::Medya => {
                    let mut yeni = self.medya.parca.lock().unwrap().clone();
                    let kapak = |p: &Option<Parca>| p.as_ref().and_then(|p| p.kapak.clone());
                    if kapak(&self.parca) != kapak(&yeni) {
                        self.eski_kapak = kapak(&self.parca);
                        self.gecis = Yay::yeni(0.0);
                        self.gecis.git(1.0, YUMUSAK);
                    }
                    let ad = |p: &Option<Parca>| p.as_ref().map(|p| p.baslik.clone());
                    let yeni_sarki = yeni.as_ref().is_some_and(|p| p.oynuyor) && ad(&self.parca) != ad(&yeni);
                    if let (Some(y), Some(e)) = (yeni.as_mut(), self.parca.as_ref()) {
                        y.resimleri_koru(e);
                    }
                    self.parca = yeni;
                    self.hedefle();
                    if yeni_sarki {
                        self.sozu_iste();
                        self.bildir(Bildirim::Sarki);
                    }
                    self.isiklari_guncelle();
                }
                Olay::Kota => {
                    self.kirli = true;
                    if !self.acik && self.duzen.gorunen().contains(&duzen::Widget::Kota) { self.hedefle() }
                }
                Olay::Ses(v, sessiz) => {
                    if let Some(k) = self.mikser.0.first_mut().map(|s| &mut s.k).filter(|_| !matches!(self.basilan, Some((Hedef::Kanal(sistem::ANA_SES), _)))) {
                        (k.duzey, k.sessiz) = (v, sessiz);
                    }
                    self.bildir(Bildirim::Ses(v, sessiz || v == 0.0));
                    self.kirli = true;
                }
                Olay::Aygit => if let Some(s) = &mut self.ses {
                    let once = s.aygit_adi();
                    s.baglan();
                    self.mikser.0.clear();
                    if let Some(ad) = s.aygit_adi().filter(|a| Some(a) != once.as_ref()) { self.bildir(Bildirim::Aygit(ad)) }
                    self.kanallari_oku(true);
                    self.hedefle();
                },
                Olay::Parlaklik(v, ilk) => {
                    // Çubuk ya da tekerlekle ayarlanırken Windows'un geciken yanıtı değeri geri oynatmasın
                    if self.parlak_an.is_some_and(|t| t.elapsed() < Duration::from_millis(800)) { return true }
                    self.parlak = Some(v);
                    self.kirli = true;
                    if !ilk { self.bildir(Bildirim::Parlaklik(v)) }
                }
                Olay::Pil => {
                    let (once, yeni) = (self.pil, sistem::pil());
                    self.pil = yeni;
                    if let (Some((p0, s0)), Some((p, s))) = (once, yeni) {
                        if s0 != s || (!s && p <= 20 && p0 > 20) { self.bildir(Bildirim::Pil(p, s)) }
                    }
                    self.duzen.pilde = yeni.is_some_and(|p| !p.1);
                    if once != yeni && !self.acik { self.hedefle() }
                }
                Olay::Pano => {
                    self.pano_deneme = 10;
                    self.panoyu_oku();
                }
                Olay::PanoFoto(true) => {
                    self.kopyalandi();
                    self.kirli = true;
                }
                Olay::PanoFoto(false) => {
                    let gelen = std::mem::take(&mut *self.pano_foto.lock().unwrap());
                    if Oz::Pano.acik() { for f in gelen { self.pano.ekle(pano::Oge::Foto(Arc::new(f))) } }
                    self.kirli = true;
                }
                Olay::RafResmi => {
                    while let Ok((y, r, b)) = self.raf_resimleri.try_recv() {
                        if let Some(o) = self.raf.ogeler.iter_mut().find(|o| o.yol == y) { (o.resim, o.boy) = (r, b) }
                    }
                    self.kirli = true;
                }
                Olay::Ek => {
                    let (b, z) = { let mut o = self.ek.ortak.lock().unwrap(); (std::mem::take(&mut o.bildirimler), o.zip.take()) };
                    if let Some(z) = z { self.raf.ekle(vec![z]) }
                    for b in b { self.bildir(b) }
                    // Ajan sütunu gelip gidebilir
                    self.hedefle();
                }
                Olay::Ayna => self.kirli = true,
                Olay::Arka => {
                    let k = self.yeni_arka.lock().unwrap().take();
                    if self.acik && Oz::Cam.acik() { (self.arka, self.kirli) = (k, true) }
                }
                Olay::SesSimge => self.kanallari_oku(false),
                Olay::SesListe => self.kanallar_geldi(),
                Olay::Karakter(c) if self.araniyor() => { let s = self.arama.karakter(c); self.aramadan(s) }
                Olay::Karakter(c) => self.karakter(c),
                Olay::Tus(t, ctrl, shift) => if self.araniyor() { let s = self.arama.tus(t, ctrl, shift); self.aramadan(s) },
                Olay::Arama => {
                    self.arama.geldi(self.araniyor());
                    if self.araniyor() { self.hedefle() }
                }
                // Hızlı kapat-aç'tan kalan haber yeni aramayı kapatmasın
                Olay::OdakGitti if self.araniyor() => self.odagi_yokla(),
                Olay::OdakGitti => {
                    self.yazmayi_birak();
                    if self.acik && self.fare.is_none() { SetTimer(self.gorunen, Z_KAPA, KAPANMA_GECIKMESI_MS, None); }
                }
                Olay::Kisayol(i) if i == K_ARAMA as usize => self.aramayi_ac(),
                Olay::Kisayol(i) => {
                    let Some((s, ..)) = sayfalar(ayar::maske(), &self.duzen).nth(i) else { return true };
                    if self.acik && self.sayfa == s {
                        self.ac(false);
                    } else {
                        self.sayfaya(s);
                        self.ac(true);
                        // Fare gelmezse kendiliğinden kapanır
                        if self.fare.is_none() { SetTimer(self.gorunen, Z_KAPA, 8000, None); }
                    }
                }
                Olay::Birakma(b) => {
                    if !Oz::Raf.acik() { return true }
                    self.suruklenen = matches!(b, raf::Birakma::Girdi);
                    match b {
                        raf::Birakma::Girdi => {
                            let _ = KillTimer(self.gorunen, Z_KAPA);
                            self.sayfaya(Sayfa::Raf);
                            self.ac(true);
                        }
                        raf::Birakma::Cikti => { self.isle(Olay::FareCikti); }
                        raf::Birakma::Birakildi(y) => {
                            self.raf.ekle(y);
                            // Bıraktıktan sonra sonuç bir süre görünsün
                            SetTimer(self.gorunen, Z_KAPA, 1500, None);
                        }
                    }
                    self.kirli = true;
                }
                Olay::Ekran => self.yerlestir(),
                Olay::Menu => return self.menu(),
                Olay::Kapat if self.araniyor() => self.ac(false),
                Olay::Surum => match guncelle::durum() {
                    guncelle::Durum::Hazir => return false,
                    // Ayarlar açıkken satırın kendisi haber verir
                    guncelle::Durum::Var(no) if !(self.acik && self.sayfa == Sayfa::Ayarlar) => self.bildir(Bildirim::Surum(no)),
                    _ => self.kirli = true,
                },
                Olay::Kapat | Olay::Cik => return false,
            }
        }
        true
    }

    fn saniye(&mut self) {
        self.odagi_yokla();
        if self.kisayol_bekliyor { self.arama_kisayolunu_kur() }
        let tam = tam_ekran();
        let g = tam && !Oz::TamEkran.acik();
        self.tam = tam;
        // Öne almak ara sıra birkaç ms sürer: hareket sırasında yapılmaz
        if !g && self.duruyor() { self.one_al() }
        if g != self.gizli {
            self.gizli = g;
            for h in [self.gorunen, self.girdi] { unsafe { let _ = ShowWindow(h, if g { SW_HIDE } else { SW_SHOWNOACTIVATE }); } }
            self.yerlestir();
            if !g { self.sonraki_bildir(); }
        }
        let dk = tarih().dakika;
        // Kapalıyken dakika değiştiğinde ya da çizer düştüyse yeniden çizilir
        if yeniden_ciz(self.acik, dk != self.dakika, self.cizer.is_none()) { self.kirli = true }
        self.dakika = dk;
        self.olc();
    }

    fn menu(&mut self) -> bool {
        unsafe {
            let Ok(m) = CreatePopupMenu() else { return true };
            let acilista = acilista_mi();
            let _ = AppendMenuW(m, MF_STRING, 1, iki!(w!("Kotaları yenile"), w!("Refresh AI usage")));
            let _ = AppendMenuW(m, MF_STRING | if acilista { MF_CHECKED } else { MF_UNCHECKED }, 2, iki!(w!("Windows ile başlat"), w!("Start with Windows")));
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(m, MF_STRING, 3, iki!(w!("Çık"), w!("Quit")));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            // Öne alınmazsa menü dışarı tıklayınca kapanmaz
            let _ = SetForegroundWindow(self.gorunen);
            let s = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, 0, self.gorunen, None);
            let _ = DestroyMenu(m);
            match s.0 {
                1 => { let _ = self.yenile.send(()); }
                2 => acilista_ayarla(!acilista),
                3 => return false,
                _ => {}
            }
        }
        true
    }

    /// Yayları, sayacı ve çubukları ilerletir; hareket sürüyorsa true. `gecen` gerçek süre, `dt` kare adımı.
    fn ilerlet(&mut self, gecen: f32, dt: f32) -> bool {
        if self.odak.calisiyor {
            let once = self.odak.kalan;
            self.odak.kalan = (once - gecen).max(0.0);
            self.kirli |= once.ceil() != self.odak.kalan.ceil();
            if self.odak.kalan == 0.0 {
                self.odak = Odak { kalan: self.odak.toplam as f32, calisiyor: false, ..self.odak };
                unsafe { let _ = MessageBeep(MB_ICONASTERISK); }
                self.bildir(Bildirim::SureDoldu);
            }
        }
        self.sozu_guncelle();
        let mut suren = false;
        let hepsi = [
            (&mut self.w, 0.1), (&mut self.h, 0.1), (&mut self.p, 0.001), (&mut self.calan, 0.004), (&mut self.muzik, 0.004), (&mut self.gecis, 0.004),
            (&mut self.sayfa_t, 0.004), (&mut self.bildirim_t, 0.004), (&mut self.kaydir, 0.2), (&mut self.cikik, 0.004),
            (&mut self.sekme, 0.002), (&mut self.seviye, 0.002), (&mut self.kart, 0.004), (&mut self.kart_yer, 0.004), (&mut self.kart_ic, 0.004),
        ];
        for (y, e) in hepsi.into_iter().chain(self.isik.iter_mut().map(|(_, y)| (y, 0.004))).chain(self.bas.iter_mut().map(|(_, y)| (y, 0.004))).chain(self.mikser.0.iter_mut().map(|s| (&mut s.gor, 0.004))) {
            if !self.hareketli { y.otur() }
            suren |= y.ilerle(dt, e);
        }
        if !self.hareketli { for y in [&mut self.kilit_t, &mut self.guc_t, &mut self.guc_halka, &mut self.belir] { y.otur() } }
        // Çentik açılıp yazı belirene dek bekler, yoksa kilidin hareketi görünmeden biter
        if self.bildirim_t.x > 0.6 { for y in [&mut self.kilit_t, &mut self.guc_t, &mut self.guc_halka, &mut self.belir] { suren |= y.ilerle(dt, 0.004) } }
        self.mikser.0.retain(|s| s.gor.x != 0.0 || s.gor.hedef != 0.0);
        suren |= self.arama.ilerle(dt, self.hareketli);
        self.isik.retain(|(_, y)| y.x != 0.0 || y.hedef != 0.0);
        self.bas = self.bas.filter(|(_, y)| y.x != 0.0 || y.hedef != 0.0);
        // Çubuklar seyrek çizilir: kare adımı değil gerçek süre
        let dt = gecen.min(0.05);
        let ses = if self.calan.hedef > 0.5 { self.ses.as_ref().map_or(0.0, |s| s.tepe()) } else { 0.0 };
        self.tepe = (self.tepe * (-dt * 0.25).exp()).max(ses).max(0.004);
        let ses = ses / self.tepe;
        let t = self.basla.elapsed().as_secs_f32();
        for (i, c) in self.cubuk.iter_mut().enumerate() {
            let f = i as f32;
            let dalga = 0.5 + 0.25 * (t * (6.1 + f * 1.3) + f * 2.1).sin() + 0.25 * (t * (9.7 - f * 0.9) + f * 4.0).sin();
            let hedef = if self.hareketli { ses * [0.65, 0.9, 1.0, 0.85, 0.6][i] * (0.35 + 0.75 * dalga) } else { 0.4 * (ses > 0.0) as u8 as f32 };
            *c += (hedef.min(1.0) - *c) * (1.0 - (-dt * if hedef > *c { 26.0 } else { 11.0 }).exp());
            suren |= self.calan.hedef < 0.5 && *c > 0.02;
        }
        suren
    }

    fn goster(&mut self) {
        if self.cizer.is_none() {
            self.cizer = Cizer::yeni(Some(self.gorunen), self.olcek).ok();
        }
        let s = self.sahne();
        // Uyku ya da ekran kartı değişimi: bir sonraki saniyede yeniden kurulur
        if self.cizer.as_mut().is_some_and(|c| c.goster(&s).is_err()) {
            self.cizer = None;
        }
    }
}

/// Açılacak yerin o anki görüntüsü; yalnızca bellekte durur. Ekranı okumak 25-30 ms sürer: ana iş parçacığında çağrılmaz.
/// shortcut: açık kaldıkça tazelenmez, arkada video oynarsa cam donuk kalır; Windows'un canlı bulanıklığı çalışırsa ona geçilir
fn arkayi_al(r: RECT) -> Option<Arc<ayna::Kare>> {
    unsafe {
        let (gw, gh) = (r.right - r.left, r.bottom - r.top);
        let (w, h) = (gw / CAM_KUCULT, gh / CAM_KUCULT);
        if w < 1 || h < 1 { return None }
        let ekran = GetDC(None);
        let dc = CreateCompatibleDC(ekran);
        let bilgi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut p = std::ptr::null_mut();
        let kare = CreateDIBSection(dc, &bilgi, DIB_RGB_COLORS, &mut p, None, 0).ok().and_then(|b| {
            let eski = SelectObject(dc, b);
            // Arkası hemen ardından güçlü bulanıklaşır; HALFTONE gereksiz CPU harcar
            SetStretchBltMode(dc, COLORONCOLOR);
            let tamam = StretchBlt(dc, 0, 0, w, h, ekran, r.left, r.top, gw, gh, SRCCOPY).as_bool();
            let _ = GdiFlush();
            let k = tamam.then(|| {
                let mut px = std::slice::from_raw_parts(p as *const u8, (w * h * 4) as usize).to_vec();
                buzla(&mut px);
                Arc::new(ayna::Kare { px, w: w as u32, h: h as u32 })
            });
            SelectObject(dc, eski);
            let _ = DeleteObject(b);
            k
        });
        let _ = DeleteDC(dc);
        ReleaseDC(None, ekran);
        kare
    }
}

fn buzla(px: &mut [u8]) {
    for x in px.chunks_exact_mut(4) {
        for c in &mut x[..3] { *c = (CAM_BUZ.0 + *c as f32 * CAM_BUZ.1) as u8 }
        x[3] = 255;
    }
}

fn tarih() -> Tarih {
    let t = unsafe { GetLocalTime() };
    Tarih { yil: t.wYear, ay: t.wMonth, gun: t.wDay, hafta_gunu: (t.wDayOfWeek + 6) % 7, saat: t.wHour, dakika: t.wMinute }
}

/// Unix saniyesi -> yerel "17:50"
fn saat(sn: i64) -> String {
    let u = (sn + 11_644_473_600) as u64 * 10_000_000;
    let (mut a, mut b) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        let _ = FileTimeToSystemTime(&FILETIME { dwLowDateTime: u as u32, dwHighDateTime: (u >> 32) as u32 }, &mut a);
        let _ = SystemTimeToTzSpecificLocalTime(None, &a, &mut b);
    }
    format!("{:02}:{:02}", b.wHour, b.wMinute)
}

/// Notch'un durduğu ekran; 0 ana ekran
static EKRAN: AtomicIsize = AtomicIsize::new(0);

fn secili_ekran() -> (RECT, f32) {
    unsafe {
        let mut m = HMONITOR(EKRAN.load(Ordering::Relaxed) as *mut _);
        let mut b = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // Seçilmemiş ya da çıkarılmış ekran
        if m.is_invalid() || !GetMonitorInfoW(m, &mut b).as_bool() {
            m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let _ = GetMonitorInfoW(m, &mut b);
        }
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (b.rcMonitor, x as f32 / 96.0)
    }
}

/// Notch'un ekranının tazeleme hızı; okunamazsa 0
fn tazeleme() -> f32 {
    unsafe {
        let mut b = MONITORINFOEXW::default();
        b.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let (r, _) = secili_ekran();
        let m = MonitorFromPoint(POINT { x: r.left, y: r.top }, MONITOR_DEFAULTTONEAREST);
        let mut d = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let oldu = GetMonitorInfoW(m, (&mut b as *mut MONITORINFOEXW).cast()).as_bool() && EnumDisplaySettingsW(PCWSTR(b.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut d).as_bool();
        if oldu && d.dmDisplayFrequency > 1 { d.dmDisplayFrequency as f32 } else { 0.0 }
    }
}

/// Uyanma birkaç yüz mikrosaniye oynar; adım ekranın gerçek kare aralığına yuvarlanır ki hareket titremesin.
/// Tazelemeye uymayan süre olduğu gibi kalır
fn kare_adimi(gecen: f32, hz: f32) -> f32 {
    let kare = (gecen * hz).round();
    if kare >= 1.0 && (gecen * hz - kare).abs() < 0.25 { kare / hz } else { gecen }
}

/// Öndeki pencere Notch'un ekranını tümüyle kaplıyor mu (oyun, tam ekran video)
fn tam_ekran() -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() || h == GetDesktopWindow() || h == GetShellWindow() {
            return false;
        }
        let mut ad = [0u16; 32];
        let n = GetClassNameW(h, &mut ad) as usize;
        // Masaüstü, Görev Görünümü, Alt+Tab
        if ["Progman", "WorkerW", "XamlExplorerHostIslandWindow", "MultitaskingViewFrame", "ForegroundStaging"].contains(&String::from_utf16_lossy(&ad[..n]).as_str()) {
            return false;
        }
        let (mut r, e) = (RECT::default(), secili_ekran().0);
        let _ = GetWindowRect(h, &mut r);
        let normal = IsZoomed(h).as_bool() && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        !normal && r.left <= e.left && r.top <= e.top && r.right >= e.right && r.bottom >= e.bottom
    }
}

const CALISTIR: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

fn acilista_mi() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, CALISTIR, w!("Notch"), RRF_RT_REG_SZ, None, None, None).is_ok() }
}
fn acilista_ayarla(ac: bool) {
    unsafe {
        if ac {
            let Ok(yol) = std::env::current_exe() else { return };
            let d: Vec<u16> = format!("\"{}\"", yol.display()).encode_utf16().chain([0]).collect();
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, CALISTIR, w!("Notch"), REG_SZ.0, Some(d.as_ptr().cast()), d.len() as u32 * 2);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, CALISTIR, w!("Notch"));
        }
    }
}

fn tepsi(h: HWND, is: NOTIFY_ICON_MESSAGE) {
    unsafe {
        let mut v = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage: WM_TEPSI, hIcon: simge(), ..Default::default() };
        for (a, b) in v.szTip.iter_mut().zip("Notch".encode_utf16()) { *a = b }
        let _ = Shell_NotifyIconW(is, &v);
    }
}

/// Tepsi simgesi: exe'ye gömülü logo (`varlik\notch.rc`)
unsafe fn simge() -> HICON {
    let (en, boy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
    GetModuleHandleW(None).and_then(|m| LoadImageW(m, PCWSTR(1 as _), IMAGE_ICON, en, boy, LR_SHARED)).map(|h| HICON(h.0)).unwrap_or_default()
}

/// Okunacak kotaların bitleri (`duzen::okunacak_kotalar`)
static KOTA_GEREKLI: AtomicU32 = AtomicU32::new(0);

fn kota_dongusu(kotalar: Arc<Mutex<[KotaHali; kota::SAYI]>>, haber: impl Fn()) -> impl FnOnce(std::sync::mpsc::Receiver<()>) {
    move |al| {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut deneme = 0;
        loop {
            for i in 0..kota::SAYI {
                if KOTA_GEREKLI.load(Ordering::Relaxed) >> i & 1 == 0 { continue }
                let yeni = kota::oku(i);
                let mut k = kotalar.lock().unwrap();
                k[i] = match (yeni, k[i]) {
                    (Some(y), _) => KotaHali::Var(y),
                    // Anahtarın süresi dolmuş ya da internet yok: son bilinen, eski diye gösterilir
                    (None, KotaHali::Var(e)) => KotaHali::Var(kota::Kota { eski: true, ..e }),
                    _ => KotaHali::Yok,
                };
                drop(k);
                haber();
            }
            // Windows'la açılışta internet geç gelebilir: hiçbiri okunamadıysa birkaç kez daha erken denenir
            let bos = kotalar.lock().unwrap().iter().all(|k| !matches!(k, KotaHali::Var(_)));
            deneme = if bos { deneme + 1 } else { 0 };
            let bekle = if (1..=5).contains(&deneme) { 30 } else { 300 };
            if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected) = al.recv_timeout(Duration::from_secs(bekle)) {
                return;
            }
            while al.try_recv().is_ok() {}
        }
    }
}

fn haberci(h: HWND, m: u32) -> impl Fn() + Send {
    let h = h.0 as isize;
    move || unsafe { let _ = PostMessageW(HWND(h as *mut _), m, WPARAM(0), LPARAM(0)); }
}

struct Olcer {
    dosya: String,
    basla: Instant,
    adim: usize,
    kareler: Vec<(Instant, Instant)>,
    cikti: String,
}
impl Olcer {
    fn yeni(dosya: String) -> Self {
        Self { dosya, basla: Instant::now(), adim: 0, kareler: vec![], cikti: String::new() }
    }
    fn adim(&mut self, u: &mut Uygulama) -> bool {
        const SIRA: [&str; 5] = ["acilma", "ana-kota", "kota-sistem", "sistem-ana", "kapanma"];
        // İlk 1,5 saniye ısınma; sonra her hareket 700 ms, 4 tur
        if self.basla.elapsed().as_millis() < 1500 + self.adim as u128 * 700 { return true }
        if self.adim > 0 {
            let k = std::mem::take(&mut self.kareler);
            if k.len() > 2 {
                let mut a: Vec<f32> = k.windows(2).map(|x| (x[1].1 - x[0].1).as_secs_f32() * 1000.0).collect();
                let ort = a.iter().sum::<f32>() / a.len() as f32;
                a.sort_by(f32::total_cmp);
                let ciz = k.iter().map(|x| (x.1 - x.0).as_secs_f32() * 1000.0).sum::<f32>() / k.len() as f32;
                self.cikti += &format!("{}\t{}\t{:.1}\t{:.1}\t{:.2}\n", SIRA[(self.adim - 1) % 5], k.len(), 1000.0 / ort, 1000.0 / a[(a.len() * 99 / 100).min(a.len() - 1)], ciz);
            }
        }
        if self.adim == 20 { let _ = std::fs::write(&self.dosya, &self.cikti); return false }
        let t = Instant::now();
        match self.adim % 5 { 0 => u.ac(true), 1 => u.sayfaya(Sayfa::Kota), 2 => u.sayfaya(Sayfa::Sistem), 3 => u.sayfaya(Sayfa::Ana), _ => u.ac(false) }
        unsafe { let _ = KillTimer(u.gorunen, Z_KAPA); }
        self.cikti += &format!("# başlatma {:.0} ms\n", t.elapsed().as_secs_f32() * 1000.0);
        self.adim += 1;
        true
    }
}

/// `--dene-arama YAZI`: boş çubuk 1 sn, YAZI 4 sn, kapanış 1 sn; sonra çıkar
struct Deneme {
    yazi: String,
    basla: Instant,
    adim: usize,
}
impl Deneme {
    fn adim(&mut self, u: &mut Uygulama) -> bool {
        const MS: [u128; 4] = [300, 1300, 5300, 6300];
        if self.basla.elapsed().as_millis() < MS[self.adim] { return true }
        match self.adim {
            0 => u.aramayi_ac(),
            1 => { u.arama.yaz(&self.yazi); u.hedefle() }
            2 => u.ac(false),
            _ => return false,
        }
        self.adim += 1;
        true
    }
}

fn main() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let args: Vec<String> = std::env::args().skip(1).collect();
        dil::sec(!dil::windows_turkce());
        if args.first().is_some_and(|a| a == "--bekliyor") {
            bekliyor::gonder(args.get(1).map_or("", |a| a));
            return Ok(());
        }
        OleInitialize(None)?;
        if args.first().is_some_and(|a| a == "--onizleme") {
            return onizleme(&args[1..]);
        }
        // `--olcum DOSYA`: açılma, sekme geçişi ve kapanma karelerini sayar; çalışan Notch'un altında durur
        let olcum = (args.first().is_some_and(|a| a == "--olcum")).then(|| args.get(1).cloned().unwrap_or("olcum.txt".into()));
        let deneme = (args.first().is_some_and(|a| a == "--dene-arama")).then(|| args[1..].join(" "));
        // Kısayol, tepsi ve kota yok
        let sade = olcum.is_some() || deneme.is_some();
        let kilit = CreateMutexW(None, false, if olcum.is_some() { w!("Local\\NotchOlcum") } else if deneme.is_some() { w!("Local\\NotchAramaDeneme") } else { w!("Local\\NotchTekKopya") })?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let ornek = GetModuleHandleW(None)?;
        // Sınıf adı "Ada" kalır: Çakı çentiği bu adla buluyor
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(pencere), hInstance: ornek.into(), hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: w!("Ada"), ..Default::default() });
        if !sade {
            GEZGIN_KURULDU.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
            GUC_MODU.store(RegisterWindowMessageW(w!("OdessaGucModu")), Ordering::Relaxed);
        }
        let ortak = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let gorunen = CreateWindowExW(ortak | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT, w!("Ada"), w!("Notch"), WS_POPUP, 0, 0, 1, 1, None, None, ornek, None)?;
        let girdi = CreateWindowExW(ortak | WS_EX_LAYERED, w!("Ada"), w!("Notch"), WS_POPUP, 0, 0, 1, 1, None, None, ornek, None)?;
        // Tam saydam pencere fareyi almaz; 1/255 gözle görülmez
        SetLayeredWindowAttributes(girdi, COLORREF(0), 1, LWA_ALPHA)?;

        let kotalar = Arc::new(Mutex::new([KotaHali::Okunuyor; kota::SAYI]));
        let (yenile, al) = channel();

        let sifir = Yay::yeni(0.0);
        let h = gorunen.0 as isize;
        let (raf_gonder, raf_resimleri) = channel();
        ayar::yukle();
        if deneme.is_some() { ayar::yalniz_gorunus() }
        // Raftaki dosya ağ klasöründe olabilir: denemede raf okunmaz
        let kayit = ayar::klasor().filter(|_| deneme.is_none()).map(|k| k.join("raf.txt"));
        sistem::parlaklik_dinle(sistem::Haber(h, WM_PARLAK));
        let mut u = Uygulama {
            gorunen, girdi, olcek: 0.0, cizer: None, medya: Medya::baslat(haberci(gorunen, WM_MEDYA)), kotalar, yenile,
            ses: sistem::Ses::yeni(sistem::Haber(h, WM_SES), sistem::Haber(h, WM_AYGIT), sistem::Haber(h, WM_SES_SIMGE), sistem::Haber(h, WM_SES_LISTE)).ok(), mikser: Default::default(), ses_aninda: false, teker: (0, 0.0),
            raf: raf::Raf::yeni(kayit, raf_gonder, sistem::Haber(h, WM_RAF)), raf_resimleri, pano: Default::default(), pano_deneme: 0, pano_foto: Default::default(), kopyalanan: None,
            parca: None, eski_kapak: None, odak: Odak { toplam: 1500, kalan: 1500.0, calisiyor: false }, pil: sistem::pil(), dakika: 99,
            acik: false, gizli: false, tam: false, suruklenen: false, hareketli: true, saydam: true, arka: None, yeni_arka: Default::default(), acilacak: false, fare: None, basilan: None,
            sayfa: Sayfa::Ana, eski_sayfa: Sayfa::Ana, bildirim: None, bildirim_acik: false, steam_yandi: None, mesaj_ustunde: false,
            w: Yay::yeni(KAPALI.0), h: sifir, p: sifir, calan: sifir, muzik: sifir, gecis: Yay::yeni(1.0), sayfa_t: Yay::yeni(1.0), bildirim_t: sifir, kilit_t: sifir, kilit_tus: 0, guc_t: Yay::yeni(1.0), guc_halka: Yay::yeni(1.0), kaydir: sifir,
            sekme: sifir, belir: Yay::yeni(1.0), seviye: sifir, bas: None,
            isik: vec![], cubuk: [0.0; 5], tepe: 0.05, basla: Instant::now(), kirli: true,
            ek: ek::Ek::baslat(sistem::Haber(h, WM_EK)), ayna: None, notlar: notlar::Notlar::yukle(), taslak: Default::default(), yazan: None, onceki: HWND::default(), soz: None, uyanik: false, bekleyen: Default::default(), cikik: Yay::yeni(!Oz::Bastir.acik() as u8 as f32), itis: None, fare_orta: None, tutulan: (0.0, 0.0), son_girdi: (0.0, 0.0),
            arama: arama::Arama::baslat(sistem::Haber(h, WM_ARAMA)), aramadan_once: Sayfa::Ana, fare_beklesin: false, kisayol_bekliyor: false, odaksiz: deneme.is_some(), odak_bekleyen: None,
            sistem_duzen: false, ayar_bolum: 0, parlak: None, parlak_yaz: sistem::parlaklik_yazici(), parlak_an: None,
            duzen: if deneme.is_some() { duzen::Duzen { yer: duzen::Yer::Kapali, ..duzen::Duzen::default() } } else { duzen::Duzen::yukle() },
            ayrinti: None, kart: sifir, kart_yer: sifir, kart_ic: sifir, kart_tur: 0, kart_sayfada: false, kart_eski: None, ustunde_widget: None, surukle_tasindi: false, girdi_sol: -KAPALI.0 / 2.0, girdi_yeri: None, hz: 0.0,
        };
        u.duzen.pilde = u.pil.is_some_and(|p| !p.1);
        u.yerlestir();
        if !sade {
            // İlk yerlestir() uyandırmasını at; ilk tur zaten hemen başlar
            while al.try_recv().is_ok() {}
            let (k, haber) = (u.kotalar.clone(), haberci(gorunen, WM_KOTA));
            std::thread::spawn(move || kota_dongusu(k, haber)(al));
            u.kisayollari_kur();
            u.arama_kisayolunu_kur();
            ham_dinle(gorunen, 6, Oz::Kilit.acik());
            u.arama.alis();
            KABUK.store(RegisterWindowMessageW(w!("SHELLHOOK")), Ordering::Relaxed);
            let _ = RegisterShellHookWindow(gorunen);
            mesaj::dinle(u.ek.ortak.clone(), sistem::Haber(h, WM_EK));
        }
        let steam_izle = if sade { HWINEVENTHOOK::default() } else {
            SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(pencere_gorundu),
                0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)
        };
        if olcum.is_none() { u.arama.tazele() }
        u.baskiyi_kur();
        if deneme.is_none() { let _ = u.ek.sehir.send(ayar::oku("sehir.txt").trim().into()); }
        let _ = ShowWindow(gorunen, SW_SHOWNOACTIVATE);
        // Denemede fareyi alan pencere gizli: yanlışlıkla tıklanan sonuç açılmasın
        if deneme.is_none() { let _ = ShowWindow(girdi, SW_SHOWNOACTIVATE); }
        if !sade {
            tepsi(gorunen, NIM_ADD);
            SURUM_PENCERESI.store(h, Ordering::Relaxed);
            guncelle::baslat(surum_haberi);
        }
        SetTimer(gorunen, Z_SANIYE, 1000, None);
        SetTimer(gorunen, Z_EKRAN, 300, None);
        AddClipboardFormatListener(gorunen)?;
        // Açılmadan önce kopyalanan da geçmişte olsun
        if !sade { OLAYLAR.with(|o| o.borrow_mut().push(Olay::Pano)) }
        let birak: IDropTarget = raf::Hedef(|b| OLAYLAR.with(|o| o.borrow_mut().push(Olay::Birakma(b)))).into();
        RegisterDragDrop(girdi, &birak)?;

        // Çizim, arka plandaki işlerin arkasında sıra beklemesin; Windows onu verimli çekirdeğe ve düşük hıza da almasın
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let hizli = THREAD_POWER_THROTTLING_STATE { Version: THREAD_POWER_THROTTLING_CURRENT_VERSION, ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED, StateMask: 0 };
        let _ = SetThreadInformation(GetCurrentThread(), ThreadPowerThrottling, (&hizli as *const THREAD_POWER_THROTTLING_STATE).cast(), size_of::<THREAD_POWER_THROTTLING_STATE>() as u32);

        let mut son = Instant::now();
        let mut suren = true;
        let mut cizim = Instant::now();
        let mut olcer = olcum.map(Olcer::yeni);
        let mut deneme = deneme.map(|yazi| Deneme { yazi, basla: Instant::now(), adim: 0 });
        'dongu: loop {
            if let Some(d) = &mut deneme { if !d.adim(&mut u) { break } }
            if let Some(o) = &mut olcer { if !o.adim(&mut u) { break } }
            let calan = !u.gizli && u.cikik.x > 0.01 && u.calan.hedef > 0.5 && u.hareketli;
            // Prizde çubuklar da ekranın hızında akar; pilde ve oyunda `CUBUK_MS`de bir
            let akici = calan && !u.tam && u.cizer.is_some() && u.pil.is_none_or(|p| p.1);
            // Hareket yoksa uyur
            if !suren && !u.kirli && !akici {
                MsgWaitForMultipleObjects(None, false, if olcer.is_some() || deneme.is_some() { 5 } else if calan { CUBUK_MS.saturating_sub(cizim.elapsed().as_millis() as u32) } else { u32::MAX }, QS_ALLINPUT);
            }
            let uyandi = Instant::now();
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT { break 'dongu }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            for o in OLAYLAR.with(|o| std::mem::take(&mut *o.borrow_mut())) {
                if !u.isle(o) { break 'dongu }
            }
            // Süre uyanma anından ölçülür: araya giren olayların işi hareketi sıçratmaz. Yeni başlayan harekette olaylar sayılmaz
            let an = if suren { uyandi } else { Instant::now() };
            let gecen = (an - son).as_secs_f32();
            // Uykudan sonraki ilk adım tek karelik sayılır
            let dt = if suren { kare_adimi(gecen, u.hz).min(0.05) } else { gecen.min(0.008) };
            son = an;
            suren = u.ilerlet(gecen, dt);
            if u.gizli {
                (suren, u.kirli) = (false, false);
                continue;
            }
            // Araya giren pencere mesajları çubuklara fazladan kare çizdirmez
            if suren || u.kirli || akici || calan && cizim.elapsed().as_millis() as u32 >= CUBUK_MS {
                u.kirli = false;
                cizim = Instant::now();
                let bas = Instant::now();
                u.goster();
                if let Some(o) = &mut olcer { if suren { o.kareler.push((bas, Instant::now())) } }
                // Çizilemiyorsa boşuna dönme
                if u.cizer.is_none() { suren = false }
            }
        }
        if !steam_izle.is_invalid() { let _ = UnhookWinEvent(steam_izle); }
        if !sade { tepsi(gorunen, NIM_DELETE) }
        if guncelle::durum() == guncelle::Durum::Hazir {
            // Pencere, kısayollar ve kilit bırakılmazsa yeni sürüm açılamaz
            drop(u);
            let _ = DestroyWindow(girdi);
            let _ = DestroyWindow(gorunen);
            let _ = CloseHandle(kilit);
            guncelle::yeniden_baslat();
        }
        Ok(())
    }
}

/// Güncelleme iş parçacığından gelir; pencere kapandıysa ileti düşer
fn surum_haberi() {
    unsafe { let _ = PostMessageW(HWND(SURUM_PENCERESI.load(Ordering::Relaxed) as _), WM_SURUM, WPARAM(0), LPARAM(0)); }
}

/// `notch --onizleme KLASÖR [en|tanitim] [KAPAK...]`: bütün durumları resme çizer. Görünüm değiştirirken bakmak için.
/// `en`: İngilizce. `tanitim`: README görselleri, İngilizce (`varlik/tanitim.ps1`).
fn onizleme(a: &[String]) -> Result<()> {
    let klasor = std::path::PathBuf::from(a.first().map_or("onizleme", |s| s));
    let tur = a.get(1).map(String::as_str).filter(|t| matches!(*t, "en" | "tanitim"));
    dil::sec(tur.is_some());
    let _ = std::fs::create_dir_all(&klasor);
    let kapak: Vec<_> = a.iter().skip(1 + tur.is_some() as usize).filter_map(|y| medya::kapak_coz(&std::fs::read(y).ok()?)).map(Arc::new).collect();
    let simdi = kota::simdi();
    let k = |b, s, h| KotaHali::Var(kota::Kota {
        bes_saat: Some(kota::Pencere { dolu: b, sifirlanma: Some(simdi + s) }), hafta: Some(kota::Pencere { dolu: h, sifirlanma: Some(simdi + 400_000) }), eski: false, olcum: simdi,
    });
    let dolu = [k(67.0, 780, 27.0), k(100.0, 1680, 67.0), k(2.0, 6300, 76.0), k(72.0, 960, 55.0)];
    let parca = |i: usize, b: &str, s: &str, sure| Some(Parca::ornek(b, s, sure, kapak.get(i).cloned()));
    let uzun = "Çok uzun bir şarkı adı burada taşmadan kesilmeli (Remastered 2026)";
    let sarki = || parca(0, "Night Drive", "The Satellites", 244.0);
    let kaynakli = |mut p: Option<Parca>, sabit| { if let Some(p) = p.as_mut() { (p.cok_kaynak, p.sabit) = (true, sabit) } p };
    let kanal = |id: u32, ad: &str, duzey, sessiz, i: Option<usize>| sistem::Kanal { id, calan: true, gor: 1.0, ad: ad.into(), duzey, sessiz, simge: i.and_then(|i| kapak.get(i).cloned()) };
    let kanallar = vec![kanal(0, iki!("Ses", "Volume"), 0.62, false, None), kanal(2, "Spotify", 0.47, false, Some(0)), kanal(3, "Discord", 0.8, false, Some(1)), kanal(4, "Zen", 0.3, true, Some(1))];
    let oge = |ad: &str, i: Option<usize>| raf::Oge { yol: ad.into(), ad: ad.into(), resim: i.and_then(|i| kapak.get(i).cloned()), boy: (!matches!(ad, "Projeler" | "Projects")).then_some(1_430_000) };
    let hava = ek::Hava { sehir: iki!("İstanbul", "Istanbul").into(), derece: 8.0, kod: 2, durum: "Parçalı bulutlu", gunduz: true, aralik: (4.0, 10.0), saatler: vec![(15, 2, 10.0), (18, 1, 8.0), (21, 61, 7.0), (0, 0, 5.0), (3, 45, 4.0)], gunler: vec![(1, 73, 2.0, -3.0), (2, 95, 11.0, 2.0)] };
    let zemin = |a: [u8; 4], b: [u8; 4]| {
        let mut px: Vec<u8> = (0..442 * 218).flat_map(|i| if (i % 442) / 50 % 2 == 0 { a } else { b }).collect();
        buzla(&mut px);
        Arc::new(ayna::Kare { w: 442, h: 218, px })
    };
    let arka = zemin([255; 4], [0, 69, 255, 255]);
    let (beyaz, koyu) = (zemin([255; 4], [255; 4]), zemin([31, 31, 31, 255], [43, 43, 43, 255]));
    const HAP: u32 = 1 << Oz::Hap as u32;
    let mut duzen_kapali = duzen::Duzen::default();
    duzen_kapali.yer = duzen::Yer::Kapali;
    let mut duzen_3hap = duzen::Duzen::default();
    duzen_3hap.widgetler.iter_mut().for_each(|x| x.1 = true);
    let duzen_argus = duzen::Duzen { servisler: [true, false, false, false], ..Default::default() };
    let mut duzen_2ic = duzen_3hap.clone();
    duzen_2ic.yer = duzen::Yer::Icinde;
    let temel = |p: Option<Parca>, sayfa, t: f32| {
        let v = p.is_some() as u8 as f32;
        let w = sayfa_genisligi(sayfa, p.is_some(), !0, &duzen_kapali, sayfa == Sayfa::Kota);
        Sahne {
            parca: p, eski_kapak: None, kotalar: dolu, simdi, tarih: Tarih { yil: 2026, ay: 12, gun: 23, hafta_gunu: 2, saat: 14, dakika: 5 },
            w: cizim::ara(KAPALI.0, w, t), h: cizim::ara(KAPALI.1, sayfa_yuksekligi(sayfa), t), acik: t, calan: v, muzik: v, gecis: 1.0,
            sayfa, eski_sayfa: sayfa, sayfa_t: 1.0, bildirim: None, bildirim_t: 0.0, kilit_t: 0.0, guc_t: 1.0, guc_halka: 1.0, cubuk: [0.35, 0.8, 1.0, 0.55, 0.3], isik: vec![], basili: None,
            sekme: cizim::sayfalar(!HAP, &duzen_kapali).position(|x| x.0 == sayfa).unwrap_or(0) as f32, belir: 1.0, seviye: 0.0, kirp: false, bas: None,
            kanallar: kanallar.clone(), raf: [("tatil.jpg", "holiday.jpg", Some(0)), ("rapor-son-hali.pdf", "report-final.pdf", None), ("logo.png", "logo.png", Some(1)), ("Projeler", "Projects", None), ("sunum.pptx", "slides.pptx", None), ("video.mp4", "video.mp4", Some(0)), ("ses.wav", "voice.wav", None)].map(|(tr, en, i)| oge(iki!(tr, en), i)).into(),
            pano: vec!["https://www.rust-lang.org", iki!("Yarın 15.00 toplantı, sunumu da getir. Sonra kargoyu almayı unutma, akşam sekizde kapanıyor.", "Meeting tomorrow at 3, bring the slides. Then pick up the parcel, they close at eight."), "cargo build --release", "4"].into_iter().map(|m| pano::Oge::Yazi(m.into())).collect(),
            kopyalanan: None, kaydir: 0.0, odak: Odak { toplam: 1500, kalan: 1500.0, calisiyor: false }, suruklenen: false,
            ayar: !HAP, arka: Some(arka.clone()), cikik: 1.0, soz: None, yazan: None, hava: ek::HavaHali::Var(hava.clone()), ayna: ayna::Hal::Aciliyor,
            notlar: [("Kargoyu al, sekizde kapanıyor", "Pick up the parcel, they close at eight", false), ("Sunumun son sayfasını düzelt ve ekibe gönder, sonra provasını yap ve süresini ölç", "Fix the last slide and send it to the team, then rehearse and time it", false), ("Süt, ekmek", "Milk, bread", true), ("Diş randevusu", "Dentist appointment", false)].map(|(tr, en, bitti)| (iki!(tr, en), bitti)).map(|(m, bitti)| notlar::Not { metin: m.into(), bitti }).into(),
            argus: Arc::new(argus::ornek(1)), kart: Default::default(), olcum: ek::Olcum { islemci: 0.23, bellek: (9_800_000_000, 16_900_000_000), disk: (870_000_000_000, 940_000_000_000), ag: (2_400_000.0, 84_000.0) },
            denetim: [Some(true), Some(false), Some(true), Some(false), Some(false), None, Some(true), Some(false)], parlak: Some(0.63),
            arama: Default::default(),
            duzen: duzen_kapali.clone(),
            pil: Some((82, false)), ses: Some((0.42, false)), bekleyen_not: 3, calisan_ajan: 2,
            ustunde_widget: None,
            suruklenen_ayar: None, sistem_duzen: false, ayar_bolum: 0, guncelleme: guncelle::Durum::Bakilmadi,
            ajanlar: if sayfa == Sayfa::Kota { vec![ek::Ajan { ad: "Claude", proje: "website".into(), calisiyor: true }, ek::Ajan { ad: "Codex", proje: "api-server".into(), calisiyor: false }] } else { vec![] },
        }
    };
    let mesaj = |app, g: &str, m: &str, satir| Bildirim::Mesaj(mesaj::Mesaj { app, gonderen: g.into(), metin: m.into(), yer: mesaj::Yer::Pencere(0), satir });
    let bildirim = |p: Option<Parca>, b: Bildirim| {
        let (w, h) = b.boy();
        let seviye = if let Bildirim::Ses(v, _) | Bildirim::Parlaklik(v) = b { v } else { 0.0 };
        Sahne { bildirim: Some(b), bildirim_t: 1.0, seviye, w, h, ..temel(p, Sayfa::Ana, 0.0) }
    };
    let sistem = |olcu: &[usize], dugme: &[usize], cubuk: &[usize], duzenle: bool| {
        let mut s = temel(None, Sayfa::Sistem, 1.0);
        s.duzen.olculer.iter_mut().for_each(|x| x.1 = !olcu.contains(&x.0));
        s.duzen.dugmeler.iter_mut().for_each(|x| x.1 = !dugme.contains(&x.0));
        s.duzen.cubuklar.iter_mut().for_each(|x| x.1 = !cubuk.contains(&x.0));
        s.sistem_duzen = duzenle;
        let y = cizim::sayfalar::SistemYeri::yeni(&s.duzen, duzenle);
        (s.w, s.h) = (y.w, y.h);
        s
    };
    let kotasiz = |kapali: &[usize], harcanan: bool| {
        let mut s = temel(None, Sayfa::Kota, 1.0);
        s.duzen.yapayzeka.iter_mut().for_each(|x| x.1 = !kapali.contains(&x.0));
        s.duzen.kalan = !harcanan;
        s.w = sayfa_genisligi(Sayfa::Kota, false, !0, &s.duzen, !harcanan && kapali.len() < 4);
        s
    };
    let yeni_widget = |atla: usize| {
        let mut d = duzen::Duzen::default();
        d.widgetler.iter_mut().enumerate().for_each(|(i, x)| x.1 = i >= 4 + atla);
        d
    };
    let surer = Odak { toplam: 1500, kalan: 1112.0, calisiyor: true };
    let arama = |sorgu: &str, satirlar: &[(&str, &str, u16)], t: f32| {
        let g = arama::Gorunus { sorgu: sorgu.into(), imlec: sorgu.len(), satirlar: satirlar.iter().map(|x| (x.0.into(), x.1.into(), arama::Simge::Glif(x.2))).collect(), hazir: true, ..Default::default() };
        let h = if sorgu.is_empty() { arama::GIRIS_H } else { arama::GIRIS_H + 2.0 * arama::PAY + satirlar.len().max(1) as f32 * arama::SATIR_H };
        Sahne { arama: g, h: cizim::ara(KAPALI.1, h, t), ..temel(sarki(), Sayfa::Arama, t) }
    };
    // Ana sayfa açıkken aramaya geçiş
    let gecis = |t: f32| Sahne { eski_sayfa: Sayfa::Ana, sayfa_t: t, w: cizim::ara(ANA_W, arama::W, t), h: cizim::ara(ACIK_H, arama::GIRIS_H, t), ..arama("", &[], 1.0) };
    // Ana sayfadan sistem sayfasına
    let ic_olc = Cizer::yeni(None, 2.0)?;
    let ic_sahne = |kart: cizim::KartHali| {
        let mut s = Sahne { duzen: duzen::Duzen { yer: duzen::Yer::Icinde, ..duzen_argus.clone() }, argus: Arc::new(argus::ornek(kart.tur)), kart, ..temel(None, Sayfa::Ana, 0.0) };
        s.w = cizim::widget::ic_yerlesim(&s.duzen, &s, None, |m| ic_olc.yazi_olc(m)).1;
        s
    };
    let kayarken = |t: f32| {
        let (a, b) = (temel(sarki(), Sayfa::Ana, 1.0), temel(sarki(), Sayfa::Sistem, 1.0));
        Sahne { eski_sayfa: Sayfa::Ana, sayfa_t: t, w: cizim::ara(a.w, b.w, t), h: cizim::ara(a.h, b.h, t), sekme: cizim::ara(a.sekme, b.sekme, t), ..b }
    };
    if tur == Some("tanitim") {
        // Gün batımı: lacivertten kuma
        let (pw, ph) = cizim::pencere_boyu();
        let renk = |y: f32| [(0.0, [34.0, 52.0, 84.0]), (0.45, [124.0, 112.0, 128.0]), (1.0, [226.0, 166.0, 128.0])].windows(2)
            .find(|d| y <= d[1].0).map_or([226.0, 166.0, 128.0], |d| { let t = (y - d[0].0) / (d[1].0 - d[0].0); std::array::from_fn(|i| cizim::ara(d[0].1[i], d[1].1[i], t)) });
        let goruntu = |w: u32, h: u32, son: f32| (0..w * h).flat_map(|i| { let [r, g, b] = renk((i / w) as f32 / h as f32 * son); [b as u8, g as u8, r as u8, 255] }).collect::<Vec<u8>>();
        // Kırpılan görüntünün boyu: renk geçişinin tamamı görünsün
        const KIRP: f32 = 320.0;
        let (kw, kh) = ((pw / 2.0) as u32, (ph / 2.0) as u32);
        let mut px = goruntu(kw, kh, ph / KIRP);
        buzla(&mut px);
        let cam = Arc::new(ayna::Kare { w: kw, h: kh, px });
        let yaz = |c: &mut Cizer, s: &Sahne, f: &mut dyn std::io::Write| -> Result<()> {
            let (w, h, px) = c.piksellere(&Sahne { arka: Some(cam.clone()), ..s.clone() }, None)?;
            let mut z = goruntu(w, h, ph / KIRP);
            for (z, p) in z.chunks_exact_mut(4).zip(px.chunks_exact(4)) {
                for i in 0..3 { z[i] = (p[i] as u32 + z[i] as u32 * (255 - p[3] as u32) / 255).min(255) as u8 }
            }
            f.write_all(&z).map_err(|e| windows::core::Error::new(E_FAIL, e.to_string()))
        };
        let dosya = |ad: String| std::fs::File::create(klasor.join(ad)).map(std::io::BufWriter::new).map_err(|e| windows::core::Error::new(E_FAIL, e.to_string()));
        let bulunan = [("Calculator", "App", 0xE8EF), ("Calendar", "App", 0xE787), ("calendar-2027.pdf", "…\\Documents\\Plans", 0xE8A5), ("Call notes", "…\\Documents\\Work", 0xE8B7)];
        let tam = |v: u8| { let mut d = duzen_3hap.clone(); d.widgetler.iter_mut().for_each(|x| x.1 = matches!(x.0, duzen::Widget::Kota | duzen::Widget::Pil | duzen::Widget::Argus) && v > 0); d };
        // Sistem sayfasının boyu içindekilere bağlıdır
        let sayfa = |x: Sayfa| if x == Sayfa::Sistem { Sahne { parca: sarki(), calan: 1.0, muzik: 1.0, ..sistem(&[], &[], &[], false) } } else { temel(sarki(), x, 1.0) };
        let mut c = Cizer::yeni(None, 2.0)?;
        for (ad, s) in [
            ("home", temel(sarki(), Sayfa::Ana, 1.0)), ("system", sayfa(Sayfa::Sistem)), ("usage", temel(None, Sayfa::Kota, 1.0)), ("shelf", temel(None, Sayfa::Raf, 1.0)),
            ("clipboard", temel(None, Sayfa::Pano, 1.0)), ("notes", temel(None, Sayfa::Notlar, 1.0)),
            ("search", arama("cal", &bulunan, 1.0)), ("widgets", Sahne { duzen: tam(1), ..temel(sarki(), Sayfa::Ana, 0.0) }),
            ("settings", Sahne { ayar_bolum: 7, ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ] { yaz(&mut c, &s, &mut dosya(format!("{ad}.bgra"))?)? }

        // Film: saniyede 25 kare, gerçek yaylarla
        const DT: f32 = 0.04;
        let mut film: Vec<Sahne> = vec![];
        let yayla = |film: &mut Vec<Sahne>, ayar, f: &dyn Fn(f32) -> Sahne| {
            let mut y = Yay::yeni(0.0);
            y.git(1.0, ayar);
            while y.ilerle(DT, 0.004) { film.push(f(y.x)) }
            film.push(f(1.0));
        };
        let dur = |film: &mut Vec<Sahne>, sn: f32| { let s = film[film.len() - 1].clone(); film.extend((0..(sn / DT) as usize).map(|_| s.clone())) };
        let kay = |x: Sayfa, y: Sayfa| { let sayfa = &sayfa; move |t: f32| {
            let (a, b) = (sayfa(x), sayfa(y));
            Sahne { eski_sayfa: x, sayfa_t: t, w: cizim::ara(a.w, b.w, t), h: cizim::ara(a.h, b.h, t), sekme: cizim::ara(a.sekme, b.sekme, t), ..b }
        } };
        film.push(temel(sarki(), Sayfa::Ana, 0.0));
        dur(&mut film, 0.8);
        yayla(&mut film, tema::AC_BOY, &|t| temel(sarki(), Sayfa::Ana, t));
        dur(&mut film, 1.6);
        yayla(&mut film, tema::SAYFA, &kay(Sayfa::Ana, Sayfa::Sistem));
        dur(&mut film, 1.6);
        yayla(&mut film, tema::SAYFA, &kay(Sayfa::Sistem, Sayfa::Kota));
        dur(&mut film, 1.6);
        yayla(&mut film, tema::KAPA, &|t| temel(sarki(), Sayfa::Kota, 1.0 - t));
        dur(&mut film, 0.5);
        let haber = |t: f32| { let s = bildirim(sarki(), Bildirim::Ajan("Claude", "website".into())); Sahne { bildirim_t: t, w: cizim::ara(KAPALI.0, s.w, t), h: cizim::ara(KAPALI.1, s.h, t), belir: t, ..s } };
        yayla(&mut film, tema::AC_BOY, &haber);
        dur(&mut film, 1.6);
        yayla(&mut film, tema::KAPA, &|t| haber(1.0 - t));
        dur(&mut film, 0.5);
        yayla(&mut film, tema::AC_BOY, &|t| arama("", &[], t));
        for (i, q) in ["c", "ca", "cal"].into_iter().enumerate() {
            let once = film[film.len() - 1].h;
            yayla(&mut film, (0.16, 1.0), &|t| { let s = arama(q, &bulunan, 1.0); Sahne { h: cizim::ara(once, s.h, t), kirp: i == 0, ..s } });
        }
        dur(&mut film, 1.6);
        yayla(&mut film, tema::KAPA, &|t| arama("cal", &bulunan, 1.0 - t));
        dur(&mut film, 0.4);
        let mut c = Cizer::yeni(None, 1.5)?;
        let mut f = dosya("film.bgra".into())?;
        for (i, s) in film.iter().enumerate() {
            let t = i as f32 * DT;
            yaz(&mut c, &Sahne { cubuk: std::array::from_fn(|k| 0.55 + 0.4 * (t * (5.0 + k as f32 * 1.3) + k as f32 * 1.7).sin()), ..s.clone() }, &mut f)?;
        }
        return Ok(());
    }
    let sonuclar = [("Odessa", "…\\Ayse\\Desktop", 0xE71D), ("Odessa", "…\\Users\\Ayse", 0xE8B7), (uzun, "…\\Çok uzun bir klasör adı\\Bir başka uzun klasör", 0xE8A5), ("Ses", "Ayar", 0xE713), ("a", "b", 0xE8A5), ("c", "d", 0xE8A5), ("e", "f", 0xE8A5)];
    let kare = [
        ("o1-arama", arama("odessa", &sonuclar, 1.0)),
        ("o2-arama-bos", arama("", &[], 1.0)),
        ("o3-arama-yok", arama("qzxqzx", &[], 1.0)),
        ("o4-acilis-1", arama("", &[], 0.15)),
        ("o5-acilis-2", arama("", &[], 0.45)),
        ("o6-acilis-3", arama("", &[], 0.75)),
        ("o7-kapanis", arama("odessa", &sonuclar, 0.5)),
        ("o8-hepsi-secili", { let mut s = arama("ses", &sonuclar[..2], 1.0); s.arama.hepsi_secili = true; s }),
        ("o9-anadan-1", gecis(0.25)),
        ("o9-anadan-2", gecis(0.5)),
        ("o9-anadan-3", gecis(0.75)),
        ("o10-ipucu", { let mut s = arama("odessa", &sonuclar[..3], 1.0); s.arama.ipucu = iki!("Ctrl+Enter: klasörde göster  ·  Ctrl+Shift+C: yolu kopyala", "Ctrl+Enter: show in folder  ·  Ctrl+Shift+C: copy path"); s }),
        ("o11-uzarken", { let mut s = arama("odessa", &sonuclar, 1.0); (s.h, s.kirp) = (200.0, true); s }),
        ("s1-sayfa-basta", kayarken(0.2)),
        ("s2-sayfa-ortada", kayarken(0.5)),
        ("s3-sayfa-sonda", kayarken(0.8)),
        ("s4-duraklarken", Sahne { calan: 0.5, ..temel(sarki(), Sayfa::Ana, 1.0) }),
        ("s5-bildirim-belirirken", Sahne { belir: 0.5, bildirim_t: 0.8, ..bildirim(None, Bildirim::Pil(80, true)) }),
        ("a1-bos", temel(None, Sayfa::Ana, 0.0)),
        ("a2-muzik", temel(sarki(), Sayfa::Ana, 0.0)),
        ("a3-sayac-muzik", Sahne { odak: surer, w: KAPALI_SAYACLI, ..temel(sarki(), Sayfa::Ana, 0.0) }),
        ("a4-sayac", Sahne { odak: surer, ..temel(None, Sayfa::Ana, 0.0) }),
        ("a5-ses", bildirim(sarki(), Bildirim::Ses(0.62, false))),
        ("a6-parlaklik", bildirim(None, Bildirim::Parlaklik(0.4))),
        ("a7-sarj", bildirim(None, Bildirim::Pil(80, true))),
        ("a71-pilde", bildirim(None, Bildirim::Pil(79, false))),
        ("a72-pil-az", bildirim(None, Bildirim::Pil(20, false))),
        ("a73-sure", bildirim(None, Bildirim::SureDoldu)),
        ("a74-gecis", { let b = Bildirim::Pil(80, true); Sahne { bildirim_t: 0.5, w: 270.0, h: 42.0, ..bildirim(None, b) } }),
        ("a75-uzun", bildirim(None, Bildirim::Indirme(uzun.into()))),
        ("w16-pilde", { let mut s = temel(None, Sayfa::Ana, 0.0); s.duzen = duzen::Duzen { yer: duzen::Yer::Icinde, pilde: true, servisler: [true, false, false, false], ..Default::default() }; s.w = 280.0; s }),
        ("a8-aygit", bildirim(None, Bildirim::Aygit("WH-1000XM4".into()))),
        ("a9-sarki", bildirim(sarki(), Bildirim::Sarki)),
        ("b1-ana", Sahne { isik: vec![(Hedef::Oynat, 1.0), (Hedef::Sekme(Sayfa::Raf), 1.0)], ..temel(sarki(), Sayfa::Ana, 1.0) }),
        ("b11-kaynak", temel(kaynakli(sarki(), false), Sayfa::Ana, 1.0)),
        ("b12-kaynak-sabit", Sahne { isik: vec![(Hedef::Kaynak, 1.0)], ..temel(kaynakli(parca(9, "Yayın", "Zen", 0.0), true), Sayfa::Ana, 1.0) }),
        ("b2-ana-muziksiz", temel(None, Sayfa::Ana, 1.0)),
        ("b3-ana-uzun", temel(parca(1, uzun, "Uzun isimli bir sanatçı ve arkadaşları", 5000.0), Sayfa::Ana, 1.0)),
        ("b6-ses-bos", Sahne { kanallar: kanallar[..1].to_vec(), ..temel(sarki(), Sayfa::Ana, 1.0) }),
        ("b7-ses-cok", Sahne { kaydir: 20.0, isik: vec![(Hedef::Kanal(3), 1.0), (Hedef::Sessiz(4), 1.0)], kanallar: kanallar.iter().cloned().chain([sistem::Kanal { gor: 0.5, ..kanal(5, "Uzun adlı uygulama", 1.0, false, None) }, kanal(1, "Sistem sesleri", 1.0, false, None)]).collect(), ..temel(sarki(), Sayfa::Ana, 1.0) }),
        ("b4-kapaksiz", Sahne { kanallar: vec![], ..temel(parca(9, "Yayın", "Zen", 0.0), Sayfa::Ana, 1.0) }),
        ("c1-raf", Sahne { isik: vec![(Hedef::RafOge(1), 1.0)], ..temel(sarki(), Sayfa::Raf, 1.0) }),
        ("c2-raf-bos", Sahne { raf: vec![], ..temel(None, Sayfa::Raf, 1.0) }),
        ("c3-raf-birak", Sahne { suruklenen: true, ..temel(None, Sayfa::Raf, 1.0) }),
        ("d1-pano", Sahne { kopyalanan: Some(0), ..temel(None, Sayfa::Pano, 1.0) }),
        ("d3-pano-foto", {
            let mut s = temel(None, Sayfa::Pano, 1.0);
            let px = (0..224u32).flat_map(|y| (0..332u32).flat_map(move |x| [(x * 255 / 332) as u8, (y * 255 / 224) as u8, 140, 255])).collect();
            s.pano.insert(0, pano::Oge::Foto(Arc::new(pano::Foto { png: vec![], w: 2560, h: 1600, kucuk: Arc::new(ayna::Kare { px, w: 332, h: 224 }) })));
            s
        }),
        ("d2-pano-bos", Sahne { pano: vec![], ..temel(None, Sayfa::Pano, 1.0) }),
        ("e1-odak", Sahne { odak: surer, ..temel(None, Sayfa::Odak, 1.0) }),
        ("f1-kota", Sahne { kotalar: [KotaHali::Yok, dolu[1], dolu[2], dolu[3]], ..temel(None, Sayfa::Kota, 1.0) }),
        ("f2-kota-eski", Sahne { kotalar: [KotaHali::Var(kota::Kota { eski: true, olcum: simdi - 2520, bes_saat: None, ..match dolu[0] { KotaHali::Var(k) => k, _ => Default::default() } }), KotaHali::Yok, dolu[2], dolu[3]], ..temel(None, Sayfa::Kota, 1.0) }),
        ("a91-soz", Sahne { soz: Some("Waiting in the car, waiting for a ride in the dark".into()), w: SOZ_W, ..temel(sarki(), Sayfa::Ana, 0.0) }),
        ("a93-surum", bildirim(None, Bildirim::Surum("0.2.0".into()))),
        ("a92-indirme", bildirim(None, Bildirim::Indirme("rapor-son-hali-gercekten-son.pdf".into()))),
        ("a93-ajan", bildirim(sarki(), Bildirim::Ajan("Claude", "website".into()))),
        ("g1-guc-basta", Sahne { guc_t: 0.15, guc_halka: 0.1, ..bildirim(None, Bildirim::Guc(1, 3)) }),
        ("g2-guc-arada", Sahne { guc_t: 0.5, guc_halka: 0.35, ..bildirim(None, Bildirim::Guc(1, 3)) }),
        ("g3-guc-sekme", Sahne { guc_t: 1.1, guc_halka: 0.65, ..bildirim(None, Bildirim::Guc(1, 3)) }),
        ("g4-guc-performans", bildirim(sarki(), Bildirim::Guc(1, 3))),
        ("g5-guc-turbo", bildirim(None, Bildirim::Guc(3, 4))),
        ("k1-kilit-kapali", bildirim(None, Bildirim::Kilit("Caps Lock", false))),
        ("k2-kilit-arada", Sahne { kilit_t: 0.5, ..bildirim(None, Bildirim::Kilit("Caps Lock", true)) }),
        ("k3-kilit-sekme", Sahne { kilit_t: 1.16, ..bildirim(None, Bildirim::Kilit("Caps Lock", true)) }),
        ("k4-kilit-acik", Sahne { kilit_t: 1.0, ..bildirim(sarki(), Bildirim::Kilit("Scroll Lock", true)) }),
        ("a95-mesaj", bildirim(None, mesaj(mesaj::App::WhatsApp, "Ayşe Yılmaz", "", 0))),
        ("a96-mesaj-discord", bildirim(sarki(), mesaj(mesaj::App::Discord, "can (#genel, Oyuncular)", "", 0))),
        ("a97-mesaj-ustunde", bildirim(None, mesaj(mesaj::App::WhatsApp, "Ayşe Yılmaz", "Akşam sekizde geliyorum", 1))),
        ("a98-mesaj-uzun", bildirim(None, mesaj(mesaj::App::Discord, "can (#genel, Oyuncular)", &"Akşam oyuna giriyor muyuz, sunucuyu ben açarım? ".repeat(5), 3))),
        ("a99-mesaj-telefon", bildirim(None, mesaj(mesaj::App::Telefon, "Ayşe Yılmaz · Instagram", "", 0))),
        ("a99-mesaj-steam", bildirim(None, Bildirim::Mesaj(mesaj::Mesaj::steam(0)))),
        ("a99-bekliyor-claude", bildirim(None, Bildirim::Mesaj(bekliyor::mesaj(mesaj::App::Claude, "Notch", iki!("plan onayı istiyor", "wants plan approval"), 0)))),
        ("a99-bekliyor-codex", bildirim(None, Bildirim::Mesaj(bekliyor::mesaj(mesaj::App::Codex, "", iki!("soru soruyor", "has a question"), 0)))),
        ("a94-zip", bildirim(None, Bildirim::Zip(Some(0)))),
        ("h1-notlar", Sahne { yazan: Some((Alan::Not, "Yeni not".into())), isik: vec![(Hedef::Not(1), 1.0)], ..temel(None, Sayfa::Notlar, 1.0) }),
        ("h2-notlar-bos", Sahne { notlar: vec![], ..temel(None, Sayfa::Notlar, 1.0) }),
        ("i1-hava", temel(None, Sayfa::Hava, 1.0)),
        ("i3-hava-uzun", Sahne { hava: ek::HavaHali::Var(ek::Hava { sehir: "Afyonkarahisar".into(), derece: -10.7, kod: 95, durum: "Kuvvetli gökgürültülü sağanak yağışlı", gunduz: false, aralik: (-22.0, -10.0), ..hava.clone() }), ..temel(None, Sayfa::Hava, 1.0) }),
        ("i2-hava-sehir", Sahne { hava: ek::HavaHali::SehirYok, ..temel(None, Sayfa::Hava, 1.0) }),
        ("j1-sistem", sistem(&[], &[], &[], false)),
        ("j2-sistem-duzenle", sistem(&[1], &[2, 5, 6], &[1], true)),
        ("j3-sistem-az", sistem(&[1, 3], &[2, 5, 6, 7, 9, 12, 13], &[], false)),
        ("j4-sistem-bos", sistem(&[0, 1, 2, 3], &std::array::from_fn::<usize, { duzen::DUGME_SAYISI }, _>(|i| i), &[0, 1], false)),
        ("j5-sistem-eski", sistem(&[], &[8, 9, 10, 11, 12, 13], &[0, 1], false)),
        ("j6-sistem-cubuk", sistem(&[0, 1, 2, 3], &[4, 5, 6, 7], &[], false)),
        ("k1-ayna", temel(None, Sayfa::Ayna, 1.0)),
        ("l1-ayarlar", Sahne { ayar: !(1 << Oz::Sozler as u32 | HAP), duzen: duzen_3hap.clone(), ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("v1-argus-bellek", Sahne { duzen: duzen_argus.clone(), kart: cizim::KartHali::tam(1), ..temel(None, Sayfa::Ana, 0.0) }),
        ("v5-argus-icinde", ic_sahne(cizim::KartHali::tam(1))),
        ("v6-argus-acilirken", ic_sahne(cizim::KartHali { g: 0.45, ..cizim::KartHali::tam(1) })),
        ("v8-argus-sayfada", Sahne { duzen: duzen_argus.clone(), kart: cizim::KartHali { sayfada: true, ..cizim::KartHali::tam(1) }, ..temel(None, Sayfa::Sistem, 1.0) }),
        ("v9-argus-sayfada-ilk", Sahne { duzen: duzen_argus.clone(), argus: Arc::new(argus::ornek(0)), kart: cizim::KartHali { sayfada: true, ..cizim::KartHali::tam(0) }, ..temel(None, Sayfa::Sistem, 1.0) }),
        ("v7-argus-gecerken", ic_sahne(cizim::KartHali { tur: 2, sayfada: false, g: 1.0, yer: 1.45, ic: 0.45, eski: Some((1, Arc::new(argus::ornek(1)))) })),
        ("v2-argus-ag", Sahne { duzen: duzen_argus.clone(), kart: cizim::KartHali::tam(3), argus: Arc::new(argus::ornek(3)), ..temel(None, Sayfa::Ana, 0.0) }),
        ("v3-argus-yok", Sahne { duzen: duzen_argus.clone(), kart: cizim::KartHali::tam(0), argus: Arc::new(argus::Veri { hata: true, ..Default::default() }), ..temel(None, Sayfa::Ana, 0.0) }),
        ("v4-argus-centik-sol", Sahne { duzen: duzen::Duzen { bicim: duzen::Bicim::Centik, taraf: duzen::Taraf::Sol, ..duzen_argus.clone() }, ..temel(None, Sayfa::Ana, 0.0) }),
        ("w1-haplar", Sahne { duzen: duzen_3hap.clone(), ..temel(None, Sayfa::Ana, 0.0) }),
        ("w2-hap-ustunde", Sahne { duzen: duzen_3hap.clone(), ustunde_widget: Some(duzen::Widget::Kota), isik: vec![(Hedef::Widget(duzen::Widget::Kota), 1.0)], kotalar: [k(67.0, 780, 27.0), k(40.0, 1680, 20.0), k(2.0, 6300, 38.0), k(72.0, 960, 55.0)], simdi: simdi + 180, ..temel(None, Sayfa::Ana, 0.0) }),
        ("w3-icinde", {
            let mut s = Sahne { duzen: duzen_2ic.clone(), ..temel(None, Sayfa::Ana, 0.0) };
            let c_olc = Cizer::yeni(None, 2.0)?;
            s.w = cizim::widget::ic_yerlesim(&s.duzen, &s, None, |m| c_olc.yazi_olc(m)).1;
            s
        }),
        ("w13-icinde-muzik", Sahne { duzen: duzen::Duzen { yer: duzen::Yer::Icinde, servisler: [true, false, false, false], ..Default::default() }, ..temel(sarki(), Sayfa::Ana, 0.0) }),
        ("w4-icinde-ustunde", {
            let mut s = Sahne { duzen: duzen_2ic.clone(), ustunde_widget: Some(duzen::Widget::Kota), isik: vec![(Hedef::Widget(duzen::Widget::Kota), 1.0)], kotalar: [k(67.0, 780, 27.0), k(40.0, 1680, 20.0), k(2.0, 6300, 38.0), k(72.0, 960, 55.0)], simdi: simdi + 180, ..temel(None, Sayfa::Ana, 0.0) };
            let c_olc = Cizer::yeni(None, 2.0)?;
            s.w = cizim::widget::ic_yerlesim(&s.duzen, &s, s.ustunde_widget, |m| c_olc.yazi_olc(m)).1;
            s
        }),
        ("w6-centik", Sahne { duzen: duzen::Duzen { bicim: duzen::Bicim::Centik, ..duzen_3hap.clone() }, ..temel(None, Sayfa::Ana, 0.0) }),
        ("w7-centik-sol-simge", Sahne { duzen: duzen::Duzen { bicim: duzen::Bicim::Centik, taraf: duzen::Taraf::Sol, goster: duzen::Goster::Simge, ..duzen_3hap.clone() }, ustunde_widget: Some(duzen::Widget::Pil), isik: vec![(Hedef::Widget(duzen::Widget::Pil), 1.0)], ..temel(sarki(), Sayfa::Ana, 0.0) }),
        ("w8-hap-sol-sade", Sahne { duzen: duzen::Duzen { taraf: duzen::Taraf::Sol, sade: true, goster: duzen::Goster::Yazi, ..duzen_3hap.clone() }, ..temel(None, Sayfa::Ana, 0.0) }),
        ("w9-centik-havada", Sahne { ayar: !0, duzen: duzen::Duzen { bicim: duzen::Bicim::Centik, sade: true, ..duzen_3hap.clone() }, ..temel(None, Sayfa::Ana, 0.0) }),
        ("w10-centik-acilirken", Sahne { duzen: duzen::Duzen { bicim: duzen::Bicim::Centik, ..duzen_3hap.clone() }, ..temel(None, Sayfa::Ana, 0.2) }),
        ("l3-ana", Sahne { ayar_bolum: 1, ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("l4-widget", Sahne { ayar_bolum: ayar::WIDGET_BOLUMU, isik: vec![(Hedef::AyarBolum(3), 1.0)], duzen: { let mut d = duzen_3hap.clone(); d.widgetler.iter_mut().for_each(|x| x.1 = true); d }, ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("l5-widget-kapali", Sahne { ayar_bolum: ayar::WIDGET_BOLUMU, ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("l6-bildirimler", Sahne { ayar_bolum: 6, ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("l7-davranis", Sahne { ayar_bolum: 7, ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("l7-surum-var", Sahne { ayar_bolum: 7, guncelleme: guncelle::Durum::Var("0.2.0".into()), ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("l7-surum-hata", Sahne { ayar_bolum: 7, guncelleme: guncelle::Durum::Bakilamadi(iki!("GitHub'a ulaşılamadı (6)", "could not reach GitHub (6)").into()), ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("l9-gorunum", Sahne { ayar_bolum: ayar::GORUNUM_BOLUMU, duzen: duzen_3hap.clone(), ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("l10-yapayzeka", { let mut d = duzen_3hap.clone(); d.yapayzeka[2].1 = false; Sahne { ayar_bolum: ayar::YAPAY_ZEKA_BOLUMU, duzen: d, ..temel(None, Sayfa::Ayarlar, 1.0) } }),
        ("l11-sistem", { let mut d = duzen_3hap.clone(); d.dugmeler[4].1 = false; Sahne { ayar_bolum: ayar::SISTEM_BOLUMU, duzen: d, ..temel(None, Sayfa::Ayarlar, 1.0) } }),
        ("f3-kota-codexsiz", kotasiz(&[1], false)),
        ("f4-kota-harcanan", Sahne { ajanlar: vec![], ..kotasiz(&[1, 2], true) }),
        ("f5-kota-bos", Sahne { ajanlar: vec![], ..kotasiz(&[0, 1, 2, 3], false) }),
        ("w14-yeni-widgetlar", Sahne { duzen: yeni_widget(0), ..temel(sarki(), Sayfa::Ana, 0.0) }),
        ("w15-ajan-ustunde", Sahne { duzen: yeni_widget(1), ustunde_widget: Some(duzen::Widget::Ajan), ..temel(None, Sayfa::Ana, 0.0) }),
        ("l8-surukle", Sahne { suruklenen_ayar: Some(Hedef::Ayar(Oz::Notlar)), arka: Some(beyaz.clone()), ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("l2-ayarlar-icinde", Sahne { ayar_bolum: ayar::WIDGET_BOLUMU, duzen: duzen_2ic.clone(), ..temel(None, Sayfa::Ayarlar, 1.0) }),
        ("w11-kota-ustunde", Sahne { duzen: duzen::Duzen { bicim: duzen::Bicim::Centik, ..Default::default() }, ustunde_widget: Some(duzen::Widget::Kota), isik: vec![(Hedef::Widget(duzen::Widget::Kota), 1.0)], kotalar: [k(100.0, 780, 27.0), k(40.0, 1680, 20.0), KotaHali::Yok, dolu[3]], ..temel(None, Sayfa::Ana, 0.0) }),
        ("w12-kota-endolu", Sahne { duzen: duzen::Duzen { servisler: [false; kota::SAYI], ..Default::default() }, ..temel(None, Sayfa::Ana, 0.0) }),
        ("w5-hap-eski", Sahne { duzen: duzen_3hap.clone(), kotalar: [KotaHali::Yok, KotaHali::Okunuyor, KotaHali::Yok, KotaHali::Yok], ..temel(None, Sayfa::Ana, 0.0) }),
        ("b5-yalniz-muzik", Sahne { ayar: !(HAP | 1 << Oz::Mikser as u32 | 1 << Oz::Takvim as u32 | 1 << Oz::Ayna as u32), w: 378.0, ..temel(sarki(), Sayfa::Ana, 1.0) }),
        ("n1-cam-koyu", Sahne { arka: Some(koyu.clone()), ..temel(sarki(), Sayfa::Ana, 1.0) }),
        ("n2-cam-koyu-hava", Sahne { arka: Some(koyu), ..temel(None, Sayfa::Hava, 1.0) }),
        ("n3-cam-beyaz-hava", Sahne { arka: Some(beyaz.clone()), ..temel(None, Sayfa::Hava, 1.0) }),
        ("n4-cam-beyaz-kota", Sahne { arka: Some(beyaz), ..temel(None, Sayfa::Kota, 1.0) }),
        ("m1-hap", Sahne { ayar: !0, ..temel(sarki(), Sayfa::Ana, 0.0) }),
        ("m2-hap-bildirim", Sahne { ayar: !0, ..bildirim(None, Bildirim::Ses(0.62, false)) }),
        ("m3-hap-gecis", Sahne { ayar: !0, ..temel(sarki(), Sayfa::Ana, 0.4) }),
        ("m4-hap-acik", Sahne { ayar: !0, ..temel(sarki(), Sayfa::Ana, 1.0) }),
        ("g3-saklanirken", Sahne { cikik: 0.5, ..temel(sarki(), Sayfa::Ana, 0.0) }),
        ("g1-gecis", temel(sarki(), Sayfa::Ana, 0.6)),
        ("g2-sayfa-gecisi", Sahne { eski_sayfa: Sayfa::Ana, sayfa_t: 0.5, w: 680.0, ..temel(sarki(), Sayfa::Raf, 1.0) }),
    ];
    let mut c = Cizer::yeni(None, 2.0)?;
    for (ad, s) in &kare {
        c.dosyaya(s, 0xFF6B_7F99, &klasor.join(format!("{ad}.bmp")))?;
    }
    let adim = |n: i32| (0..n).map(move |i| i as f32 / n as f32);
    let mut c = Cizer::yeni(None, 1.5)?;
    let mut cikti = String::new();
    for (ad, k) in [
        ("açılma", adim(150).map(|t| temel(sarki(), Sayfa::Ana, t)).collect::<Vec<_>>()),
        ("sekme", adim(150).map(|t| Sahne { eski_sayfa: Sayfa::Ana, sayfa_t: t, ..temel(sarki(), Sayfa::Kota, 1.0) }).collect()),
        ("ses", adim(150).map(|t| Sahne { kaydir: t * 30.0, ..temel(sarki(), Sayfa::Ana, 1.0) }).collect()),
        ("kapalı", adim(150).map(|t| Sahne { cubuk: [t; 5], ..temel(sarki(), Sayfa::Ana, 0.0) }).collect()),
    ] {
        let (i, t) = c.hiz(&k)?;
        cikti += &format!("{ad}: işlemci {i:.2} ms, toplam {t:.2} ms\n");
    }
    let _ = std::fs::write(klasor.join("hiz.txt"), cikti);
    // Gerçek liste ve simgelerle, iki yaygın ekran ölçeğinde
    let mut a = arama::Arama::baslat(sistem::Haber(0, 0));
    for olcek in [1.0, 1.5] {
        let mut c = Cizer::yeni(None, olcek)?;
        a.ac(olcek);
        while a.gorunus().taraniyor { std::thread::sleep(Duration::from_millis(50)) }
        for q in ["odessa", "a", "ses", "gece ışığı", "1.500*2+%10"] {
            a.ac(olcek);
            a.yaz(q);
            std::thread::sleep(Duration::from_millis(1500));
            a.geldi(true);
            let (w, h) = a.boy();
            c.dosyaya(&Sahne { arama: a.gorunus(), w, h, ..temel(sarki(), Sayfa::Arama, 1.0) }, 0xFF6B_7F99, &klasor.join(format!("p-{olcek}-{}.bmp", q.replace('*', "x"))))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn steam_masaustu_uyarisi_ayrilir() {
        assert!(steam_uyarisi("notificationtoasts_13_desktop"));
        assert!(!steam_uyarisi("notificationtoasts_uid730-10000_uid9468"));
        assert!(!steam_uyarisi("notificationtoasts__desktop"));
        assert!(!steam_uyarisi("Steam"));
    }

    #[test]
    fn arama_odagi() {
        use OdakKarari::*;
        for b in [None, Some(1), Some(ODAK_DENEME)] { assert_eq!(odak_karari(true, true, b), Alindi) }
        // Bir kez alındıktan sonra her odak kaybı kapatır
        for d in [false, true] { assert_eq!(odak_karari(false, d, None), Kapat) }
        // Hiç alınamadıysa sınırlı denenir, sonra açık bekler
        assert_eq!(odak_karari(false, false, Some(1)), Dene);
        for n in [ODAK_DENEME, u8::MAX] { assert_eq!(odak_karari(false, false, Some(n)), Bekle) }
        // Kullanıcı başka pencereye geçti
        for n in [1, ODAK_DENEME] { assert_eq!(odak_karari(false, true, Some(n)), Kapat) }
    }

    #[test]
    fn yazma_taslagi_ve_ayni_alan() {
        let mut yazan = None;
        let mut taslak = notlar::Taslak::default();
        taslak.birak("yarım".to_string());

        // Not alanı yeni açılınca taslağı alır
        yazmayi_baslat(&mut yazan, &mut taslak, Alan::Not);
        assert_eq!(yazan, Some((Alan::Not, "yarım".to_string())));
        assert_eq!(taslak.al(), "");

        // Aynı alana yeniden tıklanınca yazılan metin korunur
        yazmayi_baslat(&mut yazan, &mut taslak, Alan::Not);
        assert_eq!(yazan, Some((Alan::Not, "yarım".to_string())));

        // Başka alana geçerken not taslağı saklanır, şehir alanı taslak tutmaz
        yazmayi_baslat(&mut yazan, &mut taslak, Alan::Sehir);
        assert_eq!(yazan, Some((Alan::Sehir, String::new())));
        assert_eq!(taslak.al(), "yarım");

        // Aynı şehir alanına yeniden tıklama da metni korur
        yazan = Some((Alan::Sehir, "İzmir".to_string()));
        yazmayi_baslat(&mut yazan, &mut taslak, Alan::Sehir);
        assert_eq!(yazan, Some((Alan::Sehir, "İzmir".to_string())));
    }

    #[test]
    fn cizer_yoksa_yeniden_cizer() {
        // Boştayken ve çizer varken sıfır kare kuralı korunur
        assert!(!yeniden_ciz(false, false, false));
        // Çizer düştüyse kapalı ve aynı dakikada bile yeniden çizilir
        assert!(yeniden_ciz(false, false, true));
        // Açıkken ya da dakika değişince yeniden çizilir
        assert!(yeniden_ciz(true, false, false));
        assert!(yeniden_ciz(false, true, false));
        assert!(yeniden_ciz(true, false, true));
        assert!(yeniden_ciz(false, true, true));
        assert!(yeniden_ciz(true, true, false));
        assert!(yeniden_ciz(true, true, true));
    }

    #[test]
    fn oturum_kapanma_karari() {
        // Kapatma iptal edilince Windows wParam = 0 gönderir; uygulama çıkmamalı
        assert!(!oturum_bitiyor(WM_ENDSESSION, 0));
        // Gerçek kapanışta wParam sıfırdan farklıdır
        assert!(oturum_bitiyor(WM_ENDSESSION, 1));
        assert!(oturum_bitiyor(WM_ENDSESSION, 2));
        // Başka mesajlarda her durumda yanlış döner
        for m in [0, WM_CLOSE, WM_DESTROY] {
            assert!(!oturum_bitiyor(m, 0));
            assert!(!oturum_bitiyor(m, 1));
        }
    }

    #[test]
    fn kare_adimi_ekrana_oturur() {
        let yakin = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(yakin(kare_adimi(0.0061, 180.0), 1.0 / 180.0));
        assert!(yakin(kare_adimi(0.0108, 180.0), 2.0 / 180.0));
        // Kareye uymayan, yanlış okunan ya da bilinmeyen hızda gerçek süre
        for (g, hz) in [(0.0083, 180.0), (0.0055, 60.0), (0.0055, 0.0)] { assert_eq!(kare_adimi(g, hz), g) }
    }

    /// Cam görüntüsü alınırken masaüstü saati aksıyor mu; pencere taşımanın süresi. Ekranda bir şey göstermez.
    #[test]
    #[ignore]
    fn canli_goruntu_saati() {
        use windows::Win32::Graphics::DirectComposition::DCompositionWaitForCompositorClock;
        let saat = |ad: &str, is: &dyn Fn()| {
            let mut v = vec![];
            for i in 0..720 {
                if i % 60 == 0 { is() }
                let t = Instant::now();
                unsafe { DCompositionWaitForCompositorClock(None, 50); }
                v.push(t.elapsed().as_secs_f32() * 1000.0);
            }
            let gec = v.iter().filter(|x| **x > 8.0).count();
            v.sort_by(f32::total_cmp);
            println!("{ad}: orta {:.2}, %99 {:.2}, en uzun {:.2} ms, geciken {gec}/720", v[360], v[712], v[719]);
        };
        unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        let (r, o) = secili_ekran();
        let (w, h) = pencere_boyu();
        let x = (r.left + r.right - (w * o) as i32) / 2;
        let k = RECT { left: x, top: r.top, right: x + (w * o) as i32, bottom: r.top + (h * o) as i32 };
        for _ in 0..3 { let t = Instant::now(); arkayi_al(k); println!("görüntü {:.1} ms", t.elapsed().as_secs_f32() * 1000.0); }
        saat("boş", &|| {});
        saat("görüntü alırken", &|| { std::thread::spawn(move || arkayi_al(k)); });
        // Notch'un iki penceresinin eşi; hiç gösterilmez
        let ortak = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        for (ad, bicim) in [("katmanlı", ortak), ("yüzeysiz", ortak | WS_EX_NOREDIRECTIONBITMAP)] {
            let p = unsafe { CreateWindowExW(bicim, w!("Static"), w!(""), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap() };
            let olc = |is: &str, f: &dyn Fn(i32)| {
                let mut v: Vec<f32> = (0..150).map(|i| { let t = Instant::now(); f(i); t.elapsed().as_secs_f32() * 1000.0 }).collect();
                v.sort_by(f32::total_cmp);
                println!("{ad}, {is}: orta {:.3}, %95 {:.3}, en uzun {:.3} ms", v[75], v[142], v[149]);
            };
            let ayni = SWP_NOACTIVATE | SWP_NOOWNERZORDER;
            unsafe {
                olc("boy değişir", &|i| { let _ = SetWindowPos(p, HWND_TOPMOST, 0, 0, 200 + i % 2, 32, ayni); });
                olc("aynı yer", &|_| { let _ = SetWindowPos(p, HWND_TOPMOST, 0, 0, 200, 32, ayni); });
                olc("yalnız öne al", &|_| { let _ = SetWindowPos(p, HWND_TOPMOST, 0, 0, 0, 0, ayni | SWP_NOMOVE | SWP_NOSIZE); });
                olc("bölge", &|i| { let _ = SetWindowRgn(p, CreateRectRgn(0, 0, 100 + i % 2, 32), false); });
                // Başka iş parçacığından: ana döngü saati bekleyip iletileri boşaltırken aksıyor mu
                let (h, bitti) = (p.0 as isize, Arc::new(std::sync::atomic::AtomicBool::new(false)));
                let b = bitti.clone();
                let is = std::thread::spawn(move || {
                    for i in 0..150 { let _ = SetWindowPos(HWND(h as *mut _), HWND_TOPMOST, 0, 0, 200 + i % 2, 32, SWP_NOACTIVATE | SWP_NOOWNERZORDER); }
                    b.store(true, Ordering::Relaxed);
                });
                let mut v = vec![];
                while !bitti.load(Ordering::Relaxed) {
                    DCompositionWaitForCompositorClock(None, 50);
                    let t = Instant::now();
                    let mut m = MSG::default();
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                    v.push(t.elapsed().as_secs_f32() * 1000.0);
                }
                let _ = is.join();
                v.sort_by(f32::total_cmp);
                println!("{ad}, yardımcıdan taşınırken ana iş parçacığı: orta {:.3}, en uzun {:.3} ms, {} kare", v[v.len() / 2], v[v.len() - 1], v.len());
                let _ = DestroyWindow(p);
            }
        }
    }
}
