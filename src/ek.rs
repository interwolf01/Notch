//! Arka planda çalışan ek özellikler: hava, şarkı sözü, sistem ölçümü, hızlı düğmeler, ajanlar, indirmeler, zip.
//! Hepsi sonucunu `Ortak`a yazar ve ana pencereye haber verir; kapalı özelliğin işi yapılmaz.

use crate::ayar::Oz;
use crate::cizim::Bildirim;
use crate::hizli;
use crate::kota::{self, calistir};
use crate::sistem::Haber;
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use windows::core::w;
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eCapture, eCommunications, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Hava {
    pub sehir: String,
    pub derece: f32,
    /// WMO hava kodu: simgeyi seçer
    pub kod: u32,
    pub durum: &'static str,
    pub gunduz: bool,
    /// Önümüzdeki 24 saatin en düşüğü ve en yükseği
    pub aralik: (f32, f32),
    /// Saat, kod, derece: şimdiden sonraki 3'er saatlik adımlar
    pub saatler: Vec<(u32, u32, f32)>,
    /// Kaç gün sonra, kod, en yüksek, en düşük: yarın ve öbür gün
    pub gunler: Vec<(usize, u32, f32, f32)>,
}

#[derive(Clone, Default, PartialEq)]
pub enum HavaHali {
    #[default]
    SehirYok,
    Okunuyor,
    Bulunamadi,
    BaglantiYok,
    Var(Hava),
}

#[derive(Clone, Copy, Default)]
pub struct Olcum {
    pub islemci: f32,
    /// Bayt: kullanılan, toplam
    pub bellek: (u64, u64),
    pub disk: (u64, u64),
    /// Saniyede bayt: inen, giden
    pub ag: (f64, f64),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Ajan {
    pub ad: &'static str,
    pub proje: String,
    pub calisiyor: bool,
}

#[derive(Default)]
pub struct Ortak {
    pub argus: Arc<crate::argus::Veri>,
    pub hava: HavaHali,
    pub olcum: Olcum,
    /// Wi-Fi, Bluetooth, mikrofon; ardından `hizli::haller`. Kullanılamayan boş
    pub anahtar: [Option<bool>; 3 + hizli::SAYI],
    pub ajanlar: Vec<Ajan>,
    /// Şarkı ve saniyesiyle satırları
    pub sozler: (String, Vec<(f64, String)>),
    pub bildirimler: Vec<Bildirim>,
    pub zip: Option<PathBuf>,
}

pub enum Emir {
    Olc,
    /// `Ortak::anahtar` sırası
    Cevir(usize),
}

pub struct Ek {
    pub ortak: Arc<Mutex<Ortak>>,
    pub sehir: Sender<String>,
    pub sarki: Sender<(String, String, f64)>,
    pub sistem: Sender<Emir>,
    pub argus: Sender<Option<usize>>,
    haber: Haber,
}

fn is<T: Send + 'static>(o: &Arc<Mutex<Ortak>>, h: Haber, f: fn(Arc<Mutex<Ortak>>, Haber, Receiver<T>)) -> Sender<T> {
    let ((g, al), o) = (channel(), o.clone());
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        f(o, h, al)
    });
    g
}

impl Ek {
    pub fn baslat(haber: Haber) -> Self {
        let ortak = Arc::new(Mutex::new(Ortak::default()));
        let o = ortak.clone();
        std::thread::spawn(move || izle(o, haber));
        Self { argus: is(&ortak, haber, crate::argus::dongu), sehir: is(&ortak, haber, hava_dongusu), sarki: is(&ortak, haber, soz_dongusu), sistem: is(&ortak, haber, sistem_dongusu), ortak, haber }
    }
    /// Raftakileri İndirilenler'de tek bir zip yapar; asıllarına dokunmaz
    pub fn ziple(&self, yollar: Vec<PathBuf>, ad: String) {
        let (o, h) = (self.ortak.clone(), self.haber);
        std::thread::spawn(move || {
            let sonuc = indirilenler().map(|k| k.join(ad)).and_then(|z| zip_yap(&z, &yollar).map(|atlanan| (z, atlanan)));
            let b = match sonuc {
                Some((z, atlanan)) => { o.lock().unwrap().zip = Some(z); Bildirim::Zip(Some(atlanan)) }
                None => Bildirim::Zip(None),
            };
            o.lock().unwrap().bildirimler.push(b);
            h.ver(0, 0);
        });
    }
}

/// Windows ile gelen program; PATH'teki aynı adlı başka biri değil
fn sistem_programi(ad: &str) -> std::process::Command {
    std::process::Command::new(PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join(ad))
}

/// Anahtarsız açık adresler. Windows'un HttpClient'ı bazı geçerli sertifikaları reddediyor (0x80072F8F); curl kabul ediyor, denetim açık.
fn indir(adres: &str) -> Option<String> {
    calistir(sistem_programi("curl.exe").args(["-sf", "-m", "20", "--compressed", "--proto", "=https", "-A", "Notch/0.1", "--", adres]), 25)
}
fn getir(adres: &str) -> Option<Value> {
    serde_json::from_str(&indir(adres)?).ok()
}

