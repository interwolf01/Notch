//! Aramanın çizimi.

use super::*;
use crate::arama::{Simge, GIRIS_H, SIMGE, PAY as LISTE_PAY, SATIR_H, W};

const METIN_SOL: f32 = KENAR + SIMGE + 14.0;
const PUNTO: f32 = 19.0;

impl Cizer {
    pub(super) fn arama(&mut self, s: &Sahne) -> Result<()> {
        let (a, giris) = (&s.arama, W - METIN_SOL - KENAR);
        self.simge(0xE721, (KENAR + SIMGE / 2.0, GIRIS_H / 2.0), 18.0, METIN_2)?;
        if a.sorgu.is_empty() {
            self.yazi(iki!("Uygulama, dosya, ayar ara veya hesap yaz", "Search apps, files and settings, or type a sum"), (METIN_SOL + 5.0, 0.0, giris, GIRIS_H), PUNTO, 400, Hiza::Sol, false, METIN_2)?;
        }
        unsafe {
            let f = self.olc_bicim(PUNTO, 400)?;
            let u: Vec<u16> = a.sorgu.encode_utf16().collect();
            let d = self.dw.CreateTextLayout(&u, &f, 1e5, GIRIS_H)?;
            let (mut x, mut y, mut m) = (0.0, 0.0, Default::default());
            d.HitTestTextPosition(a.sorgu[..a.imlec].encode_utf16().count() as u32, false, &mut x, &mut y, &mut m)?;
            // Uzun yazıda imleç hep görünür
            let sol = METIN_SOL - (x - giris + 2.0).max(0.0);
            self.c.PushAxisAlignedClip(&dikdortgen((METIN_SOL - 1.0, 0.0, giris + 2.0, GIRIS_H)), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            if a.hepsi_secili {
                let mut o = DWRITE_TEXT_METRICS::default();
                d.GetMetrics(&mut o)?;
                self.c.FillRectangle(&dikdortgen((sol, 17.0, o.widthIncludingTrailingWhitespace, 26.0)), self.renkle(VURGU, 0.45));
            }
            self.c.DrawTextLayout(nokta(sol, 0.0), &d, self.renkle(METIN, 1.0), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
            self.c.FillRectangle(&dikdortgen((sol + x, 18.0, 2.0, 24.0)), self.renkle(VURGU, 1.0));
            self.c.PopAxisAlignedClip();
        }
        if a.sorgu.trim().is_empty() || a.satirlar.is_empty() && !a.hazir { return Ok(()) }

        unsafe { self.c.FillRectangle(&dikdortgen((KENAR, GIRIS_H, W - 2.0 * KENAR, 1.0)), self.renkle(KENAR_CIZGISI, 1.0)) }
        let ust = GIRIS_H + LISTE_PAY;
        if a.satirlar.is_empty() {
            let m = if a.taraniyor { iki!("Dosyalar taranıyor, birazdan burada olur", "Indexing your files, ready in a moment") } else { iki!("Sonuç yok", "No results") };
            return self.yazi(m, (METIN_SOL, ust, giris, SATIR_H), 14.0, 400, Hiza::Sol, false, METIN_2);
        }
        unsafe { self.kutu((12.0, ust + a.secili * SATIR_H + 1.0, W - 24.0, SATIR_H - 2.0), 10.0, soluk(METIN, 0.14)) }
        for (i, (ad, alt, simge)) in a.satirlar.iter().enumerate() {
            let y = ust + i as f32 * SATIR_H;
            // Satır, gövde ona ulaştıkça belirir
            let g = kis((s.h - LISTE_PAY - y) / SATIR_H);
            if g < 0.01 { break }
            let secili = if a.ipucu.is_empty() || i != a.secili.round() as usize { 0.0 } else { dilim(1.0 - (a.secili - i as f32).abs(), 0.5, 1.0) };
            match simge {
                Simge::Resim(r) => {
                    // Açık duran pencerede tam piksele oturur: piksel piksel çizilir, bulanıklaşmaz
                    let tam = |bas: f32, x: f32| ((bas + x) * self.olcek).round() / self.olcek - bas;
                    let (x, y, n) = (tam((pencere_boyu().0 - W) / 2.0, KENAR), tam(bosluk(s.ayar), y + (SATIR_H - SIMGE) / 2.0), r.n as f32 / self.olcek);
                    self.resim(r, (x, y, n, n), 0.0, g)?
                }
                Simge::Glif(kod) => self.simge(*kod, (KENAR + SIMGE / 2.0, y + SATIR_H / 2.0), 19.0, soluk(METIN, g))?,
                Simge::Bos => {}
            }
            let n = (self.olc(alt, 12.0, 400) + 2.0).min(230.0);
            self.yazi(ad, (METIN_SOL, y - 8.0 * secili, giris - n - 16.0, SATIR_H), 14.0, 600, Hiza::Sol, false, soluk(METIN, g))?;
            if secili > 0.01 { self.yazi(a.ipucu, (METIN_SOL, y + 22.0, giris - n - 16.0, 16.0), 11.0, 400, Hiza::Sol, false, soluk(METIN_2, g * secili))? }
            self.yazi(alt, (W - KENAR - n, y, n, SATIR_H), 12.0, 400, Hiza::Sag, false, soluk(METIN_2, g))?;
            self.hedefler.push(((12.0, y, W - 24.0, SATIR_H), Hedef::Sonuc(i)));
        }
        Ok(())
    }
}
