//! Dosya rafı: bırakılan dosyaların yolunu tutar. Dosyaların kendisine dokunmaz, kopyalamaz, silmez.

use crate::ayar;
use crate::medya::{kabuk_resmi, Resim};
use crate::sistem::Haber;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use windows::core::{implement, w, Result, HSTRING};
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Clone)]
pub struct Oge {
    pub yol: PathBuf,
    pub ad: String,
    pub resim: Option<Arc<Resim>>,
    /// Bayt; klasörde boş
    pub boy: Option<u64>,
}
/// Arka planda okunan küçük resim ve boyut
pub type Bilgi = (PathBuf, Option<Arc<Resim>>, Option<u64>);

pub struct Raf {
    pub ogeler: Vec<Oge>,
    kayit: Option<PathBuf>,
    gonder: Sender<Bilgi>,
    haber: Haber,
}

impl Raf {
    pub fn yeni(kayit: Option<PathBuf>, gonder: Sender<Bilgi>, haber: Haber) -> Self {
        let eski = kayit.as_deref().and_then(yeri).map_or_else(String::new, |(d, ad)| ayar::oku_klasorde(d, ad));
        let mut r = Self { ogeler: vec![], kayit: None, gonder, haber };
        r.ekle(eski.lines().map(PathBuf::from).collect());
        r.kayit = kayit;
        r
    }
    pub fn ekle(&mut self, yollar: Vec<PathBuf>) {
        let mut yeni: Vec<PathBuf> = vec![];
        for y in yollar {
            if y.is_absolute() && !yeni.contains(&y) && !self.ogeler.iter().any(|o| o.yol == y) { yeni.push(y) }
        }
        for y in yeni.iter().rev() {
            self.ogeler.insert(0, Oge { yol: y.clone(), ad: y.file_name().map_or_else(|| y.display().to_string(), |a| a.to_string_lossy().into_owned()), resim: None, boy: None });
        }
        self.kaydet();
        let (g, h) = (self.gonder.clone(), self.haber);
        // Küçük resim çıkarmak uzun sürebilir (video, ağ klasörü)
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            for y in yeni {
                let boy = std::fs::metadata(&y).ok().filter(|m| m.is_file()).map(|m| m.len());
                let resim = kabuk_resmi(&y.display().to_string(), 128, false).map(Arc::new);
                let _ = g.send((y, resim, boy));
                h.ver(0, 0);
            }
        });
    }
    /// Yalnızca listeden çıkarır
    pub fn cikar(&mut self, i: usize) {
        if i < self.ogeler.len() { self.ogeler.remove(i); }
        self.kaydet();
    }
    pub fn temizle(&mut self) {
        self.ogeler.clear();
        self.kaydet();
    }
    fn kaydet(&self) {
        let Some((d, ad)) = self.kayit.as_deref().and_then(yeri) else { return };
        ayar::yaz_klasorde(d, ad, &self.ogeler.iter().map(|o| o.yol.display().to_string()).collect::<Vec<_>>().join("\n"));
    }
}

fn yeri(k: &Path) -> Option<(&Path, &str)> {
    Some((k.parent()?, k.file_name()?.to_str()?))
}

/// Windows adresi (`ms-settings:`) ya da sistem programı; dosya yolu için `arama::dosyayi_ac`
pub fn ac(y: &Path) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(y), None, None, SW_SHOWNORMAL); }
}

/// Dosyayı sürükletir; bırakılana kadar döner. Yalnızca kopyalamaya izin var: asıl dosya yerinde kalır.
pub fn surukle(h: HWND, y: &Path) {
    unsafe {
        let o = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(y), None).and_then(|i| i.BindToHandler::<_, IDataObject>(None, &BHID_DataObject));
        if let Ok(o) = o { let _ = SHDoDragDrop(h, &o, None, DROPEFFECT_COPY); }
    }
}

pub enum Birakma {
    Girdi,
    Cikti,
    Birakildi(Vec<PathBuf>),
}

#[implement(IDropTarget)]
pub struct Hedef(pub fn(Birakma));

