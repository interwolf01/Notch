//! Windows kabuğuyla işler: uygulama listesi, simgeler, açma.

use super::dizin::{katla, Is, Uygulama};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::core::{Result, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, SIZE};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::GetLogicalDrives;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY};
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn uygulamalar() -> Result<Vec<Uygulama>> {
    unsafe {
        let k: IShellItem = SHCreateItemFromParsingName(&HSTRING::from("shell:AppsFolder"), None)?;
        let liste: IEnumShellItems = k.BindToHandler(None, &BHID_EnumItems)?;
        let mut v = vec![];
        loop {
            let mut o = [None];
            if liste.Next(&mut o, None).is_err() { break }
            let [Some(o)] = o else { break };
            let al = |t| o.GetDisplayName(t).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0.cast())); s });
            let (Some(ad), Some(kimlik)) = (al(SIGDN_NORMALDISPLAY), al(SIGDN_PARENTRELATIVEPARSING)) else { continue };
            // Programların başlat menüsüne koyduğu site bağlantıları
            if kimlik.starts_with("http") { continue }
            v.push(Uygulama { katli: katla(&ad), ad, kimlik });
        }
        Ok(v)
    }
}

/// Kullanıcı klasörü ve disklerin kökü (Windows'un kendi klasörleri dışında)
pub fn kokler() -> Vec<PathBuf> {
    let m = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| m >> i & 1 == 1).map(|i| format!("{}:\\", (b'A' + i) as char))
        // Yalnız yerleşik disk: USB ve ağ sürücüsü uyandırılmaz
        .filter(|k| unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(&HSTRING::from(k.as_str())) } == 3)
        .map(PathBuf::from).collect()
}

