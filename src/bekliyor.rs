//! "Yapay zekâ seni bekliyor": Claude Code ve Codex, izin ya da cevap beklerken `notch.exe --bekliyor claude|codex`
//! komutunu çalıştırır (kanca). Icarus Sohbet aynı kaydı kendisi yollar (`arayuz/src/sistem.rs`). Bu kısa ömürlü süreç açık olan Notch'a haber verip çıkar; karar vermez, bir şey yazmaz.

use crate::mesaj::{App, Mesaj, Yer};
use serde_json::{json, Value};
use std::io::Read;
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// `WM_COPYDATA` başka uygulamalardan da gelebilir: bizimki bu sayıyla tanınır
const IMZA: usize = 0x4E42_454B;

fn uygulama(ad: &str) -> Option<App> {
    match ad { "claude" => Some(App::Claude), "codex" => Some(App::Codex), _ => None }
}

/// Kancanın verdiği kayıttan neyin beklendiği
fn neden(v: &Value) -> &'static str {
    let arac = v["tool_name"].as_str().or_else(|| v["message"].as_str()?.rsplit(' ').next()).unwrap_or("");
    match arac {
        "AskUserQuestion" => iki!("soru soruyor", "has a question"),
        "ExitPlanMode" => iki!("plan onayı istiyor", "wants plan approval"),
        _ => iki!("izin istiyor", "needs permission"),
    }
}

/// Klasörün adı; klasörsüz oturumların uydurma adı kullanıcıya bir şey söylemez
fn proje(v: &Value) -> String {
    let y = v["cwd"].as_str().unwrap_or("");
    let ad = crate::ek::proje(y);
    if ad.starts_with("scratch-") || y.contains("scratch-workspaces") { String::new() } else { ad }
}

pub fn mesaj(app: App, proje: &str, neden: &str, pencere: isize) -> Mesaj {
    let yer = if pencere != 0 { Yer::Pencere(pencere) } else {
        Yer::Kimlik(if app == App::Claude { "Claude_pzs8sxrjxfjjc!Claude" } else { "OpenAI.Codex_2p2nqsd0c76g0!App" }.into())
    };
    Mesaj { app, gonderen: if proje.is_empty() { app.ad().into() } else { proje.into() }, metin: iki!(format!("{} seni bekliyor: {neden}", app.ad()), format!("{} is waiting: {neden}", app.ad())), yer, satir: 0 }
}

/// `--bekliyor`: kancadan gelen kaydı okur, açık Notch'a iletir. Notch kapalıysa sessizce çıkar
pub unsafe fn gonder(ad: &str) {
    if uygulama(ad).is_none() { return }
    let mut ham = vec![];
    let _ = std::io::stdin().take(4_000_000).read_to_end(&mut ham);
    let Ok(v) = serde_json::from_slice::<Value>(&ham) else { return };
    let Some(pencere) = ust_pencere() else { return };
    let Ok(notch) = FindWindowW(w!("Ada"), w!("Notch")) else { return };
    let m = json!({"ad": ad, "proje": proje(&v), "neden": neden(&v), "pencere": pencere}).to_string();
    let d = COPYDATASTRUCT { dwData: IMZA, cbData: m.len() as u32, lpData: m.as_ptr() as *mut _ };
    SendMessageTimeoutW(notch, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 2000, None);
}

/// `WM_COPYDATA` içinden bildirim; bizden değilse ya da bozuksa boş
pub unsafe fn al(lp: LPARAM) -> Option<Mesaj> {
    let d = (lp.0 as *const COPYDATASTRUCT).as_ref()?;
    if d.dwData != IMZA || d.lpData.is_null() || d.cbData > 4096 { return None }
    coz(std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize))
}

fn coz(b: &[u8]) -> Option<Mesaj> {
    let v: Value = serde_json::from_slice(b).ok()?;
    let kisa = |k: &str| crate::mesaj::duzle(v[k].as_str().unwrap_or("")).chars().take(80).collect::<String>();
    Some(mesaj(uygulama(v["ad"].as_str()?)?, &kisa("proje"), &kisa("neden"), v["pencere"].as_i64().unwrap_or(0) as isize))
}

