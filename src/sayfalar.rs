//! Eklenebilir sayfaların çizimi: notlar, hava, sistem, ayna, ajan listesi, ayarlar.

use super::*;
use crate::ayar::{DAVRANIS_BOLUMU, GORUNUM_BOLUMU, GRUPLAR, SAYFA_BOLUMU, SISTEM_BOLUMU, WIDGET_BOLUMU, YAPAY_ZEKA_BOLUMU};
use crate::ayna::Hal;
use crate::duzen::{DUGME_SAYISI, sayfa_ozu, Bicim, Duzen, Goster, Secim, SistemOge, Taraf, YER_SECENEKLERI, Yer};
use crate::ek::HavaHali;

fn derece(v: f32) -> String {
    format!("{}°", v.round() as i32)
}

pub(super) fn boyut(b: f64) -> String {
    let (v, ad) = if b >= 1e9 { (b / 1e9, "GB") } else if b >= 1e6 { (b / 1e6, "MB") } else { (b / 1e3, "KB") };
    if v < 10.0 && ad != "KB" { format!("{v:.1} {ad}").replace('.', iki!(",", ".")) } else { format!("{v:.0} {ad}") }
}

const DUGMELER: [(u16, &str); DUGME_SAYISI] = [
    (0xE701, "Wi-Fi"), (0xE702, "Bluetooth"), (0xE720, "Mikrofon"), (0xEC32, "Uyanık tut"),
    (0xE8C6, "Alıntı"), (0xE7F0, "Altyazı"), (0xE7F4, "Masaüstü"), (0xE72E, "Kilitle"),
    (0xE709, "Uçak modu"), (0xE88A, "Etkin nokta"), (0xE708, "Gece ışığı"), (0xEBC0, "Tasarruf"),
    (0xEC15, "Yayınla"), (0xEBC6, "Ekran seç"),
];
const CUBUKLAR: [(u16, &str); 2] = [(0xE706, "Parlaklık"), (0xE767, "Ses")];
const OLCULER: [&str; 5] = ["İşlemci", "Bellek", "Disk", "Ağ", "Ekran kartı"];
const KOTA_NOTLARI: [&str; SAYI] = ["Terminaldeki claude komutunun hesabı", "Codex'e giriş yapılmış hesap", "Yalnız Gemini modellerinin payı", "Claude uygulamasının hesabı. Uygulama açıkken 15 dakikada bir yenilenir"];
/// Çevrilmesi gereken sabitler
#[cfg(test)]
pub(super) fn sabitler() -> impl Iterator<Item = &'static str> {
    DUGMELER.into_iter().chain(CUBUKLAR).map(|x| x.1).chain(OLCULER).chain(KOTA_NOTLARI)
}

/// Düğmenin `Sahne::denetim` içindeki yeri; açık/kapalı hâli olmayan düğmede yok
pub fn hal_yeri(i: usize) -> Option<usize> {
    match i { 0..=3 => Some(i), 8..=11 => Some(i - 4), _ => None }
}

/// Düzenlerken gizli öğenin görünürlüğü
const GIZLI: f32 = 0.35;
/// Kullanılamayan düğme ve çubuk; camın üstünde de seçilsin diye saydam beyaz
const YOK: u32 = 0x66FF_FFFF;

/// Sistem sayfasının yerleşimi: solda göstergeler, altlarında çubuklar, sağda düğmeler. Çizim de sürükleme de buradan okur
pub struct SistemYeri {
    pub w: f32,
    pub h: f32,
    x: f32,
    /// Sol bölümün eni; boşsa sıfır
    sol: f32,
    olcu_y: f32,
    adim: f32,
    cubuk_y: f32,
    dugme_x: f32,
    dugme_y: f32,
    sutun: usize,
}
/// `duzen::OLCULER` numarasından Argus ölçümüne (4: disk, Argus kartı yok)
const OLCU_TURU: [usize; 5] = [0, 1, 4, 3, 2];

impl SistemYeri {
    /// Düzenlerken gizlenenler de yer kaplar
    pub fn yeni(d: &Duzen, duzenle: bool) -> Self {
        let say = |v: &[(usize, bool)]| v.iter().filter(|x| x.1 || duzenle).count();
        let (olcu, cubuk, dugme) = (say(&d.olculer), say(&d.cubuklar), say(&d.dugmeler));
        let satir = if dugme > 8 || olcu > 0 && cubuk > 0 { 3 } else { 2 };
        let sutun = dugme.div_ceil(satir);
        let satir = if sutun > 0 { dugme.div_ceil(sutun) } else { 0 };
        let adim = ((ANA_W - KOTA_KENAR - SISTEM_SAG - 28.0 - sutun as f32 * DENETIM_W) / olcu.max(1) as f32).min(96.0);
        let sol = (olcu as f32 * adim).max(if cubuk > 0 { CUBUK_W } else { 0.0 });
        let ara = if sol > 0.0 && sutun > 0 { 28.0 } else { 0.0 };
        let ic = KOTA_KENAR + sol + ara + sutun as f32 * DENETIM_W;
        let w = (ic + SISTEM_SAG).max(SISTEM_EN_AZ);
        // Az öğe ortada durur
        let x = KOTA_KENAR + (w - SISTEM_SAG - ic) / 2.0;
        let olcu_boy = if olcu > 0 { HALKA + 39.0 } else { 0.0 };
        let bosluk = if olcu > 0 && cubuk > 0 { 16.0 } else { 0.0 };
        let sol_boy = olcu_boy + bosluk + (cubuk as f32 * CUBUK_ADIM - (CUBUK_ADIM - CUBUK_H)).max(0.0);
        let dugme_boy = satir as f32 * DENETIM_H;
        let h = (sol_boy + 2.0 * UST).max(dugme_boy + 36.0).max(ACIK_H);
        let olcu_y = if sol_boy > olcu_boy { (h - sol_boy) / 2.0 } else { UST + (h - ACIK_H) / 2.0 };
        SistemYeri { w, h, x, sol, adim, olcu_y, cubuk_y: olcu_y + olcu_boy + bosluk, dugme_x: x + sol + ara, dugme_y: UST - 6.0 + (h - 36.0 - dugme_boy) / 2.0, sutun }
    }
    fn olcu(&self, i: usize) -> f32 {
        self.x + i as f32 * self.adim
    }
    /// Argus ölçümünün (0-3) sayfadaki kutusunun sırası
    pub fn olcum_sirasi(duzen: &crate::duzen::Duzen, tur: usize) -> Option<usize> {
        duzen.olculer.iter().filter(|x| x.1).position(|x| OLCU_TURU[x.0] == tur)
    }
    /// `sira` (arada da olabilir) kutusunun altındaki kartın (x, y, en) yeri ve büyüdüğü nokta
    pub fn kart(&self, sira: f32) -> ((f32, f32, f32), f32) {
        let orta = self.x + (sira + 0.5) * self.adim;
        (((orta - IZ_EN / 2.0).clamp(KOTA_KENAR, self.w - KOTA_KENAR - IZ_EN), self.olcu_y + 96.0 + 5.0, IZ_EN), orta)
    }
    fn dugme(&self, i: usize) -> (f32, f32) {
        (self.dugme_x + (i % self.sutun) as f32 * DENETIM_W, self.dugme_y + (i / self.sutun) as f32 * DENETIM_H)
    }
    /// Farenin altındaki sıra
    pub fn sira(&self, o: SistemOge, f: (f32, f32)) -> usize {
        let bol = |v: f32, en: f32| (v / en).max(0.0) as usize;
        match o {
            SistemOge::Olcu(_) => bol(f.0 - self.x, self.adim),
            SistemOge::Cubuk(_) => bol(f.1 - self.cubuk_y, CUBUK_ADIM),
            SistemOge::Dugme(_) => bol(f.0 - self.dugme_x, DENETIM_W).min(self.sutun.saturating_sub(1)) + self.sutun * bol(f.1 - self.dugme_y, DENETIM_H),
        }
    }
}

