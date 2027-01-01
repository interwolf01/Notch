//! Açılıp kapatılabilen özellikler. Kapalı özellik çizilmez, arka planda da çalışmaz.
//! Yeni özellik: `Oz`a ve `LISTE`ye bir satır ekle, işini yapan yerde `Oz::X.acik()` sor.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Oz {
    Raf, Pano, Odak, Kota, Notlar, Hava, Sistem, Ayna,
    Mikser, Takvim, Sozler, Ajan, Indirme, Ses, Pil, Aygit, Sarki, Kisayol, TamEkran, Bastir, Hap, Ekranlar, Cam, Kilit, Guc, Mesaj,
}

/// Özellik, dosyadaki adı, ekrandaki adı, açıklaması, ilk açılışta açık mı
pub const LISTE: [(Oz, &str, &str, &str, bool); 26] = [
    (Oz::Raf, "raf", "Dosya rafı", "Dosyaları bırakıp sonra başka yere sürüklediğin yer", true),
    (Oz::Pano, "pano", "Pano geçmişi", "Son kopyaladığın yazılar ve resimler", true),
    (Oz::Notlar, "notlar", "Notlar", "Kısa notlar ve yapılacaklar", true),
    (Oz::Odak, "odak", "Odak sayacı", "Geri sayan çalışma sayacı", true),
    (Oz::Hava, "hava", "Hava durumu", "Şehrindeki hava ve tahmin", true),
    (Oz::Sistem, "sistem", "Sistem", "İşlemci, bellek, disk, ağ ve hızlı düğmeler", true),
    (Oz::Ayna, "ayna", "Ayna", "Kameradan kendine bak", true),
    (Oz::Kota, "kota", "Yapay zekâ kotası", "Claude, Codex ve Antigravity kullanım hakkın", true),
    (Oz::Mikser, "mikser", "Uygulama sesleri", "Her uygulamanın sesini ayrı ayrı ayarla", true),
    (Oz::Takvim, "takvim", "Takvim", "Bu ayın takvimi", true),
    // Şarkı adını lrclib.net'e gönderir; bu yüzden isteğe bağlı
    (Oz::Sozler, "sozler", "Şarkı sözleri", "Çentikte çalan satırı gösterir. Şarkının adı lrclib.net sitesine gönderilir", false),
    (Oz::Kisayol, "kisayol", "Klavye kısayolları", "Ctrl+Shift+1…9 ile sayfaları aç", true),
    (Oz::TamEkran, "tamekran", "Tam ekranda da göster", "Kapalıysa oyunda ve videoda gizlenir", true),
    (Oz::Bastir, "bastir", "Çentiği gizle", "Fareyi ekranın üst kenarına bastırınca çıkar", false),
    (Oz::Hap, "hap", "Kenardan ayrı dursun", "Çentik ekranın üstüne yapışmaz, biraz altında durur", false),
    (Oz::Ekranlar, "ekranlar", "Fareyi takip et", "Çentik, farenin bulunduğu ekrana geçer", true),
    (Oz::Cam, "cam", "Buzlu cam", "Çentik açılınca arkasındaki pencere bulanık görünür", true),
    (Oz::Ajan, "ajan", "Yapay zekâ bitince ya da beklerken", "Claude ya da Codex işini bitirdiğinde, izin ya da cevap beklediğinde", true),
    (Oz::Indirme, "indirme", "İndirme bitince", "İndirilenler klasörüne yeni dosya geldiğinde", true),
    (Oz::Ses, "ses", "Ses ve parlaklık", "Sesi ya da ekran parlaklığını değiştirdiğinde", true),
    (Oz::Pil, "pil", "Pil", "Şarj takılınca, çıkarılınca ve %20'ye inince", true),
    (Oz::Aygit, "aygit", "Kulaklık ve hoparlör", "Ses çıkışı değiştiğinde", true),
    (Oz::Sarki, "sarki", "Yeni şarkı", "Çalan şarkı değiştiğinde", true),
    (Oz::Kilit, "kilit", "Caps, Num ve Scroll Lock", "Bu tuşlardan birini açıp kapattığında", true),
    // Odessa haber verir
    (Oz::Guc, "guc", "Güç modu", "Odessa güç modunu değiştirdiğinde", true),
    (Oz::Mesaj, "mesaj", "Mesajlar", "WhatsApp, Discord, Steam ya da telefondan mesaj geldiğinde", true),
];

