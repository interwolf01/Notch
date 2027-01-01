//! Kendini güncelleme: GitHub'daki son sürümün imzalı exe'sini indirir, yerine koyar, açılmazsa eskisine döner.

use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Security::Cryptography::*;

/// Son sürümün ekinde imzalı exe ve `surum.txt` durur
const DEPO: &str = "interwolf01/Notch";
const UYGULAMA: &str = env!("CARGO_PKG_NAME");
pub const SURUM: &str = env!("CARGO_PKG_VERSION");
/// ECDSA P-256 açık anahtarı (X ve Y, 64 bayt); gizli eşi yalnız yayınlayan bilgisayarda
const ANAHTAR: &[u8; 64] = include_bytes!("../assets/guncelleme-anahtari.bin");
const EN_BUYUK: usize = 64 << 20;

#[derive(Clone, PartialEq, Debug)]
pub enum Durum {
    /// Bu açılışta daha bakılmadı
    Bakilmadi,
    Bakiliyor,
    Bakilamadi(String),
    Guncel,
    Var(String),
    Iniyor,
    /// Yeni exe yerinde: uygulama kapanıp `yeniden_baslat` çağırmalı
    Hazir,
    /// Kurulamadı, eski sürüm sürüyor
    Hata(String),
}
static DURUM: Mutex<Durum> = Mutex::new(Durum::Bakilmadi);

pub fn durum() -> Durum {
    DURUM.lock().map(|d| d.clone()).unwrap_or(Durum::Bakilmadi)
}
fn yaz(d: Durum) {
    if let Ok(mut k) = DURUM.lock() {
        *k = d;
    }
}
/// Süren iş yoksa `d` olur; aynı anda iki denetim ya da kurulum başlamaz
fn basla(d: Durum) -> bool {
    let Ok(mut k) = DURUM.lock() else { return false };
    let bos = !matches!(*k, Durum::Bakiliyor | Durum::Iniyor | Durum::Hazir);
    if bos {
        *k = d;
    }
    bos
}

#[derive(Debug, PartialEq)]
struct Surum {
    no: String,
    ozet: String,
    boy: usize,
}

