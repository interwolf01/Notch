//! Çentik kapalıyken görünen küçük widget'lar.

use super::*;
use crate::kota::{yuzde_eki, MASAUSTU};
use crate::duzen::{Bicim, Duzen, Goster, Taraf, Widget, Yer};

/// Widget'ın gösterdiği; None ise gösterilecek veri yok (çizilmez, yer kaplamaz)
#[derive(Clone, PartialEq, Debug)]
pub struct Icerik {
    pub simge: Option<u16>,
    pub oran: Option<f32>,
    pub renk: u32,
    pub yazi: String,
    pub soluk: bool,
    /// Aynı widget'ta yan yana duran diğerleri (birden çok yapay zekâ kotası)
    pub ek: Vec<Icerik>,
}

const IC: f32 = 10.0;
/// Simge ya da halkanın yeri ve yazıyla arası
const SIMGE_W: f32 = 14.0;
const ARA: f32 = 6.0;
/// Aynı widget içindeki iki kota arası
const EK_ARA: f32 = 10.0;
/// Yanındaki haplar arası boşluk
pub const HAP_ARA: f32 = 6.0;
/// Çentik içindeki tarih + saat + ayırıcılar için ayrılan sabit genişlik
pub const ICINDE_TABAN: f32 = 132.0;

pub fn icerik(w: Widget, s: &Sahne, ustunde: bool) -> Option<Icerik> {
    let mut i = match w {
        Widget::Kota => {
            if s.duzen.acik_servisler().is_empty() { return None }
            kota_icerik(&s.kotalar, &s.duzen, s.simdi, ustunde)
        }
        Widget::Argus => return Some(duz(0,"".into(),false)),
        Widget::Pil => pil_icerik(s.pil?),
        Widget::Hava => hava_icerik(&s.hava, ustunde),
        Widget::Odak => odak_icerik(s.odak),
        Widget::Saat => {
            let t = s.tarih;
            let saat = format!("{:02}:{:02}", t.saat, t.dakika);
            duz(0xE823, if ustunde { format!("{saat} {}", ce(GUNLER[t.hafta_gunu as usize % 7])) } else { saat }, false)
        }
        Widget::Ses => match s.ses? {
            (v, sessiz) if sessiz || v == 0.0 => duz(0xE74F, iki!("Sessiz", "Muted").into(), true),
            (v, _) => duz(0xE767, format!("{}{}", if ustunde { iki!("Ses ", "Volume ") } else { "" }, yuzde(format!("{:.0}", v * 100.0))), false),
        },
        Widget::Not => sayili(0xE70B, s.bekleyen_not, if ustunde { iki!(" not bekliyor", " open notes") } else { "" }),
        Widget::Ajan => sayili(0xE99A, s.calisan_ajan, if ustunde { iki!(" yapay zekâ çalışıyor", " AI tasks running") } else { "" }),
    };
    bicimle(&mut i, &s.duzen, ustunde);
    i.ek.iter_mut().for_each(|e| bicimle(e, &s.duzen, ustunde));
    Some(i)
}

fn duz(simge: u16, yazi: String, soluk: bool) -> Icerik {
    Icerik { simge: Some(simge), oran: None, renk: METIN, yazi, soluk, ek: vec![] }
}
fn sayili(simge: u16, n: usize, ek: &str) -> Icerik {
    duz(simge, format!("{n}{ek}"), n == 0)
}

fn bicimle(i: &mut Icerik, duzen: &Duzen, ustunde: bool) {
    if duzen.sade && i.renk != TEHLIKE { i.renk = METIN }
    // Üstüne gelince her zaman tamamı görünür
    match duzen.goster {
        Goster::Simge if !ustunde => i.yazi.clear(),
        Goster::Yazi if !ustunde => (i.simge, i.oran) = (None, None),
        _ => {}
    }
}

/// Widget'ta gösterilecek yüzde ve haftalık olup olmadığı; hafta `DOLU` ve üstündeyken 5 saatliği geçerse öne çıkar
fn baglayan(k: &Kota) -> Option<(f32, bool)> {
    match (k.bes_saat, k.hafta) {
        (Some(b), Some(h)) if h.dolu >= DOLU && h.dolu > b.dolu => Some((h.dolu, true)),
        (Some(b), _) => Some((b.dolu, false)),
        (None, Some(h)) => Some((h.dolu, true)),
        (None, None) => None,
    }
}