pub fn masaustu_mu(y: &Path) -> bool {
    static YERLER: OnceLock<Vec<String>> = OnceLock::new();
    let yerler = YERLER.get_or_init(|| [FOLDERID_Desktop, FOLDERID_PublicDesktop].iter().filter_map(|k| unsafe {
        let p = SHGetKnownFolderPath(k, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s.map(|s| s.to_lowercase())
    }).collect());
    yerler.contains(&y.to_string_lossy().to_lowercase())
}

/// Diskte olmayan örnek dosya; türün genel simgesi bununla istenir
const ORNEK: &str = "C:\\ada-simge-ornegi";

/// Aynı simgeyi paylaşanlar aynı anahtarı alır
pub fn simge_anahtari(i: &Is) -> Option<(String, String)> {
    match i {
        Is::Uygulama(k) => { let y = format!("shell:AppsFolder\\{k}"); Some((y.clone(), y)) }
        Is::Dosya(y, klasor) => {
            let u = y.extension().map(|u| u.to_string_lossy().to_lowercase()).unwrap_or_default();
            // İndirilmiş bir kısayol simgesini uzak sunucudan isteyebilir; yalnız masaüstündekilere bakılır
            if !klasor && matches!(u.as_str(), "lnk" | "url") && !y.parent().is_some_and(masaustu_mu) { return None }
            // Dosyanın içine yalnız burada bakılır; kalan her türde simge uzantıdan gelir, dosya hiç açılmaz
            if !klasor && matches!(u.as_str(), "exe" | "ico" | "lnk" | "url") { let y = y.to_string_lossy().into_owned(); return Some((y.clone(), y)) }
            Some(if *klasor { ("/".into(), "C:\\Windows".into()) } else { (format!(".{u}"), format!("{ORNEK}.{u}")) })
        }
        _ => None,
    }
}

pub fn simge(yol: &str, boy: i32) -> Result<Vec<u8>> {
    unsafe {
        let f: IShellItemImageFactory = if yol.starts_with(ORNEK) {
            // Diske bakmadan, yalnız addan
            let k = SHSimpleIDListFromPath(&HSTRING::from(yol));
            let f = SHCreateItemFromIDList(k);
            CoTaskMemFree(Some(k.cast_const().cast()));
            f?
        } else {
            SHCreateItemFromParsingName(&HSTRING::from(yol), None)?
        };
        let buyuk = oku(&f, BUYUK)?;
        // Büyük hâli yoksa kabuktan tam boyu istenir: büyütülmüşü küçültülmez
        if kaynagi_kucuk(&buyuk, BUYUK) { return oku(&f, boy) }
        crate::medya::kucult(&buyuk, BUYUK as u32, boy as u32).ok_or_else(windows::core::Error::from_win32)
    }
}

/// Kabuğun en büyük simge boyu; bir kez küçültülür, yalnız küçük hâli saklanır
const BUYUK: i32 = 256;

/// Kabuktan `boy` piksellik kare, ön çarpımlı BGRA
unsafe fn oku(f: &IShellItemImageFactory, boy: i32) -> Result<Vec<u8>> {
    let b = f.GetImage(SIZE { cx: boy, cy: boy }, SIIGBF_ICONONLY)?;
    let mut e = BITMAP::default();
    GetObjectW(b, size_of::<BITMAP>() as i32, Some((&mut e as *mut BITMAP).cast()));
    let (w, h) = (e.bmWidth, e.bmHeight);
    let dc = CreateCompatibleDC(None);
    let mut o = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut ham = vec![0u8; (w * h * 4) as usize];
    let n = GetDIBits(dc, b, 0, h as u32, Some(ham.as_mut_ptr().cast()), &mut o, DIB_RGB_COLORS);
    let _ = DeleteDC(dc);
    let _ = DeleteObject(b);
    if n == 0 || w > boy || h > boy { return Err(windows::core::Error::from_win32()) }
    crate::medya::carp(&mut ham);
    if (w, h) == (boy, boy) { return Ok(ham) }
    // İstenenden küçük geldiyse ortalanır
    let mut px = vec![0u8; (boy * boy * 4) as usize];
    for (y, s) in ham.chunks_exact(w as usize * 4).enumerate() {
        let i = ((((boy - h) / 2) as usize + y) * boy as usize + ((boy - w) / 2) as usize) * 4;
        px[i..i + s.len()].copy_from_slice(s);
    }
    Ok(px)
}

/// Kabuk küçük simgeyi ya geniş alanın ortasına koyar (kimi zaman ince bir çerçeveyle) ya da kendisi büyütür
fn kaynagi_kucuk(px: &[u8], n: i32) -> bool {
    let (mut a, mut b) = ((n, n), (0, 0));
    for (i, _) in px.chunks_exact(4).enumerate().filter(|x| x.1[3] > 0) {
        let (x, y) = (i as i32 % n, i as i32 / n);
        // Çerçeve sayılmaz
        if x.min(y) >= 8 && x.max(y) < n - 8 { (a, b) = ((a.0.min(x), a.1.min(y)), (b.0.max(x), b.1.max(y))) }
    }
    // Büyütülmüş resimde yan yana iki piksel arasında sert geçiş olmaz (ölçülen: en çok 54, gerçek büyüklerde en az 82)
    let sert = px.chunks_exact(n as usize * 4).flat_map(|s| s.iter().zip(&s[4..])).filter(|(a, b)| a.abs_diff(**b) > 64).count();
    (b.0 - a.0).max(b.1 - a.1) < 64 || sert < 200
}

const UYGULAMA_KIMLIGI: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
const KISAYOL_HEDEFI: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };
const KISAYOL_EKI: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x436f2667_14e2_4feb_b30a_146c53b5b674), pid: 100 };

struct AcikPencere {
    h: HWND,
    /// Pencerenin, yoksa sürecinin (Mağaza uygulamaları) uygulama kimliği
    kimlik: String,
    exe: String,
}