/// Ayarlar'daki bölümlerin sağ alanı: (x, en)
const AYAR_ALANI: (f32, f32) = (AYAR_BOLUM_W + 46.0, AYAR_W - AYAR_BOLUM_W - 80.0);
/// Sistem ayarlarında üç sütunun eni ve araları
const SISTEM_SUTUN_ARA: f32 = 32.0;
const SISTEM_SUTUN: f32 = (AYAR_ALANI.1 - 2.0 * SISTEM_SUTUN_ARA) / 3.0;

/// Sistem ayarlarında farenin altındaki sıra
pub fn sistem_ayar_sirasi(o: SistemOge, f: (f32, f32)) -> usize {
    let satir = |y: f32| ((f.1 - y) / WIDGET_SATIR).max(0.0) as usize;
    match o {
        SistemOge::Olcu(_) => satir(SISTEM_LISTE_Y),
        SistemOge::Cubuk(_) => satir(CUBUK_LISTE_Y),
        SistemOge::Dugme(_) => {
            let son_sutun = f.0 >= AYAR_ALANI.0 + 2.0 * SISTEM_SUTUN + 1.5 * SISTEM_SUTUN_ARA;
            satir(SISTEM_LISTE_Y).min(DUGME_SUTUNU - 1) + son_sutun as usize * DUGME_SUTUNU
        }
    }
}