/// Zip içindeki (kök, göreli ad) çiftlerini çıkarır; aynı adlılar üst klasörleriyle ayrılır
fn zip_girdileri(yollar: &[PathBuf]) -> Vec<(PathBuf, PathBuf)> {
    let norm = |p: &Path| if p.as_os_str().is_empty() { PathBuf::from(".") } else { p.to_path_buf() };
    let mut girdiler: Vec<(PathBuf, PathBuf)> = yollar.iter().filter_map(|y| {
        Some((norm(y.parent()?), PathBuf::from(y.file_name()?)))
    }).collect();
    loop {
        let mut sayilar: HashMap<String, usize> = HashMap::new();
        for (_, ad) in &girdiler {
            *sayilar.entry(ad.to_string_lossy().to_lowercase()).or_default() += 1;
        }
        let mut degisti = false;
        for (kok, ad) in &mut girdiler {
            if sayilar[&ad.to_string_lossy().to_lowercase()] > 1 {
                if let (Some(ust), Some(yeni_kok)) = (kok.file_name(), kok.parent()) {
                    let yeni_ad = Path::new(ust).join(&*ad);
                    let yeni_kok = norm(yeni_kok);
                    *ad = yeni_ad;
                    *kok = yeni_kok;
                    degisti = true;
                }
            }
        }
        if !degisti { break }
    }
    girdiler
}

/// Var olan yolları tek bir zip'e toplar; başarılıysa atlanan dosya sayısını döner
fn zip_yap(hedef: &Path, yollar: &[PathBuf]) -> Option<usize> {
    if hedef.exists() || yollar.is_empty() { return None }
    let var: Vec<PathBuf> = yollar.iter().filter(|y| y.exists()).cloned().collect();
    let girdiler = zip_girdileri(&var);
    if girdiler.is_empty() { return None }
    let mut c = sistem_programi("tar.exe");
    c.args(["--options", "zip:hdrcharset=UTF-8", "-a", "-cf"]).arg(hedef);
    for (k, ad) in &girdiler {
        // "@" ile başlayan ad arşiv sayılır
        c.arg("-C").arg(k).arg(Path::new(".").join(ad));
    }
    let tamam = c.creation_flags(0x0800_0000).status().is_ok_and(|s| s.success());
    if !tamam {
        let _ = std::fs::remove_file(hedef);
        return None;
    }
    Some(yollar.len() - girdiler.len())
}

// ---- Hava ----

pub fn kodla(m: &str) -> String {
    m.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// MGM'nin kodu, sitesindeki karşılığı ve simge için WMO kodu
pub const MGM: [(&str, &str, u32); 29] = [
    ("A", "Açık", 0), ("AB", "Az bulutlu", 1), ("PB", "Parçalı bulutlu", 2), ("CB", "Çok bulutlu", 3), ("PUS", "Puslu", 45), ("SIS", "Sisli", 45), ("DMN", "Dumanlı", 45),
    ("HY", "Hafif yağmurlu", 61), ("Y", "Yağmurlu", 63), ("KY", "Kuvvetli yağmurlu", 65), ("HHY", "Yağışlı", 61),
    ("HSY", "Hafif sağanak yağışlı", 80), ("SY", "Sağanak yağışlı", 81), ("KSY", "Kuvvetli sağanak yağışlı", 82), ("MSY", "Mevzi sağanak yağışlı", 80),
    ("GSY", "Gökgürültülü sağanak yağışlı", 95), ("KGY", "Kuvvetli gökgürültülü sağanak yağışlı", 95), ("DY", "Dolu", 96),
    ("K", "Kar yağışlı", 73), ("HKY", "Hafif kar yağışlı", 71), ("YKY", "Yoğun kar yağışlı", 75), ("KYK", "Yoğun kar yağışlı", 75), ("KKY", "Karla karışık yağmurlu", 67),
    ("R", "Rüzgarlı", 2), ("GKR", "Güneyli kuvvetli rüzgar", 2), ("KKR", "Kuzeyli kuvvetli rüzgar", 2), ("KF", "Toz veya kum fırtınası", 45), ("SCK", "Sıcak", 0), ("SGK", "Soğuk", 0),
];
fn mgm(kod: &str) -> Option<(&'static str, u32)> {
    MGM.iter().find(|m| m.0 == kod).map(|m| (m.1, m.2))
}

/// "Şanlıurfa" ve "SANLIURFA" aynı olsun
fn sade(m: &str) -> String {
    m.chars().filter_map(|c| Some(match c {
        'ç' | 'Ç' => 'C', 'ğ' | 'Ğ' => 'G', 'ı' | 'İ' => 'I', 'ö' | 'Ö' => 'O', 'ş' | 'Ş' => 'S', 'ü' | 'Ü' => 'U', 'â' | 'Â' => 'A',
        c if c.is_ascii_alphabetic() => c.to_ascii_uppercase(),
        _ => return None,
    })).collect()
}

fn etiket<'a>(m: &'a str, ad: &str) -> Option<&'a str> {
    let m = &m[m.find(&format!("<{ad}>"))? + ad.len() + 2..];
    Some(&m[..m.find("</")?])
}
fn derece(m: &str, ad: &str) -> Option<f32> {
    etiket(m, ad)?.replace(',', ".").parse().ok().filter(|v| (-60.0..60.0).contains(v))
}
/// shortcut: güneşin gerçek doğuş ve batışı değil, yalnızca güneş mi ay mı çizileceğini seçer
pub fn gunduz(saat: u32) -> bool {
    (7..18).contains(&saat)
}

