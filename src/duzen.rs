//! Sekme sırası ve widget seçimi (`%APPDATA%\Notch\duzen.txt`).

use crate::ayar::Oz;
use crate::cizim::Sayfa;
use crate::kota::{MASAUSTU, SAYI};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Widget {
    Kota,
    Pil,
    Hava,
    Odak,
    Saat,
    Ses,
    Not,
    Ajan,
    Argus,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Yer {
    Kapali,
    Yaninda,
    Icinde,
}

impl Widget {
    pub fn ad(self) -> &'static str {
        match self {
            Widget::Kota => iki!("Yapay zekâ kotası", "AI usage"),
            Widget::Pil => iki!("Pil", "Battery"),
            Widget::Hava => iki!("Hava", "Weather"),
            Widget::Odak => iki!("Odak", "Focus"),
            Widget::Saat => iki!("Saat", "Clock"),
            Widget::Ses => iki!("Ses", "Volume"),
            Widget::Not => iki!("Notlar", "Notes"),
            Widget::Ajan => iki!("Yapay zekâ işleri", "AI tasks"),
            Widget::Argus => iki!("Sistem grafikleri", "System graphs"),
        }
    }

    pub fn aciklama(self) -> &'static str {
        match self {
            Widget::Kota => iki!("Kullanım hakkın", "How much you have left"),
            Widget::Pil => iki!("Şarj yüzdesi. Kapalı olsa da pilde görünür", "Charge level. Always shown on battery"),
            Widget::Hava => iki!("Şehrindeki sıcaklık", "Temperature in your city"),
            Widget::Odak => iki!("Geri sayan sayaç", "Countdown timer"),
            Widget::Saat => iki!("Müzik çalarken de görünür", "Stays visible while music plays"),
            Widget::Ses => iki!("Ses düzeyi", "Current volume"),
            Widget::Not => iki!("Bitmemiş not sayısı", "Number of open notes"),
            Widget::Argus => iki!("CPU, RAM, GPU ve ağın canlı grafiği", "Live CPU, RAM, GPU and network"),
            Widget::Ajan => iki!("Şu an çalışan Claude ve Codex sayısı", "Claude and Codex tasks running now"),
        }
    }

    pub fn sayfa(self) -> Sayfa {
        match self {
            Widget::Kota | Widget::Ajan => Sayfa::Kota,
            Widget::Saat | Widget::Ses => Sayfa::Ana,
            Widget::Not => Sayfa::Notlar,
            Widget::Pil | Widget::Argus => Sayfa::Sistem,
            Widget::Hava => Sayfa::Hava,
            Widget::Odak => Sayfa::Odak,
        }
    }
}

impl Yer {
    pub fn ad(self) -> &'static str {
        match self {
            Yer::Kapali => iki!("Kapalı", "Off"),
            Yer::Yaninda => iki!("Yanında", "Beside"),
            Yer::Icinde => iki!("İçinde", "Inside"),
        }
    }
}

/// Yanındaki widget'ların biçimi: havada ayrı haplar ya da üst kenara bağlı küçük çentik
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bicim { Hap, Centik }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Taraf { Sol, Sag }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goster { Ikisi, Simge, Yazi }

/// Sistem sayfasındaki bir gösterge, düğme ya da çubuk (`OLCULER`, `DUGMELER` ve `CUBUKLAR` sırası)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SistemOge { Olcu(usize), Dugme(usize), Cubuk(usize) }

/// Ayarlar'daki widget seçeneklerinden biri
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Secim {
    Bicim(Bicim),
    Taraf(Taraf),
    Goster(Goster),
    Sade(bool),
    /// Kota widget'ında gösterilen yapay zekâ (`kota::ADLAR` sırası); None: yalnız en dolusu
    Servis(Option<usize>),
    /// Kota yüzdesi: kalan hak ya da harcanan
    Kalan(bool),
}

