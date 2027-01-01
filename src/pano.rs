//! Pano geçmişi: yazı ve fotoğraf, yalnızca bellekte. Diske yazılmaz, Notch kapanınca silinir.

use crate::ayna::Kare;
use std::io::Read;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::Arc;
use windows::core::{w, Interface, Result};
use windows::Win32::Foundation::{GlobalFree, E_FAIL, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, GetHGlobalFromStream};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, STATFLAG_NONAME, STATSTG};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

const EN_COK: usize = 20;
const EN_UZUN: usize = 200_000;
/// Fotoğrafların toplam yeri; aşılınca en eskisi düşer (sonuncusu hep kalır)
const FOTO_BELLEK: usize = 32 << 20;
/// Tek fotoğrafın ham boyu ve piksel sayısı
const FOTO_HAM: usize = 200 << 20;
const FOTO_PIKSEL: u64 = 50_000_000;
/// Kartın iki kat ölçekteki boyu
const KUCUK: (u32, u32) = (332, 224);

pub struct Foto {
    pub png: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub kucuk: Arc<Kare>,
}

#[derive(Clone)]
pub enum Oge {
    Yazi(Arc<str>),
    Foto(Arc<Foto>),
}
impl Oge {
    fn boy(&self) -> usize {
        if let Oge::Foto(f) = self { f.png.len() + f.kucuk.px.len() } else { 0 }
    }
}
impl PartialEq for Oge {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Oge::Yazi(a), Oge::Yazi(b)) => a == b,
            (Oge::Foto(a), Oge::Foto(b)) => a.png == b.png,
            _ => false,
        }
    }
}

#[derive(Default)]
pub struct Pano(pub Vec<Oge>);

impl Pano {
    pub fn ekle(&mut self, o: Oge) {
        if matches!(&o, Oge::Yazi(m) if m.trim().is_empty()) { return }
        self.0.retain(|x| *x != o);
        self.0.insert(0, o);
        self.0.truncate(EN_COK);
        while self.0.iter().map(Oge::boy).sum::<usize>() > FOTO_BELLEK {
            let Some(i) = self.0.iter().rposition(|x| x.boy() > 0).filter(|i| *i > 0) else { break };
            self.0.remove(i);
        }
    }
    /// Kopyalanan kart başa geçer
    pub fn basa(&mut self, i: usize) {
        if i < self.0.len() { self.0[..=i].rotate_right(1) }
    }
}

/// None: pano meşgul
fn ac<T>(h: HWND, f: impl FnOnce() -> T) -> Option<T> {
    unsafe {
        // Kopyalayan program panoyu birkaç ms tutabilir
        for _ in 0..8 {
            if OpenClipboard(h).is_ok() {
                let r = f();
                let _ = CloseClipboard();
                return Some(r);
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
    }
    None
}

unsafe fn var(tur: u32) -> bool {
    IsClipboardFormatAvailable(tur).is_ok()
}
unsafe fn png_turu() -> u32 {
    RegisterClipboardFormatW(w!("PNG"))
}

/// Açık panodaki verinin kopyası
unsafe fn veri(tur: u32, en_cok: usize) -> Option<Vec<u8>> {
    let v = HGLOBAL(GetClipboardData(tur).ok()?.0);
    let n = GlobalSize(v);
    if n == 0 || n > en_cok { return None }
    let p = GlobalLock(v).cast::<u8>();
    if p.is_null() { return None }
    let b = std::slice::from_raw_parts(p, n).to_vec();
    let _ = GlobalUnlock(v);
    Some(b)
}

/// Parola yöneticilerinin "geçmişe alma" işareti yoksa
unsafe fn izinli() -> bool {
    for ad in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")] {
        if var(RegisterClipboardFormatW(ad)) { return false }
    }
    let g = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
    // İşaret var ama okunamıyorsa da alınmaz
    !var(g) || veri(g, 1 << 20).is_some_and(|b| b.iter().take(4).any(|x| *x != 0))
}

/// Dosya Gezgini'nde kopyalanan resim dosyaları; bir seferde en çok 5
unsafe fn resim_dosyalari() -> Vec<PathBuf> {
    if !var(CF_HDROP.0 as u32) { return vec![] }
    let Ok(v) = GetClipboardData(CF_HDROP.0 as u32) else { return vec![] };
    let h = HDROP(v.0);
    (0..DragQueryFileW(h, u32::MAX, None)).map(|i| {
        let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
        let n = DragQueryFileW(h, i, Some(&mut b)) as usize;
        PathBuf::from(String::from_utf16_lossy(&b[..n]))
    }).filter(|y| resim_mi(y)).take(5).collect()
}
fn resim_mi(y: &Path) -> bool {
    // Ağ yolu (\\sunucu\...) açılırsa Windows oraya oturum bilgisi gönderir: yalnız sürücü harfli yollar
    let yerel = matches!(y.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)));
    yerel && y.extension().is_some_and(|u| ["png", "jpg", "jpeg", "jfif", "bmp", "gif", "webp", "heic", "avif", "tif", "tiff"].iter().any(|x| u.eq_ignore_ascii_case(x)))
}
// shortcut: telefonun "yan çevir" bilgisi okunmaz, yan görünen fotoğraf olursa eklenir
fn dosyadan(y: &Path) -> Option<Foto> {
    let d = std::fs::File::open(y).ok()?;
    if !d.metadata().ok()?.is_file() { return None }
    let mut b = vec![];
    d.take(FOTO_HAM as u64 + 1).read_to_end(&mut b).ok()?;
    if b.len() > FOTO_HAM { return None }
    foto_yap(b, y.extension().is_some_and(|u| u.eq_ignore_ascii_case("png"))).ok()
}