fn sayi(s: &str) -> Option<[u32; 3]> {
    let l: Vec<u32> = s.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    l.try_into().ok()
}
fn yeni_mi(no: &str) -> bool {
    matches!((sayi(no), sayi(SURUM)), (Some(y), Some(s)) if y > s)
}
fn coz_onalti(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}
fn sha256(b: &[u8]) -> Option<[u8; 32]> {
    let mut o = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o) }.is_ok().then_some(o)
}
fn imza_dogru(metin: &[u8], imza: &[u8], anahtar: &[u8; 64]) -> bool {
    let Some(ozet) = sha256(metin) else { return false };
    let mut blob = Vec::with_capacity(72);
    blob.extend(BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob.extend(32u32.to_le_bytes());
    blob.extend(anahtar);
    unsafe {
        let mut k = BCRYPT_KEY_HANDLE::default();
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut k, &blob, 0).is_err() {
            return false;
        }
        let ok = BCryptVerifySignature(k, None, &ozet, imza, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(k);
        ok
    }
}
/// `surum.txt`: ilk satır "uygulama sürüm sha256 boyut", ikinci satır o satırın imzası
fn surum_oku(m: &str, uygulama: &str, anahtar: &[u8; 64]) -> Option<Surum> {
    let mut l = m.lines();
    let (bilgi, imza) = (l.next()?, coz_onalti(l.next()?.trim())?);
    if !imza_dogru(bilgi.as_bytes(), &imza, anahtar) {
        return None;
    }
    let p: Vec<&str> = bilgi.split(' ').collect();
    let [ad, no, ozet, boy] = p[..] else { return None };
    let boy = boy.parse().ok().filter(|b| *b <= EN_BUYUK)?;
    (ad == uygulama && sayi(no).is_some()).then(|| Surum { no: no.into(), ozet: ozet.to_lowercase(), boy })
}
fn exe_dogru(s: &Surum, b: &[u8]) -> bool {
    b.len() == s.boy && sha256(b).is_some_and(|o| coz_onalti(&s.ozet).as_deref() == Some(&o[..]))
}

/// `None`: son sürüm
fn adres(no: Option<&str>, dosya: &str) -> String {
    match no {
        Some(n) => format!("/{DEPO}/releases/download/v{n}/{dosya}"),
        None => format!("/{DEPO}/releases/latest/download/{dosya}"),
    }
}
/// Windows'la gelen curl: ek paket istemez, sertifikayı denetler
fn indir(yol: &str, en_cok: usize) -> Result<Vec<u8>, String> {
    let curl = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\curl.exe");
    let mut c = Command::new(curl)
        // -q: kullanıcının curl ayarı karışmasın. 30 sn boyunca saniyede 1 KB'ın altına düşerse bırakır
        .args(["-q", "-sfL", "--proto", "=https", "--connect-timeout", "20", "-y", "30", "-Y", "1000", "--", &format!("https://github.com{yol}")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
        .map_err(|e| iki!(format!("curl açılamadı: {e}"), format!("could not run curl: {e}")))?;
    let mut v = Vec::new();
    let okundu = c.stdout.take().map(|o| o.take(en_cok as u64 + 1).read_to_end(&mut v));
    let _ = (v.len() > en_cok).then(|| c.kill());
    let kod = c.wait().map_err(|e| e.to_string())?.code();
    match kod {
        Some(0) if v.len() <= en_cok && matches!(okundu, Some(Ok(_))) => Ok(v),
        Some(22) => Err(iki!("Sürüm dosyası alınamadı", "release file not found").into()),
        k => Err(iki!(format!("GitHub'a ulaşılamadı ({})", k.unwrap_or(-1)), format!("could not reach GitHub ({})", k.unwrap_or(-1)))),
    }
}
/// `None`: yeni sürüm yok
fn bak() -> Result<Option<Surum>, String> {
    let b = indir(&adres(None, "surum.txt"), 4096)?;
    let s = surum_oku(&String::from_utf8_lossy(&b), UYGULAMA, ANAHTAR).ok_or(iki!("Sürüm bilgisinin imzası geçersiz", "release signature is not valid"))?;
    Ok(yeni_mi(&s.no).then_some(s))
}

/// Açılıştan 30 sn sonra bir kez bakar (oturum açılırken internet geç gelebilir); sonrası yalnız `denetle` ile
pub fn baslat(haber: fn()) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(30));
        if let Ok(e) = std::env::current_exe() {
            let _ = std::fs::remove_file(ek(&e, "eski"));
        }
        // Kullanıcı bu arada kendisi denetlediyse ikinci kez bakılmaz
        if durum() == Durum::Bakilmadi {
            denetle(haber);
        }
    });
}

/// Kullanıcı "Denetle"ye bastı ya da uygulama yeni açıldı. Her durum değişiminde `haber` çağrılır
pub fn denetle(haber: fn()) {
    if !basla(Durum::Bakiliyor) {
        return;
    }
    haber();
    std::thread::spawn(move || {
        yaz(match bak() {
            Ok(Some(s)) => Durum::Var(s.no),
            Ok(None) => Durum::Guncel,
            Err(e) => Durum::Bakilamadi(e),
        });
        haber();
    });
}

/// Kullanıcı "Güncelle"ye bastı: indirir, doğrular, yerine koyar
pub fn kur(haber: fn()) {
    if !basla(Durum::Iniyor) {
        return;
    }
    haber();
    std::thread::spawn(move || {
        let is = || -> Result<bool, String> {
            let Some(s) = bak()? else { return Ok(false) };
            let b = indir(&adres(Some(&s.no), &format!("{UYGULAMA}-{}.exe", s.no)), s.boy)?;
            if !exe_dogru(&s, &b) {
                return Err(iki!("İnen dosya bozuk", "downloaded file is damaged").into());
            }
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            degistir(&exe, &b).map_err(|e| iki!(format!("Dosya değiştirilemedi: {e}"), format!("could not replace the file: {e}")))?;
            Ok(true)
        };
        yaz(match is() {
            Ok(true) => Durum::Hazir,
            Ok(false) => Durum::Guncel,
            Err(e) => Durum::Hata(e),
        });
        haber();
    });
}