/// Seçili yapay zekâların kotası yan yana; hiçbiri seçili değilse en dolusu
fn kota_icerik(kotalar: &[KotaHali; SAYI], duzen: &Duzen, simdi: i64, ustunde: bool) -> Icerik {
    let dolu = |i: &usize| match &kotalar[*i] {
        KotaHali::Var(k) => baglayan(k).map(|x| x.0),
        _ => None,
    };
    let mut secili = duzen.servis_secimi();
    if secili.is_empty() {
        secili.extend(duzen.acik_servisler().into_iter().filter(|i| dolu(i).is_some()).reduce(|a, b| if dolu(&b) > dolu(&a) { b } else { a }));
    }
    let coklu = secili.len() > 1;
    let mut hepsi = secili.into_iter().map(|i| tek_kota(&kotalar[i], i, duzen.kalan, simdi, ustunde, coklu));
    let mut ilk = hepsi.next().unwrap_or_else(|| kota_yok(iki!("Kota", "Usage"), ustunde));
    ilk.ek = hepsi.collect();
    // Yan yana dururken yer dar: ne olduğu bir kez, sonda yazar
    if let Some(son) = ilk.ek.last_mut().filter(|_| ustunde) { son.yazi += &format!(" {}", yuzde_eki(duzen.kalan)) }
    ilk
}

fn kota_yok(ad: &str, ustunde: bool) -> Icerik {
    Icerik { simge: None, oran: Some(0.0), renk: PASIF, yazi: if ustunde { format!("{ad} · –") } else { "–".into() }, soluk: true, ek: vec![] }
}

fn tek_kota(hal: &KotaHali, i: usize, kalan: bool, simdi: i64, ustunde: bool, coklu: bool) -> Icerik {
    let ad = if coklu { crate::duzen::KISA_ADLAR[i] } else { ADLAR[i] };
    let ad = ce(ad);
    let KotaHali::Var(k) = hal else { return kota_yok(ad, ustunde) };
    let Some((dolu, haftalik)) = baglayan(k) else { return kota_yok(ad, ustunde) };
    let dk = (k.olcum > 0 && simdi >= k.olcum).then(|| ((simdi - k.olcum) / 60) as u32);
    let mut yazi = yuzde(format!("{:.0}", if kalan { 100.0 - dolu } else { dolu }));
    if ustunde {
        yazi = if haftalik { iki!(format!("{ad} hafta {yazi}"), format!("{ad} week {yazi}")) } else { format!("{ad} {yazi}") };
        if !coklu { yazi = format!("{yazi} {}", yuzde_eki(kalan)) }
        match dk {
            // Birden çok kotada yalnız ad: yan yana sığsınlar
            _ if coklu => {}
            Some(0) => yazi += iki!(" · şimdi", " · now"),
            Some(d) => yazi += &iki!(format!(" · {d} dk önce"), format!(" · {d} min ago")),
            None => {}
        }
    }
    let renk = if dolu >= DOLU { TEHLIKE } else { KOTA_RENGI[i] };
    Icerik { simge: None, oran: Some(if kalan { 100.0 - dolu } else { dolu } / 100.0), renk, yazi, soluk: k.eski || i != MASAUSTU && dk.is_some_and(|d| d > 15), ek: vec![] }
}

fn pil_icerik((yuzde, prizde): (u8, bool)) -> Icerik {
    let n = (yuzde / 10).min(10) as u16;
    let simge = match (prizde, n) {
        (true, 10) => 0xEA93,
        (true, 9) => 0xE83E,
        (true, _) => 0xE85A + n,
        (false, 10) => 0xE83F,
        (false, _) => 0xE850 + n,
    };
    let renk = if prizde { BASARI } else if yuzde <= 20 { TEHLIKE } else { METIN };
    Icerik { simge: Some(simge), oran: None, renk, yazi: crate::dil::yuzde(yuzde), soluk: false, ek: vec![] }
}