impl Cizer {
    /// Tek satırlık yazı alanı; yazılırken sonu görünür
    fn alan(&mut self, s: &Sahne, k: Kutu, a: Alan, ipucu: &str) -> Result<()> {
        let h = Hedef::Yaz(a);
        let yazi = s.yazan.as_ref().filter(|y| y.0 == a).map(|y| y.1.as_str());
        unsafe {
            self.kutu(k, 9.0, soluk(METIN, 0.08 + 0.05 * s.isik(h)));
            if yazi.is_some() {
                self.c.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(k), radiusX: 9.0, radiusY: 9.0 }, self.renkle(VURGU, 1.0), 1.5, None);
            }
        }
        let ic = (k.0 + 11.0, k.1, k.2 - 22.0, k.3 - 1.0);
        self.hedefler.push((k, h));
        let Some(t) = yazi else { return self.yazi(ipucu, ic, 13.0, 400, Hiza::Sol, false, METIN_2) };
        // Uzun notta her harf için ayrı ölçüm kareyi takar: ikiye bölerek aranır
        let harfler: Vec<usize> = t.char_indices().map(|x| x.0).collect();
        let bas = harfler.partition_point(|&i| self.olc(&t[i..], 13.0, 400) > ic.2 - 4.0);
        let gorunen = harfler.get(bas).map_or("", |&i| &t[i..]).to_string();
        let w = self.olc(&gorunen, 13.0, 400);
        if t.is_empty() { self.yazi(ipucu, ic, 13.0, 400, Hiza::Sol, false, PASIF)? }
        self.yazi(&gorunen, ic, 13.0, 400, Hiza::Sol, false, METIN)?;
        unsafe { self.hap((ic.0 + w + 1.0, k.1 + 7.0, 1.5, k.3 - 14.0), VURGU, 1.0) }
        Ok(())
    }

    pub(super) fn notlar(&mut self, s: &Sahne) -> Result<()> {
        let w = NOTLAR_W - 2.0 * KENAR;
        self.alan(s, (KENAR, UST - 6.0, w, 32.0), Alan::Not, iki!("Not ya da yapılacak yaz, Enter'a bas", "Write a note or a to-do, then press Enter"))?;
        let (y0, boy) = (UST + 36.0, UZUN_H - UST - 36.0 - 16.0);
        if s.notlar.is_empty() {
            return self.yazi(iki!("Henüz not yok", "No notes yet"), (KENAR, y0, w, boy), 13.0, 500, Hiza::Orta, false, METIN_2);
        }
        unsafe { self.c.PushAxisAlignedClip(&dikdortgen((0.0, y0, NOTLAR_W, boy)), D2D1_ANTIALIAS_MODE_ALIASED) }
        for (i, n) in s.notlar.iter().enumerate() {
            let y = y0 + i as f32 * NOT_H - s.kaydir;
            if y + NOT_H < y0 || y > y0 + boy { continue }
            let (h, sil) = (Hedef::Not(i), Hedef::NotSil(i));
            let isik = s.isik(h).max(s.isik(sil));
            let o = y + NOT_H / 2.0;
            unsafe {
                self.kutu((KENAR, y + 1.0, w, NOT_H - 2.0), 8.0, soluk(METIN, 0.07 * isik));
                let d = D2D1_ELLIPSE { point: nokta(KENAR + 15.0, o), radiusX: 8.0, radiusY: 8.0 };
                if n.bitti { self.c.FillEllipse(&d, self.renkle(VURGU, 1.0)) } else { self.c.DrawEllipse(&d, self.renkle(METIN_2, 1.0), 1.5, None) }
            }
            if n.bitti { self.simge(0xE73E, (KENAR + 15.0, o), 9.0, METIN)? }
            let en = w - 32.0 - 34.0;
            self.yazi(&n.metin, (KENAR + 32.0, y, en, NOT_H - 1.0), 13.0, 400, Hiza::Sol, false, if n.bitti { METIN_2 } else { METIN })?;
            if n.bitti {
                let u = self.olc(&n.metin, 13.0, 400).min(en);
                unsafe { self.hap((KENAR + 32.0, o, u, 1.0), METIN_2, 1.0) }
            }
            // Kırpılan satır yalnızca göründüğü yerde tıklanır
            let (ust, alt) = (y.max(y0), (y + NOT_H).min(y0 + boy));
            if alt <= ust { continue }
            self.hedefler.push(((KENAR, ust, w, alt - ust), h));
            if isik > 0.02 { self.simge(0xE711, (KENAR + w - 16.0, o), 10.0, soluk(if s.isik(sil) > 0.5 { TEHLIKE } else { METIN_2 }, isik))? }
            self.hedefler.push(((KENAR + w - 30.0, ust, 30.0, alt - ust), sil));
        }
        unsafe { self.c.PopAxisAlignedClip() }
        Ok(())
    }

    fn hava_simgesi(&mut self, kod: u32, gunduz: bool, (x, y): (f32, f32), b: f32) -> Result<()> {
        const GUNES: u32 = 0xFFFF_CC00;
        let gok = if gunduz { (0xE706, GUNES) } else { (0xE708, METIN) };
        if kod == 0 { return self.simge(gok.0, (x, y), b, gok.1) }
        if kod < 3 { self.simge(gok.0, (x + b * 0.26, y - b * 0.24), b * 0.62, gok.1)? }
        let yagis = kod > 50;
        let y = if yagis { y - b * 0.14 } else { y };
        unsafe {
            // Dolu bulut: üç daire ve taban
            let d = |cx: f32, cy: f32, r: f32| self.c.FillEllipse(&D2D1_ELLIPSE { point: nokta(x + cx * b, y + cy * b), radiusX: r * b, radiusY: r * b }, self.renkle(METIN, 1.0));
            d(-0.24, 0.1, 0.18);
            d(0.0, -0.04, 0.26);
            d(0.26, 0.09, 0.19);
            self.hap((x - 0.42 * b, y + 0.04 * b, 0.87 * b, 0.24 * b), METIN, 1.0);
            let alt = y + 0.36 * b;
            match kod {
                45 | 48 => for i in 0..2 { self.hap((x - 0.36 * b, alt + i as f32 * 0.12 * b, 0.72 * b, 0.05 * b), METIN_2, 1.0) },
                71..=77 | 85 | 86 => for i in 0..3 { let r = 0.06 * b; self.hap((x + (i as f32 - 1.0) * 0.24 * b - r, alt + (i % 2) as f32 * 0.1 * b, 2.0 * r, 2.0 * r), METIN, 1.0) },
                51.. => for i in 0..3 {
                    let ux = x + (i as f32 - 1.0) * 0.24 * b;
                    self.c.DrawLine(nokta(ux + 0.04 * b, alt), nokta(ux - 0.04 * b, alt + 0.2 * b), self.renkle(if kod >= 95 && i == 1 { GUNES } else { VURGU }, 1.0), 0.075 * b, &self.yuvarlak);
                },
                _ => {}
            }
        }
        Ok(())
    }

    pub(super) fn hava(&mut self, s: &Sahne) -> Result<()> {
        let w = HAVA_W - 2.0 * KENAR;
        let h = match &s.hava {
            HavaHali::Var(h) if !matches!(s.yazan, Some((Alan::Sehir, _))) => h,
            hal => {
                self.yazi(match hal {
                    HavaHali::Okunuyor => iki!("Hava durumu alınıyor", "Getting the weather"),
                    HavaHali::Bulunamadi => iki!("Bu il bulunamadı, il adını yaz", "Province not found, try another name"),
                    HavaHali::BaglantiYok => iki!("Bağlantı yok, birazdan yeniden denenecek", "No connection, trying again shortly"),
                    _ => iki!("Hangi ilin havası gösterilsin?", "Which Turkish province?"),
                }, (KENAR, UST + 12.0, w, 22.0), 14.0, 600, Hiza::Orta, false, METIN)?;
                self.alan(s, (HAVA_W / 2.0 - 120.0, UST + 44.0, 240.0, 32.0), Alan::Sehir, iki!("İl adı", "Province name"))?;
                return self.yazi(iki!("Veriler Meteoroloji'den (mgm.gov.tr) alınır, il adı gönderilmez", "Turkey only. Data from mgm.gov.tr; your province is never sent"), (KENAR, UST + 86.0, w, 18.0), 11.0, 400, Hiza::Orta, false, METIN_2);
            }
        };
        let k = Hedef::Yaz(Alan::Sehir);
        self.yazi(&h.sehir, (KENAR, UST - 2.0, 150.0, 18.0), 12.0, 600, Hiza::Sol, false, if s.isik(k) > 0.5 { METIN } else { VURGU })?;
        self.hedefler.push(((KENAR - 6.0, UST - 8.0, 156.0, 28.0), k));
        self.hava_simgesi(h.kod, h.gunduz, (KENAR + 20.0, UST + 46.0), 38.0)?;
        self.yazi(&derece(h.derece), (KENAR + 48.0, UST + 20.0, 100.0, 50.0), 38.0, 600, Hiza::Sol, true, METIN)?;
        self.yazi(ce(h.durum), (KENAR, UST + 76.0, 164.0, 18.0), 13.0, 500, Hiza::Sol, false, METIN)?;
        self.yazi(&iki!(format!("24 saat: {} ile {} arası", derece(h.aralik.0), derece(h.aralik.1)), format!("Next 24 h: {} to {}", derece(h.aralik.0), derece(h.aralik.1))), (KENAR, UST + 94.0, 164.0, 16.0), 11.0, 400, Hiza::Sol, false, METIN_2)?;
        self.yazi("MGM", (KENAR + 104.0, UST - 2.0, 60.0, 18.0), 11.0, 400, Hiza::Sag, false, METIN_2)?;
        let ayir = |z: &Self, x: f32| unsafe { z.hap((x, UST + 4.0, 1.0, KAPAK - 8.0), AYIRICI, 1.0) };
        let x0 = KENAR + 190.0;
        ayir(self, x0 - 13.0);
        for (i, (saat, kod, d)) in h.saatler.iter().enumerate() {
            let x = x0 + i as f32 * SAAT_W;
            self.yazi(&format!("{saat:02}:00"), (x, UST + 2.0, SAAT_W, 16.0), 12.0, 500, Hiza::Orta, false, METIN_2)?;
            self.hava_simgesi(*kod, crate::ek::gunduz(*saat), (x + SAAT_W / 2.0, UST + 44.0), 26.0)?;
            self.yazi(&derece(*d), (x + 2.0, UST + 72.0, SAAT_W, 18.0), 13.0, 600, Hiza::Orta, false, METIN)?;
        }
        let x0 = x0 + 5.0 * SAAT_W + 13.0;
        ayir(self, x0);
        let en = (HAVA_W - KENAR + 6.0 - x0) / 2.0;
        for (i, (fark, kod, u, a)) in h.gunler.iter().enumerate() {
            let x = x0 + 4.0 + i as f32 * en;
            let gun = if *fark == 1 { iki!("Yarın", "Tomorrow") } else { ce(GUNLER[(s.tarih.hafta_gunu as usize + fark) % 7]) };
            self.yazi(gun, (x, UST + 2.0, en, 16.0), 12.0, 500, Hiza::Orta, false, METIN_2)?;
            self.hava_simgesi(*kod, true, (x + en / 2.0, UST + 44.0), 26.0)?;
            self.yazi(&derece(*u), (x + 2.0, UST + 72.0, en, 18.0), 13.0, 600, Hiza::Orta, false, METIN)?;
            self.yazi(&derece(*a), (x + 2.0, UST + 90.0, en, 16.0), 12.0, 400, Hiza::Orta, false, METIN_2)?;
        }
        Ok(())
    }

    pub(super) fn sistem(&mut self, s: &Sahne) -> Result<()> {
        let o = &s.olcum;
        let pay = |(a, b): (u64, u64)| if b > 0 { a as f32 / b as f32 } else { 0.0 };
        let gb = |(a, b): (u64, u64), t: f64| format!("{:.0} / {:.0} GB", a as f64 / t, b as f64 / t);

        let (duzenle, yer) = (s.sistem_duzen, SistemYeri::yeni(&s.duzen, s.sistem_duzen));
        let gorunen = |v: &[(usize, bool)]| v.iter().copied().filter(|x| x.1 || duzenle).collect::<Vec<_>>();
        let (olculer, dugmeler, cubuklar) = (gorunen(&s.duzen.olculer), gorunen(&s.duzen.dugmeler), gorunen(&s.duzen.cubuklar));
        let ust = yer.olcu_y;
        for (sira, &(i, secili)) in olculer.iter().enumerate() {
            let x = yer.olcu(sira);
            let g = if secili { 1.0 } else { GIZLI };
            let w = yer.adim;
            if duzenle { self.sistem_ogesi(s, SistemOge::Olcu(i), secili, (x + 2.0, ust - 8.0, w - 4.0, HALKA + 53.0)) }
            let tur = OLCU_TURU[i];
            if !duzenle && tur < 4 { self.hedefler.push(((x + 2.0, ust, w - 4.0, 96.0), Hedef::Olcum(tur))) }
            let c = soluk(IZ_RENK[tur],g);
            let (ad, v, alt) = match i {
                0 => (iki!("İşlemci", "Processor"), s.argus.an[0].unwrap_or(o.islemci as f64 * 100.), "CPU".into()),
                1 => (iki!("Bellek", "Memory"), s.argus.an[1].unwrap_or(pay(o.bellek) as f64 * 100.), gb(o.bellek,1073741824.0)),
                2 => ("Disk C", pay(o.disk) as f64 * 100., gb(o.disk,1e9)),
                3 => (iki!("Ağ", "Network"), s.argus.an[3].unwrap_or(o.ag.0/1024.), format!("↑ {}",boyut(s.argus.an[4].map_or(o.ag.1,|x|x*1024.)))),
                _ => ("GPU", s.argus.an[2].unwrap_or(-1.), iki!("Ekran kartı", "Graphics").into()),
            };
            let yazi = if i==3 {format!("↓ {}",boyut(v*1024.))} else if v<0. {"–".into()} else {format!("{v:.0}%")};
            unsafe { self.kutu((x+2.,ust,w-4.,96.),10.,soluk(c,0.085)) }
            self.yazi(ad,(x+4.,ust+4.,w-8.,16.),12.,600,Hiza::Orta,false,c)?;
            self.yazi(&yazi,(x+3.,ust+21.,w-6.,22.),if i==3 {12.} else {17.},600,Hiza::Orta,true,soluk(METIN,g))?;
            self.yazi(&alt,(x+3.,ust+44.,w-6.,16.),11.,400,Hiza::Orta,false,soluk(METIN_2,g))?;
            if i==2 {
                unsafe {
                    self.kutu((x+10.,ust+76.,w-20.,5.),2.5,soluk(c,0.2));
                    self.kutu((x+10.,ust+76.,(w-20.)*pay(o.disk),5.),2.5,c);
                }
            } else { self.iz(s,tur,(x+9.,ust+64.,w-18.,24.),c)? }
        }
        for (sira, &(i, secili)) in cubuklar.iter().enumerate() {
            let k = (yer.x + 6.0, yer.cubuk_y + sira as f32 * CUBUK_ADIM, yer.sol - 12.0, CUBUK_H);
            let g = if secili { 1.0 } else { GIZLI };
            if duzenle { self.sistem_ogesi(s, SistemOge::Cubuk(i), secili, (k.0 - 4.0, k.1 - 3.0, k.2 + 8.0, k.3 + 6.0)) }
            let (h, deger) = if i == 0 { (Hedef::Parlaklik, s.parlak.map(|p| (p, false))) } else { (Hedef::Kanal(ANA_SES), s.ses) };
            let (v, sessiz) = deger.unwrap_or((0.0, false));
            let (kod, ad) = CUBUKLAR[i];
            let ad = ce(ad);
            let c = soluk(if deger.is_some() { METIN } else { YOK }, g);
            unsafe {
                self.hap(k, YUZEY, g);
                // Dolu kısım kutunun yuvarlak ucunu korur
                self.c.PushAxisAlignedClip(&dikdortgen((k.0, k.1, k.2 * v, k.3)), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                self.hap(k, METIN, g * if sessiz { 0.08 } else { 0.24 + 0.08 * s.isik(h).max((s.basili == Some(h)) as u8 as f32) });
                self.c.PopAxisAlignedClip();
            }
            self.simge(if sessiz { 0xE74F } else { kod }, (k.0 + 16.0, k.1 + k.3 / 2.0), 13.0, c)?;
            self.yazi(ad, (k.0 + 30.0, k.1, k.2 - 90.0, k.3 - 1.0), 12.0, 600, Hiza::Sol, false, c)?;
            let yuzde = match deger { None => iki!("yok", "none").into(), Some(_) if sessiz => iki!("sessiz", "muted").into(), _ => yuzde(format!("{:.0}", v * 100.0)) };
            self.yazi(&yuzde, (k.0 + k.2 - 60.0, k.1, 50.0, k.3 - 1.0), 11.0, 500, Hiza::Sag, false, soluk(METIN_2, g))?;
            if deger.is_some() && !duzenle { self.hedefler.push((k, h)) }
        }
        if yer.sol > 0.0 && !dugmeler.is_empty() {
            unsafe { self.hap((yer.dugme_x - 14.0, UST + 4.0, 1.0, yer.h - 2.0 * UST - 8.0), AYIRICI, 1.0) }
        }
        for (sira, &(i, secili)) in dugmeler.iter().enumerate() {
            let ((kod, ad), (x, y)) = (DUGMELER[i], yer.dugme(sira));
            let g = if secili { 1.0 } else { GIZLI };
            if duzenle { self.sistem_ogesi(s, SistemOge::Dugme(i), secili, (x + 2.0, y - 3.0, DENETIM_W - 4.0, DENETIM_H - 3.0)) }
            let (h, hal) = (Hedef::Denetim(i), hal_yeri(i).map(|y| s.denetim[y]));
            let (acik, var) = (hal == Some(Some(true)), hal != Some(None));
            let (r, m) = (18.0 * s.basik(h), (x + DENETIM_W / 2.0, y + 18.0));
            unsafe { self.kutu((m.0 - r, m.1 - r, 2.0 * r, 2.0 * r), r, soluk(if acik { VURGU } else { soluk(METIN, 0.1 + 0.1 * s.isik(h) * var as u8 as f32) }, g)) }
            let kod = if i == 2 && !acik { 0xF781 } else { kod };
            self.simge(kod, m, 15.0, soluk(if var { METIN } else { YOK }, g))?;
            self.yazi(ce(ad), (x - 4.0, y + 40.0, DENETIM_W + 8.0, 15.0), 11.0, 500, Hiza::Orta, false, soluk(if var { METIN_2 } else { YOK }, g))?;
            if var && !duzenle { self.hedefler.push(((x, y, DENETIM_W, 56.0), h)) }
        }
        if duzenle {
            self.yazi(iki!("Tıkla: gizle ya da göster  ·  Sürükle: yerini değiştir", "Click: hide or show  ·  Drag: reorder"), (0.0, yer.h - 21.0, yer.w, 16.0), 11.0, 500, Hiza::Orta, false, METIN)?;
        } else if olculer.is_empty() && dugmeler.is_empty() && cubuklar.is_empty() {
            self.yazi(iki!("Hepsi gizli. Kalemle geri ekle", "Everything is hidden. Use the pencil to add items"), (KENAR, UST + KAPAK / 2.0 - 10.0, yer.w - SISTEM_SAG - KENAR, 20.0), 13.0, 500, Hiza::Orta, false, METIN_2)?;
        }
        self.dugme(s, Hedef::SistemDuzenle, if duzenle { 0xE73E } else { 0xE70F }, (yer.w - KENAR - 14.0, yer.h / 2.0), 15.0)
    }

    /// Düzenlenen öğenin zemini; sürüklenen mavi çerçeve alır
    fn sistem_ogesi(&mut self, s: &Sahne, o: SistemOge, secili: bool, k: Kutu) {
        let h = Hedef::SistemOge(o);
        let suruk = s.suruklenen_ayar == Some(h);
        unsafe {
            self.kutu(k, 10.0, soluk(METIN, if suruk { 0.16 } else { 0.07 * secili as u8 as f32 + 0.07 * s.isik(h) }));
            if suruk { self.c.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(k), radiusX: 10.0, radiusY: 10.0 }, self.renkle(VURGU, 0.8), 1.2, None) }
        }
        self.hedefler.push((k, h));
    }

    pub(super) fn ayna(&mut self, s: &Sahne) -> Result<()> {
        let k = (14.0, 14.0, AYNA_BOY.0 - 28.0, AYNA_BOY.1 - 28.0);
        unsafe {
            if let Hal::Var(r) = &s.ayna {
                let b = self.c.CreateBitmap(D2D_SIZE_U { width: r.w, height: r.h }, Some(r.px.as_ptr().cast()), r.w * 4, &ozellik(false, false))?;
                // Kutuyu doldurur, ayna gibi sağı sola çevrilir
                let o = (k.2 / r.w as f32).max(k.3 / r.h as f32);
                let (w, h) = (r.w as f32 * o, r.h as f32 * o);
                let f = self.c.CreateBitmapBrush(&b, None, Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: Matrix3x2 { M11: -o, M12: 0.0, M21: 0.0, M22: o, M31: k.0 + (k.2 + w) / 2.0, M32: k.1 + (k.3 - h) / 2.0 } }))?;
                self.c.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(k), radiusX: 20.0, radiusY: 20.0 }, &f);
                return Ok(());
            }
            self.kutu(k, 20.0, YUZEY);
        }
        let orta = AYNA_BOY.0 / 2.0;
        self.simge(0xE722, (orta, k.1 + k.3 / 2.0 - 14.0), 24.0, METIN_2)?;
        self.yazi(if matches!(s.ayna, Hal::Yok) { iki!("Kamera açılamadı", "Could not open the camera") } else { iki!("Kamera açılıyor", "Opening the camera") }, (k.0, k.1 + k.3 / 2.0 + 8.0, k.2, 20.0), 13.0, 500, Hiza::Orta, false, METIN_2)
    }

    /// Kota sayfasının sağında son 10 dakikanın ajanları
    pub(super) fn ajanlar(&mut self, s: &Sahne, sol: f32) -> Result<()> {
        if s.ajanlar.is_empty() { return Ok(()) }
        let x = sol + 4.0;
        unsafe { self.hap((x - 8.0, UST + 4.0, 1.0, KAPAK - 8.0), AYIRICI, 1.0) }
        for (i, a) in s.ajanlar.iter().enumerate().take(3) {
            let y = UST + i as f32 * 39.0;
            unsafe { self.hap((x + 12.0, y + 6.0, 7.0, 7.0), if a.calisiyor { BASARI } else { PASIF }, 1.0) }
            self.yazi(if a.proje.is_empty() { a.ad } else { &a.proje }, (x + 27.0, y, AJAN_W - 50.0, 18.0), 12.0, 600, Hiza::Sol, false, METIN)?;
            self.yazi(&format!("{} {}", a.ad, if a.calisiyor { iki!("çalışıyor", "working") } else { iki!("bitirdi", "finished") }), (x + 27.0, y + 16.0, AJAN_W - 50.0, 16.0), 11.0, 400, Hiza::Sol, false, METIN_2)?;
        }
        Ok(())
    }

    /// Sürüklenebilir satırın solundaki altı nokta tutamacı
    unsafe fn tutamac(&self, x: f32, y: f32, c: u32) {
        for r in 0..3 {
            for k in 0..2 {
                self.hap((x + k as f32 * 3.5, y - 4.5 + r as f32 * 3.5, 1.8, 1.8), c, 1.0);
            }
        }
    }

    /// Solda bölümler, sağda seçilenin ayarları
    pub(super) fn ayarlar(&mut self, s: &Sahne) -> Result<()> {
        for (i, (ad, kod, ..)) in GRUPLAR.into_iter().enumerate() {
            let (h, secili) = (Hedef::AyarBolum(i), s.ayar_bolum == i);
            let k = (16.0, 16.0 + i as f32 * (AYAR_BOLUM_H + 4.0), AYAR_BOLUM_W, AYAR_BOLUM_H);
            unsafe { self.kutu(k, 10.0, soluk(METIN, if secili { 0.16 } else { 0.08 * s.isik(h) })) }
            let c = if secili { METIN } else { METIN_2 };
            self.simge(kod, (k.0 + 18.0, k.1 + k.3 / 2.0), 14.0, c)?;
            self.yazi(ce(ad), (k.0 + 34.0, k.1, k.2 - 38.0, k.3 - 1.0), 12.5, if secili { 600 } else { 500 }, Hiza::Sol, false, c)?;
            self.hedefler.push((k, h));
        }
        let Some((_, _, aciklama, ogeler)) = GRUPLAR.get(s.ayar_bolum).copied() else { return Ok(()) };
        // Zemin düz: cam açıkken altta kalan yazılar da okunsun
        let (x, w) = AYAR_ALANI;
        unsafe { self.kutu((x - 18.0, 16.0, w + 36.0, AYAR_H - 32.0), 16.0, YUZEY) }
        self.yazi(ce(aciklama), (x, 25.0, w, 20.0), 12.0, 500, Hiza::Sol, false, METIN_2)?;
        match s.ayar_bolum {
            WIDGET_BOLUMU => return self.widget_ayarlari(s, x, w),
            GORUNUM_BOLUMU => return self.widget_gorunumu(s, x, w),
            YAPAY_ZEKA_BOLUMU => return self.yapay_zeka_ayarlari(s, x, w),
            SISTEM_BOLUMU => return self.sistem_ayarlari(s, x),
            _ => {}
        }
        let sayfalar: Vec<Oz>;
        let suruklenir = s.ayar_bolum == SAYFA_BOLUMU;
        let ogeler = if suruklenir { sayfalar = s.duzen.sekmeler.iter().copied().filter_map(sayfa_ozu).collect(); &sayfalar } else { ogeler };
        for (i, oz) in ogeler.iter().copied().enumerate() {
            self.ayar_satiri(s, Hedef::Ayar(oz), (x, AYAR_LISTE_Y + i as f32 * AYAR_SATIR, w, AYAR_SATIR), (oz.ad(), oz.aciklama()), oz.var(s.ayar), suruklenir, i > 0)?;
        }
        if s.ayar_bolum == DAVRANIS_BOLUMU { self.surum_satiri(s, (x, AYAR_LISTE_Y + ogeler.len() as f32 * AYAR_SATIR, w))? }
        Ok(())
    }

    /// Solda sürüm ve durumu, sağda denetleme ya da güncelleme düğmesi
    fn surum_satiri(&mut self, s: &Sahne, (x, y, w): (f32, f32, f32)) -> Result<()> {
        use crate::guncelle::Durum as G;
        let (alt, dugme, ana) = match &s.guncelleme {
            G::Bakilmadi => (iki!("Yeni sürüm olup olmadığına Notch açılınca bir kez bakılır", "Notch checks for a new version once at startup").into(), iki!("Denetle", "Check"), false),
            G::Bakiliyor => (iki!("Yeni sürüm olup olmadığına bakılıyor", "Checking for a new version").into(), "", false),
            G::Bakilamadi(e) => (iki!(format!("Denetlenemedi: {e}"), format!("Could not check: {e}")), iki!("Yeniden dene", "Try again"), false),
            G::Guncel => (iki!("Güncel, yeni sürüm yok", "You have the latest version").into(), iki!("Denetle", "Check"), false),
            G::Var(no) => (iki!(format!("Yeni sürüm {no} hazır. Notch kapanıp yeniden açılır"), format!("Version {no} is ready. Notch will restart")), iki!("Güncelle", "Update"), true),
            G::Iniyor | G::Hazir => (iki!("İndiriliyor. Bitince Notch yeniden açılır", "Downloading. Notch restarts when it is done").into(), "", false),
            G::Hata(e) => (iki!(format!("Güncellenemedi, eski sürüm sürüyor: {e}"), format!("Update failed, still on the old version: {e}")), iki!("Yeniden dene", "Try again"), false),
        };
        const TW: f32 = 104.0;
        unsafe { self.hap((x, y - 0.5, w, 1.0), METIN, 0.08) }
        self.yazi(&iki!(format!("Sürüm {}", crate::guncelle::SURUM), format!("Version {}", crate::guncelle::SURUM)), (x, y + 4.0, w - TW - 12.0, 19.0), 13.0, 600, Hiza::Sol, false, METIN)?;
        self.yazi(&alt, (x, y + 22.0, w - TW - 12.0, 17.0), 11.5, 400, Hiza::Sol, false, METIN_2)?;
        if dugme.is_empty() { return Ok(()) }
        let k = (x + w - TW, y + 8.0, TW, 28.0);
        unsafe { self.kutu(k, 9.0, if ana { VURGU } else { soluk(METIN, 0.1 + 0.08 * s.isik(Hedef::Surum)) }) }
        self.yazi(dugme, (k.0, k.1, k.2, k.3 - 1.0), 12.0, 600, Hiza::Orta, false, METIN)?;
        self.hedefler.push((k, Hedef::Surum));
        Ok(())
    }

    /// Adı, açıklaması ve sağda anahtarı olan satır; `suruklenir` ise solunda tutamaç
    #[allow(clippy::too_many_arguments)]
    fn ayar_satiri(&mut self, s: &Sahne, h: Hedef, (x, y, w, yuk): Kutu, (ad, aciklama): (&str, &str), acik: bool, suruklenir: bool, cizgi: bool) -> Result<()> {
        let suruk = s.suruklenen_ayar == Some(h);
        let k = (x - 10.0, y + 1.0, w + 20.0, yuk - 2.0);
        let mx = if suruklenir { x + 16.0 } else { x };
        unsafe {
            if cizgi { self.hap((mx, y - 0.5, x + w - mx, 1.0), METIN, 0.08) }
            self.kutu(k, 9.0, soluk(METIN, if suruk { 0.14 } else { 0.07 * s.isik(h) }));
            if suruk { self.c.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(k), radiusX: 9.0, radiusY: 9.0 }, self.renkle(VURGU, 0.8), 1.2, None) }
            if suruklenir { self.tutamac(x, y + yuk / 2.0, if suruk || s.isik(h) > 0.3 { METIN } else { METIN_2 }) }
        }
        let c = if acik { METIN } else { METIN_2 };
        // Yüksek satırda açıklama adın altında, alçakta sağında
        if yuk >= AYAR_SATIR {
            self.yazi(ad, (mx, y + 4.0, w - 60.0, 19.0), 13.0, 600, Hiza::Sol, false, c)?;
            self.yazi(aciklama, (mx, y + 22.0, w - 60.0, 17.0), 11.5, 400, Hiza::Sol, false, METIN_2)?;
        } else {
            self.yazi(ad, (mx, y, 130.0, yuk - 1.0), 13.0, 500, Hiza::Sol, false, c)?;
            if !aciklama.is_empty() { self.yazi(aciklama, (mx + 130.0, y, x + w - 46.0 - mx - 130.0, yuk - 1.0), 11.5, 400, Hiza::Sag, false, METIN_2)? }
        }
        unsafe {
            let a = (x + w - 34.0, y + (yuk - 19.0) / 2.0, 34.0, 19.0);
            self.hap(a, if acik { VURGU } else { PASIF }, 1.0);
            self.hap((if acik { a.0 + 17.0 } else { a.0 + 2.0 }, a.1 + 2.0, 15.0, 15.0), METIN, 1.0);
        }
        self.hedefler.push(((k.0, y, k.2, yuk), h));
        Ok(())
    }

    /// Solda adı, sağda yan yana seçenekleri olan satır
    fn secim_satiri(&mut self, s: &Sahne, (x, y, w): (f32, f32, f32), ad: &str, ogeler: &[(&str, Hedef, bool)]) -> Result<()> {
        const TW: f32 = 340.0;
        const TH: f32 = 28.0;
        self.yazi(ad, (x, y, w - TW - 8.0, TH - 1.0), 13.0, 500, Hiza::Sol, false, METIN)?;
        let tx = x + w - TW;
        unsafe { self.kutu((tx, y, TW, TH), 9.0, IZ) }
        let sw = (TW - 4.0) / ogeler.len() as f32;
        for (i, &(ad, h, secili)) in ogeler.iter().enumerate() {
            let k = (tx + 3.0 + i as f32 * sw, y + 2.0, sw - 2.0, TH - 4.0);
            unsafe { self.kutu(k, 7.0, if secili { VURGU } else { soluk(METIN, 0.08 * s.isik(h)) }) }
            self.yazi(ad, (k.0, k.1, k.2, k.3 - 1.0), 11.5, if secili { 600 } else { 500 }, Hiza::Orta, false, if secili { METIN } else { METIN_2 })?;
            self.hedefler.push((k, h));
        }
        Ok(())
    }

    /// Seçime uymayan satırlar hiç çizilmez
    fn widget_ayarlari(&mut self, s: &Sahne, x: f32, w: f32) -> Result<()> {
        let d = &s.duzen;
        self.secim_satiri(s, (x, AYAR_LISTE_Y, w), iki!("Nerede dursun?", "Position"), &YER_SECENEKLERI.map(|y| (y.ad(), Hedef::WidgetYer(y), d.yer == y)))?;
        if d.yer == Yer::Kapali {
            return self.yazi(iki!("Widget'lar kapalı. Açmak için yukarıdan Yanında ya da İçinde seç", "Widgets are off. Pick Beside or Inside above to turn them on"), (x, AYAR_LISTE_Y + 44.0, w, 20.0), 12.0, 400, Hiza::Sol, false, METIN_2);
        }
        let sinir = if d.yer == Yer::Yaninda { 3 } else { 2 };
        self.yazi(&iki!(format!("Neler görünsün? En çok {sinir} tanesi sığar, üsttekiler önce gelir"), format!("What to show. Up to {sinir} fit, the ones on top come first")), (x, WIDGET_LISTE_Y - 22.0, w, 20.0), 12.0, 500, Hiza::Sol, false, METIN_2)?;
        let gorunen = d.gorunen();
        for (i, &(wt, acik)) in d.widgetler.iter().enumerate() {
            let not = if acik && !gorunen.contains(&wt) { iki!("Yer kalmadı. Yukarı sürükle", "No room. Drag it up") } else { wt.aciklama() };
            self.ayar_satiri(s, Hedef::WidgetAyar(wt), (x, WIDGET_LISTE_Y + i as f32 * WIDGET_SATIR, w, WIDGET_SATIR), (wt.ad(), not), acik, true, false)?;
        }
        Ok(())
    }

    /// Seçime uymayan satırlar hiç çizilmez
    fn widget_gorunumu(&mut self, s: &Sahne, x: f32, w: f32) -> Result<()> {
        let d = &s.duzen;
        if d.yer == Yer::Kapali {
            return self.yazi(iki!("Widget'lar kapalı. Widget'lar bölümünden Yanında ya da İçinde seç", "Widgets are off. Pick Beside or Inside in the Widgets section"), (x, AYAR_LISTE_Y, w, 20.0), 12.0, 400, Hiza::Sol, false, METIN_2);
        }
        let mut satirlar: Vec<(&str, &[Secim])> = Vec::new();
        if d.yer == Yer::Yaninda {
            satirlar.push((iki!("Hangi tarafta?", "Side"), &[Secim::Taraf(Taraf::Sol), Secim::Taraf(Taraf::Sag)]));
            satirlar.push((iki!("Şekli", "Shape"), &[Secim::Bicim(Bicim::Hap), Secim::Bicim(Bicim::Centik)]));
        }
        satirlar.push((iki!("Ne gösterilsin?", "Show"), &[Secim::Goster(Goster::Ikisi), Secim::Goster(Goster::Simge), Secim::Goster(Goster::Yazi)]));
        satirlar.push((iki!("Renk", "Color"), &[Secim::Sade(false), Secim::Sade(true)]));
        for (i, (ad, r)) in satirlar.into_iter().enumerate() { self.secimler(s, (x, AYAR_LISTE_Y + i as f32 * 38.0, w), ad, r)? }
        Ok(())
    }

    fn secimler(&mut self, s: &Sahne, k: (f32, f32, f32), ad: &str, r: &[Secim]) -> Result<()> {
        let ogeler: Vec<_> = r.iter().map(|&o| (o.ad(), Hedef::WidgetSec(o), s.duzen.secili(o))).collect();
        self.secim_satiri(s, k, ad, &ogeler)
    }

    fn yapay_zeka_ayarlari(&mut self, s: &Sahne, x: f32, w: f32) -> Result<()> {
        for (sira, &(i, acik)) in s.duzen.yapayzeka.iter().enumerate() {
            self.ayar_satiri(s, Hedef::KotaAyar(i), (x, AYAR_LISTE_Y + sira as f32 * AYAR_SATIR, w, AYAR_SATIR), (ce(ADLAR[i]), ce(KOTA_NOTLARI[i])), acik, true, sira > 0)?;
        }
        let y = AYAR_LISTE_Y + SAYI as f32 * AYAR_SATIR + 14.0;
        self.secimler(s, (x, y, w), iki!("Yüzde neyi göstersin?", "Percentage shows"), &[Secim::Kalan(true), Secim::Kalan(false)])?;
        let acik = s.duzen.acik_servisler();
        if acik.is_empty() { return Ok(()) }
        let r: Vec<Secim> = std::iter::once(Secim::Servis(None)).chain(acik.into_iter().map(|i| Secim::Servis(Some(i)))).collect();
        self.secimler(s, (x, y + 38.0, w), iki!("Widget'ta hangileri?", "Shown in the widget"), &r)
    }

    /// Solda göstergeler ile çubuklar, sağda iki sütun düğme
    fn sistem_ayarlari(&mut self, s: &Sahne, x: f32) -> Result<()> {
        let adim = SISTEM_SUTUN + SISTEM_SUTUN_ARA;
        for (sx, y, baslik) in [(x, SISTEM_LISTE_Y, iki!("Göstergeler", "Gauges")), (x, CUBUK_LISTE_Y, iki!("Çubuklar", "Sliders")), (x + adim, SISTEM_LISTE_Y, iki!("Düğmeler", "Buttons"))] {
            self.yazi(baslik, (sx, y - 24.0, SISTEM_SUTUN, 20.0), 12.0, 600, Hiza::Sol, false, METIN)?;
        }
        let satirlar = s.duzen.olculer.iter().enumerate().map(|(n, &(i, a))| (SistemOge::Olcu(i), OLCULER[i], a, x, SISTEM_LISTE_Y, n))
            .chain(s.duzen.cubuklar.iter().enumerate().map(|(n, &(i, a))| (SistemOge::Cubuk(i), CUBUKLAR[i].1, a, x, CUBUK_LISTE_Y, n)))
            .chain(s.duzen.dugmeler.iter().enumerate().map(|(n, &(i, a))| (SistemOge::Dugme(i), DUGMELER[i].1, a, x + adim * (1 + n / DUGME_SUTUNU) as f32, SISTEM_LISTE_Y, n % DUGME_SUTUNU)));
        for (oge, ad, acik, sx, y, n) in satirlar {
            self.ayar_satiri(s, Hedef::SistemOge(oge), (sx, y + n as f32 * WIDGET_SATIR, SISTEM_SUTUN, WIDGET_SATIR), (ce(ad), ""), acik, true, false)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn sistem_yerlesimi() {
        let mut d = Duzen::default();
        let y = SistemYeri::yeni(&d, true);
        assert!(y.w <= ANA_W && y.h <= AYAR_H, "pencereye sığmalı: {} {}", y.w, y.h);
        // Her öğenin ortası kendi sırasını verir
        for i in 0..5 { assert_eq!(y.sira(SistemOge::Olcu(0), (y.olcu(i) + y.adim / 2.0, 0.0)), i) }
        for i in 0..2 { assert_eq!(y.sira(SistemOge::Cubuk(0), (0.0, y.cubuk_y + i as f32 * CUBUK_ADIM + CUBUK_H / 2.0)), i) }
        for i in 0..DUGME_SAYISI {
            let k = y.dugme(i);
            assert_eq!(y.sira(SistemOge::Dugme(0), (k.0 + DENETIM_W / 2.0, k.1 + 20.0)), i);
        }
        assert_eq!(y.sira(SistemOge::Dugme(0), (-50.0, -50.0)), 0);
        assert!(y.sira(SistemOge::Dugme(0), (9999.0, 9999.0)) >= DUGME_SAYISI - 1);
        d.olculer.iter_mut().chain(&mut d.dugmeler).chain(&mut d.cubuklar).for_each(|x| x.1 = false);
        assert_eq!((SistemYeri::yeni(&d, false).w, SistemYeri::yeni(&d, false).h), (SISTEM_EN_AZ, ACIK_H));
        assert_eq!(SistemYeri::yeni(&d, true).w, y.w, "düzenlerken gizliler de görünür");
        // Kaç düğme kalırsa kalsın hepsi gövdenin içinde
        for n in 1..=DUGME_SAYISI {
            for cubuk in [false, true] {
                d.dugmeler.iter_mut().enumerate().for_each(|(i, x)| x.1 = i < n);
                d.cubuklar.iter_mut().for_each(|x| x.1 = cubuk);
                let y = SistemYeri::yeni(&d, false);
                for i in 0..n {
                    let k = y.dugme(i);
                    assert!(k.0 >= KOTA_KENAR && k.0 + DENETIM_W <= y.w - SISTEM_SAG + 0.01 && k.1 >= UST - 6.01 && k.1 + 56.0 <= y.h - 16.0, "{n} {i}");
                }
            }
        }
    }
}