/// Ayarlar'ın bölümleri: adı, simgesi, üstündeki açıklama, anahtarları
pub const GRUPLAR: [(&str, u16, &str, &[Oz]); 8] = [
    ("Sayfalar", 0xE8A9, "Alttaki çubukta görünen sayfalar. Sürükleyerek sırala", &[Oz::Raf, Oz::Pano, Oz::Notlar, Oz::Odak, Oz::Hava, Oz::Sistem, Oz::Ayna, Oz::Kota]),
    ("Ana sayfa", 0xE80F, "Müziğin yanında görünenler", &[Oz::Mikser, Oz::Takvim, Oz::Sozler]),
    // Bu dördünün anahtarları `Duzen`de durur
    ("Widget'lar", 0xE74C, "Çentik kapalıyken de görünen küçük göstergeler", &[]),
    ("Widget görünümü", 0xE790, "Widget'ların yeri, şekli ve rengi", &[]),
    ("Yapay zekâ", 0xE945, "Kullanmadığını kapat, hiçbir yerde görünmez. Sürükleyerek sırala", &[]),
    ("Sistem", 0xE950, "Sistem sayfasında görünenler. Sürükleyerek sırala", &[]),
    ("Bildirimler", 0xEA8F, "Çentikte ne zaman kısa bildirim çıksın?", &[Oz::Ses, Oz::Pil, Oz::Aygit, Oz::Sarki, Oz::Ajan, Oz::Indirme, Oz::Kilit, Oz::Guc, Oz::Mesaj]),
    ("Görünüm ve davranış", 0xE771, "Çentiğin duruşu ve nasıl açıldığı", &[Oz::Hap, Oz::Cam, Oz::Bastir, Oz::TamEkran, Oz::Ekranlar, Oz::Kisayol]),
];
pub const SAYFA_BOLUMU: usize = 0;
pub const WIDGET_BOLUMU: usize = 2;
pub const GORUNUM_BOLUMU: usize = 3;
pub const YAPAY_ZEKA_BOLUMU: usize = 4;
pub const SISTEM_BOLUMU: usize = 5;
/// Sürüm satırı da burada
pub const DAVRANIS_BOLUMU: usize = 7;

static ACIK: AtomicU32 = AtomicU32::new(0);

impl Oz {
    pub fn acik(self) -> bool {
        self.var(maske())
    }
    pub fn ad(self) -> &'static str {
        LISTE.iter().find(|x| x.0 == self).map_or("", |x| crate::dil::ce(x.2))
    }
    pub fn aciklama(self) -> &'static str {
        LISTE.iter().find(|x| x.0 == self).map_or("", |x| crate::dil::ce(x.3))
    }
    pub fn var(self, m: u32) -> bool {
        m >> self as u32 & 1 == 1
    }
}
pub fn maske() -> u32 {
    ACIK.load(Ordering::Relaxed)
}

pub fn klasor() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Notch"))
}
/// Açılışta ya da son okumada okunamayan dosyalar; ilk yazmadan önce yedeklenir
static OKUNAMAYAN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Dosya baytlarını metne çevirir: BOM'u atar, UTF-16 LE'yi çözer; kayıplıysa `false` döner
fn metne(b: &[u8]) -> (String, bool) {
    if let Some(kalan) = b.strip_prefix(&[0xFF, 0xFE]) {
        let kodlar: Vec<u16> = kalan.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return match (kalan.len() % 2 == 0, String::from_utf16(&kodlar)) {
            (true, Ok(s)) => (s, true),
            _ => (String::from_utf16_lossy(&kodlar), false),
        };
    }
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => (s.to_owned(), true),
        Err(_) => (String::from_utf8_lossy(b).into_owned(), false),
    }
}

