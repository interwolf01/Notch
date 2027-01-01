//! Arama: Ctrl+Boşluk ile çentik arama çubuğuna dönüşür. Yazılan hiçbir yere kaydedilmez, gönderilmez;
//! yalnız açılan öğeler sayılır (`kullanim.rs`).
//! Notch'a yalnızca `Arama`nın durumunu ve `Gorunus`ü verir; çizimi `gorunum.rs`dedir.

pub mod dizin;
pub mod kabuk;
mod kullanim;

use crate::medya::Resim;
use crate::sistem::Haber;
use crate::tema::YUMUSAK;
use crate::yay::Yay;
use dizin::{Dizin, Is, Sonuc};
use kullanim::Kullanim;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, GetCursorPos, ASFW_ANY};

pub const W: f32 = 640.0;
pub const GIRIS_H: f32 = 60.0;
pub const SATIR_H: f32 = 44.0;
/// Listenin üstündeki ve altındaki boşluk
pub const PAY: f32 = 8.0;
pub const EN_UZUN_H: f32 = yukseklik(dizin::EN_COK);
/// %100 ölçekte 32, %150'de 48 piksel: simge bu boyda saklanır, çizerken yeniden ölçeklenmez
pub const SIMGE: f32 = 32.0;
/// Dosya listesi bundan eskiyse arama açılırken arkada yenilenir
const TAZE: Duration = Duration::from_secs(120);

const fn yukseklik(satir: usize) -> f32 {
    GIRIS_H + satir as f32 * SATIR_H + 2.0 * PAY
}

/// Raftaki dosya da aramadaki gibi açılır
pub fn dosyayi_ac(y: &std::path::Path) { kabuk::ac(&Is::Dosya(y.into(), false), true) }

#[derive(Clone)]
pub enum Simge {
    Resim(Arc<Resim>),
    Glif(u16),
    /// Simgesi daha gelmedi ya da yok
    Bos,
}

/// Çizilecek hali
#[derive(Clone, Default)]
pub struct Gorunus {
    pub sorgu: String,
    /// İmlecin bayt yeri
    pub imlec: usize,
    pub hepsi_secili: bool,
    pub satirlar: Vec<(String, String, Simge)>,
    /// Seçili satırın kayan yeri
    pub secili: f32,
    /// Sonuç yoksa neden
    pub taraniyor: bool,
    /// İlk cevap geldi: daha gelmeden "Sonuç yok" yazılmaz
    pub hazir: bool,
    /// Seçili satırdaki öğeyle yapılabilecekler
    pub ipucu: &'static str,
}

/// Tuştan sonra Notch'un yapacağı
#[derive(PartialEq, Debug)]
pub enum Sonra {
    Kal,
    /// Kapanınca önceki pencereye dönülür
    Kapat,
    Ac,
    Kopyala(String),
    Yapistir,
}

/// Arkada aranacak
struct Soru {
    no: u32,
    sorgu: String,
    dizin: Arc<Dizin>,
    kullanim: Arc<Kullanim>,
}

type Gelen = Arc<Mutex<Vec<(String, Option<Arc<Resim>>)>>>;

pub struct Arama {
    haber: Haber,
    dizin: Arc<Mutex<Arc<Dizin>>>,
    /// Son aramada kullanılan dizin
    aranan: std::sync::Weak<Dizin>,
    taraniyor: Arc<AtomicBool>,
    son_tarama: Option<Instant>,
    simge_iste: Sender<(String, String, i32)>,
    gelen: Gelen,
    /// None: istendi, daha gelmedi ya da yok
    simgeler: HashMap<String, Option<Arc<Resim>>>,
    sorgu: String,
    imlec: usize,
    hepsi: bool,
    sonuclar: Vec<Sonuc>,
    secili: usize,
    sec: Yay,
    /// Ekran ölçeğinde simgenin piksel boyu
    simge_px: i32,
    fare: Option<POINT>,
    kullanim: Arc<Kullanim>,
    sor: Sender<Soru>,
    cevap: Arc<Mutex<Option<(u32, Vec<Sonuc>)>>>,
    /// Son sorunun numarası; öncekilerin cevabı atılır
    no: u32,
    bekliyor: bool,
    /// Beklenen cevapta seçim ilk satıra döner
    basa: bool,
    hazir: bool,
    /// İki parçalı karakterin (emoji) gelen ilk yarısı
    yarim: Option<u16>,
}