impl Secim {
    pub fn ad(self) -> &'static str {
        match self {
            Secim::Bicim(Bicim::Hap) => iki!("Ayrı hap", "Separate pills"),
            Secim::Bicim(Bicim::Centik) => iki!("Üst kenara bitişik", "Attached to edge"),
            Secim::Taraf(Taraf::Sol) => iki!("Solda", "Left"),
            Secim::Taraf(Taraf::Sag) => iki!("Sağda", "Right"),
            Secim::Goster(Goster::Ikisi) => iki!("Simge ve yazı", "Icon and text"),
            Secim::Goster(Goster::Simge) => iki!("Yalnız simge", "Icon only"),
            Secim::Goster(Goster::Yazi) => iki!("Yalnız yazı", "Text only"),
            Secim::Sade(false) => iki!("Renkli", "Color"),
            Secim::Sade(true) => iki!("Tek renk", "Monochrome"),
            Secim::Servis(None) => iki!("En dolusu", "Fullest"),
            Secim::Servis(Some(i)) => crate::dil::ce(KISA_ADLAR[i]),
            Secim::Kalan(true) => iki!("Kalan hakkı", "What's left"),
            Secim::Kalan(false) => iki!("Harcananı", "What's used"),
        }
    }
}

pub const KISA_ADLAR: [&str; SAYI] = ["Terminal", "Codex", "Antigravity", "Masaüstü"];
/// Varsayılan sırayla: iki Claude yan yana
const SERVISLER: [(&str, usize); SAYI] = [("masaustu", MASAUSTU), ("claude", 0), ("codex", 1), ("antigravity", 2)];
pub const YER_SECENEKLERI: [Yer; 3] = [Yer::Kapali, Yer::Yaninda, Yer::Icinde];

#[derive(Clone, PartialEq, Debug)]
pub struct Duzen {
    pub sekmeler: Vec<Sayfa>,
    pub yer: Yer,
    pub widgetler: Vec<(Widget, bool)>,
    pub bicim: Bicim,
    pub taraf: Taraf,
    pub goster: Goster,
    /// Simgeler tek renk; uyarı kırmızısı kalır
    pub sade: bool,
    /// Kota widget'ındaki yapay zekâlar; hiçbiri seçili değilse en dolusu gösterilir
    pub servisler: [bool; SAYI],
    /// Kullanılan yapay zekâlar: sırası, açık mı. Kapalı olan hiçbir yerde görünmez, okunmaz
    pub yapayzeka: Vec<(usize, bool)>,
    /// Kota yüzdesi kalan hakkı gösterir; değilse harcananı
    pub kalan: bool,
    /// Sistem sayfasındaki göstergeler ve düğmeler: sırası, görünür mü
    pub olculer: Vec<(usize, bool)>,
    pub dugmeler: Vec<(usize, bool)>,
    pub cubuklar: Vec<(usize, bool)>,
    /// Bilgisayar pille çalışıyor: pil widget'ı seçilmemişse de görünür. Dosyaya yazılmaz
    pub pilde: bool,
}

/// Dosyadaki adlar, varsayılan sırayla
const SEKMELER: [(&str, Sayfa, Oz); 8] = [
    ("raf", Sayfa::Raf, Oz::Raf),
    ("pano", Sayfa::Pano, Oz::Pano),
    ("notlar", Sayfa::Notlar, Oz::Notlar),
    ("odak", Sayfa::Odak, Oz::Odak),
    ("hava", Sayfa::Hava, Oz::Hava),
    ("sistem", Sayfa::Sistem, Oz::Sistem),
    ("ayna", Sayfa::Ayna, Oz::Ayna),
    ("kota", Sayfa::Kota, Oz::Kota),
];
const YERLER: [(&str, Yer); 3] = [("kapali", Yer::Kapali), ("yaninda", Yer::Yaninda), ("icinde", Yer::Icinde)];
const BICIMLER: [(&str, Bicim); 2] = [("hap", Bicim::Hap), ("centik", Bicim::Centik)];
const TARAFLAR: [(&str, Taraf); 2] = [("sol", Taraf::Sol), ("sag", Taraf::Sag)];
const GOSTERLER: [(&str, Goster); 3] = [("ikisi", Goster::Ikisi), ("simge", Goster::Simge), ("yazi", Goster::Yazi)];
const RENKLER: [(&str, bool); 2] = [("renkli", false), ("sade", true)];
const YUZDELER: [(&str, bool); 2] = [("kalan", true), ("harcanan", false)];
const WIDGETLER: [(&str, Widget); 9] = [("kota", Widget::Kota), ("pil", Widget::Pil), ("hava", Widget::Hava), ("odak", Widget::Odak),
    ("saat", Widget::Saat), ("ses", Widget::Ses), ("not", Widget::Not), ("ajan", Widget::Ajan), ("argus", Widget::Argus)];
