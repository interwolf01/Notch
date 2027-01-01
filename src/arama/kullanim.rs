//! Hangi öğe ne sıklıkta açılıyor: çok açılan üste çıkar. Yalnız açılan öğe `arama.txt`ye yazılır, yazılan sorgu yazılmaz.

use super::dizin::{katla, Is};
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

const DOSYA: &str = "arama.txt";
const EN_COK: usize = 300;
/// Bu kadar günde bir açılışın değeri yarıya iner: bırakılan alışkanlık geri düşer
const YARI_GUN: f32 = 30.0;
/// En yüksek ek puan. Sık açılan, kelime başı tutunca açılmamış her şeyi geçer; adın ortası tutunca geçemez
const EN_COK_EK: f32 = 60.0;

#[derive(Default, Clone)]
pub struct Kullanim {
    /// Anahtar -> (o günkü değer, gün)
    liste: HashMap<String, (f32, u32)>,
    /// Açılmış dosyaların katlanmış adları: yolu yalnız bunlar için kurulur
    adlar: HashSet<String>,
    kalici: bool,
}

fn bugun() -> u32 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| (t.as_secs() / 86_400) as u32) }

fn anahtar(i: &Is) -> Option<String> {
    let a = match i {
        Is::Uygulama(k) => format!("u:{k}"),
        Is::Dosya(y, _) => format!("d:{}", y.to_str()?),
        Is::Ayar(a) => format!("a:{a}"),
        Is::Hesap(_) => return None,
    };
    (!a.contains(char::is_control)).then_some(a)
}

fn degeri((puan, gun): (f32, u32), bugun: u32) -> f32 { puan * 0.5f32.powf(bugun.saturating_sub(gun) as f32 / YARI_GUN) }

impl Kullanim {
    pub fn yukle() -> Self {
        Self { kalici: true, ..Self::coz(&crate::ayar::oku(DOSYA)) }
    }

    fn coz(m: &str) -> Self {
        let mut k = Self::default();
        for s in m.lines() {
            let mut p = s.splitn(3, '\t');
            let (Some(Ok(puan)), Some(Ok(gun)), Some(a)) = (p.next().map(str::parse::<f32>), p.next().map(str::parse), p.next()) else { continue };
            if puan.is_finite() && puan > 0.0 { k.liste.insert(a.into(), (puan, gun)); }
        }
        k.adlari_kur();
        k
    }

    fn metin(&self) -> String { self.liste.iter().map(|(a, (p, g))| format!("{p:.3}\t{g}\t{a}\n")).collect() }

    fn adlari_kur(&mut self) {
        self.adlar = self.liste.keys().filter_map(|a| a.strip_prefix("d:")).filter_map(|y| y.rsplit('\\').next()).map(katla).collect();
    }

    pub fn acildi(&mut self, i: &Is) { self.acildi_gunde(i, bugun()) }

    fn acildi_gunde(&mut self, i: &Is, gun: u32) {
        let Some(a) = anahtar(i) else { return };
        let k = self.liste.entry(a).or_insert((0.0, gun));
        *k = (degeri(*k, gun) + 1.0, gun);
        if self.liste.len() > EN_COK {
            // Yeni açılan en az 1 eder, en zayıf o değildir
            let zayif = self.liste.iter().min_by(|a, b| degeri(*a.1, gun).total_cmp(&degeri(*b.1, gun))).map(|x| x.0.clone());
            if let Some(z) = zayif { self.liste.remove(&z); }
        }
        self.adlari_kur();
        if self.kalici { crate::ayar::yaz(DOSYA, &self.metin()) }
    }

    /// Sıralamaya eklenecek puan; hiç açılmamışsa 0
    pub fn ek(&self, i: &Is) -> i32 { self.ek_gunde(i, bugun()) }

    fn ek_gunde(&self, i: &Is, gun: u32) -> i32 {
        let d = anahtar(i).and_then(|a| self.liste.get(&a)).map_or(0.0, |k| degeri(*k, gun));
        (EN_COK_EK * d / (d + 2.0)).round() as i32
    }

    pub fn dosya_adi_var(&self, katli: &str) -> bool { self.adlar.contains(katli) }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn sik_acilan_yukselir_birakilan_duser() {
        let (mut k, x, y) = (Kullanim::default(), Is::Uygulama("x".into()), Is::Uygulama("y".into()));
        assert_eq!(k.ek_gunde(&x, 100), 0);
        for _ in 0..5 { k.acildi_gunde(&x, 100) }
        k.acildi_gunde(&y, 100);
        assert!(k.ek_gunde(&x, 100) > k.ek_gunde(&y, 100) && k.ek_gunde(&y, 100) > 0);
        // Aylar sonra yeni alışkanlık eskisini geçer
        for _ in 0..3 { k.acildi_gunde(&y, 220) }
        assert!(k.ek_gunde(&y, 220) > k.ek_gunde(&x, 220));
        for _ in 0..1000 { k.acildi_gunde(&x, 220) }
        assert!(k.ek_gunde(&x, 220) <= EN_COK_EK as i32);
        k.acildi_gunde(&Is::Hesap("5".into()), 220);
        assert_eq!(k.liste.len(), 2);
    }

    #[test]
    fn kayit_geri_okunur_bozuk_satir_atlanir() {
        let mut k = Kullanim::default();
        let d = Is::Dosya("C:\\Işık\\Rapor son.txt".into(), false);
        k.acildi_gunde(&d, 100);
        let o = Kullanim::coz(&(k.metin() + "bozuk\nNaN\t1\tu:a\n1\tx\tu:b\n"));
        assert_eq!((o.liste.len(), o.ek_gunde(&d, 100)), (1, k.ek_gunde(&d, 100)));
        assert!(o.dosya_adi_var("rapor son.txt"));
        for i in 0..EN_COK + 20 { k.acildi_gunde(&Is::Uygulama(i.to_string()), 200) }
        assert_eq!(k.liste.len(), EN_COK);
    }
}