/// Kancayı başlatan uygulamanın penceresi: masaüstünde Claude ya da Codex, uçbirimde uçbirim. Bulunamazsa 0.
/// Icarus Sohbet'in içinden başlatıldıysa boş: o kendisi haber verir, ikinci kez çıkmasın
unsafe fn ust_pencere() -> Option<isize> {
    let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return Some(0) };
    let mut surecler = vec![];
    let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut var = Process32FirstW(s, &mut e).is_ok();
    while var {
        let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
        surecler.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
        var = Process32NextW(s, &mut e).is_ok();
    }
    let _ = CloseHandle(s);
    let mut pid = std::process::id();
    for _ in 0..16 {
        let Some(ust) = surecler.iter().find(|x| x.0 == pid).map(|x| x.1) else { return Some(0) };
        let adi = |ad: &str| surecler.iter().any(|x| x.0 == ust && x.2.eq_ignore_ascii_case(ad));
        if adi("sohbet-motor.exe") { return None }
        // Gezgin her şeyin atasıdır: onun pencereleri aranan değil
        if adi("explorer.exe") { return Some(0) }
        let mut a = (ust, 0isize);
        let _ = EnumWindows(Some(bak), LPARAM(&mut a as *mut _ as isize));
        if a.1 != 0 { return Some(a.1) }
        pid = ust;
    }
    Some(0)
}

unsafe extern "system" fn bak(h: HWND, lp: LPARAM) -> BOOL {
    let a = &mut *(lp.0 as *mut (u32, isize));
    let mut p = 0;
    GetWindowThreadProcessId(h, Some(&mut p));
    let ana = p == a.0 && IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0
        && GetWindow(h, GW_OWNER).map_or(true, |o| o.is_invalid()) && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0;
    if ana { a.1 = h.0 as isize }
    (!ana).into()
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kanca_kaydi_anlasilir() {
        // 2026-12-29'da Claude Code 2.1.358'den alınan gerçek metinler
        let c = |m: &str| neden(&json!({"hook_event_name": "Notification", "notification_type": "permission_prompt", "message": m}));
        assert_eq!(c("Claude needs your permission to use Bash"), "izin istiyor");
        assert_eq!(c("Claude needs your permission to use AskUserQuestion"), "soru soruyor");
        assert_eq!(c("Claude needs your permission to use ExitPlanMode"), "plan onayı istiyor");
        assert_eq!(neden(&json!({"tool_name": "Bash"})), "izin istiyor");
        assert_eq!(neden(&json!({})), "izin istiyor");
        assert_eq!(proje(&json!({"cwd": r"C:\Projeler\Notch"})), "Notch");
        assert_eq!(proje(&json!({"cwd": r"C:\x\scratch-workspaces\a\scratch-2026-12-29-25e501"})), "");
    }

    #[test]
    fn ileti_bildirime_doner() {
        let m = coz(json!({"ad": "claude", "proje": "Notch", "neden": "izin istiyor", "pencere": 42}).to_string().as_bytes()).unwrap();
        assert_eq!((m.gonderen.as_str(), m.metin.as_str(), m.yer), ("Notch", "Claude seni bekliyor: izin istiyor", Yer::Pencere(42)));
        // Pencere bulunamazsa uygulamanın kendisi açılır
        let m = coz(br#"{"ad":"codex"}"#).unwrap();
        assert_eq!((m.gonderen.as_str(), matches!(m.yer, Yer::Kimlik(_))), ("Codex", true));
        assert!(coz(br#"{"ad":"baska"}"#).is_none() && coz(b"bozuk").is_none());
    }

    /// Sohbet'in yolladığı kayıt gerçek pencere işlevinden geçer: 1 dönmezse Sohbet kendi bildirimini de çıkarır
    #[test]
    fn sohbetin_iletisi_alinir() {
        let k = r#"{"ad":"claude","proje":"Fatura \"düzeni\"","neden":"soru soruyor","pencere":42}"#;
        let yolla = |imza: usize| unsafe {
            let d = COPYDATASTRUCT { dwData: imza, cbData: k.len() as u32, lpData: k.as_ptr() as *mut _ };
            crate::pencere(HWND::default(), WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize)).0
        };
        assert_eq!(yolla(IMZA), 0, "ayar kapalı");
        crate::ayar::testte_ac(crate::ayar::Oz::Ajan);
        assert_eq!((yolla(IMZA), yolla(7)), (1, 0));
    }

    /// Testi başlatan uygulamanın penceresini bulur; ekranda bir şey açmaz
    #[test]
    #[ignore]
    fn gercek_pencere_bulunur() {
        unsafe {
            let h = ust_pencere().unwrap();
            let mut b = [0u16; 200];
            let n = GetClassNameW(HWND(h as *mut _), &mut b);
            println!("pencere {h:x}, sınıf {}", String::from_utf16_lossy(&b[..n as usize]));
            assert_ne!(h, 0);
        }
    }
}