fn hava_icerik(hava: &HavaHali, ustunde: bool) -> Icerik {
    let HavaHali::Var(h) = hava else {
        return Icerik { simge: Some(0xE753), oran: None, renk: METIN_2, yazi: "–".into(), soluk: true, ek: vec![] };
    };
    let (simge, renk) = match (h.kod, h.gunduz) {
        (0..=2, true) => (0xE706, 0xFFFF_CC00),
        (0..=2, false) => (0xE708, METIN),
        _ => (0xE753, METIN),
    };
    let mut yazi = format!("{}°", h.derece.round() as i32);
    if ustunde {
        yazi.push(' ');
        yazi.extend(ce(h.durum).chars().take(24));
    }
    Icerik { simge: Some(simge), oran: None, renk, yazi, soluk: false, ek: vec![] }
}

fn odak_icerik(o: Odak) -> Icerik {
    if o.surer() {
        Icerik {
            simge: None,
            oran: Some(o.kalan / o.toplam as f32),
            renk: if o.calisiyor { VURGU } else { METIN_2 },
            yazi: sayac(o.kalan),
            soluk: false,
            ek: vec![],
        }
    } else {
        Icerik { simge: Some(0xE916), oran: None, renk: METIN_2, yazi: "–".into(), soluk: true, ek: vec![] }
    }
}

pub fn en_olc(i: &Icerik, olc: &mut impl FnMut(&str) -> f32) -> f32 {
    2.0 * IC + ic_en(i, olc) + i.ek.iter().map(|e| EK_ARA + ic_en(e, olc)).sum::<f32>()
}

/// Kenar boşluğu olmadan tek bir simge ve yazının eni
fn ic_en(i: &Icerik, olc: &mut impl FnMut(&str) -> f32) -> f32 {
    let simge = if i.oran.is_some() || i.simge.is_some() { SIMGE_W } else { 0.0 };
    if i.yazi.is_empty() { return simge }
    // 1 nokta pay: ölçüyle birebir kutuda yazı üç noktaya düşebiliyor
    olc(&i.yazi).ceil() + 1.0 + if simge > 0.0 { simge + ARA } else { 0.0 }
}

/// Bağlı çentikte ilk ve son widget'ın kenarla arası
const CENTIK_PAY: f32 = 4.0;

/// Çentiğin yanındaki widget'ların gövdeye göre (x, w) yerleşimi; pencere dışına taşanlar alınmaz.
/// Üstüne gelince açılan yazı bir widget'ı sığdırmıyorsa önce halkalar bırakılır, yetmezse yazı açılmaz
pub fn yan_yerlesim(duzen: &Duzen, s: &Sahne, ustunde: Option<Widget>, mut olc: impl FnMut(&str) -> f32) -> Vec<(Widget, Icerik, f32, f32)> {
    let sade = yan_dene(duzen, s, None, false, &mut olc);
    if ustunde.is_none() { return sade }
    [false, true].into_iter().map(|halkasiz| yan_dene(duzen, s, ustunde, halkasiz, &mut olc)).find(|h| h.len() == sade.len()).unwrap_or(sade)
}

fn yan_dene(duzen: &Duzen, s: &Sahne, ustunde: Option<Widget>, halkasiz: bool, olc: &mut impl FnMut(&str) -> f32) -> Vec<(Widget, Icerik, f32, f32)> {
    if duzen.yer != Yer::Yaninda { return vec![]; }
    // Bağlı çentiğin kavisi ana çentiğinkine değmez
    let (bas, ara, pay) = if duzen.bicim == Bicim::Centik { (2.0 * KULAK.0 + 4.0 + CENTIK_PAY, 0.0, CENTIK_PAY + KULAK.0) } else { (HAP_ARA, HAP_ARA, 0.0) };
    let yer = (pencere_boyu().0 - s.w) / 2.0 - 4.0 - bas - pay;
    let mut top = 0.0;
    let mut sonuc = Vec::new();
    for w in duzen.gorunen() {
        let Some(mut ic) = icerik(w, s, ustunde == Some(w)) else { continue };
        if halkasiz && ustunde == Some(w) {
            ic.oran = None;
            ic.ek.iter_mut().for_each(|e| e.oran = None);
            if let Some(son) = ic.ek.last_mut() { son.yazi = son.yazi.trim_end_matches(yuzde_eki(duzen.kalan)).trim_end().into() }
        }
        let en = if w == Widget::Argus { (yer - top).clamp(IZ_EN_AZ, IZ_EN) } else { en_olc(&ic, olc) };
        if top + en > yer { break }
        sonuc.push((w, ic, top, en));
        top += en + ara;
    }
    let sol = if duzen.taraf == Taraf::Sol { ara - bas - top } else { s.w + bas };
    for h in &mut sonuc { h.2 += sol }
    sonuc
}