unsafe fn metin() -> Option<String> {
    let v = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0);
    let p = GlobalLock(v).cast::<u16>();
    if p.is_null() { return None }
    let d = std::slice::from_raw_parts(p, GlobalSize(v) / 2);
    let n = d.iter().position(|c| *c == 0).unwrap_or(d.len());
    let m = (n <= EN_UZUN).then(|| String::from_utf16_lossy(&d[..n]));
    let _ = GlobalUnlock(v);
    m
}

pub fn oku(h: HWND) -> Option<String> {
    ac(h, || unsafe { if izinli() { metin() } else { None } }).flatten()
}

pub enum Okunan {
    Yazi(String),
    /// Fotoğraf var; `foto_oku` ile arka planda alınır
    Foto,
    Yok,
    Mesgul,
}

/// Geçmişe girecek içerik. Yazı da resim de varsa (Excel, Word) yazı alınır
pub fn gecmise(h: HWND) -> Okunan {
    ac(h, || unsafe {
        if !izinli() { return Okunan::Yok }
        if var(CF_UNICODETEXT.0 as u32) { return metin().map_or(Okunan::Yok, Okunan::Yazi) }
        if var(png_turu()) || var(CF_DIB.0 as u32) || !resim_dosyalari().is_empty() { Okunan::Foto } else { Okunan::Yok }
    }).unwrap_or(Okunan::Mesgul)
}

/// Panodaki fotoğrafı alıp sıkıştırır; büyük ekran görüntüsünde yüzlerce ms sürebilir, ana iş parçacığında çağrılmaz
pub fn foto_oku() -> Vec<Foto> {
    let Some((png, dib, dosyalar)) = (0..10).find_map(|_| ac(HWND::default(), || unsafe {
        // Bu arada pano değişmiş olabilir
        if !izinli() || var(CF_UNICODETEXT.0 as u32) { return (None, None, vec![]) }
        let png = if var(png_turu()) { veri(png_turu(), FOTO_HAM) } else { None };
        let dib = if png.is_none() && var(CF_DIB.0 as u32) { veri(CF_DIB.0 as u32, FOTO_HAM) } else { None };
        let dosyalar = if png.is_none() && dib.is_none() { resim_dosyalari() } else { vec![] };
        (png, dib, dosyalar)
    })) else { return vec![] };
    match (png, dib) {
        (Some(p), _) => foto_yap(p, true).ok().into_iter().collect(),
        (_, Some(d)) => bmp(&d).and_then(|b| foto_yap(b, false).ok()).into_iter().collect(),
        // İlk seçilen en üstte kalsın
        _ => dosyalar.iter().rev().filter_map(|y| dosyadan(y)).collect(),
    }
}

/// DIB'in önüne dosya başlığı koyar
fn bmp(d: &[u8]) -> Option<Vec<u8>> {
    let u = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?));
    let (baslik, bit, tur, renk) = (u(0)?, u(12)? >> 16, u(16)?, u(32)?);
    if baslik < 40 || renk > 256 { return None }
    let maske = if baslik == 40 { match tur { 3 => 12, 6 => 16, _ => 0 } } else { 0 };
    let palet = if renk > 0 { renk } else if bit <= 8 { 1 << bit } else { 0 };
    let bas = baslik.checked_add(maske + palet * 4).filter(|b| (*b as usize) < d.len())?;
    let mut b = b"BM".to_vec();
    for x in [14 + d.len() as u32, 0, 14 + bas] { b.extend(x.to_le_bytes()) }
    b.extend(d);
    Some(b)
}

