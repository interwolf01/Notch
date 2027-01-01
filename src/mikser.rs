//! Ana sayfadaki ses listesi: ses çıkaran eklenir, susan bir süre sonra yumuşakça çıkar. Ses aygıtına dokunmaz.

use crate::sistem::{Kanal, ANA_SES, SISTEM_SESI};
use crate::tema::{SES_KALIR, SES_DOKUNULAN_KALIR, YUMUSAK};
use crate::yay::Yay;
use std::time::Instant;

pub struct Satir {
    pub k: Kanal,
    /// 0 yok, 1 yerinde; yüksekliği ve saydamlığı birlikte değişir
    pub gor: Yay,
    /// Bu ana kadar sussa da listede durur
    kalir: Instant,
}

#[derive(Default)]
pub struct Mikser(pub Vec<Satir>);

impl Mikser {
    /// `ustunde`: fare listedeyken satır kaybolmaz, yeni gelen de araya girmez. `aninda`: Notch yeni açılıyor, satırlar hazır gelir.
    pub fn yenile(&mut self, okunan: Vec<Kanal>, simdi: Instant, ustunde: bool, aninda: bool) {
        if aninda { self.0.retain(|s| s.kalir > simdi) }
        for s in &mut self.0 {
            s.k.calan = false;
        }
        for k in okunan {
            let (id, calan) = (k.id, k.calan);
            if let Some(s) = self.0.iter_mut().find(|s| s.k.id == id) {
                s.k = k;
                if calan { s.kalir = s.kalir.max(simdi + SES_KALIR) }
            } else if calan {
                let sistem = self.0.iter().position(|s| s.k.id == SISTEM_SESI).unwrap_or(self.0.len());
                let yer = match id {
                    ANA_SES => 0,
                    SISTEM_SESI => self.0.len(),
                    _ if ustunde || aninda => sistem,
                    _ => 1.min(self.0.len()),
                };
                self.0.insert(yer, Satir { k, gor: Yay::yeni((aninda || id == ANA_SES) as u8 as f32), kalir: simdi + SES_KALIR });
            }
        }
        for s in &mut self.0 {
            let kal = s.k.id == ANA_SES || s.kalir > simdi || ustunde && s.gor.hedef > 0.0;
            s.gor.git(kal as u8 as f32, YUMUSAK);
        }
    }
    /// Kullanıcının ayarladığı satır, geri açabilsin diye daha uzun kalır
    pub fn dokunuldu(&mut self, id: u32, simdi: Instant) -> Option<&mut Kanal> {
        let s = self.0.iter_mut().find(|s| s.k.id == id)?;
        s.kalir = s.kalir.max(simdi + SES_DOKUNULAN_KALIR);
        Some(&mut s.k)
    }
    /// Çıkmakta olmayan uygulama satırları
    pub fn uygulama(&self) -> usize {
        self.0.iter().filter(|s| s.k.id != ANA_SES && s.gor.hedef > 0.0).count()
    }
}

/// Bir tekerlek dişi 2 puandır. Dokunmatik yüzeyin küçük farkları tam puan olana dek birikir.
pub fn teker_puani(birikim: &mut f32, t: f32) -> i32 {
    // Yön değişince eski yönde birikeni bekletme
    if *birikim * t < 0.0 { *birikim = 0.0 }
    *birikim += t * 2.0;
    let n = (*birikim + 0.001 * birikim.signum()).trunc();
    *birikim -= n;
    n as i32
}

#[cfg(test)]
mod testler {
    use super::*;
    use std::time::Duration;

    fn k(id: u32, calan: bool) -> Kanal {
        Kanal { id, ad: id.to_string(), duzey: 0.5, sessiz: false, calan, simge: None, gor: 1.0 }
    }
    fn sira(m: &Mikser) -> Vec<u32> { m.0.iter().map(|s| s.k.id).collect() }
    fn otur(m: &mut Mikser) {
        for s in &mut m.0 { s.gor.otur() }
        m.0.retain(|s| s.gor.hedef > 0.0);
    }

    #[test]
    fn calan_gelir_susan_gider_sira_ziplamaz() {
        let (mut m, t) = (Mikser::default(), Instant::now());
        let sn = |x| t + Duration::from_millis(x);
        m.yenile(vec![k(0, true), k(2, true), k(3, false), k(1, true)], t, false, true);
        assert_eq!(sira(&m), [0, 2, 1]);
        // Yeni gelen üste, sistem sesleri hep altta
        m.yenile(vec![k(0, true), k(2, false), k(3, true), k(1, true)], sn(1000), false, false);
        assert_eq!(sira(&m), [0, 3, 2, 1]);
        // Kısa sessizlikte satır durur, yeniden çalınca yeri değişmez
        m.yenile(vec![k(0, true), k(2, true), k(3, false), k(1, true)], sn(3900), false, false);
        otur(&mut m);
        assert_eq!(sira(&m), [0, 3, 2, 1]);
        // Susan, fare üstündeyken kalır; çekilince gider
        m.yenile(vec![k(0, true), k(2, true), k(3, false)], sn(9000), true, false);
        otur(&mut m);
        assert_eq!(sira(&m), [0, 3, 2, 1]);
        m.yenile(vec![k(0, true), k(2, true), k(3, false)], sn(9100), false, false);
        otur(&mut m);
        assert_eq!(sira(&m), [0, 2]);
        // Fare üstündeyken gelen araya girmez
        m.yenile(vec![k(0, true), k(2, true), k(4, true)], sn(9200), true, false);
        assert_eq!(sira(&m), [0, 2, 4]);
    }
    #[test]
    fn dokunulan_daha_uzun_kalir() {
        let (mut m, t) = (Mikser::default(), Instant::now());
        m.yenile(vec![k(0, true), k(2, true)], t, false, true);
        m.dokunuldu(2, t);
        m.yenile(vec![k(0, true), k(2, false)], t + SES_KALIR * 2, false, false);
        assert_eq!(m.uygulama(), 1);
        m.yenile(vec![k(0, true), k(2, false)], t + SES_DOKUNULAN_KALIR, false, false);
        assert_eq!(m.uygulama(), 0);
    }
    #[test]
    fn teker_iki_puan_ve_birikir() {
        let mut b = 0.0;
        assert_eq!([teker_puani(&mut b, 1.0), teker_puani(&mut b, -1.0)], [2, -2]);
        assert_eq!((0..10).map(|_| teker_puani(&mut b, 0.1)).sum::<i32>(), 2);
        assert_eq!(teker_puani(&mut b, 0.3), 0);
        assert_eq!(teker_puani(&mut b, -0.5), -1);
    }
}