/// Asıl dosyayı `<ad>.yedek` adıyla kopyalar; var olan yedeği ezmez. Yedek hazırsa ya da asıl dosya yoksa `true` döner
fn yedekle(k: &Path, ad: &str, icerik: Option<&[u8]>) -> bool {
    let yedek = k.join(format!("{ad}.yedek"));
    if yedek.exists() { return true }
    let okunan: Vec<u8>;
    let ham: &[u8] = match icerik {
        Some(b) => b,
        None => match std::fs::read(k.join(ad)) {
            Ok(b) => { okunan = b; okunan.as_slice() }
            Err(e) => return e.kind() == std::io::ErrorKind::NotFound,
        },
    };
    let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&yedek) {
        Ok(f) => f,
        Err(e) => return e.kind() == std::io::ErrorKind::AlreadyExists,
    };
    let tamam = std::io::Write::write_all(&mut f, ham).is_ok();
    drop(f);
    if !tamam { let _ = std::fs::remove_file(&yedek); }
    tamam
}

/// Yarım kalan yazma eski dosyayı bozmasın diye önce yanına yazar
pub fn yaz(ad: &str, m: &str) {
    let Some(k) = klasor() else { return };
    yaz_klasorde(&k, ad, m);
}

pub fn yaz_klasorde(k: &Path, ad: &str, m: &str) {
    let yol = k.join(ad);
    let yedeklenecek = OKUNAMAYAN.lock().unwrap().contains(&yol);
    if yedeklenecek && !yedekle(k, ad, None) { return }
    let _ = std::fs::create_dir_all(k);
    let g = k.join(format!("{ad}.yeni"));
    if std::fs::write(&g, m).is_ok() && std::fs::rename(&g, &yol).is_ok() && yedeklenecek {
        OKUNAMAYAN.lock().unwrap().retain(|p| p != &yol);
    }
}

pub fn oku(ad: &str) -> String {
    klasor().map_or_else(String::new, |k| oku_klasorde(&k, ad))
}

pub fn oku_klasorde(k: &Path, ad: &str) -> String {
    let yol = k.join(ad);
    for i in 0..3 {
        match std::fs::read(&yol) {
            Ok(b) => {
                let (m, tam) = metne(&b);
                if !tam && !yedekle(k, ad, Some(b.as_slice())) {
                    let mut l = OKUNAMAYAN.lock().unwrap();
                    if !l.contains(&yol) { l.push(yol); }
                } else {
                    OKUNAMAYAN.lock().unwrap().retain(|p| p != &yol);
                }
                return m;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                OKUNAMAYAN.lock().unwrap().retain(|p| p != &yol);
                return String::new();
            }
            Err(_) if i < 2 => std::thread::sleep(Duration::from_millis(30)),
            Err(_) => {
                let mut l = OKUNAMAYAN.lock().unwrap();
                if !l.contains(&yol) { l.push(yol); }
                return String::new();
            }
        }
    }
    String::new()
}

fn coz(m: &str) -> u32 {
    LISTE.iter().fold(0, |t, (o, ad, _, _, ilk)| {
        let v = m.lines().filter_map(|s| s.split_once('=')).find(|x| x.0 == *ad).map_or(*ilk, |x| x.1.trim() == "1");
        t | (v as u32) << *o as u32
    })
}
fn metin(m: u32) -> String {
    LISTE.iter().map(|(o, ad, ..)| format!("{ad}={}\n", o.var(m) as u8)).collect()
}