/// Alt+Tab'daki pencereler, en öndeki başta. shortcut: başka sanal masaüstündekiler sayılmaz, onlarda yeni pencere açılır
unsafe fn pencereler() -> Vec<AcikPencere> {
    unsafe extern "system" fn ekle(h: HWND, v: LPARAM) -> BOOL {
        let v = &mut *(v.0 as *mut Vec<HWND>);
        let ek = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        let uygun = IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0
            && (ek.contains(WS_EX_APPWINDOW) || !ek.contains(WS_EX_TOOLWINDOW) && GetWindow(h, GW_OWNER).unwrap_or_default().is_invalid());
        if uygun { v.push(h) }
        true.into()
    }
    let mut v: Vec<HWND> = vec![];
    let _ = EnumWindows(Some(ekle), LPARAM(&mut v as *mut _ as isize));
    v.into_iter().filter_map(|h| {
        let mut gizli = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut gizli as *mut u32).cast(), 4);
        let mut sinif = [0u16; 32];
        let n = GetClassNameW(h, &mut sinif) as usize;
        // Masaüstü de görünür bir Gezgin penceresidir
        if gizli != 0 || ["Progman", "WorkerW"].contains(&String::from_utf16_lossy(&sinif[..n]).as_str()) { return None }
        let kimlik = SHGetPropertyStoreForWindow::<_, IPropertyStore>(h).and_then(|d| d.GetValue(&UYGULAMA_KIMLIGI)).and_then(|d| PropVariantToStringAlloc(&d)).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0.cast())); s }).unwrap_or_default();
        let (surec, exe) = surec_izi(h).unwrap_or_default();
        Some(AcikPencere { h, kimlik: if kimlik.is_empty() { surec } else { kimlik }, exe })
    }).collect()
}

/// Sürecin paket kimliği (Mağaza uygulaması değilse boş) ve programı
pub unsafe fn surec_izi(h: HWND) -> Option<(String, String)> {
    let mut p = 0;
    GetWindowThreadProcessId(h, Some(&mut p));
    let s = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p).ok()?;
    let (mut ad, mut n) = ([0u16; 1024], 1024);
    let r = QueryFullProcessImageNameW(s, PROCESS_NAME_WIN32, PWSTR(ad.as_mut_ptr()), &mut n);
    let (mut k, mut kn) = ([0u16; 256], 256);
    let paketli = GetApplicationUserModelId(s, &mut kn, PWSTR(k.as_mut_ptr())).is_ok();
    let _ = CloseHandle(s);
    let kimlik = if paketli { String::from_utf16_lossy(&k[..(kn as usize).saturating_sub(1)]) } else { String::new() };
    r.ok().map(|_| (kimlik, String::from_utf16_lossy(&ad[..n as usize])))
}

/// Uygulamanın (ya da kısayolun) kimliği ve programı. Ek komutlu kısayolda program boş: aynı exe başka iş de yapıyor olabilir
unsafe fn uygulama_izi(hedef: &str) -> Option<(String, String)> {
    let o: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(hedef), None).ok()?;
    let al = |k: &PROPERTYKEY| o.GetString(k).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0.cast())); s }).unwrap_or_default();
    let kimlik = match hedef.strip_prefix("shell:AppsFolder\\") { Some(k) => k.to_string(), None => al(&UYGULAMA_KIMLIGI) };
    Some((kimlik, if al(&KISAYOL_EKI).trim().is_empty() { al(&KISAYOL_HEDEFI) } else { String::new() }))
}

/// Kimlik bildiren pencerede yalnız kimliğe bakılır: tarayıcının açtığı site uygulaması tarayıcı sanılmasın
fn eslesen<'a>(v: &'a [AcikPencere], (kimlik, exe): &(String, String)) -> Option<&'a AcikPencere> {
    let ayni = |a: &str, b: &str| !a.is_empty() && a.to_lowercase() == b.to_lowercase();
    v.iter().find(|p| if p.kimlik.is_empty() { ayni(&p.exe, exe) } else { ayni(&p.kimlik, kimlik) })
        // Aynı paketin eki: Xbox penceresi "…!Microsoft.Xbox.App" yerine sonu "AppL" olan kimlik bildirir
        .or_else(|| v.iter().find(|p| kimlik.contains('!') && p.kimlik.starts_with(kimlik.as_str())))
}

unsafe fn aciga_gec(hedef: &str) -> bool {
    let Some(iz) = uygulama_izi(hedef) else { return false };
    let v = pencereler();
    let Some(p) = eslesen(&v, &iz) else { return false };
    // Donmuş pencere bizi bekletmesin
    if IsIconic(p.h).as_bool() { let _ = ShowWindowAsync(p.h, SW_RESTORE); }
    SetForegroundWindow(p.h).as_bool()
}

/// Dosya Gezgini'nde dosyanın klasörünü açıp dosyayı seçer
pub fn klasorunde_goster(y: &Path) {
    let y = HSTRING::from(y);
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut k = std::ptr::null_mut();
        if SHParseDisplayName(&y, None, &mut k, 0, None).is_ok() {
            let _ = SHOpenFolderAndSelectItems(k, None, 0);
            CoTaskMemFree(Some(k.cast_const().cast()));
        }
        CoUninitialize();
    });
}