/// MGM'nin herkese açık üç dosyası: 3 saatlik tahmin, günlük tahmin, istasyon ölçümleri
fn hava_coz(il: &str, saatlik: &str, gunluk: &str, olcum: &str, simdi: i64) -> HavaHali {
    const TR: i64 = 3 * 3600;
    let aranan = match sade(il).as_str() {
        "KAHRAMANMARAS" | "MARAS" => "KMARAS".into(), "AFYON" => "AFYONKARAHISAR".into(), "URFA" => "SANLIURFA".into(), "ANTEP" => "GAZIANTEP".into(), "IZMIT" => "KOCAELI".into(),
        _ => sade(il),
    };
    // "23.12.2026 12": ilk adımın UTC saati
    let bas = etiket(saatlik, "basTarih").and_then(|b| {
        let (t, s) = b.trim().split_once(' ')?;
        let t: Vec<_> = t.split('.').collect();
        kota::tarih(&format!("{}-{}-{}T{s:0>2}:00:00Z", t.get(2)?, t.get(1)?, t.first()?))
    });
    let Some(bas) = bas else { return HavaHali::BaglantiYok };
    let Some(s) = saatlik.split("</Table>").find(|t| etiket(t, "merkezAd").is_some_and(|a| sade(a) == aranan)) else { return HavaHali::Bulunamadi };
    let adimlar: Vec<_> = (1..=12).filter_map(|i| Some((bas + (i - 1) * 3 * 3600, mgm(etiket(s, &format!("tDurumT{i}"))?)?, derece(s, &format!("tSckT{i}"))?))).collect();
    let Some(&su_an) = adimlar.iter().rev().find(|a| a.0 <= simdi).or(adimlar.first()) else { return HavaHali::BaglantiYok };
    let saat = |t: i64| ((t + TR) / 3600 % 24) as u32;

    let g = gunluk.split("</Merkez>").find(|t| etiket(t, "ilEn").is_some_and(|a| sade(a) == aranan)).unwrap_or_default();
    let gunler = (1..=3).filter_map(|i| {
        let t = etiket(g, &format!("Gun{i}"))?;
        let t = kota::tarih(&format!("20{}-{}-{}T00:00:00Z", t.get(..2)?, t.get(2..4)?, t.get(4..6)?))?;
        let fark = t / 86400 - (simdi + TR) / 86400;
        Some((fark as usize, mgm(etiket(g, &format!("d{i}"))?)?.1, derece(g, &format!("makk{i}"))?, derece(g, &format!("minn{i}"))?)).filter(|_| (1..=2).contains(&fark))
    }).collect();

    // Merkez istasyonu susmuşsa aynı ilde durumu da gözleyen bir istasyon
    let (no, plaka) = (etiket(s, "istNo"), etiket(g, "ilP"));
    let ist = || olcum.split("</Merkezler>").filter(|o| derece(o, "tmp").is_some());
    let durum = |o: &str| etiket(o, "Durum").map(sade).filter(|d| !d.is_empty()).and_then(|d| MGM.iter().find(|m| sade(m.1).starts_with(&d))).map(|m| (m.1, m.2));
    let o = ist().find(|o| etiket(o, "staind") == no).or_else(|| ist().find(|o| etiket(o, "ilP") == plaka && durum(o).is_some()));
    let (ad, kod) = o.and_then(durum).unwrap_or(su_an.1);
    let gun: Vec<f32> = adimlar.iter().filter(|a| a.0 >= su_an.0 && a.0 <= simdi + 86400).map(|a| a.2).collect();
    let mut harf = il.trim().chars();
    let ilk = harf.next().map(|c| if c == 'i' { 'İ'.to_string() } else { c.to_uppercase().collect() }).unwrap_or_default();
    HavaHali::Var(Hava {
        sehir: ilk + &harf.map(|c| match c { 'I' => 'ı', 'İ' => 'i', c => c.to_lowercase().next().unwrap_or(c) }).collect::<String>(),
        derece: o.and_then(|o| derece(o, "tmp")).unwrap_or(su_an.2), kod, durum: ad, gunduz: gunduz(saat(simdi)),
        aralik: (gun.iter().copied().fold(f32::MAX, f32::min), gun.iter().copied().fold(f32::MIN, f32::max)),
        saatler: adimlar.iter().filter(|a| a.0 > simdi).take(5).map(|a| (saat(a.0), a.1.1, a.2)).collect(),
        gunler,
    })
}

fn hava_oku(il: &str) -> HavaHali {
    let al = |ad: &str| indir(&format!("https://www.mgm.gov.tr/FTPDATA/analiz/{ad}.xml"));
    let (Some(s), Some(g)) = (al("SaatlikTahmin"), al("GunlukTahmin")) else { return HavaHali::BaglantiYok };
    hava_coz(il, &s, &g, &al("sonDurumlarTumu").unwrap_or_default(), kota::simdi())
}