unsafe fn fabrika() -> Result<IWICImagingFactory> {
    CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
}
unsafe fn cevir(f: &IWICImagingFactory, k: &IWICBitmapSource, w: u32, h: u32) -> Result<Vec<u8>> {
    let c = f.CreateFormatConverter()?;
    c.Initialize(k, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut px = vec![0u8; w as usize * h as usize * 4];
    c.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
    Ok(px)
}
/// Resmi çözüp `f`ye verir; bozuk ya da aşırı büyükse hata
unsafe fn coz<T>(ham: &[u8], f: impl FnOnce(&IWICImagingFactory, &IWICBitmapFrameDecode, u32, u32) -> Result<T>) -> Result<T> {
    let fab = fabrika()?;
    let akis = fab.CreateStream()?;
    akis.InitializeFromMemory(ham)?;
    let kare = fab.CreateDecoderFromStream(&akis, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    kare.GetSize(&mut w, &mut h)?;
    if w == 0 || h == 0 || w as u64 * h as u64 > FOTO_PIKSEL { return Err(E_FAIL.into()) }
    f(&fab, &kare, w, h)
}

fn foto_yap(ham: Vec<u8>, png_mi: bool) -> Result<Foto> {
    unsafe {
        let (w, h, px, png) = coz(&ham, |f, kare, w, h| {
            // Kartı dolduracak en büyük orta parça
            let o = (w as f32 / KUCUK.0 as f32).min(h as f32 / KUCUK.1 as f32);
            let (kw, kh) = (((KUCUK.0 as f32 * o) as u32).clamp(1, w), ((KUCUK.1 as f32 * o) as u32).clamp(1, h));
            let kirp = f.CreateBitmapClipper()?;
            kirp.Initialize(kare, &WICRect { X: ((w - kw) / 2) as i32, Y: ((h - kh) / 2) as i32, Width: kw as i32, Height: kh as i32 })?;
            let olcek = f.CreateBitmapScaler()?;
            olcek.Initialize(&kirp, KUCUK.0, KUCUK.1, WICBitmapInterpolationModeFant)?;
            let px = cevir(f, &olcek.cast()?, KUCUK.0, KUCUK.1)?;
            Ok((w, h, px, if png_mi { None } else { Some(sikistir(f, kare, w, h)?) }))
        })?;
        Ok(Foto { png: png.unwrap_or(ham), w, h, kucuk: Arc::new(Kare { px, w: KUCUK.0, h: KUCUK.1 }) })
    }
}

unsafe fn sikistir(f: &IWICImagingFactory, kare: &IWICBitmapFrameDecode, w: u32, h: u32) -> Result<Vec<u8>> {
    let akis = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
    let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
    e.Initialize(&akis, WICBitmapEncoderNoCache)?;
    let mut k = None;
    e.CreateNewFrame(&mut k, std::ptr::null_mut())?;
    let k = k.ok_or(E_FAIL)?;
    k.Initialize(None)?;
    k.SetSize(w, h)?;
    k.SetPixelFormat(&mut GUID_WICPixelFormat24bppBGR.clone())?;
    k.WriteSource(kare, std::ptr::null())?;
    k.Commit()?;
    e.Commit()?;
    let mut s = STATSTG::default();
    akis.Stat(&mut s, STATFLAG_NONAME)?;
    let g = GetHGlobalFromStream(&akis)?;
    let p = GlobalLock(g).cast::<u8>();
    if p.is_null() { return Err(E_FAIL.into()) }
    let b = std::slice::from_raw_parts(p, s.cbSize as usize).to_vec();
    let _ = GlobalUnlock(g);
    Ok(b)
}

/// PNG'den, her programın yapıştırabildiği 32 bitlik DIB. Saydam yer beyaz olur
fn dib(png: &[u8]) -> Result<Vec<u8>> {
    unsafe {
        coz(png, |f, kare, w, h| {
            let px = cevir(f, &kare.cast()?, w, h)?;
            let mut d = Vec::with_capacity(40 + px.len());
            for x in [40, w, h, 1 | 32 << 16, 0, px.len() as u32, 0, 0, 0, 0] { d.extend(x.to_le_bytes()) }
            // Satırlar alttan üste
            for satir in px.chunks_exact(w as usize * 4).rev() {
                for p in satir.chunks_exact(4) {
                    let b = 255 - p[3];
                    d.extend([p[0].saturating_add(b), p[1].saturating_add(b), p[2].saturating_add(b), 255]);
                }
            }
            Ok(d)
        })
    }
}

/// Bütün türler hazırlandıktan sonra pano boşaltılır: hata eldekini sildirmez
fn koy(h: HWND, turler: &[(u32, &[u8])]) -> bool {
    unsafe {
        let mut hazir = vec![];
        for (tur, b) in turler {
            let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { break };
            let p = GlobalLock(g).cast::<u8>();
            if !p.is_null() {
                p.copy_from_nonoverlapping(b.as_ptr(), b.len());
                let _ = GlobalUnlock(g);
            }
            hazir.push((*tur, g));
        }
        let mut kalan = hazir.clone();
        let oldu = hazir.len() == turler.len() && ac(h, || {
            if EmptyClipboard().is_err() { return false }
            // Verilen bellek artık panonundur
            kalan.retain(|(tur, g)| SetClipboardData(*tur, HANDLE(g.0)).is_err());
            kalan.is_empty()
        }) == Some(true);
        for (_, g) in kalan { let _ = GlobalFree(g); }
        oldu
    }
}

pub fn yaz(h: HWND, m: &str) -> bool {
    let b: Vec<u8> = m.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    koy(h, &[(CF_UNICODETEXT.0 as u32, &b)])
}

/// Çözmesi uzun sürebilir, ana iş parçacığında çağrılmaz
pub fn foto_yaz(h: HWND, f: &Foto) -> bool {
    let Ok(d) = dib(&f.png) else { return false };
    koy(h, &[(unsafe { png_turu() }, &f.png), (CF_DIB.0 as u32, &d)])
}

#[cfg(test)]
mod testler {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    fn yazi(m: &str) -> Oge { Oge::Yazi(m.into()) }
    fn sahte(i: u8, boy: usize) -> Oge {
        Oge::Foto(Arc::new(Foto { png: vec![i; boy], w: 1, h: 1, kucuk: Arc::new(Kare { px: vec![], w: 0, h: 0 }) }))
    }
    /// 2x2, alttan üste 24 bit: alt satır mavi ve yeşil, üst satır kırmızı ve beyaz
    fn ornek_dib() -> Vec<u8> {
        let mut d = vec![];
        for x in [40u32, 2, 2, 1 | 24 << 16, 0, 16, 0, 0, 0, 0] { d.extend(x.to_le_bytes()) }
        d.extend([255, 0, 0, 0, 255, 0, 0, 0, 0, 0, 255, 255, 255, 255, 0, 0]);
        d
    }

    #[test]
    fn tekrar_basa_alinir_bos_eklenmez() {
        let mut p = Pano::default();
        for m in ["a", "b", " \n", "a"] { p.ekle(yazi(m)) }
        assert!(p.0 == [yazi("a"), yazi("b")]);
        p.basa(1);
        assert!(p.0 == [yazi("b"), yazi("a")]);
        for i in 0..50 { p.ekle(yazi(&i.to_string())) }
        assert!(p.0.len() == EN_COK && p.0[0] == yazi("49"));
    }
    #[test]
    fn fotograflar_bellegi_doldurmaz() {
        let mut p = Pano::default();
        p.ekle(yazi("a"));
        for i in 0..5 { p.ekle(sahte(i, 10 << 20)) }
        assert!(p.0 == [sahte(4, 10 << 20), sahte(3, 10 << 20), sahte(2, 10 << 20), yazi("a")]);
        p.ekle(sahte(9, 40 << 20));
        assert!(p.0 == [sahte(9, 40 << 20), yazi("a")], "tek büyük fotoğraf kalır, yazı silinmez");
    }
    #[test]
    fn yalniz_yerel_resimler() {
        for y in [r"C:\a\foto.JPG", r"\\?\D:\foto.png"] { assert!(resim_mi(Path::new(y)), "{y}") }
        for y in [r"\\sunucu\p\foto.png", r"\\?\UNC\sunucu\p\foto.png", r"\\.\pipe\foto.png", "//sunucu/p/foto.png", "foto.png", r"C:\a.txt"] { assert!(!resim_mi(Path::new(y)), "{y}") }
    }
    #[test]
    fn fotograf_gidip_gelir() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let f = foto_yap(bmp(&ornek_dib()).unwrap(), false).unwrap();
        assert_eq!((f.w, f.h, f.kucuk.px.len()), (2, 2, (KUCUK.0 * KUCUK.1 * 4) as usize));
        let d = dib(&f.png).unwrap();
        assert_eq!(d[40..], [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255]);
        assert!(foto_yap(b"resim degil".to_vec(), true).is_err());
        for n in [0, 10, 39, 40] { assert!(bmp(&ornek_dib()[..n]).is_none()) }
    }
    /// Ayrı pencere istasyonunun panosu ayrıdır: kullanıcının panosuna dokunmaz. Bütün süreci taşıdığı için tek başına çalışır:
    /// `cargo test ayri_panoda -- --ignored`
    #[test]
    #[ignore]
    fn ayri_panoda_yazilir_okunur() {
        #[link(name = "user32")]
        extern "system" {
            fn CreateWindowStationW(ad: *const u16, bayrak: u32, erisim: u32, g: *const u8) -> isize;
            fn SetProcessWindowStation(h: isize) -> i32;
            fn CreateDesktopW(ad: *const u16, a: *const u16, b: *const u8, bayrak: u32, erisim: u32, g: *const u8) -> isize;
            fn SetThreadDesktop(h: isize) -> i32;
        }
        use windows::Win32::UI::WindowsAndMessaging::*;
        std::thread::spawn(|| unsafe {
            let i = CreateWindowStationW(std::ptr::null(), 0, 0x37F, std::ptr::null());
            assert!(i != 0 && SetProcessWindowStation(i) != 0, "istasyon açılamadı");
            let m = CreateDesktopW(w!("t").0, std::ptr::null(), std::ptr::null(), 0, 0x1FF, std::ptr::null());
            assert!(m != 0 && SetThreadDesktop(m) != 0);
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, 1, 1, None, None, None, None).unwrap();
            assert!(yaz(h, "çay"));
            assert!(matches!(gecmise(h), Okunan::Yazi(m) if m == "çay"));
            assert!(foto_oku().is_empty());
            // Başka programın yalnız DIB koyması
            assert!(koy(h, &[(CF_DIB.0 as u32, &ornek_dib())]));
            assert!(matches!(gecmise(h), Okunan::Foto));
            let f = Arc::new(foto_oku().remove(0));
            // Uygulamadaki gibi başka iş parçacığından yazılır
            let (p, g) = (h.0 as isize, f.clone());
            let is = std::thread::spawn(move || { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); foto_yaz(HWND(p as *mut _), &g) });
            let mut m = MSG::default();
            while !is.is_finished() { let _ = PeekMessageW(&mut m, None, 0, 0, PM_REMOVE); }
            assert!(is.join().unwrap());
            // Geri okunan aynı sayılır: geçmişte ikinci kart açılmaz
            assert!(Oge::Foto(Arc::new(foto_oku().remove(0))) == Oge::Foto(f));
            // Parola işareti
            assert!(koy(h, &[(CF_DIB.0 as u32, &ornek_dib()), (RegisterClipboardFormatW(w!("Clipboard Viewer Ignore")), &[1])]));
            assert!(matches!(gecmise(h), Okunan::Yok) && foto_oku().is_empty());
            // Geçmiş işareti: sıfırsa alınmaz, tek baytlık 1 ise alınır
            let izin = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
            assert!(koy(h, &[(CF_DIB.0 as u32, &ornek_dib()), (izin, &[0, 0, 0, 0])]) && matches!(gecmise(h), Okunan::Yok));
            assert!(koy(h, &[(CF_DIB.0 as u32, &ornek_dib()), (izin, &[1])]) && matches!(gecmise(h), Okunan::Foto));
            // Dosya Gezgini'nden kopyalanan dosyalar: resim olmayan atlanır
            let k = std::env::temp_dir().join(format!("notch-pano-{}.bmp", std::process::id()));
            std::fs::write(&k, bmp(&ornek_dib()).unwrap()).unwrap();
            let mut d: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|x| x.to_le_bytes()).collect();
            d.extend(format!("C:\\yok.txt\0{}\0\0", k.display()).encode_utf16().flat_map(u16::to_le_bytes));
            assert!(koy(h, &[(CF_HDROP.0 as u32, &d)]));
            assert!(matches!(gecmise(h), Okunan::Foto));
            let f = foto_oku();
            let _ = std::fs::remove_file(&k);
            assert_eq!((f.len(), f[0].w), (1, 2));
        }).join().unwrap();
    }
}