/// Uygulama açıksa penceresine geçer (`yeni` değilse).
/// Açma işi yavaş olabilir; pencere kapanırken takılmasın diye ayrı iş parçacığında
pub fn ac(i: &Is, yeni: bool) {
    let hedef = match i {
        Is::Uygulama(k) => format!("shell:AppsFolder\\{k}"),
        Is::Dosya(y, _) => y.to_string_lossy().into_owned(),
        Is::Ayar(a) => a.to_string(),
        _ => return,
    };
    let dosya = matches!(i, Is::Dosya(..));
    let gecilir = !yeni && match i { Is::Uygulama(_) => true, Is::Dosya(y, false) => y.extension().is_some_and(|u| u.eq_ignore_ascii_case("lnk")), _ => false };
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // Açılamazsa Windows kendi hata penceresini gösterir
        if !(gecilir && aciga_gec(&hedef)) { let _ = calistir(&hedef, dosya, SEE_MASK_NOASYNC, SW_SHOWNORMAL); }
        CoUninitialize();
    });
}

unsafe fn calistir(hedef: &str, dosya: bool, bayrak: u32, goster: SHOW_WINDOW_CMD) -> Result<()> {
    let mut b = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: bayrak, nShow: goster.0, ..Default::default() };
    let mut h = HSTRING::from(hedef);
    // Gezgin'deki gibi dosyanın kendi klasöründe başlar; yanındaki dosyaları arayan .bat ve taşınabilir exe bozulmasın
    let klasor = Path::new(hedef).parent().filter(|_| dosya).map(HSTRING::from);
    if let Some(k) = &klasor { b.lpDirectory = PCWSTR(k.as_ptr()) }
    // Tam o öğe açılır: "rapor" klasörü yerine yanındaki rapor.exe çalışmasın
    let mut kimlik = std::ptr::null_mut();
    if dosya {
        if SHParseDisplayName(&h, None, &mut kimlik, 0, None).is_ok() {
            (b.fMask, b.lpIDList) = (b.fMask | SEE_MASK_IDLIST, kimlik.cast());
        } else {
            // Silinmiş: sondaki "\\" ile Windows "bulunamadı" der, yanındaki rapor.exe'yi denemez
            h = HSTRING::from(format!("{hedef}\\"));
        }
    }
    if kimlik.is_null() { b.lpFile = PCWSTR(h.as_ptr()) }
    let r = ShellExecuteExW(&mut b);
    CoTaskMemFree(Some(kimlik.cast_const().cast()));
    r
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn acik_pencere_eslesir() {
        let p = |kimlik: &str, exe: &str| AcikPencere { h: HWND::default(), kimlik: kimlik.into(), exe: exe.into() };
        let v = [p("Chrome.site", "C:\\c.exe"), p("", "C:\\Zen\\zen.exe"), p("Chrome", "C:\\c.exe")];
        let bul = |k: &str, e: &str| eslesen(&v, &(k.into(), e.into())).map(|x| x.kimlik.as_str());
        assert_eq!(bul("chrome", "c:\\C.exe"), Some("Chrome"));
        assert_eq!(bul("x", "c:\\zen\\ZEN.exe"), Some(""));
        // Yalnız site uygulaması açıkken tarayıcı yeni açılır; bilinmeyen program hiçbir şeyle eşleşmez
        assert_eq!(eslesen(&[p("X!AppL", "")], &("X!App".into(), String::new())).is_some(), true);
        assert_eq!((bul("y", "C:\\c.exe"), bul("", "")), (None, None));
    }

    /// `cargo test acik_uygulamalar -- --ignored --nocapture`: hangi açık pencere aramadaki uygulamayla eşleşiyor. Hiçbirine geçmez
    #[test]
    #[ignore]
    fn acik_uygulamalar() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let t = std::time::Instant::now();
            let v = pencereler();
            println!("{} pencere, {} ms", v.len(), t.elapsed().as_millis());
            let u: Vec<_> = uygulamalar().unwrap().into_iter().filter_map(|u| Some((uygulama_izi(&format!("shell:AppsFolder\\{}", u.kimlik))?, u.ad))).collect();
            for p in &v {
                let ad: Vec<_> = u.iter().filter(|x| eslesen(std::slice::from_ref(p), &x.0).is_some()).map(|x| &x.1).collect();
                println!("{} [{}] -> {ad:?}", p.exe.rsplit('\\').next().unwrap(), p.kimlik);
            }
        }
    }
    /// `cargo test buyuk_simgesi -- --ignored --nocapture`: 256'lık simgesi olmayan uygulamalar
    #[test]
    #[ignore]
    fn buyuk_simgesi_olmayanlar() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let u = uygulamalar().unwrap();
        println!("{} uygulama", u.len());
        for u in u {
            let f: Result<IShellItemImageFactory> = unsafe { SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{}", u.kimlik)), None) };
            match f.and_then(|f| unsafe { oku(&f, BUYUK) }) {
                Ok(p) => if kaynagi_kucuk(&p, BUYUK) { println!("küçük: {}", u.ad) },
                Err(e) => println!("yok: {} {e}", u.ad),
            }
        }
    }

    #[test]
    fn simge_buyukten_kuculur() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        for n in [32, 40, 48] {
            let p = simge("C:\\Windows\\explorer.exe", n).unwrap();
            assert_eq!(p.len(), (n * n * 4) as usize);
            assert!(p.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3])) && p.iter().any(|x| *x > 0));
        }
        // Çerçeve içinde 48'lik, kenarı yumuşak (büyütülmüş) ve gerçek 256'lık kare
        let kare = |f: fn(i32) -> i32, cerceve: bool| (0..256 * 256i32).flat_map(|i| { let d = (i % 256 - 128).abs().max((i / 256 - 128).abs()); [if cerceve && d > 125 { 90 } else { f(d).clamp(0, 255) as u8 }; 4] }).collect::<Vec<u8>>();
        assert!(kaynagi_kucuk(&kare(|d| if d < 24 { 255 } else { 0 }, true), 256));
        assert!(kaynagi_kucuk(&kare(|d| (110 - d) * 40, false), 256));
        assert!(!kaynagi_kucuk(&kare(|d| if d < 110 { 255 } else { 0 }, false), 256));
    }

    #[test]
    fn dosya_kendi_klasorunde_acilir_silinen_yanindakini_calistirmaz() {
        use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
        let d = std::env::temp_dir().join(format!("notch-ac-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // Çalıştığı klasöre yazar
        std::fs::write(d.join("rapor.bat"), "@echo x> iz.txt\r\n").unwrap();
        let ac = |ad: &str| unsafe { calistir(d.join(ad).to_str().unwrap(), true, SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, SW_HIDE) };
        let iz_var = |sn: u64| { let t = std::time::Instant::now(); while t.elapsed().as_secs() < sn && !d.join("iz.txt").exists() { std::thread::sleep(std::time::Duration::from_millis(50)) } d.join("iz.txt").exists() };
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        // Silinmiş "rapor": hata döner, rapor.bat çalışmaz
        assert!(ac("rapor").is_err() && !iz_var(3));
        ac("rapor.bat").unwrap();
        assert!(iz_var(20));
        std::thread::sleep(std::time::Duration::from_millis(500));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn yabanci_kisayola_bakilmaz() {
        let d = |y: &str| simge_anahtari(&Is::Dosya(y.into(), false));
        assert!(d("C:\\Users\\x\\Downloads\\a.lnk").is_none() && d("C:\\indirilen\\Desktop\\a.url").is_none());
        for u in ["txt", "library-ms", "searchconnector-ms", "scf", "website"] {
            assert_eq!(d(&format!("C:\\indirilen\\a.{u}")).unwrap(), (format!(".{u}"), format!("{ORNEK}.{u}")));
        }
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        // Örnek dosya olmadan da türe özgü simge gelir
        let (t, p) = (simge(&format!("{ORNEK}.txt"), 32).unwrap(), simge(&format!("{ORNEK}.png"), 32).unwrap());
        assert!(t != p && t.iter().any(|x| *x > 0));
        assert!(simge("C:\\Windows", 32).unwrap() != t);
        assert!(!masaustu_mu(Path::new("C:\\indirilen\\Desktop")));
    }
}