fn ek(exe: &Path, uzanti: &str) -> PathBuf {
    let mut y = exe.as_os_str().to_owned();
    y.push(".");
    y.push(uzanti);
    y.into()
}
/// Çalışan exe silinemez ama adı değişebilir
fn degistir(exe: &Path, b: &[u8]) -> std::io::Result<()> {
    let (yeni, eski) = (ek(exe, "yeni"), ek(exe, "eski"));
    let mut f = std::fs::File::create(&yeni)?;
    f.write_all(b)?;
    f.sync_all()?; // elektrik kesilirse yerinde yarım exe kalmasın
    drop(f);
    std::fs::rename(exe, &eski)?;
    std::fs::rename(&yeni, exe).inspect_err(|_| {
        let _ = std::fs::rename(&eski, exe);
    })
}

/// Uygulama her şeyini bırakıp tek kopya kilidini kapattıktan sonra, çıkmadan hemen önce çağrılır
pub fn yeniden_baslat() {
    if let Ok(exe) = std::env::current_exe() {
        baslat_ya_da_don(&exe, Duration::from_secs(15));
    }
}
/// Yeni sürüm açılamaz ya da `sure` içinde hatayla kapanırsa eskisi yerine konup açılır; dönen: yeni sürüm tuttu mu
// shortcut: yalnız ilk saniyelerdeki çökmeyi görür; donma ya da geç çökme için yeni sürümün "açıldım" demesi gerekir
fn baslat_ya_da_don(exe: &Path, sure: Duration) -> bool {
    let bas = Instant::now();
    let tuttu = match Command::new(exe).spawn() {
        Ok(mut c) => loop {
            match c.try_wait() {
                Ok(Some(k)) => break k.success(),
                Ok(None) if bas.elapsed() < sure => std::thread::sleep(Duration::from_millis(200)),
                _ => break true,
            }
        },
        Err(_) => false,
    };
    if !tuttu {
        if std::fs::rename(ek(exe, "eski"), exe).is_ok() {
            let _ = Command::new(exe).spawn();
        }
    }
    tuttu
}

#[cfg(test)]
mod tests {
    use super::*;

    // Yalnız bu test için üretilmiş, gizli eşi atılmış anahtar
    const DENEME_ANAHTAR: &str = "72A49E4848AC945E075D8BB89790753A6C0CE6F9B7B35D2D500127D9C42111990B3F3A1F7AF4FF8E2EDBE756510D408D8F4B0D7AB1F91480726292F2118A959A";
    const DENEME: &str = "odessa 99.0.0 6f5c0407cf31982dcd8e43311ef6b7f4600158f06b6fe44edbf7184945b1f954 4\nE2E1FF9AAB4FB4895FCDCAA404E4EA5F522E44DFF55359E5F0CBC9A2D381A622E3CD9B9EF80F6B20054B15DDD6E5604E753785E80311A55D6CE113A52CC00B88\n";

    #[test]
    fn imza_ve_surum() {
        let a: [u8; 64] = coz_onalti(DENEME_ANAHTAR).unwrap().try_into().unwrap();
        let s = surum_oku(DENEME, "odessa", &a).unwrap();
        assert_eq!((s.no.as_str(), s.boy), ("99.0.0", 4));
        assert!(exe_dogru(&s, b"yeni") && !exe_dogru(&s, b"yenI") && !exe_dogru(&s, b"yeni2"));
        assert!(surum_oku(&DENEME.replace("99.0.0", "99.0.1"), "odessa", &a).is_none(), "değiştirilmiş bilgi kabul edilmemeli");
        assert!(surum_oku(DENEME, "odessa", ANAHTAR).is_none(), "başka anahtarın imzası kabul edilmemeli");
        assert!(surum_oku(DENEME, "baska", &a).is_none(), "başka uygulamanın sürümü kabul edilmemeli");
        assert!(surum_oku("", "odessa", &a).is_none() && surum_oku("odessa 99.0.0 aa 4\nzz", "odessa", &a).is_none() && coz_onalti("ığ").is_none());
        assert!(yeni_mi("99.0.0") && !yeni_mi(SURUM) && !yeni_mi("0.0.9") && !yeni_mi("99.0"));
    }