fn hava_dongusu(o: Arc<Mutex<Ortak>>, h: Haber, al: Receiver<String>) {
    let mut sehir = String::new();
    loop {
        // İnternet yoksa daha sık dener
        let bekle = if o.lock().unwrap().hava == HavaHali::BaglantiYok { 60 } else { 900 };
        match al.recv_timeout(Duration::from_secs(bekle)) {
            Ok(s) => {
                o.lock().unwrap().hava = if s.is_empty() { HavaHali::SehirYok } else { HavaHali::Okunuyor };
                h.ver(0, 0);
                sehir = s;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            _ => {}
        }
        if sehir.is_empty() || !Oz::Hava.acik() { continue }
        let yeni = hava_oku(&sehir);
        let mut k = o.lock().unwrap();
        // Bağlantı koptuysa son bilinen hava kalsın
        if !(yeni == HavaHali::BaglantiYok && matches!(&k.hava, HavaHali::Var(_))) { k.hava = yeni }
        drop(k);
        h.ver(0, 0);
    }
}

// ---- Şarkı sözü ----

fn soz_coz(m: &str) -> Vec<(f64, String)> {
    let mut v: Vec<(f64, String)> = m.lines().filter_map(|s| {
        let (z, m) = s.strip_prefix('[')?.split_once(']')?;
        let (dk, sn) = z.split_once(':')?;
        Some((dk.parse::<f64>().ok()? * 60.0 + sn.parse::<f64>().ok()?, m.trim().to_string()))
    }).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// O anki satır. Kısa boşlukta son satır kalır; uzun sözsüz bölümde boş döner ki Notch küçülsün.
pub fn soz_satiri(v: &[(f64, String)], t: f64) -> Option<&str> {
    let i = v.partition_point(|x| x.0 <= t + 0.2);
    let son = v[..i].iter().rposition(|x| !x.1.is_empty())?;
    let bosluk = v[..i].get(son + 1).map(|b| v[i..].iter().find(|x| !x.1.is_empty()).map_or(f64::MAX, |s| s.0 - b.0));
    bosluk.is_none_or(|b| b < 6.0).then_some(v[son].1.as_str())
}

fn soz_dongusu(o: Arc<Mutex<Ortak>>, h: Haber, al: Receiver<(String, String, f64)>) {
    while let Ok(mut s) = al.recv() {
        while let Ok(y) = al.try_recv() { s = y }
        let (ad, sanatci, sure) = s;
        let v = getir(&format!("https://lrclib.net/api/search?track_name={}&artist_name={}", kodla(&ad), kodla(&sanatci)));
        let satirlar = v.as_ref().and_then(Value::as_array).and_then(|v| v.iter().find(|x| {
            x["syncedLyrics"].as_str().is_some_and(|m| !m.is_empty()) && (sure <= 0.0 || x["duration"].as_f64().is_some_and(|d| (d - sure).abs() < 4.0))
        })).and_then(|x| x["syncedLyrics"].as_str()).map(soz_coz).unwrap_or_default();
        o.lock().unwrap().sozler = (ad, satirlar);
        h.ver(0, 0);
    }
}

// ---- Sistem ----

fn sayi(f: FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}

/// İşlemci (boş, toplam) ve ağ (inen, giden) sayaçları
unsafe fn sayaclar() -> ((u64, u64), (u64, u64)) {
    let (mut b, mut k, mut u) = Default::default();
    let _ = GetSystemTimes(Some(&mut b), Some(&mut k), Some(&mut u));
    let (mut inen, mut giden) = (0, 0);
    let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if GetIfTable2(&mut t).is_ok() && !t.is_null() {
        for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
            // Yalnızca gerçek donanım; süzgeç ve sanal aygıtlar aynı baytı yeniden sayar
            if r.InterfaceAndOperStatusFlags._bitfield & 1 == 1 {
                inen += r.InOctets;
                giden += r.OutOctets;
            }
        }
        FreeMibTable(t.cast());
    }
    ((sayi(b), sayi(k) + sayi(u)), (inen, giden))
}

fn mikrofon() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let l: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        l.GetDefaultAudioEndpoint(eCapture, eCommunications)?.Activate(CLSCTX_ALL, None)
    }
}
fn radyo(i: usize) -> Option<Radio> {
    let tur = [RadioKind::WiFi, RadioKind::Bluetooth][i];
    Radio::GetRadiosAsync().ok()?.get().ok()?.into_iter().find(|r| r.Kind().is_ok_and(|k| k == tur))
}
fn anahtarlar() -> [Option<bool>; 3 + hizli::SAYI] {
    let r = |i| radyo(i).and_then(|r| r.State().ok()).map(|s| s == RadioState::On);
    let mikrofon = mikrofon().and_then(|m| unsafe { m.GetMute() }).ok().map(|m| !m.as_bool());
    let [ucak, nokta, gece, tasarruf] = hizli::haller();
    [r(0), r(1), mikrofon, ucak, nokta, gece, tasarruf]
}

/// İş sürerken birikenler: ölçümler atılır (ardından zaten ölçülür), aynı düğmenin yinelenen basışları tek sayılır
fn sirayi_ayikla(gelen: impl Iterator<Item = Emir>, yapilan: Option<usize>) -> Vec<Emir> {
    let mut v: Vec<usize> = vec![];
    for e in gelen {
        if let Emir::Cevir(i) = e { if Some(i) != yapilan && !v.contains(&i) { v.push(i) } }
    }
    v.into_iter().map(Emir::Cevir).collect()
}