/// Yandaki widget'ların kapladığı yer (sol, sağ kenar)
pub fn yan_sinir(duzen: &Duzen, haplar: &[(Widget, Icerik, f32, f32)]) -> Option<(f32, f32)> {
    let pay = if duzen.bicim == Bicim::Centik { CENTIK_PAY } else { 0.0 };
    Some((haplar.first()?.2 - pay, haplar.last().map(|h| h.2 + h.3)? + pay))
}

/// Çentik içindeki widget'ların listesi ve gereken toplam gövde genişliği
pub fn ic_yerlesim(duzen: &Duzen, s: &Sahne, ustunde: Option<Widget>, mut olc: impl FnMut(&str) -> f32) -> (Vec<(Widget, Icerik, f32)>, f32) {
    if duzen.yer != Yer::Icinde { return (vec![], KAPALI.0); }
    let mut ogeler = Vec::new();
    let mut top = 0.0;
    for w in duzen.gorunen() {
        let Some(ic) = icerik(w, s, ustunde == Some(w)) else { continue };
        let en = if w == Widget::Argus { IZ_EN } else { en_olc(&ic, &mut olc) };
        if !ogeler.is_empty() { top += 2.0; }
        top += en;
        ogeler.push((w, ic, en));
    }
    if ogeler.is_empty() { return (vec![], KAPALI.0); }
    let w = (ICINDE_TABAN + top).max(KAPALI.0).min(pencere_boyu().0 - 2.0 * PAY);
    (ogeler, w)
}

/// Argus kartının (x, y, en) yeri ve büyüdüğü nokta; açıkken Sistem sayfasındaki kutunun, kapalıyken şeridin altında
pub fn kart_yeri(duzen: &Duzen, s: &Sahne, olc: impl FnMut(&str) -> f32) -> Option<((f32, f32, f32), f32)> {
    if s.kart.sayfada {
        return (s.sayfa == Sayfa::Sistem && !s.sistem_duzen).then(|| sayfalar::SistemYeri::yeni(duzen, false).kart(s.kart.yer));
    }
    let (x, w) = argus_yeri(duzen, s, olc)?;
    Some(((x, KAPALI.1 + 5.0, w), x + w * (s.kart.yer + 0.5) / 4.0))
}

/// Argus şeridinin gövdeye göre (x, en) yeri; görünmüyorsa boş
pub fn argus_yeri(duzen: &Duzen, s: &Sahne, mut olc: impl FnMut(&str) -> f32) -> Option<(f32, f32)> {
    if duzen.yer != Yer::Icinde {
        return yan_yerlesim(duzen, s, s.ustunde_widget, olc).into_iter().find(|h| h.0 == Widget::Argus).map(|h| (h.2, h.3));
    }
    // Sayaç ve şarkı sözü içerideki widget'ların yerini alır
    if s.odak.surer() || s.soz.is_some() { return None }
    let (ogeler, _) = ic_yerlesim(duzen, s, s.ustunde_widget, &mut olc);
    let i = ogeler.iter().position(|o| o.0 == Widget::Argus)?;
    let en = |v: &[(Widget, Icerik, f32)]| v.iter().map(|o| o.2 + 2.0).sum::<f32>();
    Some(((s.w - en(&ogeler) + 2.0) / 2.0 + en(&ogeler[..i]), ogeler[i].2))
}