pub fn yukle() {
    // Uygulamanın eski adı Ada'ydı: ilk açılışta oradaki ayarlar alınır
    if let Some(k) = klasor().filter(|k| !k.exists()) {
        let _ = std::fs::create_dir_all(&k);
        for f in ["ayarlar.txt", "notlar.txt", "raf.txt", "sehir.txt", "duzen.txt"] { let _ = std::fs::copy(k.with_file_name("Ada-deneme").join(f), k.join(f)); }
    }
    ACIK.store(coz(&oku("ayarlar.txt")), Ordering::Relaxed);
}
/// Deneme kipi: yalnız görünüşü etkileyenler kalır; dosyaya yazılmaz
pub fn yalniz_gorunus() {
    ACIK.fetch_and(1 << Oz::Hap as u32 | 1 << Oz::Cam as u32, Ordering::Relaxed);
}
/// Yalnız bellekte açar: testler kullanıcının ayar dosyasına yazmasın
#[cfg(test)]
pub fn testte_ac(o: Oz) { ACIK.fetch_or(1 << o as u32, Ordering::Relaxed); }

pub fn degistir(o: Oz) {
    ACIK.fetch_xor(1 << o as u32, Ordering::Relaxed);
    yaz("ayarlar.txt", &metin(maske()));
}

