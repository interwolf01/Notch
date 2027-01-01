//! Argus şeridi ve Sistem sayfasının ortak çizimleri.
use super::*;

fn hiz(v: Option<f64>) -> String {
    v.map_or("–".into(), |mut n| {
        let mut i = 0;
        while n >= 1000. && i < 2 {
            n /= 1024.;
            i += 1
        }
        format!("{n:.0}{}", ["K", "M", "G"][i])
    })
}
fn yuzde(v: Option<f64>) -> String {
    v.map_or("–".into(), |n| format!("{n:.0}%"))
}

impl Cizer {
    pub(super) fn iz(&self, s: &Sahne, i: usize, (x, y, w, h): Kutu, renk: u32) -> Result<()> {
        let iz = &s.argus.iz;
        if iz.len() < 2 {
            return Ok(());
        }
        let max = if i < 3 {
            100.
        } else {
            iz.iter().filter_map(|v| v[i]).fold(1., f64::max)
        };
        let noktalar: Vec<_> = iz
            .iter()
            .enumerate()
            .filter_map(|(j, v)| {
                let a = (v[i]? / max).clamp(0., 1.) as f32;
                Some(nokta(
                    x + j as f32 * w / (iz.len() - 1) as f32,
                    y + h - h * a,
                ))
            })
            .collect();
        if noktalar.len() < 2 {
            return Ok(());
        }
        unsafe {
            for dolu in [true, false] {
                let p = self.fab.CreatePathGeometry()?;
                let f = p.Open()?;
                f.BeginFigure(
                    noktalar[0],
                    if dolu {
                        D2D1_FIGURE_BEGIN_FILLED
                    } else {
                        D2D1_FIGURE_BEGIN_HOLLOW
                    },
                );
                // Yatay teğetli eğri: sivri köşe kalmaz, ölçülen değerin dışına taşmaz
                for n in noktalar.windows(2) {
                    let orta = (n[0].x + n[1].x) / 2.;
                    f.AddBezier(&D2D1_BEZIER_SEGMENT { point1: nokta(orta, n[0].y), point2: nokta(orta, n[1].y), point3: n[1] })
                }
                if dolu {
                    f.AddLine(nokta(x + w, y + h));
                    f.AddLine(nokta(x, y + h));
                }
                f.EndFigure(if dolu {
                    D2D1_FIGURE_END_CLOSED
                } else {
                    D2D1_FIGURE_END_OPEN
                });
                f.Close()?;
                if dolu {
                    self.c.FillGeometry(&p, self.renkle(renk, 0.18), None)
                } else {
                    self.c.DrawGeometry(&p, self.renkle(renk, 1.), 1.35, None)
                }
            }
        }
        Ok(())
    }
    /// Çentikle aynı siyah ve kenar çizgisi: koyu pencerenin üstünde de seçilir
    fn iz_zemin(&self, k: Kutu, r: f32, g: f32) {
        let (x, y, w, h) = k;
        let cerceve = D2D1_ROUNDED_RECT { rect: dikdortgen((x + 0.5, y + 0.5, w - 1., h - 1.)), radiusX: r - 0.5, radiusY: r - 0.5 };
        unsafe {
            self.kutu(k, r, soluk(ZEMIN, g));
            self.c.DrawRoundedRectangle(&cerceve, self.renkle(soluk(KENAR_CIZGISI, g), 1.), 1., None);
        }
    }
    pub(super) fn iz_seridi(&mut self, s: &Sahne, (x, y, w): (f32, f32, f32), zemin: bool, g: f32) -> Result<()> {
        let en = w / 4.;
        if zemin { self.iz_zemin((x, y, w, 29.), 12., g) }
        let k = &s.kart;
        if k.g > 0.004 {
            let c = karis(IZ_RENK[k.eski.as_ref().map_or(k.tur, |e| e.0)], IZ_RENK[k.tur], kis(k.ic));
            unsafe { self.kutu((x + en * k.yer + 1., y + 1., en - 2., 27.), 11., soluk(c, 0.15 * kis(k.g) * g)) }
        }
        for i in 0..4 {
            let a = x + en * i as f32;
            let c = soluk(if s.duzen.sade { METIN } else { IZ_RENK[i] }, g);
            if s.acik < 0.05 {
                self.hedefler.push((
                    (a, -bosluk(s.ayar), en, KAPALI.1 + bosluk(s.ayar)),
                    Hedef::Olcum(i),
                ))
            }
            if i < 3 {
                self.yazi(
                    ["CPU", "RAM", "GPU"][i],
                    (a + 7., y, en - 8., 16.),
                    10.5,
                    600,
                    Hiza::Sol,
                    false,
                    c,
                )?;
                self.yazi(
                    &yuzde(s.argus.an[i]),
                    (a + 30., y, en - 34., 16.),
                    11.,
                    700,
                    Hiza::Sag,
                    false,
                    soluk(METIN, g),
                )?;
                self.iz(s, i, (a + 6., y + 17., en - 12., 9.), c)?;
            } else {
                for j in 0..2 {
                    let b = y + 1. + j as f32 * 13.;
                    self.simge([0xE74B, 0xE74A][j], (a + 14., b + 6.5), 10., c)?;
                    self.yazi(
                        &hiz(s.argus.an[i + j]),
                        (a + 22., b, en - 33., 13.),
                        11.,
                        600,
                        Hiza::Sag,
                        false,
                        soluk(METIN, g),
                    )?;
                }
            }
        }
        Ok(())
    }
    pub(super) fn kart_hedefleri(&mut self, x: f32, w: f32) {
        self.hedefler.push(((x, KAPALI.1, w, IZ_BOY - KAPALI.1), Hedef::ArgusKart));
        self.hedefler.push(((x + 15., 334., w - 30., 29.), Hedef::ArgusAc));
    }
    /// Kartın tamamı; ölçüm değişirken eski içerik yana kayıp solar, ardından yenisi gelir (yazılar üst üste binmez)
    pub(super) fn iz_kart(&mut self, s: &Sahne, (x, w): (f32, f32)) -> Result<()> {
        let k = &s.kart;
        // Kart şeridin altındaymış gibi çizilir, yerine çizim sonunda taşınır
        self.kart_hedefleri(x, w);
        self.iz_zemin((x, 37., w, IZ_BOY - 37.), 16., 1.);
        let ic = kis(k.ic);
        if let Some((tur, veri)) = k.eski.as_ref().filter(|_| ic < 0.996) {
            let yon = if k.tur > *tur { -1. } else { 1. };
            self.iz_icerik(s, veri, *tur, (x + 12. * yon * ic, w), 1. - dilim(ic, 0., 0.45))?;
            return self.iz_icerik(s, &s.argus, k.tur, (x - 12. * yon * (1. - ic), w), dilim(ic, 0.4, 1.));
        }
        self.iz_icerik(s, &s.argus, k.tur, (x, w), 1.)
    }
    fn iz_icerik(&mut self, s: &Sahne, veri: &crate::argus::Veri, i: usize, (x, en): (f32, f32), g: f32) -> Result<()> {
        let (c, m1, m2) = (soluk(IZ_RENK[i], g), soluk(METIN, g), soluk(METIN_2, g));
        let (l, w) = (x + 15., en - 30.);
        self.simge([0xE950, 0xEEA0, 0xE7F4, 0xE968][i], (l + 7., 57.), 14., c)?;
        self.yazi(
            ce(crate::argus::AD[i]),
            (l + 21., 46., 100., 22.),
            14.,
            600,
            Hiza::Sol,
            false,
            m1,
        )?;
        let deger = if i == 3 {
            s.argus.an[3].map_or("–".into(), |v| format!("↓ {}", crate::argus::hiz(v)))
        } else {
            yuzde(s.argus.an[i])
        };
        self.yazi(
            &deger,
            (l, 69., 114., 36.),
            if i == 3 { 18. } else { 27. },
            600,
            Hiza::Sol,
            true,
            m1,
        )?;
        self.iz(s, i, (l + 116., 74., w - 116., 29.), c)?;
        if let Some((_, k)) = veri.ayrinti.as_ref().filter(|k| k.0 == i) {
            self.yazi(
                &k.model,
                (l + 103., 47., w - 103., 21.),
                11.,
                400,
                Hiza::Sag,
                false,
                m2,
            )?;
            for (j, (ad, v)) in k.bilgi.iter().enumerate() {
                let a = l + (w + 6.) / 3. * j as f32;
                self.yazi(
                    ad,
                    (a, 109., w / 3., 16.),
                    11.,
                    400,
                    Hiza::Sol,
                    false,
                    m2,
                )?;
                self.yazi(v, (a, 125., w / 3., 18.), 12., 600, Hiza::Sol, false, m1)?;
            }
            unsafe { self.kutu((l, 150., w, 1.), 0., soluk(m1, 0.10)) }
            self.yazi(
                iki!("En yoğun", "Most active"),
                (l, 154., w, 20.),
                11.,
                500,
                Hiza::Sol,
                false,
                m2,
            )?;
            self.yazi(
                ce(crate::argus::AD[i]),
                (l, 154., w, 20.),
                11.,
                500,
                Hiza::Sag,
                false,
                m2,
            )?;
            if k.satirlar.is_empty() {
                self.yazi(
                    iki!("Uygulama verisi yok", "No app data"),
                    (l, 212., w, 24.),
                    12.,
                    400,
                    Hiza::Orta,
                    false,
                    m2,
                )?;
            }
            for (j, r) in k.satirlar.iter().enumerate() {
                let y = 175. + j as f32 * 27.;
                if let Some(im) = &r.simge {
                    self.resim(im, (l, y + 2., 15., 15.), 3., g)?
                } else {
                    self.simge(0xECAA, (l + 7., y + 10.), 13., m2)?
                }
                self.yazi(
                    &r.ad,
                    (l + 21., y, w - 105., 19.),
                    12.,
                    500,
                    Hiza::Sol,
                    false,
                    m1,
                )?;
                self.yazi(
                    &r.deger,
                    (l + w - 83., y, 83., 19.),
                    12.,
                    600,
                    Hiza::Sag,
                    false,
                    m1,
                )?;
                unsafe {
                    self.kutu((l + 21., y + 20., w - 21., 2.5), 1., soluk(m1, 0.1));
                    self.kutu((l + 21., y + 20., (w - 21.) * r.oran, 2.5), 1., c);
                }
            }
            if let Some((a, b)) = &k.kalan {
                self.yazi(
                    a,
                    (l + 21., 310., 150., 18.),
                    11.,
                    400,
                    Hiza::Sol,
                    false,
                    m2,
                )?;
                self.yazi(b, (l, 310., w, 18.), 11., 400, Hiza::Sag, false, m2)?;
            }
        } else {
            self.yazi(
                if veri.hata {
                    iki!("Argus’a ulaşılamadı", "Could not reach Argus")
                } else {
                    iki!("Ölçümler alınıyor…", "Reading sensors…")
                },
                (l, 193., w, 24.),
                13.,
                500,
                Hiza::Orta,
                false,
                soluk(m2, g * 2. - 1.),
            )?;
        }
        let buton = (l, 334., w, 29.);
        unsafe { self.kutu(buton, 8., soluk(c, 0.12 + 0.10 * s.isik(Hedef::ArgusAc))) }
        self.yazi(iki!("Argus’u aç", "Open Argus"), buton, 13., 600, Hiza::Orta, false, c)
    }
}