impl Cizer {
    /// `zemin`: ayrı hap; `g`: görünürlük 0-1
    pub(super) fn widget_ciz(&mut self, i: &Icerik, k: Kutu, zemin: bool, isik: f32, g: f32) -> Result<()> {
        if g < 0.004 { return Ok(()) }
        let (x, y, w, h) = k;
        unsafe {
            if zemin {
                self.hap(k, soluk(ZEMIN, g), 1.0);
            }
            if isik > 0.0 {
                self.hap(k, soluk(METIN, 0.09 * isik * g), 1.0);
            }
            if zemin {
                let r = (h - 1.0) / 2.0;
                let cerceve = D2D1_ROUNDED_RECT { rect: dikdortgen((x + 0.5, y + 0.5, w - 1.0, h - 1.0)), radiusX: r, radiusY: r };
                self.c.DrawRoundedRectangle(&cerceve, self.renkle(soluk(KENAR_CIZGISI, g), 1.0), 1.0, None);
            }
        }
        let mut sol = x + IC;
        for i in std::iter::once(i).chain(&i.ek) {
            let en = ic_en(i, &mut |m| self.olc(m, 12.0, 600));
            let g = if i.soluk { 0.5 * g } else { g };
            let orta = (sol + SIMGE_W / 2.0, y + h / 2.0);
            let mut yx = sol;
            if let Some(oran) = i.oran {
                unsafe { self.halka(orta, 5.7, 2.6, oran, soluk(i.renk, g))? }
                yx += SIMGE_W + ARA;
            } else if let Some(kod) = i.simge {
                self.simge(kod, orta, 13.0, soluk(i.renk, g))?;
                yx += SIMGE_W + ARA;
            }
            self.yazi(&i.yazi, (yx, y, ((sol + en).min(x + w - IC) - yx).max(0.0), h - 1.0), 12.0, 600, Hiza::Sol, false, soluk(METIN, g))?;
            sol += en + EK_ARA;
        }
        Ok(())
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::kota::Pencere;

    fn var(bes: Option<f32>, hafta: Option<f32>, eski: bool, olcum: i64) -> KotaHali {
        let p = |v: Option<f32>| v.map(|dolu| Pencere { dolu, sifirlanma: None });
        KotaHali::Var(Kota { bes_saat: p(bes), hafta: p(hafta), eski, olcum })
    }

    /// Terminal, Codex, Antigravity; harcanan yüzdeyle
    fn uclu(k: &[KotaHali; 3], s: [bool; 3], simdi: i64, ustunde: bool) -> Icerik {
        let mut d = Duzen { kalan: false, servisler: [s[0], s[1], s[2], false], ..Default::default() };
        d.yapayzeka[0].1 = false;
        kota_icerik(&[k[0], k[1], k[2], KotaHali::Yok], &d, simdi, ustunde)
    }

    #[test]
    fn kalan_hak_gosterilir_uyari_doluluga_bakar() {
        let k = [var(Some(9.0), Some(76.0), false, 1000), KotaHali::Yok, var(None, Some(76.0), false, 1000), var(Some(95.0), None, false, 1000)];
        let mut d = Duzen { servisler: [false, false, true, false], ..Default::default() };
        let i = kota_icerik(&k, &d, 1000, true);
        assert_eq!((i.yazi.as_str(), i.oran, i.renk), ("Antigravity hafta %24 kaldı · şimdi", Some(0.24), KOTA_RENGI[2]));
        d.servisler = [true, false, false, true];
        // Kullanıcının sırası: önce masaüstü
        let i = kota_icerik(&k, &d, 1000, true);
        assert_eq!((i.yazi.as_str(), i.renk, i.ek[0].yazi.as_str()), ("Masaüstü %5", TEHLIKE, "Terminal %91 kaldı"));
        // Çıkarılan yapay zekâ en dolusu olsa da seçilmez
        d.servisler = [false; 4];
        d.yapayzeka[0].1 = false;
        assert_eq!(kota_icerik(&k, &d, 1000, true).yazi, "Antigravity hafta %24 kaldı · şimdi");
    }

    #[test]
    fn kota_en_yuksegi_secer() {
        let k = [var(Some(40.0), Some(85.0), false, 1000), var(Some(67.0), None, false, 1000), var(None, Some(50.0), false, 1000)];
        let i = uclu(&k, [false; 3], 1180, true);
        assert_eq!((i.yazi.as_str(), i.renk, i.soluk), ("Codex %67 doldu · 3 dk önce", KOTA_RENGI[1], false));
        assert_eq!(uclu(&k, [false; 3], 1020, true).yazi, "Codex %67 doldu · şimdi");
        assert_eq!(uclu(&k, [false; 3], 1180, false).yazi, "%67");
    }

    #[test]
    fn kota_haftalik_sinir() {
        let k = [var(Some(10.0), Some(100.0), false, 1000), var(Some(40.0), Some(60.0), false, 1000), var(None, Some(27.0), false, 1000)];
        // Hafta DOLU ve üstünde, 5 saatlikten yüksek: hafta öne geçer
        let dolu = uclu(&k, [true, false, false], 1000, false);
        assert_eq!((dolu.yazi.as_str(), dolu.oran, dolu.renk), ("%100", Some(1.0), TEHLIKE));
        assert_eq!(uclu(&k, [true, false, false], 1000, true).yazi, "Claude terminal hafta %100 doldu · şimdi");

        // Hafta DOLU altında: 5 saatlik kalır
        let sakin = uclu(&k, [false, true, false], 1000, false);
        assert_eq!((sakin.yazi.as_str(), sakin.renk), ("%40", KOTA_RENGI[1]));
        assert_eq!(uclu(&k, [false, true, false], 1000, true).yazi, "Codex %40 doldu · şimdi");

        // 5 saatlik yoksa haftalık gösterilir ve üstüne gelince "hafta" geçer
        let yalniz_hafta = uclu(&k, [false, false, true], 1000, false);
        assert_eq!((yalniz_hafta.yazi.as_str(), yalniz_hafta.renk), ("%27", KOTA_RENGI[2]));
        assert_eq!(uclu(&k, [false, false, true], 1000, true).yazi, "Antigravity hafta %27 doldu · şimdi");

        // En dolu kipinde de dolu haftalık seçilir
        assert_eq!(uclu(&k, [false; 3], 1000, false).yazi, "%100");

        // Çoklu görünümde kısa adla "hafta" yazılır; 5 saatlik daha yüksekse o kalır
        let coklu = [var(Some(40.0), Some(99.0), false, 1000), var(Some(95.0), Some(90.0), false, 1000), var(Some(40.0), Some(DOLU), false, 1000)];
        let i = uclu(&coklu, [true; 3], 1000, true);
        assert_eq!((i.yazi.as_str(), i.renk), ("Terminal hafta %99", TEHLIKE));
        assert_eq!((i.ek[0].yazi.as_str(), i.ek[0].renk), ("Codex %95", TEHLIKE));
        assert_eq!((i.ek[1].yazi.as_str(), i.ek[1].renk), ("Antigravity hafta %90 doldu", TEHLIKE));
    }

    #[test]
    fn kota_eski_soluk_ve_verisiz() {
        let k = [var(Some(95.0), None, false, 1000), KotaHali::Yok, KotaHali::Okunuyor];
        assert!(!uclu(&k, [false; 3], 1900, false).soluk);
        assert!(uclu(&k, [false; 3], 1960, false).soluk);
        assert_eq!(uclu(&k, [false; 3], 1000, false).renk, TEHLIKE);
        assert!(uclu(&[var(Some(1.0), None, true, 1000), KotaHali::Yok, KotaHali::Yok], [false; 3], 1000, false).soluk);
        let bos = uclu(&[var(None, None, false, 1000), KotaHali::Yok, KotaHali::Okunuyor], [false; 3], 1000, false);
        assert_eq!((bos.yazi.as_str(), bos.soluk), ("–", true));
    }

    #[test]
    fn secili_kotalar_yan_yana() {
        let k = [var(Some(40.0), None, false, 1000), var(Some(67.0), None, false, 1000), KotaHali::Yok];
        let i = uclu(&k, [true; 3], 1180, false);
        assert_eq!((i.yazi.as_str(), i.ek[0].yazi.as_str(), i.ek[1].yazi.as_str(), i.ek.len()), ("%40", "%67", "–", 2));
        assert_eq!(uclu(&k, [true, false, true], 1180, true).yazi, "Terminal %40");
        let tek = uclu(&k, [true, false, false], 1180, true);
        assert_eq!((tek.yazi.as_str(), tek.ek.len()), ("Claude terminal %40 doldu · 3 dk önce", 0));
        assert_eq!(uclu(&k, [false, false, true], 1180, true).yazi, "Antigravity · –");
        let mut olc = |t: &str| t.chars().count() as f32 * 7.0;
        assert!(en_olc(&i, &mut olc) > en_olc(&tek_kota(&k[0], 0, false, 1180, false, true), &mut olc) * 2.0);
    }

    #[test]
    fn pil_renkleri() {
        assert_eq!([(80, true), (10, true), (20, false), (21, false)].map(|p| pil_icerik(p).renk), [BASARI, BASARI, TEHLIKE, METIN]);
        assert_eq!(pil_icerik((80, false)).yazi, "%80");
    }

    #[test]
    fn yer_hesabi() {
        let mut s = crate::cizim::testler::ornek_sahne();
        s.pil = Some((82, false));
        let mut d = Duzen::default();
        d.widgetler.iter_mut().for_each(|x| x.1 = true);
        let yan = yan_yerlesim(&d, &s, None, |t| t.chars().count() as f32 * 7.0);
        assert_eq!(yan.len(), 3);
        assert!(yan[0].2 > s.w && yan[1].2 > yan[0].2 + yan[0].3);
        for bicim in [Bicim::Hap, Bicim::Centik] {
            d.bicim = bicim;
            d.taraf = Taraf::Sag;
            let sag = yan_yerlesim(&d, &s, None, |t| t.chars().count() as f32 * 7.0);
            d.taraf = Taraf::Sol;
            let sol = yan_yerlesim(&d, &s, None, |t| t.chars().count() as f32 * 7.0);
            // İki yan aynı sırada ve çentiğe aynı uzaklıkta
            assert_eq!(sol.iter().map(|x| x.0).collect::<Vec<_>>(), sag.iter().map(|x| x.0).collect::<Vec<_>>());
            let ((a, b), (c, e)) = (yan_sinir(&d, &sol).unwrap(), yan_sinir(&d, &sag).unwrap());
            assert!(b < 0.0 && (-b - (c - s.w)).abs() < 0.01 && (b - a - (e - c)).abs() < 0.01);
        }
        // Üstüne gelmek hiçbir widget'ı kaybettirmez
        s.kotalar = [100.0; SAYI].map(|x| var(Some(x), None, false, 1000));
        for bicim in [Bicim::Hap, Bicim::Centik] {
            d.bicim = bicim;
            for n in 1..=3 {
                d.widgetler.iter_mut().enumerate().for_each(|(i, x)| x.1 = i < n);
                let say = |u| yan_yerlesim(&d, &s, u, |t| t.chars().count() as f32 * 7.0).len();
                assert!(say(None) > 0);
                assert_eq!(say(Some(Widget::Kota)), say(None));
            }
        }
        d.widgetler.iter_mut().for_each(|x| x.1 = true);
        s.duzen.goster = Goster::Simge;
        assert!(icerik(Widget::Pil, &s, false).unwrap().yazi.is_empty() && !icerik(Widget::Pil, &s, true).unwrap().yazi.is_empty());
        s.duzen.goster = Goster::Ikisi;
        d.yer = Yer::Icinde;
        let (ic, w) = ic_yerlesim(&d, &s, None, |t| t.chars().count() as f32 * 7.0);
        assert_eq!(ic.len(), 2);
        assert!(w > KAPALI.0);
        d.yer = Yer::Kapali;
        assert!(yan_yerlesim(&d, &s, None, |_| 20.0).is_empty());
        assert_eq!(ic_yerlesim(&d, &s, None, |_| 20.0).1, KAPALI.0);
    }
}