fn sistem_dongusu(o: Arc<Mutex<Ortak>>, h: Haber, al: Receiver<Emir>) {
    let mut once = (unsafe { sayaclar() }, Instant::now());
    let mut bekleyen = VecDeque::new();
    while let Some(e) = bekleyen.pop_front().or_else(|| al.recv().ok()) {
        let cevrilen = if let Emir::Cevir(i) = e { Some(i) } else { None };
        if let Some(i) = cevrilen {
            if i < 2 {
                if let Some(r) = radyo(i) {
                    let yeni = if r.State().is_ok_and(|s| s == RadioState::On) { RadioState::Off } else { RadioState::On };
                    let _ = Radio::RequestAccessAsync().and_then(|a| a.get());
                    let _ = r.SetStateAsync(yeni).and_then(|a| a.get());
                }
            } else if i > 2 {
                hizli::cevir(i - 3);
            } else if let Ok(m) = mikrofon() {
                unsafe { let _ = m.SetMute(!m.GetMute().is_ok_and(|x| x.as_bool()), std::ptr::null()); }
            }
        }
        // Etkin nokta saniyeler sürebilir; o sırada sabırsızca yeniden basılan düğme işi geri çevirmesin
        bekleyen.extend(sirayi_ayikla(al.try_iter(), cevrilen));
        let a = anahtarlar();
        let gecen = once.1.elapsed().as_secs_f64();
        let mut k = o.lock().unwrap();
        k.anahtar = a;
        // Çok kısa aralıkta ölçüm gürültüdür
        if gecen > 0.4 {
            unsafe {
                let s = sayaclar();
                let (bos, top) = (s.0 .0.saturating_sub(once.0 .0 .0), s.0 .1.saturating_sub(once.0 .0 .1));
                k.olcum.islemci = if top > 0 { 1.0 - bos as f32 / top as f32 } else { 0.0 }.clamp(0.0, 1.0);
                k.olcum.ag = (s.1 .0.saturating_sub(once.0 .1 .0) as f64 / gecen, s.1 .1.saturating_sub(once.0 .1 .1) as f64 / gecen);
                let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
                let _ = GlobalMemoryStatusEx(&mut m);
                k.olcum.bellek = (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys);
                let (mut bos, mut top) = (0, 0);
                let _ = GetDiskFreeSpaceExW(w!("C:\\"), Some(&mut bos), Some(&mut top), None);
                k.olcum.disk = (top - bos, top);
                once = (s, Instant::now());
            }
        }
        drop(k);
        h.ver(0, 0);
    }
}

// ---- Ajanlar ve indirmeler ----

/// Kaydın sonundan ajanın hâlâ çalışıp çalışmadığı ve klasörü; anlaşılmıyorsa boş
fn claude_hali(son: &str) -> Option<(bool, Option<String>)> {
    son.lines().rev().filter_map(|s| serde_json::from_str::<Value>(s).ok()).find_map(|v| {
        if v["isSidechain"] == true || v["isMeta"] == true { return None }
        let calisiyor = match v["type"].as_str()? {
            "assistant" => !matches!(v["message"]["stop_reason"].as_str(), Some("end_turn" | "stop_sequence" | "refusal")),
            "user" => !v["message"].to_string().contains("[Request interrupted"),
            _ => return None,
        };
        Some((calisiyor, v["cwd"].as_str().map(proje)))
    })
}
fn codex_hali(son: &str) -> Option<(bool, Option<String>)> {
    son.lines().rev().filter_map(|s| serde_json::from_str::<Value>(s).ok()).find_map(|v| match v["payload"]["type"].as_str()? {
        "task_complete" | "turn_aborted" => Some((false, None)),
        "task_started" | "reasoning" | "function_call" | "custom_tool_call" | "function_call_output" | "custom_tool_call_output" => Some((true, None)),
        _ => None,
    })
}
/// Codex'in kullanıcıya sorduğu son sorunun kimliği. Cevabı beklemeden sürdüğü için çalışma hâlinden anlaşılmaz
fn codex_sorusu(son: &str) -> Option<String> {
    son.lines().rev().filter(|s| s.contains("request_user_input")).filter_map(|s| serde_json::from_str::<Value>(s).ok()).find_map(|v| {
        let y = &v["payload"];
        if y["type"] != "function_call" || !y["name"].as_str()?.starts_with("request_user_input") { return None }
        y["call_id"].as_str().map(Into::into)
    })
}
pub fn proje(y: &str) -> String {
    y.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(y).to_string()
}

fn sonu(y: &Path) -> Option<String> {
    let mut f = std::fs::File::open(y).ok()?;
    let n = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(n.saturating_sub(400_000))).ok()?;
    let mut b = vec![];
    f.read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}
/// Codex klasörü yalnızca ilk satırda yazar
fn codex_projesi(y: &Path) -> Option<String> {
    let mut s = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(std::fs::File::open(y).ok()?), &mut s).ok()?;
    Some(proje(serde_json::from_str::<Value>(&s).ok()?["payload"]["cwd"].as_str()?))
}

fn dosyalar(k: &Path) -> impl Iterator<Item = (PathBuf, std::fs::Metadata)> {
    std::fs::read_dir(k).into_iter().flatten().flatten().filter_map(|d| Some((d.path(), d.metadata().ok()?)))
}
fn yeni_mi(m: &std::fs::Metadata, sn: u64) -> bool {
    m.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map_or(true, |d| d.as_secs() < sn)
}

