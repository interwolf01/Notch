//! Neyin arandığı ve nasıl sıralandığı. Burada hiçbir şey diske yazılmaz, hiçbir yere gönderilmez.

use super::kullanim::Kullanim;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub const EN_COK: usize = 7;

#[derive(Clone, PartialEq, Debug)]
pub enum Is {
    Uygulama(String),
    Dosya(PathBuf, bool),
    Ayar(&'static str),
    Hesap(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Sonuc {
    pub ad: String,
    pub alt: String,
    pub is: Is,
}

/// Türkçe harfleri ve büyük harfi yok sayar: "İstanbul", "ıstanbul" ve "istanbul" aynıdır
pub fn katla(s: &str) -> String {
    let mut c = String::with_capacity(s.len());
    for h in s.chars() {
        match h {
            'İ' | 'I' | 'ı' => c.push('i'),
            'ş' | 'Ş' => c.push('s'),
            'ç' | 'Ç' => c.push('c'),
            'ğ' | 'Ğ' => c.push('g'),
            'ü' | 'Ü' => c.push('u'),
            'ö' | 'Ö' => c.push('o'),
            'â' | 'Â' => c.push('a'),
            'î' | 'Î' => c.push('i'),
            'û' | 'Û' => c.push('u'),
            // Ayrık yazılmış aksan (a + ˆ)
            '\u{300}'..='\u{36f}' => {}
            _ if h.is_ascii() => c.push(h.to_ascii_lowercase()),
            _ => c.extend(h.to_lowercase()),
        }
    }
    c
}

/// Bütün kelimeler geçiyorsa puan. Baştan tutan > kelime başı > ortası; kısa ad öne geçer.
fn puan(ad: &str, kelimeler: &[&str]) -> Option<i32> {
    let mut t = 0;
    for k in kelimeler {
        t += ad.match_indices(k).map(|(i, _)| match ad[..i].chars().next_back() {
            None => 100,
            Some(c) if !c.is_alphanumeric() => 75,
            _ => 35,
        }).max()?;
    }
    let tam = if kelimeler.len() == 1 && ad == kelimeler[0] { 40 } else { 0 };
    Some(t / kelimeler.len() as i32 + tam - ad.len().min(90) as i32 / 3)
}

/// "vsc" -> Visual Studio Code
fn bas_harfler(ad: &str, sorgu: &str) -> Option<i32> {
    let b: String = ad.split(|c: char| !c.is_alphanumeric()).filter_map(|k| k.chars().next()).collect();
    (sorgu.len() > 1 && b.starts_with(sorgu)).then_some(60)
}

/// Tek harf yanlış, eksik, fazla ya da yer değiştirmişse: "aple" ve "appel" -> Apple Music
fn yakin(ad: &str, sorgu: &str) -> Option<i32> {
    let q = sorgu.as_bytes();
    if q.len() < 4 || sorgu.contains(' ') { return None }
    let tutar = |a: &[u8], i: usize, j: usize| matches!((a.get(i..), q.get(j..)), (Some(a), Some(q)) if a.starts_with(q));
    ad.split(|c: char| !c.is_alphanumeric()).map(str::as_bytes).any(|a| {
        let p = a.iter().zip(q).take_while(|(x, y)| x == y).count();
        p > 0 && (tutar(a, p + 1, p + 1) || tutar(a, p + 1, p) || tutar(a, p, p + 1)
            || a.get(p).is_some() && a.get(p) == q.get(p + 1) && a.get(p + 1) == q.get(p) && tutar(a, p + 2, p + 2))
    }).then_some(35)
}

pub struct Uygulama {
    pub ad: String,
    pub katli: String,
    pub kimlik: String,
}

struct Girdi {
    ust: u32,
    ad: u32,
    katli: u32,
    klasor: bool,
}

/// Dosya adları tek uzun metinde durur: hem az yer tutar hem tek geçişte aranır
#[derive(Default)]
pub struct Dizin {
    girdiler: Vec<Girdi>,
    adlar: String,
    katli: String,
    pub uygulamalar: Vec<Uygulama>,
}

fn satir(m: &str, bas: u32) -> &str {
    let m = &m[bas as usize..];
    &m[..m.find('\n').unwrap_or(m.len())]
}

const GIZLI: u32 = 0x2;
const SISTEM: u32 = 0x4;
const BAGLANTI: u32 = 0x400;
/// İçinde aranacak bir şey olmayan, binlerce dosyalık klasörler
const ATLA: [&str; 6] = ["node_modules", "target", "__pycache__", "site-packages", "venv", "appdata"];
const KOK_ATLA: [&str; 9] = ["windows", "program files", "program files (x86)", "programdata", "windows.old", "perflogs", "recovery", "amd", "nvidia"];
/// shortcut: bundan sonrası dizine girmez, kullanıcı daha çok dosya biriktirirse yükselt
const SINIR: usize = 400_000;

impl Dizin {
    pub fn yeni(uygulamalar: Vec<Uygulama>) -> Self { Self { uygulamalar, ..Default::default() } }
    pub fn dosya_sayisi(&self) -> usize { self.girdiler.len() }

    fn ekle(&mut self, ust: u32, ad: &str, klasor: bool) -> u32 {
        self.girdiler.push(Girdi { ust, ad: self.adlar.len() as u32, katli: self.katli.len() as u32, klasor });
        self.adlar.push_str(ad);
        self.adlar.push('\n');
        self.katli.push_str(&katla(ad));
        self.katli.push('\n');
        self.girdiler.len() as u32 - 1
    }

    pub fn tara(&mut self, kokler: &[PathBuf]) {
        self.tara_sinirli(kokler, SINIR);
    }

    fn tara_sinirli(&mut self, kokler: &[PathBuf], sinir: usize) {
        // Önce sığ klasörler: sınıra takılırsa derindekiler dışarıda kalsın
        let mut sira = std::collections::VecDeque::new();
        for k in kokler {
            if self.girdiler.len() >= sinir { break }
            let i = self.ekle(u32::MAX, k.to_string_lossy().trim_end_matches('\\'), true);
            sira.push_back((k.clone(), i, true));
        }
        'tarama: while let Some((yol, ust, kok)) = sira.pop_front() {
            let Ok(liste) = std::fs::read_dir(&yol) else { continue };
            for d in liste.flatten() {
                if self.girdiler.len() >= sinir { break 'tarama }
                // Windows'ta liste okunurken gelir, dosyaya ayrıca gidilmez
                let Ok(m) = d.metadata() else { continue };
                let Ok(ad) = d.file_name().into_string() else { continue };
                let o = m.file_attributes();
                if o & (GIZLI | SISTEM) != 0 || ad.starts_with(['.', '$', '~']) { continue }
                let kucuk = ad.to_lowercase();
                if m.is_dir() && (ATLA.contains(&kucuk.as_str()) || kok && KOK_ATLA.contains(&kucuk.as_str())) { continue }
                let i = self.ekle(ust, &ad, m.is_dir());
                if m.is_dir() && o & BAGLANTI == 0 { sira.push_back((d.path(), i, false)) }
            }
        }
        self.girdiler.shrink_to_fit();
        self.adlar.shrink_to_fit();
        self.katli.shrink_to_fit();
    }

    fn yol(&self, i: usize) -> PathBuf {
        let (mut parcalar, mut i) = (vec![], i as u32);
        while i != u32::MAX {
            let g = &self.girdiler[i as usize];
            parcalar.push(satir(&self.adlar, g.ad));
            i = g.ust;
        }
        parcalar.reverse();
        PathBuf::from(parcalar.join("\\"))
    }

    fn masaustunde(&self, g: &Girdi) -> bool {
        // Adı Desktop olan her klasör değil, yalnız Windows'un masaüstü
        g.ust != u32::MAX && super::kabuk::masaustu_mu(&self.yol(g.ust as usize))
    }

    fn dosyalar(&self, kelimeler: &[&str], kul: &Kullanim, cik: &mut Vec<(i32, usize)>) {
        let Some(uzun) = kelimeler.iter().max_by_key(|k| k.len()).filter(|k| k.len() > 1) else { return };
        let mut son = usize::MAX;
        for (yer, _) in self.katli.match_indices(uzun) {
            let i = self.girdiler.partition_point(|g| g.katli as usize <= yer) - 1;
            if i == son { continue }
            son = i;
            let g = &self.girdiler[i];
            if g.ust == u32::MAX { continue }
            let ad = satir(&self.katli, g.katli);
            let Some(p) = puan(ad.strip_suffix(".lnk").unwrap_or(ad), kelimeler) else { continue };
            // Masaüstündeki kısayol uygulama yerine geçer; başka yerdekiler çoğunlukla kopyadır
            let ek = if ad.ends_with(".lnk") { if self.masaustunde(g) { 40 } else { -60 } } else if g.klasor { 8 } else { 0 };
            // Elemeden önce: sık açılan dosya, aynı sözü taşıyan yüzlercesinin arasında kaybolmasın
            let ek = ek + if kul.dosya_adi_var(ad) { kul.ek(&Is::Dosya(self.yol(i), g.klasor)) } else { 0 };
            cik.push((p + ek, i));
        }
        // Yalnız ilk birkaçı gerekli
        let sira = |a: &(i32, usize), b: &(i32, usize)| b.0.cmp(&a.0).then(a.1.cmp(&b.1));
        if cik.len() > EN_COK {
            cik.select_nth_unstable_by(EN_COK, sira);
            cik.truncate(EN_COK);
        }
        // Seçme sırayı karıştırır: eşit puanda sığdaki (önce eklenen) öne geçsin
        cik.sort_unstable_by(sira);
    }

    pub fn ara(&self, sorgu: &str, kul: &Kullanim) -> Vec<Sonuc> {
        let mut ilk = vec![];
        if let Some(h) = hesapla(sorgu) {
            ilk.push(Sonuc { ad: format!("= {h}"), alt: iki!("Enter kopyalar", "Press Enter to copy").into(), is: Is::Hesap(h) });
        }
        let s = katla(sorgu.trim());
        let k: Vec<&str> = s.split_whitespace().collect();
        if k.is_empty() { return ilk }

        let mut hepsi: Vec<(i32, Sonuc)> = vec![];
        for u in &self.uygulamalar {
            let is = Is::Uygulama(u.kimlik.clone());
            let ek = kul.ek(&is);
            // Yazım yanlışı yalnız daha önce açılmış uygulamada hoş görülür: liste ilgisizle dolmasın
            let Some(p) = puan(&u.katli, &k).or_else(|| bas_harfler(&u.katli, &s)).or_else(|| yakin(&u.katli, &s).filter(|_| ek > 0)) else { continue };
            // Kaldırma programları yanlışlıkla ilk sıraya çıkmasın
            let ceza = if u.katli.contains("uninstall") || u.katli.contains("kaldir") { 80 } else { 0 };
            hepsi.push((p + 40 + ek - ceza, Sonuc { ad: u.ad.clone(), alt: iki!("Uygulama", "App").into(), is }));
        }
        for (ad, en, ek, adres) in AYARLAR {
            // Aranırken iki dildeki adı da bulunur
            let (ad, diger) = iki!((ad, en), (en, ad));
            let (ad_k, ek) = (katla(ad), format!("{} {ek}", katla(diger)));
            let Some(p) = puan(&ad_k, &k).or_else(|| puan(&format!("{ad_k} {ek}"), &k).map(|p| p - 15)) else { continue };
            hepsi.push((p + 20 + kul.ek(&Is::Ayar(adres)), Sonuc { ad: ad.into(), alt: iki!("Ayar", "Setting").into(), is: Is::Ayar(adres) }));
        }
        let mut d = vec![];
        self.dosyalar(&k, kul, &mut d);
        for (p, i) in d {
            let yol = self.yol(i);
            let g = &self.girdiler[i];
            // Masaüstü dışındaki kısayolun uzantısı görünür kalır: program sanılıp açılmasın
            let ad = satir(&self.adlar, g.ad);
            let ad = if ad.to_lowercase().ends_with(".lnk") && self.masaustunde(g) { &ad[..ad.len() - 4] } else { ad };
            hepsi.push((p, Sonuc { ad: gorunur(ad), alt: gorunur(&kisa_yer(&yol)), is: Is::Dosya(yol, g.klasor) }));
        }
        hepsi.sort_by(|a, b| b.0.cmp(&a.0));
        ilk.extend(hepsi.into_iter().map(|x| x.1));
        ilk.truncate(EN_COK);
        ilk
    }
}

/// Yazı yönünü çeviren görünmez karakterler atılır: "rapor\u{202e}fdp.exe" sonu pdf gibi okunmasın
fn gorunur(ad: &str) -> String {
    ad.chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{61c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect()
}

/// Bulunduğu yerin son iki klasörü
fn kisa_yer(yol: &Path) -> String {
    let p: Vec<_> = yol.parent().map(|u| u.iter().map(|x| x.to_string_lossy()).filter(|x| x != "\\").collect()).unwrap_or_default();
    let n = p.len();
    if n > 2 { format!("…\\{}\\{}", p[n - 2], p[n - 1]) } else { p.join("\\") }
}

/// Ad, İngilizce adı, aranınca bulan başka sözcükler (katlanmış), adres
const AYARLAR: [(&str, &str, &str, &str); 34] = [
    ("Ekran", "Display", "cozunurluk parlaklik hz yenileme hizi display", "ms-settings:display"),
    ("Gece ışığı", "Night light", "night light mavi isik", "ms-settings:nightlight"),
    ("Grafik ayarları", "Graphics settings", "ekran karti gpu", "ms-settings:display-advancedgraphics"),
    ("Ses", "Sound", "hoparlor kulaklik mikrofon sound", "ms-settings:sound"),
    ("Ses karıştırıcı", "Volume mixer", "uygulama sesi mixer", "ms-settings:apps-volume"),
    ("Bildirimler", "Notifications", "notification", "ms-settings:notifications"),
    ("Rahatsız etmeyin", "Do not disturb", "odak focus", "ms-settings:quiethours"),
    ("Güç ve pil", "Power & battery", "sarj uyku batarya power", "ms-settings:powersleep"),
    ("Depolama", "Storage", "disk alan storage", "ms-settings:storagesense"),
    ("Pano", "Clipboard", "kopyala clipboard", "ms-settings:clipboard"),
    ("Bilgisayar hakkında", "About this PC", "sistem ozellikleri ram about", "ms-settings:about"),
    ("Bluetooth ve cihazlar", "Bluetooth & devices", "kulaklik esle", "ms-settings:bluetooth"),
    ("Yazıcılar", "Printers", "printer tarayici", "ms-settings:printers"),
    ("Fare", "Mouse", "mouse imlec hizi", "ms-settings:mousetouchpad"),
    ("Dokunmatik yüzey", "Touchpad", "touchpad", "ms-settings:devices-touchpad"),
    ("Wi-Fi", "Wi-Fi", "wifi kablosuz internet ag", "ms-settings:network-wifi"),
    ("Ethernet", "Ethernet", "kablolu internet ag dns", "ms-settings:network-ethernet"),
    ("Ağ ve internet", "Network & internet", "network dns", "ms-settings:network-status"),
    ("VPN", "VPN", "ag", "ms-settings:network-vpn"),
    ("Proxy", "Proxy", "vekil ag", "ms-settings:network-proxy"),
    ("Arka plan", "Background", "duvar kagidi wallpaper masaustu", "ms-settings:personalization-background"),
    ("Renkler", "Colors", "koyu tema acik saydamlik", "ms-settings:colors"),
    ("Temalar", "Themes", "masaustu simge", "ms-settings:themes"),
    ("Kilit ekranı", "Lock screen", "lock", "ms-settings:lockscreen"),
    ("Görev çubuğu", "Taskbar", "taskbar", "ms-settings:taskbar"),
    ("Yüklü uygulamalar", "Installed apps", "program kaldir sil uninstall", "ms-settings:appsfeatures"),
    ("Varsayılan uygulamalar", "Default apps", "tarayici default", "ms-settings:defaultapps"),
    ("Başlangıç uygulamaları", "Startup apps", "acilis startup otomatik", "ms-settings:startupapps"),
    ("Hesap bilgileri", "Your info", "kullanici profil", "ms-settings:yourinfo"),
    ("Oturum açma seçenekleri", "Sign-in options", "sifre pin parmak izi", "ms-settings:signinoptions"),
    ("Tarih ve saat", "Date & time", "zaman", "ms-settings:dateandtime"),
    ("Dil ve bölge", "Language & region", "klavye language", "ms-settings:regionlanguage"),
    ("Oyun modu", "Game Mode", "game mode", "ms-settings:gaming-gamemode"),
    ("Windows Update", "Windows Update", "guncelleme guncelle", "ms-settings:windowsupdate"),
];

/// 2026-12-28, 28-12-2026, 28/12/2026
fn tarih_mi(h: &[char]) -> bool {
    let m: String = h.iter().collect();
    ['-', '/'].iter().any(|a| {
        let p: Vec<&str> = m.split(*a).collect();
        let sayi = |x: &str, n: usize, en_cok: u32| x.len() == n && x.parse::<u32>().is_ok_and(|v| (1..=en_cok).contains(&v));
        let iki = |a: &str, b: &str| sayi(a, 2, 31) && sayi(b, 2, 31);
        matches!(p[..], [y, a, b] if sayi(y, 4, 9999) && iki(a, b)) || matches!(p[..], [a, b, y] if sayi(y, 4, 9999) && iki(a, b))
    })
}

/// Dört işlem, üs, parantez ve yüzde. İşlem yoksa None: düz sayı aranıyor olabilir.
pub fn hesapla(s: &str) -> Option<String> {
    let h: Vec<char> = s.trim().trim_end_matches('=').chars().filter(|c| !c.is_whitespace()).collect();
    if !h.iter().any(|c| "+-*x×/÷^%".contains(*c)) || !h.iter().any(|c| c.is_ascii_digit()) || h.len() > 200 || tarih_mi(&h) { return None }
    let mut a = Ayristir { h: &h, i: 0 };
    let v = a.toplam()?;
    if a.i != h.len() || !v.is_finite() { return None }
    let t = format!("{v:.10}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    // Çok küçük sonuç 0'a yuvarlanmasın, 2^53'ten büyüğün uydurma basamakları yazılmasın
    if v != 0.0 && (v.abs() < 1e-6 || v.abs() > 9_007_199_254_740_992.0) { return Some(format!("{v:e}").replace('.', iki!(",", "."))) }
    Some(if t == "-0" { "0".into() } else { t.replace('.', iki!(",", ".")) })
}

struct Ayristir<'a> {
    h: &'a [char],
    i: usize,
}

impl Ayristir<'_> {
    fn bak(&self) -> char { self.h.get(self.i).copied().unwrap_or('\0') }

    fn toplam(&mut self) -> Option<f64> {
        let mut v = self.carpim()?.0;
        while matches!(self.bak(), '+' | '-') {
            let eksi = self.bak() == '-';
            self.i += 1;
            let (b, yuzde) = self.carpim()?;
            // 200 + %10 = 220
            let b = if yuzde { v * b } else { b };
            let t = if eksi { v - b } else { v + b };
            // 0,1*3-0,3 kayan nokta artığı bırakmasın
            v = if t.abs() <= v.abs().max(b.abs()) * f64::EPSILON * 4.0 { 0.0 } else { t };
        }
        Some(v)
    }

    /// Değer ve tek başına yüzde olup olmadığı
    fn carpim(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut yuzde) = self.tekli()?;
        while matches!(self.bak(), '*' | 'x' | '×' | '/' | '÷') {
            let bol = matches!(self.bak(), '/' | '÷');
            self.i += 1;
            let b = self.tekli()?.0;
            v = if bol { v / b } else { v * b };
            yuzde = false;
        }
        Some((v, yuzde))
    }

    fn tekli(&mut self) -> Option<(f64, bool)> {
        match self.bak() {
            '-' => { self.i += 1; self.tekli().map(|(v, y)| (-v, y)) }
            '%' => { self.i += 1; Some((self.us()? / 100.0, true)) }
            _ => {
                let v = self.us()?;
                if self.bak() == '%' { self.i += 1; return Some((v / 100.0, true)) }
                Some((v, false))
            }
        }
    }

    fn us(&mut self) -> Option<f64> {
        let v = self.sayi()?;
        if self.bak() != '^' { return Some(v) }
        self.i += 1;
        let eksi = self.bak() == '-';
        if eksi { self.i += 1 }
        let u = self.us()?;
        Some(v.powf(if eksi { -u } else { u }))
    }

    fn sayi(&mut self) -> Option<f64> {
        if self.bak() == '(' {
            self.i += 1;
            let v = self.toplam()?;
            if self.bak() != ')' { return None }
            self.i += 1;
            return Some(v);
        }
        let b = self.i;
        while self.bak().is_ascii_digit() || matches!(self.bak(), '.' | ',') { self.i += 1 }
        let m: String = self.h[b..self.i].iter().collect();
        sayi_oku(&iki!(m, nokta_virgul(&m)))
    }
}

/// İngilizcede ikisinin görevi terstir: 1,500.25
fn nokta_virgul(m: &str) -> String {
    m.chars().map(|c| match c { '.' => ',', ',' => '.', c => c }).collect()
}

/// Türkçe yazım: 1.500 bin beş yüz, 1,5 bir buçuk. 0.5 ve 1.25 de ondalık sayılır.
fn sayi_oku(m: &str) -> Option<f64> {
    let (tam, kesir) = m.split_once(',').map_or((m, None), |(a, b)| (a, Some(b)));
    let mut p = tam.split('.');
    let bas = p.next()?;
    let binlik = !bas.is_empty() && bas.len() <= 3 && !bas.starts_with('0') && tam.contains('.') && p.all(|x| x.len() == 3);
    match kesir {
        Some(k) if tam.contains('.') && !binlik || k.contains(['.', ',']) => None,
        Some(k) => format!("{}.{k}", tam.replace('.', "")).parse().ok(),
        None if binlik => tam.replace('.', "").parse().ok(),
        None => tam.parse().ok(),
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn ingilizce_sayi() {
        for (s, b) in [("1.5", 1.5), ("1,500", 1500.0), ("1,500.25", 1500.25), ("0.125", 0.125), ("1.234", 1.234), ("12", 12.0)] { assert_eq!(sayi_oku(&nokta_virgul(s)), Some(b), "{s}") }
    }

    #[test]
    fn hesap() {
        for (s, b) in [("2+3*4", "14"), ("(2+3)*4=", "20"), ("2^3^2", "512"), ("-2^2", "-4"), ("0,1+0,2", "0,3"), ("1.500*2", "3000"), ("1.25*2", "2,5"),
            ("1.234,5+1", "1235,5"), ("200+%10", "220"), ("200-10%", "180"), ("200*%10", "20"), ("10/4", "2,5"), ("2^-1", "0,5"), ("3 x 4", "12"),
            ("0,1*3-0,3", "0"), ("10^15+1-10^15", "1"), ("1/10^7", "1e-7"), ("10^22", "1e22"), ("2^50+0", "1125899906842624")] {
            assert_eq!(hesapla(s).as_deref(), Some(b), "{s}");
        }
        for s in ["", "5", "1/0", "2+", "a+b", "7-zip", "(2+3", "1,2,3+1", "+", "2026-12-28", "28/12/2026", "28-12-2026"] { assert_eq!(hesapla(s), None, "{s}") }
        // Derin iç içe yazım yığını taşırmaz
        for s in ["(".repeat(199) + "1+", "-".repeat(199) + "1", "2^".repeat(99) + "2"] { let _ = hesapla(&s); }
    }

    #[test]
    fn uzanti_gizlenemez() {
        assert_eq!(gorunur("rapor\u{202e}fdp.exe"), "raporfdp.exe");
    }

    #[test]
    fn arama() {
        let kok = std::env::temp_dir().join(format!("caki-test-{}", std::process::id()));
        std::fs::create_dir_all(kok.join("Işık Klasörü")).unwrap();
        std::fs::create_dir_all(kok.join("node_modules")).unwrap();
        for d in ["Işık Klasörü/İstanbul gezisi.txt", "eski istanbul.txt", "node_modules/istanbul.js"] { std::fs::write(kok.join(d), "").unwrap() }
        let mut d = Dizin::default();
        d.tara(&[kok.clone()]);
        let u = |ad: &str| Uygulama { ad: ad.into(), katli: katla(ad), kimlik: ad.into() };
        d.uygulamalar = vec![u("Visual Studio Code"), u("Uninstall Zen"), u("Zen"), u("İstanbul Haritası")];
        let adlar = |s: &str| d.ara(s, &Kullanim::default()).into_iter().map(|x| x.ad).collect::<Vec<_>>();
        assert_eq!(adlar("ISTANBUL"), ["İstanbul Haritası", "İstanbul gezisi.txt", "eski istanbul.txt"]);
        assert_eq!(adlar("zen")[0], "Zen");
        assert_eq!(adlar("vsc")[0], "Visual Studio Code");
        assert_eq!(adlar("gezi ist"), ["İstanbul gezisi.txt"]);
        assert_eq!(adlar("duvar kağıdı")[0], "Arka plan");
        assert!(adlar("  ").is_empty() && adlar("qqqq").is_empty());
        // Eşit puanda sıra bozulmaz
        for i in 0..9 { std::fs::write(kok.join(format!("esit{i}")), "").unwrap() }
        let mut e = Dizin::default();
        e.tara(&[kok.clone()]);
        assert_eq!(e.ara("esit", &Kullanim::default()).into_iter().map(|x| x.ad).collect::<Vec<_>>(), (0..7).map(|i| format!("esit{i}")).collect::<Vec<_>>());
        // Bulunan yol gerçekten var
        let Is::Dosya(y, false) = &d.ara("gezisi", &Kullanim::default())[0].is else { panic!() };
        assert!(y.is_file());
        // Dokuz eşitin sonuncusu açılınca listeye girer ve başa geçer
        let mut kul = Kullanim::default();
        kul.acildi(&Is::Dosya(kok.join("esit8"), false));
        assert_eq!(e.ara("esit", &kul)[0].ad, "esit8");
        std::fs::remove_dir_all(kok).unwrap();
    }

    #[test]
    fn sik_acilan_uygulama_one_gecer() {
        let u = |ad: &str| Uygulama { ad: ad.into(), katli: katla(ad), kimlik: ad.into() };
        let d = Dizin::yeni(vec![u("App"), u("Apex"), u("Apple Music"), u("WhatsApp"), u("Çok Apartman")]);
        let mut kul = Kullanim::default();
        let ilk = |s: &str, k: &Kullanim| d.ara(s, k).first().map(|x| x.ad.clone()).unwrap_or_default();
        assert_eq!((ilk("ap", &kul), ilk("app", &kul), ilk("aple", &kul)), ("App".into(), "App".into(), String::new()));
        for _ in 0..8 { kul.acildi(&Is::Uygulama("Apple Music".into())) }
        for s in ["a", "ap", "app", "apple", "aple", "appel", "aplle", "muzic"] { assert_eq!(ilk(s, &kul), "Apple Music", "{s}") }
        // Çok açılan WhatsApp, "ap" ile başlayanların önüne geçmez
        for _ in 0..500 { kul.acildi(&Is::Uygulama("WhatsApp".into())) }
        assert_eq!(ilk("ap", &kul), "Apple Music");
        assert_eq!(ilk("whas", &kul), "WhatsApp");
        assert_eq!(ilk("xqzt", &kul), "");
    }

    #[test]
    fn sinirda_fazla_bellek_birakilir() {
        let kok = std::env::temp_dir().join(format!("caki-sinir-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kok);
        std::fs::create_dir_all(&kok).unwrap();
        for i in 0..50 { std::fs::write(kok.join(format!("dosya{i:02}.txt")), "").unwrap() }
        let mut d = Dizin::default();
        d.tara_sinirli(&[kok.clone()], 20);
        let _ = std::fs::remove_dir_all(&kok);
        assert_eq!(d.dosya_sayisi(), 20);
        assert_eq!(d.girdiler.capacity(), d.girdiler.len());
        assert_eq!(d.adlar.capacity(), d.adlar.len());
        assert_eq!(d.katli.capacity(), d.katli.len());
    }
}