#[cfg(test)]
mod testler {
    use super::*;
    #[test]
    fn her_ayar_tek_grupta() {
        let hepsi: Vec<Oz> = GRUPLAR.iter().flat_map(|g| g.3).copied().collect();
        assert_eq!(hepsi.len(), LISTE.len());
        assert!(LISTE.iter().all(|a| hepsi.contains(&a.0)));
    }
    #[test]
    fn ayarlar_gidip_gelir() {
        let ilk = coz("");
        assert!(Oz::Raf.var(ilk) && !Oz::Sozler.var(ilk));
        let m = coz("raf=0\nsozler=1\nbilinmeyen=1\nbozuk");
        assert!(!Oz::Raf.var(m) && Oz::Sozler.var(m) && Oz::Pano.var(m));
        assert_eq!(coz(&metin(m)), m);
        for (i, a) in LISTE.iter().enumerate() { assert!(LISTE[i + 1..].iter().all(|b| b.0 != a.0 && b.1 != a.1)) }
    }
    #[test]
    fn metne_kodlamalari_cozer() {
        assert_eq!(metne("süt\n".as_bytes()), ("süt\n".to_string(), true));

        // BOM'lu UTF-8: ilk satır bozulmadan okunur
        let mut bom_utf8 = vec![0xEF, 0xBB, 0xBF];
        bom_utf8.extend_from_slice("raf=0\n".as_bytes());
        assert_eq!(metne(&bom_utf8), ("raf=0\n".to_string(), true));
        assert!(!Oz::Raf.var(coz(&metne(&bom_utf8).0)));

        // BOM'lu UTF-16 LE
        let mut utf16 = vec![0xFF, 0xFE];
        for u in "- [ ] süt\r\n".encode_utf16() { utf16.extend_from_slice(&u.to_le_bytes()); }
        assert_eq!(metne(&utf16), ("- [ ] süt\r\n".to_string(), true));

        // Tek baytlık bozuk harf ve eksik UTF-16 LE kayıplı sayılır
        assert_eq!(metne(b"s\xfct"), ("s\u{FFFD}t".to_string(), false));
        assert_eq!(metne(b"\xEF\xBB\xBFs\xfct"), ("s\u{FFFD}t".to_string(), false));
        assert!(!metne(&[0xFF, 0xFE, b'a', 0, 0x41]).1);
    }
    #[test]
    fn bozuk_dosya_yedeklenir_ve_ezilmez() {
        let d = std::env::temp_dir().join(format!("notch-ayar-bozuk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();

        assert_eq!(oku_klasorde(&d, "yok.txt"), "");
        assert!(!d.join("yok.txt.yedek").exists());

        // BOM'lu ayarlar.txt yedek oluşturmaz ve raf=0 tanınır
        std::fs::write(d.join("ayarlar.txt"), b"\xEF\xBB\xBFraf=0\n").unwrap();
        assert!(!Oz::Raf.var(coz(&oku_klasorde(&d, "ayarlar.txt"))));
        assert!(!d.join("ayarlar.txt.yedek").exists());

        // Bozuk UTF-8: asıl dosya bayt bayt yedeklenir
        let ham: &[u8] = b"- [ ] s\xfct\n";
        std::fs::write(d.join("notlar.txt"), ham).unwrap();
        assert_eq!(oku_klasorde(&d, "notlar.txt"), "- [ ] s\u{FFFD}t\n");
        assert_eq!(std::fs::read(d.join("notlar.txt.yedek")).unwrap(), ham);

        // Var olan yedek sonraki bozuk okumada ezilmez
        std::fs::write(d.join("notlar.txt"), b"baska\xff").unwrap();
        let _ = oku_klasorde(&d, "notlar.txt");
        assert_eq!(std::fs::read(d.join("notlar.txt.yedek")).unwrap(), ham);

        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn kilitli_dosya_yazilmadan_once_yedeklenir() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = std::env::temp_dir().join(format!("notch-ayar-kilit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();

        let yol = d.join("notlar.txt");
        let eski: &[u8] = b"- [ ] eski not\n";
        std::fs::write(&yol, eski).unwrap();

        let kilit = std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&yol).unwrap();
        assert_eq!(oku_klasorde(&d, "notlar.txt"), "");
        assert!(!d.join("notlar.txt.yedek").exists());
        drop(kilit);

        // İlk yazma önce asıl dosyayı yedekler, sonraki yazma yedeği korur
        yaz_klasorde(&d, "notlar.txt", "- [ ] yeni\n");
        assert_eq!(std::fs::read(d.join("notlar.txt.yedek")).unwrap(), eski);
        assert_eq!(std::fs::read_to_string(&yol).unwrap(), "- [ ] yeni\n");

        yaz_klasorde(&d, "notlar.txt", "- [ ] ikinci\n");
        assert_eq!(std::fs::read(d.join("notlar.txt.yedek")).unwrap(), eski);
        assert_eq!(std::fs::read_to_string(&yol).unwrap(), "- [ ] ikinci\n");

        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn yedeklenemeyen_kilitli_dosya_ustune_yazilmaz() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = std::env::temp_dir().join(format!("notch-ayar-yedeksiz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();

        let yol = d.join("notlar.txt");
        let eski: &[u8] = b"- [ ] eski not\n";
        std::fs::write(&yol, eski).unwrap();

        let kilit = std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&yol).unwrap();
        assert_eq!(oku_klasorde(&d, "notlar.txt"), "");
        // Dosya hâlâ kilitliyken yedek alınamaz: yazma durur, .yeni bırakılmaz
        yaz_klasorde(&d, "notlar.txt", "- [ ] yeni\n");
        assert!(!d.join("notlar.txt.yedek").exists());
        assert!(!d.join("notlar.txt.yeni").exists());
        drop(kilit);

        // Kilit açılınca asıl dosya yedeklenir ve yeni içerik yazılır
        assert_eq!(std::fs::read(&yol).unwrap(), eski);
        yaz_klasorde(&d, "notlar.txt", "- [ ] yeni\n");
        assert_eq!(std::fs::read(d.join("notlar.txt.yedek")).unwrap(), eski);
        assert_eq!(std::fs::read_to_string(&yol).unwrap(), "- [ ] yeni\n");

        // Asıl dosya dışarıdan silindiyse yedeklenecek şey yoktur; yazma engellenmez
        let yol2 = d.join("silinen.txt");
        std::fs::write(&yol2, b"eski").unwrap();
        let kilit2 = std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&yol2).unwrap();
        assert_eq!(oku_klasorde(&d, "silinen.txt"), "");
        drop(kilit2);
        std::fs::remove_file(&yol2).unwrap();
        yaz_klasorde(&d, "silinen.txt", "yeni\n");
        assert!(!d.join("silinen.txt.yedek").exists());
        assert_eq!(std::fs::read_to_string(&yol2).unwrap(), "yeni\n");

        let _ = std::fs::remove_dir_all(&d);
    }
}