/// Son 10 dakikada yazılmış ajan kayıtları
fn kayitlar() -> Vec<(&'static str, PathBuf, SystemTime)> {
    let Some(ev) = std::env::var_os("USERPROFILE").map(PathBuf::from) else { return vec![] };
    let mut v = vec![];
    let mut ekle = |ad, k: &Path| v.extend(dosyalar(k).filter(|(y, m)| m.is_file() && y.extension().is_some_and(|x| x == "jsonl") && yeni_mi(m, 600)).filter_map(|(y, m)| Some((ad, y, m.modified().ok()?))));
    for (y, m) in dosyalar(&ev.join(".claude").join("projects")) { if m.is_dir() { ekle("Claude", &y) } }
    // sessions\yıl\ay\gün; oturum gece yarısını geçebilir, son iki gün yeter
    let mut gunler = vec![ev.join(".codex").join("sessions")];
    for _ in 0..3 {
        gunler = gunler.iter().flat_map(|k| dosyalar(k).filter(|x| x.1.is_dir()).map(|x| x.0)).collect();
        gunler.sort();
        gunler = gunler.split_off(gunler.len().saturating_sub(2));
    }
    for g in gunler { ekle("Codex", &g) }
    v
}

fn indirilenler() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let y = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0.cast()));
        y
    }
}
/// Bitmiş dosya: tarayıcılar inerken geçici ad ya da boş yer tutucu kullanır
fn inen(ad: &str, boy: u64) -> bool {
    let u = ad.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase());
    boy > 0 && !["crdownload", "part", "partial", "tmp", "download", "opdownload", "ini"].contains(&u.as_str()) && !ad.starts_with("Raf ") && !ad.starts_with("Shelf ")
}

