//! Notlar ve yapılacaklar: `%APPDATA%\Notch\notlar.txt`, satır başına bir not ("- [ ] metin").

use crate::ayar;

#[derive(Clone, PartialEq, Debug)]
pub struct Not {
    pub metin: String,
    pub bitti: bool,
}

pub struct Notlar(pub Vec<Not>);

/// Yarım kalan not metni; yalnız bellekte tutulur
#[derive(Default)]
pub struct Taslak(String);

impl Taslak {
    pub fn birak(&mut self, metin: String) {
        self.0 = metin;
    }
    pub fn al(&mut self) -> String {
        std::mem::take(&mut self.0)
    }
    pub fn sil(&mut self) {
        self.0.clear();
    }
}

fn coz(m: &str) -> Vec<Not> {
    m.lines().filter_map(|s| {
        let (bitti, m) = match (s.strip_prefix("- [x] "), s.strip_prefix("- [ ] ")) { (Some(m), _) => (true, m), (_, Some(m)) => (false, m), _ => (false, s) };
        (!m.trim().is_empty()).then(|| Not { metin: m.trim().into(), bitti })
    }).collect()
}

impl Notlar {
    pub fn yukle() -> Self {
        Self(coz(&ayar::oku("notlar.txt")))
    }
    pub fn ekle(&mut self, m: &str) {
        let m = m.split_whitespace().collect::<Vec<_>>().join(" ");
        if m.is_empty() { return }
        self.0.insert(0, Not { metin: m, bitti: false });
        self.kaydet();
    }
    pub fn cevir(&mut self, i: usize) {
        if let Some(n) = self.0.get_mut(i) { n.bitti = !n.bitti }
        self.kaydet();
    }
    pub fn sil(&mut self, i: usize) {
        if i < self.0.len() { self.0.remove(i); }
        self.kaydet();
    }
    fn kaydet(&self) {
        ayar::yaz("notlar.txt", &self.metin());
    }
    fn metin(&self) -> String {
        self.0.iter().map(|n| format!("- [{}] {}\n", if n.bitti { 'x' } else { ' ' }, n.metin)).collect()
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    #[test]
    fn notlar_gidip_gelir() {
        let v = coz("- [ ] süt al\n- [x] kargo\n\nelle yazılmış\n");
        assert_eq!(v.iter().map(|n| (n.metin.as_str(), n.bitti)).collect::<Vec<_>>(), [("süt al", false), ("kargo", true), ("elle yazılmış", false)]);
        assert_eq!(coz(&Notlar(v.clone()).metin()), v);
    }
    #[test]
    fn taslak_saklar_ve_temizlenir() {
        let mut t = Taslak::default();
        assert_eq!(t.al(), "");
        t.birak("yarım not ".into());
        assert_eq!(t.al(), "yarım not ");
        assert_eq!(t.al(), "");
        t.birak("vazgeçilen".into());
        t.sil();
        assert_eq!(t.al(), "");
    }
}