impl Arama {
    /// `haber`: liste ya da simge gelince verilir; ardından `geldi` çağrılmalı
    pub fn baslat(haber: Haber) -> Self {
        let (simge_iste, al) = channel::<(String, String, i32)>();
        let gelen = Gelen::default();
        let ver = gelen.clone();
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            for (a, yol, n) in al {
                let r = kabuk::simge(&yol, n).ok().map(|px| Arc::new(Resim { px, n: n as u32, renk: 0 }));
                ver.lock().unwrap().push((a, r));
                haber.ver(0, 0);
            }
        });
        // Kısa sözler 10 ms'yi bulur: ana iş parçacığında aranırsa kare atlanır
        let (sor, sorular) = channel::<Soru>();
        let cevap = Arc::new(Mutex::new(None));
        let ver = cevap.clone();
        std::thread::spawn(move || while let Ok(mut s) = sorular.recv() {
            // Yazarken biriken eski sözler aranmaz
            while let Ok(y) = sorular.try_recv() { s = y }
            let v = s.dizin.ara(&s.sorgu, &s.kullanim);
            *ver.lock().unwrap() = Some((s.no, v));
            haber.ver(0, 0);
        });
        Self {
            haber, dizin: Default::default(), aranan: Default::default(), taraniyor: Default::default(), son_tarama: None, simge_iste, gelen, simgeler: HashMap::new(),
            sorgu: String::new(), imlec: 0, hepsi: false, sonuclar: vec![], secili: 0, sec: Yay::yeni(0.0), simge_px: SIMGE as i32, fare: None, kullanim: Default::default(),
            sor, cevap, no: 0, bekliyor: false, basa: false, hazir: false, yarim: None,
        }
    }

    /// Alışkanlıkları diskten alır ve bundan sonrakileri yazar
    pub fn alis(&mut self) { self.kullanim = Arc::new(Kullanim::yukle()) }

    /// Eskidiyse dosya listesini arkada yeniler
    pub fn tazele(&mut self) {
        if self.son_tarama.is_some_and(|t| t.elapsed() < TAZE) || self.taraniyor.swap(true, Ordering::AcqRel) { return }
        self.son_tarama = Some(Instant::now());
        let (d, t, haber) = (self.dizin.clone(), self.taraniyor.clone(), self.haber);
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let mut y = Dizin::yeni(kabuk::uygulamalar().unwrap_or_default());
            // İlk açılışta uygulamalar hemen bulunur, dosyalar sonra gelir
            if d.lock().unwrap().dosya_sayisi() == 0 {
                *d.lock().unwrap() = Arc::new(Dizin::yeni(kabuk::uygulamalar().unwrap_or_default()));
                haber.ver(0, 0);
            }
            // Diski ve işlemciyi başka işlere bırakır
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
            y.tara(&kabuk::kokler());
            *d.lock().unwrap() = Arc::new(y);
            t.store(false, Ordering::Release);
            haber.ver(0, 0);
            CoUninitialize();
        });
    }

    /// Boş arama kutusuyla başlar
    pub fn ac(&mut self, olcek: f32) {
        self.sorgu.clear();
        self.bosalt();
        (self.imlec, self.hepsi, self.secili, self.sec, self.fare) = (0, false, 0, Yay::yeni(0.0), None);
        // shortcut: simgeler açılışta sınırlanır, tek aramada yüzlercesi görünürse o sırada birikir
        let px = (SIMGE * olcek).round() as i32;
        if self.simgeler.len() > 200 || px != self.simge_px { self.simgeler.clear() }
        self.simge_px = px;
        self.tazele();
    }

    pub fn boy(&self) -> (f32, f32) {
        (W, if !self.hazir { GIRIS_H } else { yukseklik(self.sonuclar.len().max(1)) })
    }

    pub fn gorunus(&self) -> Gorunus {
        let simge = |i: &Is| match i {
            Is::Ayar(_) => Simge::Glif(0xE713),
            Is::Hesap(_) => Simge::Glif(0xE8EF),
            _ if kabuk::simge_anahtari(i).is_none() => Simge::Glif(0xE71B),
            _ => kabuk::simge_anahtari(i).and_then(|(a, _)| self.simgeler.get(&a).cloned().flatten()).map_or(Simge::Bos, Simge::Resim),
        };
        Gorunus {
            sorgu: self.sorgu.clone(), imlec: self.imlec, hepsi_secili: self.hepsi, secili: self.sec.x, taraniyor: self.taraniyor.load(Ordering::Relaxed),
            hazir: self.hazir,
            ipucu: match self.sonuclar.get(self.secili).map(|s| &s.is) {
                Some(Is::Uygulama(_)) => iki!("Açıksa ona geçer  ·  Ctrl+Shift+Enter: yeni pencere", "Switches to it if open  ·  Ctrl+Shift+Enter: new window"),
                Some(Is::Dosya(..)) => iki!("Ctrl+Enter: klasörde göster  ·  Ctrl+Shift+C: yolu kopyala", "Ctrl+Enter: show in folder  ·  Ctrl+Shift+C: copy path"),
                _ => "",
            },
            satirlar: self.sonuclar.iter().map(|s| (s.ad.clone(), s.alt.clone(), simge(&s.is))).collect(),
        }
    }

    pub fn ilerle(&mut self, dt: f32, hareketli: bool) -> bool {
        if !hareketli { self.sec.otur() }
        self.sec.ilerle(dt, 0.004)
    }

    /// Arkadan gelenleri alır; `acik` ise liste yeni dosyalarla yenilenir
    pub fn geldi(&mut self, acik: bool) {
        let g = std::mem::take(&mut *self.gelen.lock().unwrap());
        let cevap = self.cevap.lock().unwrap().take();
        if let Some((_, v)) = cevap.filter(|c| self.bekliyor && c.0 == self.no) { self.yerlestir(v) }
        // Simge haberi bütün dizini yeniden aratmaz: yazarken takılırdı
        let yeni = Arc::as_ptr(&self.dizin.lock().unwrap()) != self.aranan.as_ptr();
        if yeni && acik { self.ara(false) }
        // Başka ölçekteki ekrandan kalan istek
        self.simgeler.extend(g.into_iter().filter(|(_, r)| r.as_ref().is_none_or(|r| r.n == self.simge_px as u32)));
    }

    fn bosalt(&mut self) {
        self.sonuclar.clear();
        self.no = self.no.wrapping_add(1);
        (self.bekliyor, self.hazir, self.secili, self.sec) = (false, false, 0, Yay::yeni(0.0));
    }

    /// Arkada aratır, cevap `geldi`de alınır. `basa`: yeni sorguda seçim ilk satıra döner
    fn ara(&mut self, basa: bool) {
        let d = self.dizin.lock().unwrap().clone();
        self.aranan = Arc::downgrade(&d);
        if self.sorgu.trim().is_empty() { return self.bosalt() }
        self.basa = basa || self.bekliyor && self.basa;
        self.no = self.no.wrapping_add(1);
        self.bekliyor = true;
        let _ = self.sor.send(Soru { no: self.no, sorgu: self.sorgu.clone(), dizin: d, kullanim: self.kullanim.clone() });
    }

    /// Cevap yoldayken Enter'a ya da oka basılırsa hemen burada aranır: önceki sözün sonucu açılmasın
    fn yetis(&mut self) {
        if !self.bekliyor { return }
        let d = self.dizin.lock().unwrap().clone();
        self.no = self.no.wrapping_add(1);
        self.yerlestir(d.ara(&self.sorgu, &self.kullanim));
    }

    fn yerlestir(&mut self, yeni: Vec<Sonuc>) {
        (self.bekliyor, self.hazir) = (false, true);
        let eski = std::mem::replace(&mut self.sonuclar, yeni);
        if std::mem::take(&mut self.basa) { (self.secili, self.sec) = (0, Yay::yeni(0.0)) } else {
            // Arkada yenilenen listede sıra değişse de seçim aynı öğede kalır: Enter başkasını açmasın
            let i = eski.get(self.secili).and_then(|e| self.sonuclar.iter().position(|s| s.is == e.is));
            self.sec(i.unwrap_or(0));
        }
        for r in &self.sonuclar {
            let Some((a, yol)) = kabuk::simge_anahtari(&r.is) else { continue };
            if !self.simgeler.contains_key(&a) {
                self.simgeler.insert(a.clone(), None);
                let _ = self.simge_iste.send((a, yol, self.simge_px));
            }
        }
    }

    fn sec(&mut self, i: usize) {
        self.secili = i;
        self.sec.git(i as f32, YUMUSAK);
    }

    /// Fare `i`. satırın üstünde. Liste duran farenin altına gelince seçim oraya kaymaz.
    pub fn fare(&mut self, i: Option<usize>) {
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        if self.fare.replace(p).is_some_and(|e| e != p) {
            if let Some(i) = i.filter(|i| *i < self.sonuclar.len()) { self.sec(i) }
        }
    }

    pub fn tikla(&mut self, i: usize) -> Sonra {
        if i >= self.sonuclar.len() { return Sonra::Kal }
        self.sec(i);
        self.calistir(false)
    }

    /// `yeni`: uygulama açık olsa da bir pencere daha açar
    fn calistir(&mut self, yeni: bool) -> Sonra {
        match self.sonuclar.get(self.secili).map(|s| &s.is) {
            None => Sonra::Kal,
            Some(Is::Hesap(m)) => Sonra::Kopyala(m.clone()),
            Some(i) => {
                // Açılan program öne geçebilsin
                unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
                kabuk::ac(i, yeni);
                Arc::make_mut(&mut self.kullanim).acildi(i);
                Sonra::Ac
            }
        }
    }

    /// Seçiliyse hepsinin yerine, değilse imlece yazar
    pub fn yaz(&mut self, m: &str) {
        let m: String = m.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect();
        if std::mem::take(&mut self.hepsi) { self.sorgu.clear(); self.imlec = 0 }
        if self.sorgu.len() > 500 { return }
        self.sorgu.insert_str(self.imlec, &m);
        self.imlec += m.len();
        self.ara(true);
    }

    fn sil(&mut self, bas: usize, son: usize) {
        if std::mem::take(&mut self.hepsi) { self.sorgu.clear(); self.imlec = 0 }
        else { self.sorgu.replace_range(bas..son, ""); self.imlec = bas }
        self.ara(true);
    }

    pub fn hepsini_sec(&mut self) { self.hepsi = !self.sorgu.is_empty() }

    fn onceki(&self) -> usize { self.sorgu[..self.imlec].char_indices().next_back().map_or(0, |x| x.0) }

    /// WM_CHAR
    pub fn karakter(&mut self, c: u16) -> Sonra {
        match c {
            1 => self.hepsini_sec(),
            3 => if self.hepsi { return Sonra::Kopyala(self.sorgu.clone()) },
            8 => self.sil(self.onceki(), self.imlec),
            13 => { self.yetis(); return self.calistir(false) }
            22 => return Sonra::Yapistir,
            27 => return Sonra::Kapat,
            // Ctrl+Geri: önceki kelime
            127 => { let k = self.sorgu[..self.imlec].trim_end().rfind(' ').map_or(0, |i| i + 1); self.sil(k, self.imlec) }
            0xD800..=0xDBFF => self.yarim = Some(c),
            _ => {
                let onceki = self.yarim.take();
                if let Some(Ok(c)) = char::decode_utf16(onceki.into_iter().chain([c])).last().filter(|c| c.as_ref().is_ok_and(|c| !c.is_control())) { self.yaz(c.encode_utf8(&mut [0; 4])) }
            }
        }
        Sonra::Kal
    }

    /// WM_KEYDOWN: karakter üretmeyen tuşlar ve Ctrl'li kısayollar
    pub fn tus(&mut self, t: u16, ctrl: bool, shift: bool) -> Sonra {
        let t = VIRTUAL_KEY(t);
        if [VK_DOWN, VK_UP, VK_TAB, VK_RETURN, VK_C].contains(&t) { self.yetis() }
        let n = self.sonuclar.len();
        let sonraki = self.sorgu[self.imlec..].chars().next().map_or(self.imlec, |c| self.imlec + c.len_utf8());
        match (t, self.sonuclar.get(self.secili).map(|s| &s.is)) {
            (VK_RETURN, Some(Is::Uygulama(_) | Is::Dosya(..))) if ctrl && shift => return self.calistir(true),
            (VK_RETURN, Some(Is::Dosya(y, _))) if ctrl => {
                unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
                kabuk::klasorunde_goster(y);
                return Sonra::Ac;
            }
            (VK_C, Some(Is::Dosya(y, _))) if ctrl && shift => return Sonra::Kopyala(y.to_string_lossy().into_owned()),
            _ => {}
        }
        match t {
            VK_DOWN | VK_TAB if n > 0 => self.sec((self.secili + 1) % n),
            VK_UP if n > 0 => self.sec((self.secili + n - 1) % n),
            VK_DELETE => self.sil(self.imlec, sonraki),
            VK_HOME => (self.imlec, self.hepsi) = (0, false),
            VK_END => (self.imlec, self.hepsi) = (self.sorgu.len(), false),
            VK_LEFT => (self.imlec, self.hepsi) = (self.onceki(), false),
            VK_RIGHT => (self.imlec, self.hepsi) = (sonraki, false),
            _ => {}
        }
        Sonra::Kal
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn liste_yenilenince_secim_ogede_kalir() {
        let mut a = Arama::baslat(Haber(0, 0));
        let liste = |adlar: &[&str]| Arc::new(Dizin::yeni(adlar.iter().map(|x| dizin::Uygulama { ad: x.to_string(), katli: dizin::katla(x), kimlik: x.to_string() }).collect()));
        *a.dizin.lock().unwrap() = liste(&["Zen Uzun"]);
        a.yaz("zen");
        a.yetis();
        *a.dizin.lock().unwrap() = liste(&["Zen", "Zen Uzun"]);
        a.ara(false);
        a.yetis();
        assert_eq!((a.secili, a.sonuclar[a.secili].ad.as_str()), (1, "Zen Uzun"));
    }

    #[test]
    fn simge_haberi_yeniden_aratmaz() {
        let mut a = Arama::baslat(Haber(0, 0));
        a.yaz("zen");
        a.yetis();
        a.sonuclar.push(Sonuc { ad: "iz".into(), alt: String::new(), is: Is::Hesap("1".into()) });
        a.geldi(true);
        assert_eq!(a.sonuclar.last().map(|s| s.ad.as_str()), Some("iz"));
        *a.dizin.lock().unwrap() = Default::default();
        a.geldi(true);
        a.yetis();
        assert_ne!(a.sonuclar.last().map(|s| s.ad.as_str()), Some("iz"));
    }

    #[test]
    fn arkada_arar_enter_yeni_sozu_acar() {
        let mut a = Arama::baslat(Haber(0, 0));
        a.yaz("1+1");
        // İlk cevap gelene dek kutu büyümez
        assert_eq!((a.boy().1, a.hazir), (GIRIS_H, false));
        for _ in 0..500 { if a.hazir { break } std::thread::sleep(Duration::from_millis(2)); a.geldi(false); }
        assert_eq!(a.sonuclar[0].ad, "= 2");
        // Cevabı beklemeden Enter: eski sonuç değil yenisi
        a.yaz("0");
        assert_eq!(a.karakter(13), Sonra::Kopyala("11".into()));
        // Yola çıkmış eski cevap boşaltılan kutuyu doldurmaz
        a.yaz("+1");
        a.hepsini_sec();
        a.karakter(8);
        std::thread::sleep(Duration::from_millis(50));
        a.geldi(false);
        assert!(a.sonuclar.is_empty() && !a.hazir);
    }

    #[test]
    fn emoji_ve_dosya_kisayolu() {
        let mut a = Arama::baslat(Haber(0, 0));
        for c in "a😀b".encode_utf16() { a.karakter(c); }
        assert_eq!(a.sorgu, "a😀b");
        // Yarım kalan parça sonraki harfi yutmaz
        a.karakter(0xD83D);
        a.karakter('c' as u16);
        assert_eq!(a.sorgu, "a😀bc");
        a.yetis();
        a.sonuclar = vec![Sonuc { ad: "r".into(), alt: String::new(), is: Is::Dosya("C:\\x\\r.txt".into(), false) }];
        assert_eq!(a.tus(VK_C.0, true, false), Sonra::Kal);
        assert_eq!(a.tus(VK_C.0, true, true), Sonra::Kopyala("C:\\x\\r.txt".into()));
    }

    #[test]
    fn yazma_ve_imlec() {
        let mut a = Arama::baslat(Haber(0, 0));
        a.ac(1.0);
        assert_eq!(a.boy().1, GIRIS_H);
        for c in "ışık ağ".encode_utf16() { a.karakter(c); }
        a.tus(VK_LEFT.0, false, false);
        a.karakter(8);
        assert_eq!((a.sorgu.as_str(), a.imlec), ("ışık ğ", "ışık ".len()));
        a.tus(VK_DELETE.0, false, false);
        a.tus(VK_DELETE.0, false, false);
        a.karakter(127);
        assert_eq!((a.sorgu.as_str(), a.imlec), ("", 0));
        a.yaz("2+3\nikinci satır");
        assert_eq!(a.karakter(13), Sonra::Kopyala("5".into()));
        a.karakter(1);
        a.yaz("x");
        assert_eq!(a.sorgu, "x");
        a.tus(VK_HOME.0, false, false);
        a.tus(VK_LEFT.0, false, false);
        assert_eq!(a.karakter(27), Sonra::Kapat);
    }

    /// Gerçek diskte tarama ve arama süresi. Dosya adı yazmaz, ekranda bir şey göstermez.
    #[test]
    #[ignore]
    fn canli_arama() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let t = Instant::now();
        let mut d = Dizin::yeni(kabuk::uygulamalar().unwrap());
        println!("uygulamalar {} ms, {} tane", t.elapsed().as_millis(), d.uygulamalar.len());
        let t = Instant::now();
        d.tara(&kabuk::kokler());
        println!("tarama {} ms, {} oge", t.elapsed().as_millis(), d.dosya_sayisi());
        let k = kullanim::Kullanim::yukle();
        for q in ["a", "in", "te", "oyun", "rapor", "png", "zen", "e s", "qzxqzx"] {
            let mut v: Vec<f32> = (0..25).map(|_| { let t = Instant::now(); d.ara(q, &k); t.elapsed().as_secs_f32() * 1000.0 }).collect();
            v.sort_by(f32::total_cmp);
            println!("{q}: orta {:.2} en uzun {:.2} ms", v[12], v[24]);
        }
        let t = Instant::now(); drop(d); println!("eski liste birakma {:.2} ms", t.elapsed().as_secs_f32() * 1000.0);
    }
}