const OLCULER: [(&str, usize); 5] = [("islemci", 0), ("bellek", 1), ("gpu", 4), ("ag", 3), ("disk", 2)];
pub const DUGME_SAYISI: usize = 14;
const CUBUKLAR: [(&str, usize); 2] = [("parlaklik", 0), ("ses", 1)];
const DUGMELER: [(&str, usize); DUGME_SAYISI] = [("wifi", 0), ("bluetooth", 1), ("mikrofon", 2), ("uyanik", 3), ("alinti", 4), ("altyazi", 5), ("masaustu", 6), ("kilitle", 7),
    ("ucak", 8), ("etkinnokta", 9), ("gece", 10), ("tasarruf", 11), ("yayinla", 12), ("ekran", 13)];

pub fn sayfa_ozu(s: Sayfa) -> Option<Oz> {
    SEKMELER.iter().find(|x| x.1 == s).map(|x| x.2)
}

pub fn oz_sayfasi(o: Oz) -> Option<Sayfa> {
    SEKMELER.iter().find(|x| x.2 == o).map(|x| x.1)
}

fn bul<T: Copy>(tablo: &[(&str, T)], ad: &str) -> Option<T> {
    tablo.iter().find(|x| x.0 == ad.trim()).map(|x| x.1)
}
fn ad<T: PartialEq>(tablo: &[(&'static str, T)], o: T) -> &'static str {
    tablo.iter().find(|x| x.1 == o).map_or("", |x| x.0)
}
/// `ad:1,ad:0`; eksikler varsayılan sırayla sona eklenir
fn liste_coz<T: Copy + PartialEq>(m: &str, tablo: &[(&str, T)], varsayilan: Vec<(T, bool)>) -> Vec<(T, bool)> {
    let mut v: Vec<(T, bool)> = Vec::new();
    let okunan = m.split(',').filter_map(|p| {
        let (a, d) = p.split_once(':')?;
        let acik = match d.trim() { "1" => true, "0" => false, _ => return None };
        Some((bul(tablo, a)?, acik))
    });
    for o in okunan.chain(varsayilan) {
        if v.iter().all(|x| x.0 != o.0) { v.push(o); }
    }
    v
}
fn liste_metni<T: Copy + PartialEq>(v: &[(T, bool)], tablo: &[(&'static str, T)]) -> String {
    v.iter().map(|(o, a)| format!("{}:{}", ad(tablo, *o), *a as u8)).collect::<Vec<_>>().join(",")
}

impl Default for Duzen {
    fn default() -> Self {
        Duzen {
            sekmeler: SEKMELER.iter().map(|x| x.1).collect(),
            yer: Yer::Yaninda,
            widgetler: WIDGETLER.iter().map(|x| (x.1, matches!(x.1, Widget::Kota | Widget::Argus))).collect(),
            bicim: Bicim::Hap,
            taraf: Taraf::Sag,
            goster: Goster::Ikisi,
            sade: false,
            // Dördü birden öbür widget'lara yer bırakmaz
            servisler: std::array::from_fn(|i| i != MASAUSTU),
            yapayzeka: SERVISLER.map(|x| (x.1, true)).to_vec(),
            kalan: true,
            olculer: OLCULER.map(|x| (x.1, true)).to_vec(),
            dugmeler: DUGMELER.map(|x| (x.1, true)).to_vec(),
            cubuklar: CUBUKLAR.map(|x| (x.1, true)).to_vec(),
            pilde: false,
        }
    }
}

impl Duzen {
    pub fn yukle() -> Self {
        Self::coz(&crate::ayar::oku("duzen.txt"))
    }
    pub fn kaydet(&self) {
        crate::ayar::yaz("duzen.txt", &self.metin());
    }

    pub fn coz(m: &str) -> Self {
        let deger = |k: &str| m.trim_start_matches('\u{feff}').lines().filter_map(|s| s.split_once('=')).find(|x| x.0.trim() == k).map_or("", |x| x.1);
        let varsayilan = Self::default();

        let mut sekmeler = Vec::new();
        // Eksikler varsayılan sırayla sona: hiçbir sekme kaybolmasın
        let sekme_bul = |a: &str| SEKMELER.iter().find(|x| x.0 == a.trim()).map(|x| x.1);
        for s in deger("sekmeler").split(',').filter_map(sekme_bul).chain(varsayilan.sekmeler) {
            if !sekmeler.contains(&s) { sekmeler.push(s); }
        }

        let widgetler = liste_coz(deger("widgetler"), &WIDGETLER, varsayilan.widgetler);

        let secilen: Vec<usize> = deger("servis").split(',').filter_map(|a| bul(&SERVISLER, a)).collect();
        let servisler = if secilen.is_empty() && deger("servis").trim() != "endolu" { varsayilan.servisler } else { std::array::from_fn(|i| secilen.contains(&i)) };

        Duzen {
            servisler,
            yapayzeka: liste_coz(deger("yapayzeka"), &SERVISLER, varsayilan.yapayzeka),
            kalan: bul(&YUZDELER, deger("yuzde")).unwrap_or(varsayilan.kalan),
            olculer: liste_coz(deger("olculer"), &OLCULER, varsayilan.olculer),
            dugmeler: liste_coz(deger("dugmeler"), &DUGMELER, varsayilan.dugmeler),
            cubuklar: liste_coz(deger("cubuklar"), &CUBUKLAR, varsayilan.cubuklar),
            pilde: false, sekmeler, yer: bul(&YERLER, deger("yer")).unwrap_or(varsayilan.yer), widgetler,
            bicim: bul(&BICIMLER, deger("bicim")).unwrap_or(varsayilan.bicim),
            taraf: bul(&TARAFLAR, deger("taraf")).unwrap_or(varsayilan.taraf),
            goster: bul(&GOSTERLER, deger("goster")).unwrap_or(varsayilan.goster),
            sade: bul(&RENKLER, deger("renk")).unwrap_or(varsayilan.sade),
        }
    }

    pub fn metin(&self) -> String {
        let s: Vec<&str> = self.sekmeler.iter().map(|s| SEKMELER.iter().find(|x| x.1 == *s).map_or("", |x| x.0)).collect();
        let v: Vec<&str> = SERVISLER.iter().filter(|x| self.servisler[x.1]).map(|x| x.0).collect();
        let v = if v.is_empty() { "endolu".into() } else { v.join(",") };
        format!("sekmeler={}\nyer={}\nwidgetler={}\nbicim={}\ntaraf={}\ngoster={}\nrenk={}\nservis={v}\nyapayzeka={}\nyuzde={}\nolculer={}\ndugmeler={}\ncubuklar={}\n", s.join(","), ad(&YERLER, self.yer), liste_metni(&self.widgetler, &WIDGETLER),
            ad(&BICIMLER, self.bicim), ad(&TARAFLAR, self.taraf), ad(&GOSTERLER, self.goster), ad(&RENKLER, self.sade),
            liste_metni(&self.yapayzeka, &SERVISLER), ad(&YUZDELER, self.kalan), liste_metni(&self.olculer, &OLCULER), liste_metni(&self.dugmeler, &DUGMELER), liste_metni(&self.cubuklar, &CUBUKLAR))
    }

    pub fn secili(&self, s: Secim) -> bool {
        match s {
            Secim::Bicim(x) => self.bicim == x,
            Secim::Taraf(x) => self.taraf == x,
            Secim::Goster(x) => self.goster == x,
            Secim::Sade(x) => self.sade == x,
            Secim::Servis(None) => self.servis_secimi().is_empty(),
            Secim::Servis(Some(i)) => self.servisler[i],
            Secim::Kalan(x) => self.kalan == x,
        }
    }
    pub fn sec(&mut self, s: Secim) {
        match s {
            Secim::Bicim(x) => self.bicim = x,
            Secim::Taraf(x) => self.taraf = x,
            Secim::Goster(x) => self.goster = x,
            Secim::Sade(x) => self.sade = x,
            Secim::Servis(None) => self.servisler = [false; SAYI],
            Secim::Kalan(x) => self.kalan = x,
            Secim::Servis(Some(i)) => self.servisler[i] = !self.servisler[i],
        }
    }

    /// Kullanılan yapay zekâlar, kullanıcının sırasıyla
    pub fn acik_servisler(&self) -> Vec<usize> {
        self.yapayzeka.iter().filter(|x| x.1).map(|x| x.0).collect()
    }
    /// Kota widget'ı için seçilenler; boşsa en dolusu gösterilir
    pub fn servis_secimi(&self) -> Vec<usize> {
        self.acik_servisler().into_iter().filter(|&i| self.servisler[i]).collect()
    }

    /// Öğenin listesi ve oradaki yeri
    pub fn sistem_ogesi(&mut self, o: SistemOge) -> (&mut Vec<(usize, bool)>, usize) {
        let (v, no) = match o { SistemOge::Olcu(i) => (&mut self.olculer, i), SistemOge::Dugme(i) => (&mut self.dugmeler, i), SistemOge::Cubuk(i) => (&mut self.cubuklar, i) };
        let yer = v.iter().position(|x| x.0 == no).unwrap_or(0);
        (v, yer)
    }

    /// Görünecek widget'lar: yer Kapali ise boş, Yaninda en çok 3, Icinde en çok 2, kullanıcının sırasıyla.
    /// Pildeyken pil bunların yanına eklenir
    pub fn gorunen(&self) -> Vec<Widget> {
        let en_cok = match self.yer { Yer::Kapali => 0, Yer::Yaninda => 3, Yer::Icinde => 2 };
        let mut v: Vec<_> = self.widgetler.iter().filter(|x| x.1).map(|x| x.0).take(en_cok).collect();
        if self.pilde && self.yer != Yer::Kapali && !v.contains(&Widget::Pil) { v.push(Widget::Pil) }
        v
    }

    /// Ana başta, sonra kullanıcının sırası, Ayarlar sonda
    pub fn sira(&self) -> impl Iterator<Item = Sayfa> + '_ {
        std::iter::once(Sayfa::Ana).chain(self.sekmeler.iter().copied()).chain(std::iter::once(Sayfa::Ayarlar))
    }
}

/// Öğeyi yeni sırasına taşır; sıra taşarsa sona koyar
pub fn tasi<T>(v: &mut Vec<T>, nereden: usize, nereye: usize) {
    if nereden >= v.len() { return; }
    let o = v.remove(nereden);
    v.insert(nereye.min(v.len()), o);
}

/// Arka planda okunacak kotaların bitleri; kota sayfası da widget'ı da kapalıysa hiçbiri
pub fn okunacak_kotalar(sayfa_acik: bool, d: &Duzen) -> u32 {
    if !sayfa_acik && !d.gorunen().contains(&Widget::Kota) { return 0 }
    d.acik_servisler().iter().fold(0, |t, i| t | 1 << i)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn duzen_gidip_gelir() {
        let mut d = Duzen::default();
        assert_eq!(Duzen::coz(&d.metin()), d);
        tasi(&mut d.sekmeler, 7, 0);
        tasi(&mut d.widgetler, 0, 3);
        d.yer = Yer::Icinde;
        d.widgetler[0].1 = true;
        for x in [Secim::Bicim(Bicim::Centik), Secim::Taraf(Taraf::Sol), Secim::Goster(Goster::Simge), Secim::Sade(true), Secim::Servis(None), Secim::Servis(Some(1)), Secim::Kalan(false)] {
            assert!(!d.secili(x));
            d.sec(x);
            assert!(d.secili(x));
            assert_eq!(Duzen::coz(&d.metin()), d);
        }
        assert_eq!(d.servisler, [false, true, false, false]);
        assert_eq!(Duzen::coz(&d.metin()), d);
    }

    #[test]
    fn sistem_sayfasi_saklanir() {
        let mut d = Duzen::default();
        for o in [SistemOge::Olcu(2), SistemOge::Dugme(5), SistemOge::Cubuk(1)] {
            let (v, i) = d.sistem_ogesi(o);
            v[i].1 = false;
            tasi(v, i, 0);
        }
        assert_eq!(d.olculer, [(2, false), (0, true), (1, true), (4, true), (3, true)]);
        assert_eq!(d.dugmeler[0], (5, false));
        assert_eq!(d.cubuklar, [(1, false), (0, true)]);
        assert_eq!(Duzen::coz(&d.metin()), d);
        // Eski dosyada bu satırlar yok; bozuk satır da öğe kaybettirmez
        assert_eq!(Duzen::coz("yer=yaninda\nolculer=ag:0,x:1,ag:1").olculer, [(3, false), (0, true), (1, true), (4, true), (2, true)]);
    }

    #[test]
    fn bozuk_dosya_bir_sey_kaybettirmez() {
        assert_eq!(Duzen::coz(""), Duzen::default());
        assert_eq!(Duzen::coz("bozuk\nyer=ustte\nsekmeler=ana,ayarlar,x\nwidgetler=pil,x:1"), Duzen::default());
        let d = Duzen::coz("sekmeler=kota,yok,raf,kota\nyer=kapali\nwidgetler=odak:1,odak:0,pil:evet");
        use Sayfa::*;
        assert_eq!(d.sekmeler, [Kota, Raf, Pano, Notlar, Odak, Hava, Sistem, Ayna]);
        assert_eq!(d.yer, Yer::Kapali);
        assert_eq!(d.widgetler, [(Widget::Odak, true), (Widget::Kota, true), (Widget::Pil, false), (Widget::Hava, false),
            (Widget::Saat, false), (Widget::Ses, false), (Widget::Not, false), (Widget::Ajan, false), (Widget::Argus, true)]);
        let s: Vec<Sayfa> = d.sira().collect();
        assert_eq!((s.len(), s[0], s[1], s[9]), (10, Ana, Kota, Ayarlar));
    }

    #[test]
    fn cikarilan_yapay_zeka_hicbir_yerde_kalmaz() {
        // Eski dosyada `yapayzeka` satırı yok: hepsi açık, widget seçimi korunur
        let mut d = Duzen::coz("yer=icinde\nwidgetler=kota:1\nservis=claude,codex");
        assert_eq!((d.acik_servisler(), d.servis_secimi()), (vec![3, 0, 1, 2], vec![0, 1]));
        assert_eq!(okunacak_kotalar(false, &d), 0b1111);
        d.yapayzeka[2].1 = false;
        tasi(&mut d.yapayzeka, 3, 0);
        let d = Duzen::coz(&d.metin());
        assert_eq!((d.acik_servisler(), d.servis_secimi()), (vec![2, 3, 0], vec![0]));
        assert_eq!(okunacak_kotalar(true, &d), 0b1101);
    }

    #[test]
    fn tasi_sinirlari() {
        let mut v = vec![1, 2, 3];
        tasi(&mut v, 0, 99);
        assert_eq!(v, [2, 3, 1]);
        tasi(&mut v, 3, 0);
        assert_eq!(v, [2, 3, 1]);
        tasi(&mut v, 2, 0);
        assert_eq!(v, [1, 2, 3]);
    }

    #[test]
    fn gorunen_sinirlari() {
        let mut d = Duzen::default();
        d.widgetler.iter_mut().for_each(|x| x.1 = true);
        assert_eq!(d.gorunen(), [Widget::Kota, Widget::Pil, Widget::Hava]);
        d.yer = Yer::Icinde;
        assert_eq!(d.gorunen(), [Widget::Kota, Widget::Pil]);
        d.yer = Yer::Kapali;
        assert!(d.gorunen().is_empty());
    }

    #[test]
    fn pildeyken_pil_eklenir() {
        let mut d = Duzen { pilde: true, yer: Yer::Icinde, ..Default::default() };
        assert_eq!(d.gorunen(), [Widget::Kota, Widget::Argus, Widget::Pil]);
        assert_eq!(Duzen::coz(&d.metin()), Duzen { pilde: false, ..d.clone() });
        d.widgetler.iter_mut().for_each(|x| x.1 = x.0 != Widget::Pil);
        assert_eq!(d.gorunen(), [Widget::Kota, Widget::Hava, Widget::Pil]);
        d.widgetler.iter_mut().for_each(|x| x.1 = x.0 == Widget::Pil);
        assert_eq!(d.gorunen(), [Widget::Pil]);
        d.yer = Yer::Kapali;
        assert!(d.gorunen().is_empty());
    }

    #[test]
    fn kota_gerekli_durumlari() {
        let mut d = Duzen::default();
        // Yalnız widget açık
        assert_ne!(okunacak_kotalar(false, &d), 0);

        // Widget seçili ama yeri Kapali
        d.yer = Yer::Kapali;
        assert_eq!(okunacak_kotalar(false, &d), 0);

        // Sayfa açık: widget kapalı ve yer Kapali olsa da gerekli
        d.widgetler.iter_mut().for_each(|x| x.1 = false);
        assert_ne!(okunacak_kotalar(true, &d), 0);

        // İkisi de kapalı
        d.yer = Yer::Yaninda;
        assert_eq!(okunacak_kotalar(false, &d), 0);

        // Widget seçili ama Icinde sınırının dışında
        d.yer = Yer::Icinde;
        d.widgetler.iter_mut().for_each(|x| x.1 = true);
        tasi(&mut d.widgetler, 0, 3);
        assert_eq!(okunacak_kotalar(false, &d), 0);
    }
}