/// Çalışan yapay zekâ widget'ı görünüyor mu; bildirimi kapalı olsa da kayıtlara bakılır
pub static AJAN_WIDGETI: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn izle(o: Arc<Mutex<Ortak>>, h: Haber) {
    // Kayıt: son değişim, çalışıyor mu, proje, Codex'in son sorusu
    let mut hal: HashMap<PathBuf, (SystemTime, bool, String, Option<String>)> = HashMap::new();
    let mut gorulen: Option<HashSet<PathBuf>> = None;
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let mut haber = vec![];
        let mut ajanlar = vec![];
        if Oz::Ajan.acik() || AJAN_WIDGETI.load(std::sync::atomic::Ordering::Relaxed) {
            for (ad, y, t) in kayitlar() {
                let once = hal.get(&y).cloned();
                if once.as_ref().is_none_or(|x| x.0 != t) {
                    let Some(m) = sonu(&y) else { continue };
                    let Some((c, p)) = (if ad == "Claude" { claude_hali(&m) } else { codex_hali(&m) }) else { continue };
                    let p = p.or_else(|| once.as_ref().map(|x| x.2.clone())).or_else(|| codex_projesi(&y)).unwrap_or_default();
                    let soru = if ad == "Codex" { codex_sorusu(&m) } else { None };
                    if Oz::Ajan.acik() && soru.is_some() && once.as_ref().is_some_and(|x| x.3 != soru) { haber.push(Bildirim::Mesaj(crate::bekliyor::mesaj(crate::mesaj::App::Codex, &p, iki!("soru soruyor", "has a question"), 0))) }
                    if Oz::Ajan.acik() && once.is_some_and(|x| x.1) && !c { haber.push(Bildirim::Ajan(ad, p.clone())) }
                    hal.insert(y.clone(), (t, c, p, soru));
                }
                let x = &hal[&y];
                ajanlar.push(Ajan { ad, proje: x.2.clone(), calisiyor: x.1 });
            }
            ajanlar.sort_by_key(|a| !a.calisiyor);
        } else {
            hal.clear();
        }
        if Oz::Indirme.acik() {
            if let Some(k) = indirilenler() {
                let v: HashSet<PathBuf> = dosyalar(&k).filter(|(y, m)| m.is_file() && inen(&y.file_name().unwrap_or_default().to_string_lossy(), m.len())).map(|x| x.0).collect();
                if let Some(e) = &gorulen {
                    haber.extend(v.difference(e).take(1).map(|y| Bildirim::Indirme(y.file_name().unwrap_or_default().to_string_lossy().into_owned())));
                }
                gorulen = Some(v);
            }
        } else {
            gorulen = None;
        }
        let mut k = o.lock().unwrap();
        if !haber.is_empty() || k.ajanlar != ajanlar {
            k.bildirimler.extend(haber);
            k.ajanlar = ajanlar;
            drop(k);
            h.ver(0, 0);
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use serde_json::json;

    #[test]
    fn yinelenen_basis_geri_cevirmez() {
        let v = sirayi_ayikla([Emir::Cevir(4), Emir::Olc, Emir::Cevir(5), Emir::Cevir(5), Emir::Olc].into_iter(), Some(4));
        assert!(matches!(v[..], [Emir::Cevir(5)]));
        assert!(sirayi_ayikla([Emir::Olc].into_iter(), None).is_empty());
    }

    #[test]
    fn hava_yaniti() {
        let s = "<Tahmin><Table><istNo>17095</istNo><merkezAd>ERZURUM</merkezAd><tDurumT1>AB</tDurumT1><tSckT1>-2</tSckT1><tDurumT2>PB</tDurumT2><tSckT2>-4</tSckT2><tDurumT3>HKY</tDurumT3><tSckT3>-5</tSckT3><tDurumT4>AB</tDurumT4><tSckT4>-7</tSckT4></Table><Tarih><basTarih>23.12.2026 12</basTarih></Tarih></Tahmin>";
        let g = "<Merkez><ilEn>ERZURUM</ilEn><d1>PB</d1><minn1>-12</minn1><makk1>-1</makk1><d2>HKY</d2><makk2>-1</makk2><minn2>-10</minn2><d3>PB</d3><makk3>0</makk3><minn3>-8</minn3><ilP>25</ilP><Gun1>261224</Gun1><Gun2>261225</Gun2><Gun3>261226</Gun3></Merkez>";
        let o = "<Merkezler><staind>LTCE</staind><ilP>25</ilP><Durum>AÇIK</Durum><tmp>-14,5</tmp></Merkezler><Merkezler><staind>17095</staind><ilP>25</ilP><Durum>PUS</Durum><tmp>-10,7</tmp></Merkezler>";
        let t = |z: &str| kota::tarih(z).unwrap();
        let oku = |il: &str, o: &str, z| match hava_coz(il, s, g, o, t(z)) { HavaHali::Var(h) => h, _ => panic!() };
        // Türkiye saatiyle 22.00
        let h = oku("erzurum", o, "2026-12-23T19:00:00Z");
        assert_eq!((h.sehir.as_str(), h.derece, h.durum, h.kod, h.gunduz), ("Erzurum", -10.7, "Puslu", 45, false));
        assert_eq!((h.saatler, h.aralik), (vec![(0, 1, -7.0)], (-7.0, -5.0)));
        assert_eq!(h.gunler, vec![(1, 2, -1.0, -12.0), (2, 71, -1.0, -10.0)]);
        // Gece yarısından sonra dosya eskiyse günler kayar
        assert_eq!(oku("erzurum", o, "2026-12-23T22:00:00Z").gunler, vec![(1, 71, -1.0, -10.0), (2, 2, 0.0, -8.0)]);
        // Merkez istasyonu yoksa ildeki öteki, o da yoksa tahmin
        assert_eq!(oku("ERZURUM", &o.replace("17095", "1"), "2026-12-23T19:00:00Z").derece, -14.5);
        let h = oku("Erzurum", "", "2026-12-23T19:00:00Z");
        assert_eq!((h.derece, h.durum), (-5.0, "Hafif kar yağışlı"));
        assert!(matches!(hava_coz("Paris", s, g, o, 0), HavaHali::Bulunamadi));
        assert!(matches!(hava_coz("Erzurum", "<html>", g, o, 0), HavaHali::BaglantiYok));
        assert_eq!([sade("Şanlıurfa"), sade("K.MARAS"), sade("İzmir"), sade("ığdır")], ["SANLIURFA", "KMARAS", "IZMIR", "IGDIR"]);
        assert_eq!(kodla("Muğla & x"), "Mu%C4%9Fla%20%26%20x");
    }
    /// `cargo test -- --ignored`: servislere gerçekten bağlanır
    #[test]
    #[ignore]
    fn servisler_yanit_veriyor() {
        for il in ["erzurum", "İstanbul", "Kahramanmaraş", "Şanlıurfa", "Hatay"] {
            let HavaHali::Var(h) = hava_oku(il) else { panic!("{il}") };
            eprintln!("{h:?}");
            assert!(h.saatler.len() >= 4 && h.gunler.len() == 2, "{il}");
        }
        assert!(getir("https://lrclib.net/api/search?track_name=Midnight%20City&artist_name=M83").is_some_and(|v| v.as_array().is_some_and(|v| !v.is_empty())));
    }
    #[test]
    fn soz_satiri_zamana_gore() {
        let v = soz_coz("[ar:M83]\n[00:10.50] bir\n[01:02.00] iki\n[01:10.00]\n");
        assert_eq!([5.0, 11.0, 70.0 - 5.0, 75.0].map(|t| soz_satiri(&v, t)), [None, Some("bir"), Some("iki"), None]);
        let v = soz_coz("[00:01.00] a\n[00:03.00]\n[00:06.00] b\n[00:08.00]\n[00:09.00]\n[00:30.00] c\n");
        assert_eq!([4.0, 6.5, 8.5, 20.0, 31.0].map(|t| soz_satiri(&v, t)), [Some("a"), Some("b"), None, None, Some("c")]);
    }
    #[test]
    fn codex_sorusu_bulunur() {
        let c = |t: &str, ad: &str, id: &str| json!({"type": "response_item", "payload": {"type": t, "name": ad, "call_id": id}}).to_string();
        let k = [c("function_call", "request_user_input_async", "a"), c("function_call", "request_user_input", "b"), c("function_call_output", "", "b"), c("custom_tool_call", "exec", "d")].join("\n");
        assert_eq!(codex_sorusu(&k).as_deref(), Some("b"));
        assert_eq!(codex_sorusu(&c("custom_tool_call", "exec", "request_user_input")), None);
    }

    #[test]
    fn ajan_bitisi_anlasilir() {
        let a = |s: &str| json!({"type": "assistant", "cwd": "C:\\Projeler\\Ada", "message": {"stop_reason": s}}).to_string();
        let k = |x: &str| claude_hali(x).map(|x| x.0);
        assert_eq!(claude_hali(&(a("end_turn") + "\n{\"type\":\"system\"}\nyarım{")), Some((false, Some("Ada".into()))));
        assert_eq!(k(&a("tool_use")), Some(true));
        assert_eq!(k(&(a("end_turn") + "\n{\"type\":\"user\",\"message\":{\"content\":\"devam\"}}")), Some(true));
        assert_eq!(k(&(a("tool_use") + "\n{\"type\":\"user\",\"message\":{\"content\":\"[Request interrupted by user]\"}}")), Some(false));
        let c = |t: &str| json!({"type": "event_msg", "payload": {"type": t}}).to_string();
        assert_eq!(codex_hali(&(c("task_complete") + "\n" + &c("thread_settings_applied"))).map(|x| x.0), Some(false));
        assert_eq!(codex_hali(&(c("task_started") + "\n" + &c("token_count"))).map(|x| x.0), Some(true));
    }
    #[test]
    fn yarim_indirme_sayilmaz() {
        assert!(inen("film.mkv", 5) && !inen("film.mkv", 0) && !inen("film.mkv.crdownload", 5) && !inen("x.PART", 5));
    }
    #[test]
    fn zip_turkce_adla_calisir_asil_kalir() {
        let d = std::env::temp_dir().join(format!("ada-zip-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Klasör ğ")).unwrap();
        let (a, b, z) = (d.join("çalışma şİ.txt"), d.join("Klasör ğ"), d.join("cikti.zip"));
        std::fs::write(&a, "x").unwrap();
        std::fs::write(b.join("ic.txt"), "y").unwrap();
        assert_eq!(zip_yap(&z, &[a.clone(), b.clone()]), Some(0));
        assert_eq!(zip_yap(&z, &[a.clone()]), None, "var olanın üstüne yazılmaz");
        let ham = std::fs::read(&z).unwrap();
        assert!(ham.windows("çalışma şİ.txt".len()).any(|p| p == "çalışma şİ.txt".as_bytes()));
        assert!(a.exists() && b.exists());
        assert!(zip_yap(&d.join("2.zip"), &[d.join("yok.txt")]).is_none() && !d.join("2.zip").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn zip_girdileri_ayni_adlari_ayirir() {
        let p = |s: &str| PathBuf::from(s);
        // Farklı adlara üst klasör eklenmez
        assert_eq!(zip_girdileri(&[p(r"C:\a\bir.txt"), p(r"C:\b\iki.txt")]), vec![(p(r"C:\a"), p("bir.txt")), (p(r"C:\b"), p("iki.txt"))]);
        // Büyük/küçük harf farkında da çakışma sayılır
        assert_eq!(
            zip_girdileri(&[p(r"C:\x\Projeler\Rapor.txt"), p(r"C:\x\Belgeler\rapor.txt")]),
            vec![(p(r"C:\x"), p(r"Projeler\Rapor.txt")), (p(r"C:\x"), p(r"Belgeler\rapor.txt"))],
        );
        // Üst klasör adı da aynıysa bir üst daha katılır
        assert_eq!(
            zip_girdileri(&[p(r"C:\p\a\rapor.txt"), p(r"C:\q\A\rapor.txt")]),
            vec![(p(r"C:\"), p(r"p\a\rapor.txt")), (p(r"C:\"), p(r"q\A\rapor.txt"))],
        );
        // Biri kökteyse öteki üst klasörüyle ayrılır; farklı sürücüde sonsuz döngü olmaz
        assert_eq!(
            zip_girdileri(&[p(r"C:\rapor.txt"), p(r"C:\Projeler\rapor.txt")]),
            vec![(p(r"C:\"), p("rapor.txt")), (p(r"C:\"), p(r"Projeler\rapor.txt"))],
        );
        assert_eq!(
            zip_girdileri(&[p(r"C:\a\rapor.txt"), p(r"D:\a\rapor.txt")]),
            vec![(p(r"C:\"), p(r"a\rapor.txt")), (p(r"D:\"), p(r"a\rapor.txt"))],
        );
    }
    #[test]
    fn zip_cakisan_ve_eksik_dosyalar() {
        let d = std::env::temp_dir().join(format!("ada-zip-eksik-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("a")).unwrap();
        std::fs::create_dir_all(d.join("b")).unwrap();
        let (a, b, yok, z, ac) = (d.join("a").join("rapor.txt"), d.join("b").join("rapor.txt"), d.join("silinmis.txt"), d.join("cikti.zip"), d.join("ac"));
        std::fs::write(&a, "bir").unwrap();
        std::fs::write(&b, "iki").unwrap();
        assert_eq!(zip_yap(&z, &[a, b, yok]), Some(1));
        std::fs::create_dir_all(&ac).unwrap();
        assert!(sistem_programi("tar.exe").args(["-xf"]).arg(&z).arg("-C").arg(&ac).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success()));
        assert_eq!(std::fs::read_to_string(ac.join("a").join("rapor.txt")).unwrap(), "bir");
        assert_eq!(std::fs::read_to_string(ac.join("b").join("rapor.txt")).unwrap(), "iki");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
