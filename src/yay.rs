//! Yay hareketi: hedef yarı yolda değişse de hız korunur, geçiş kopmaz.

#[derive(Clone, Copy)]
pub struct Yay {
    pub x: f32,
    pub hedef: f32,
    hiz: f32,
    ayar: (f32, f32),
}

impl Yay {
    pub fn yeni(x: f32) -> Self {
        Self { x, hedef: x, hiz: 0.0, ayar: crate::tema::YUMUSAK }
    }
    pub fn git(&mut self, hedef: f32, ayar: (f32, f32)) {
        (self.hedef, self.ayar) = (hedef, ayar);
    }
    pub fn otur(&mut self) {
        (self.x, self.hiz) = (self.hedef, 0.0);
    }
    /// 0-1 arası geçişi olduğu yerden, hızıyla birlikte ters yöne okur
    pub fn cevir(&mut self) {
        (self.x, self.hiz) = (1.0 - self.x, -self.hiz);
    }
    /// Hâlâ hareket ediyorsa true. `esik`: gözle görülmeyen fark
    pub fn ilerle(&mut self, dt: f32, esik: f32) -> bool {
        let w = std::f32::consts::TAU / self.ayar.0;
        // Küçük adımlar: kare gecikse de yay patlamaz
        let n = (dt / 0.002).ceil().max(1.0);
        for _ in 0..n as u32 {
            let ivme = -w * w * (self.x - self.hedef) - 2.0 * self.ayar.1 * w * self.hiz;
            self.hiz += ivme * dt / n;
            self.x += self.hiz * dt / n;
        }
        if (self.x - self.hedef).abs() < esik && self.hiz.abs() < esik * 10.0 {
            self.otur();
            return false;
        }
        true
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    #[test]
    fn yarida_donen_gecis_kopmaz() {
        let mut y = Yay::yeni(0.0);
        y.git(1.0, (0.36, 1.0));
        for _ in 0..6 { y.ilerle(0.016, 0.004); }
        let (x, hiz) = (y.x, y.hiz);
        assert!(x > 0.1 && x < 0.9 && hiz > 0.0);
        y.cevir();
        y.git(1.0, (0.36, 1.0));
        assert_eq!((y.x, y.hiz), (1.0 - x, -hiz));
        while y.ilerle(0.016, 0.004) {}
        assert_eq!(y.x, 1.0);
    }
    #[test]
    fn hedefe_varir_ve_durur() {
        for ayar in [crate::tema::AC, crate::tema::KAPA, crate::tema::AC_BOY, crate::tema::KAPA_EN] {
            for dt in [0.004, 0.0167, 0.1] {
                let mut y = Yay::yeni(0.0);
                y.git(100.0, ayar);
                let mut tepe = 0.0f32;
                let mut t = 0.0;
                while y.ilerle(dt, 0.05) {
                    tepe = tepe.max(y.x);
                    t += dt;
                    assert!(t < 2.0);
                }
                assert_eq!(y.x, 100.0);
                assert!(tepe < 104.0, "fazla sekti: {tepe}");
            }
        }
    }
}