    #[test]
    fn degisir_ve_acilmazsa_doner() {
        let k = std::env::temp_dir().join(format!("{UYGULAMA}-test-guncelle"));
        let _ = std::fs::remove_dir_all(&k);
        std::fs::create_dir_all(&k).unwrap();
        let exe = k.join("a.exe");
        let sistem = |ad: &str| std::fs::read(format!("C:\\Windows\\System32\\{ad}")).unwrap();
        // hostname 0 ile, parametresiz where hata koduyla kapanır
        let (iyi, kotu) = (sistem("hostname.exe"), sistem("where.exe"));
        std::fs::write(&exe, &iyi).unwrap();
        degistir(&exe, &kotu).unwrap();
        assert!(std::fs::read(&exe).unwrap() == kotu);
        assert!(!baslat_ya_da_don(&exe, Duration::from_secs(15)));
        assert!(std::fs::read(&exe).unwrap() == iyi, "eski sürüm geri gelmeli");
        std::thread::sleep(Duration::from_secs(1));
        degistir(&exe, b"exe degil").unwrap();
        assert!(!baslat_ya_da_don(&exe, Duration::from_secs(15)) && std::fs::read(&exe).unwrap() == iyi);
        std::thread::sleep(Duration::from_secs(1));
        degistir(&exe, &iyi).unwrap();
        assert!(baslat_ya_da_don(&exe, Duration::from_secs(15)));
    }

    /// `yayinla.ps1` yüklemeden önce çalıştırır: arkadaşlardaki sürüm bu dosyaları kabul edecek mi
    #[test]
    #[ignore]
    fn yayin_dogrula() {
        let k = PathBuf::from(std::env::var("YAYIN_KLASORU").unwrap());
        let s = surum_oku(&std::fs::read_to_string(k.join("surum.txt")).unwrap(), UYGULAMA, ANAHTAR).expect("imza geçersiz");
        assert_eq!(s.no, SURUM);
        assert!(exe_dogru(&s, &std::fs::read(k.join(format!("{UYGULAMA}-{SURUM}.exe"))).unwrap()));
    }

    /// Gerçek internet: GitHub'ın açık bir sürümünden hesapsız iniyor mu
    #[test]
    #[ignore]
    fn github_indirme() {
        let yol = "/BurntSushi/ripgrep/releases/latest/download/";
        assert!(indir(&format!("{yol}yok"), 4096).is_err());
        let yol = "/BurntSushi/ripgrep/releases/download/14.1.1/ripgrep-14.1.1-x86_64-pc-windows-msvc.zip.sha256";
        assert!(!indir(yol, 4096).unwrap().is_empty() && indir(yol, 10).is_err());
    }

    /// Gerçek yayın: kurulu uygulamanın indireceği dosyalar kabul ediliyor mu
    #[test]
    #[ignore]
    fn yayindan_iner() {
        let b = indir(&adres(None, "surum.txt"), 4096).unwrap();
        let s = surum_oku(&String::from_utf8_lossy(&b), UYGULAMA, ANAHTAR).expect("imza geçersiz");
        assert!(exe_dogru(&s, &indir(&adres(Some(&s.no), &format!("{UYGULAMA}-{}.exe", s.no)), s.boy).unwrap()));
    }

    /// Süren denetim ya da kurulum varken ikincisi başlamaz
    #[test]
    fn tek_is_surer() {
        assert!(basla(Durum::Bakiliyor) && !basla(Durum::Iniyor));
        yaz(Durum::Var("99.0.0".into()));
        assert!(basla(Durum::Iniyor) && !basla(Durum::Bakiliyor));
        yaz(Durum::Bakilmadi);
    }
}
