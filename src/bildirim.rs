//! Kalıcı bildirim sırası: Notch açıkken, gizliyken ya da başka kalıcı bildirim görünürken gelenleri tutar.

use crate::cizim::Bildirim;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const EN_COK: usize = 5;
const OMUR: Duration = Duration::from_secs(10 * 60);

/// Kaybolmaması gereken bildirimler; ses ve parlaklık gibi anlık olanlar sıraya girmez
pub fn kalici(b: &Bildirim) -> bool {
    matches!(b, Bildirim::SureDoldu | Bildirim::Indirme(_) | Bildirim::Ajan(..) | Bildirim::Zip(_) | Bildirim::Mesaj(_) | Bildirim::Surum(_))
}

#[derive(Default)]
pub struct Sira(VecDeque<(Bildirim, Instant)>);

impl Sira {
    pub fn ekle(&mut self, b: Bildirim, simdi: Instant) {
        if !kalici(&b) { return }
        self.0.retain(|(_, t)| simdi.saturating_duration_since(*t) <= OMUR);
        // Aynı kişinin yalnız son mesajı bekler
        if let Bildirim::Mesaj(y) = &b { self.0.retain(|(e, _)| !matches!(e, Bildirim::Mesaj(e) if e.ayni_kisi(y))) }
        while self.0.len() >= EN_COK { self.0.pop_front(); }
        self.0.push_back((b, simdi));
    }

    pub fn sonraki(&mut self, simdi: Instant) -> Option<Bildirim> {
        while let Some((b, t)) = self.0.pop_front() {
            if simdi.saturating_duration_since(t) <= OMUR { return Some(b) }
        }
        None
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn iki_oge_gelis_sirasiyla_cikar() {
        let (mut s, t) = (Sira::default(), Instant::now());
        s.ekle(Bildirim::SureDoldu, t);
        s.ekle(Bildirim::Ajan("Claude", "Notch".into()), t + Duration::from_secs(1));
        assert_eq!(s.sonraki(t + Duration::from_secs(2)), Some(Bildirim::SureDoldu));
        assert_eq!(s.sonraki(t + Duration::from_secs(3)), Some(Bildirim::Ajan("Claude", "Notch".into())));
        assert_eq!(s.sonraki(t + Duration::from_secs(4)), None);
    }

    #[test]
    fn altinci_oge_en_eskiyi_dusurur() {
        let (mut s, t) = (Sira::default(), Instant::now());
        for i in 1..=6 {
            s.ekle(Bildirim::Indirme(format!("dosya-{i}.zip")), t + Duration::from_secs(i));
        }
        let cikan: Vec<_> = (0..6).filter_map(|_| s.sonraki(t + Duration::from_secs(10))).collect();
        let beklenen: Vec<_> = (2..=6).map(|i| Bildirim::Indirme(format!("dosya-{i}.zip"))).collect();
        assert_eq!(cikan, beklenen);
    }

    #[test]
    fn ayni_kisinin_son_mesaji_kalir() {
        use crate::mesaj::{App, Mesaj, Yer};
        let m = |g: &str, metin: &str| Bildirim::Mesaj(Mesaj { app: App::Discord, gonderen: g.into(), metin: metin.into(), yer: Yer::Pencere(0), satir: 0 });
        let (mut s, t) = (Sira::default(), Instant::now());
        for b in [m("Ayşe", "bir"), m("Can", "selam"), m("Ayşe", "iki")] { s.ekle(b, t) }
        assert_eq!([s.sonraki(t), s.sonraki(t), s.sonraki(t)], [Some(m("Can", "selam")), Some(m("Ayşe", "iki")), None]);
    }

    #[test]
    fn on_bir_dakikalik_oge_cikmaz() {
        let (mut s, t) = (Sira::default(), Instant::now());
        s.ekle(Bildirim::Zip(Some(0)), t);
        assert_eq!(s.sonraki(t + Duration::from_secs(11 * 60)), None);

        // Eski öğe atılır, ardından gelen taze öğe çıkar
        s.ekle(Bildirim::SureDoldu, t);
        s.ekle(Bildirim::Zip(None), t + Duration::from_secs(9 * 60));
        assert_eq!(s.sonraki(t + Duration::from_secs(11 * 60)), Some(Bildirim::Zip(None)));
        assert_eq!(s.sonraki(t + Duration::from_secs(11 * 60)), None);
    }

    #[test]
    fn anlik_turler_siraya_girmez() {
        let (mut s, t) = (Sira::default(), Instant::now());
        for b in [
            Bildirim::Ses(0.5, false),
            Bildirim::Parlaklik(0.8),
            Bildirim::Pil(20, false),
            Bildirim::Aygit("Kulaklık".into()),
            Bildirim::Sarki,
        ] {
            s.ekle(b, t);
        }
        assert_eq!(s.sonraki(t), None);
    }
}