fn dosya_mi(o: Option<&IDataObject>) -> Option<Vec<PathBuf>> {
    let f = FORMATETC { cfFormat: CF_HDROP.0, dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32, ..Default::default() };
    unsafe {
        let mut m = o?.GetData(&f).ok()?;
        let h = HDROP(m.u.hGlobal.0);
        let v = (0..DragQueryFileW(h, u32::MAX, None)).map(|i| {
            let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
            let n = DragQueryFileW(h, i, Some(&mut b)) as usize;
            PathBuf::from(String::from_utf16_lossy(&b[..n]))
        }).collect();
        ReleaseStgMedium(&mut m);
        Some(v)
    }
}

impl IDropTarget_Impl for Hedef_Impl {
    fn DragEnter(&self, o: Option<&IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let dosya = dosya_mi(o).is_some();
        KABUL.with(|k| k.set(dosya));
        if dosya { (self.0)(Birakma::Girdi) }
        self.etki(e);
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        self.etki(e);
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        (self.0)(Birakma::Cikti);
        Ok(())
    }
    fn Drop(&self, o: Option<&IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        (self.0)(dosya_mi(o).map_or(Birakma::Cikti, Birakma::Birakildi));
        self.etki(e);
        Ok(())
    }
}
thread_local!(static KABUL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
impl Hedef {
    /// Asla "taşı" denmez: kaynak program dosyayı silmesin
    fn etki(&self, e: *mut DROPEFFECT) {
        unsafe {
            if let Some(e) = e.as_mut() {
                *e = if !KABUL.with(|k| k.get()) { DROPEFFECT_NONE } else if e.contains(DROPEFFECT_LINK) { DROPEFFECT_LINK } else { *e & DROPEFFECT_COPY };
            }
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use std::cell::RefCell;
    thread_local!(static GELEN: RefCell<Vec<Birakma>> = const { RefCell::new(vec![]) });

    #[test]
    fn birakilan_dosyanin_yolu_gelir_ve_tasinmaz() {
        unsafe { OleInitialize(None).unwrap() };
        let y = std::env::current_exe().unwrap();
        let o: IDataObject = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(y.as_path()), None).unwrap().BindToHandler(None, &BHID_DataObject).unwrap() };
        let h: IDropTarget = Hedef(|b| GELEN.with(|g| g.borrow_mut().push(b))).into();
        let mut e = DROPEFFECT_MOVE | DROPEFFECT_COPY;
        unsafe {
            h.DragEnter(&o, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut e).unwrap();
            assert_eq!(e, DROPEFFECT_COPY);
            h.Drop(&o, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut e).unwrap();
        }
        GELEN.with(|g| {
            let g = g.borrow();
            assert!(matches!(g[0], Birakma::Girdi));
            assert!(matches!(&g[1], Birakma::Birakildi(v) if *v == [y.clone()]));
        });
        assert!(y.exists());
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        assert!(kabuk_resmi(&y.display().to_string(), 128, false).is_some());
    }

    #[test]
    fn liste_kaydedilir_cikarmak_dosyayi_silmez() {
        let d = std::env::temp_dir().join(format!("ada-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (kayit, f) = (d.join("raf.txt"), d.join("çalışma.txt"));
        std::fs::write(&f, "x").unwrap();
        let yeni = || Raf::yeni(Some(kayit.clone()), std::sync::mpsc::channel().0, Haber(0, 0));
        let mut r = yeni();
        r.ekle(vec![f.clone(), f.clone()]);
        r.ekle(vec![f.clone(), "göreli.txt".into()]);
        assert!(yeni().ogeler.iter().all(|o| o.yol == f));
        r.cikar(0);
        r.temizle();
        assert!(yeni().ogeler.is_empty() && f.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn okunamayan_liste_ezilmeden_yedeklenir() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = std::env::temp_dir().join(format!("notch-raf-kilit-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let kayit = d.join("raf.txt");
        std::fs::write(&kayit, "C:\\eski.txt").unwrap();
        let kilit = std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&kayit).unwrap();
        let mut r = Raf::yeni(Some(kayit.clone()), std::sync::mpsc::channel().0, Haber(0, 0));
        drop(kilit);
        r.ekle(vec!["C:\\yeni.txt".into()]);
        assert_eq!(std::fs::read_to_string(&kayit).unwrap(), "C:\\yeni.txt");
        assert_eq!(std::fs::read_to_string(d.join("raf.txt.yedek")).unwrap(), "C:\\eski.txt");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
