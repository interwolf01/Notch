//! Claude, Codex ve Antigravity kotası.
//! Claude ve Codex yöntemi Muelle'den uyarlandı (MIT, © 2026 Muelle contributors, lisans: MUELLE-LISANS.txt).
//! Giriş anahtarları yalnızca okunur; saklanmaz, günlüğe yazılmaz, yenilenmez ve yalnızca kendi sunucusuna gönderilir.

use serde_json::Value;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::HSTRING;
use windows::Foundation::Uri;
use windows::Web::Http::Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCookieUsageBehavior};
use windows::Web::Http::{HttpClient, HttpMethod, HttpRequestMessage};

pub const SAYI: usize = 4;
/// Masaüstündeki Claude uygulamasının hesabı terminaldekinden ayrıdır
pub const MASAUSTU: usize = 3;
pub const ADLAR: [&str; SAYI] = ["Claude terminal", "Codex", "Antigravity", "Claude masaüstü"];
/// Sayının neye ait olduğu
pub const HESAPLAR: [&str; SAYI] = ["claude komutunun hesabı", "Codex'e girili hesap", "yalnız Gemini payı", "15 dk'da bir ölçülür"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pencere {
    pub dolu: f32,
    /// Unix saniyesi
    pub sifirlanma: Option<i64>,
}

impl Pencere {
    /// Ekrana yazılan yüzde
    pub fn goster(&self, kalan: bool) -> f32 {
        if kalan { 100.0 - self.dolu } else { self.dolu }
    }
}
pub fn yuzde_eki(kalan: bool) -> &'static str {
    if kalan { iki!("kaldı", "left") } else { iki!("doldu", "used") }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kota {
    pub bes_saat: Option<Pencere>,
    pub hafta: Option<Pencere>,
    /// Son okuma başarısız; eldeki değer eski
    pub eski: bool,
    /// Son başarılı okuma, Unix saniyesi
    pub olcum: i64,
}

impl Kota {
    /// Sıfırlanma anı geçince eldeki yüzde geçersizdir; yeni okumaya kadar bilinmez
    pub fn guncelle(&mut self, simdi: i64) {
        for p in [&mut self.bes_saat, &mut self.hafta] {
            if p.and_then(|p| p.sifirlanma).is_some_and(|s| s <= simdi) { *p = None }
        }
    }
}

pub fn simdi() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub fn oku(i: usize) -> Option<Kota> {
    match i {
        0 => claude(),
        1 => codex(),
        MASAUSTU => claude_masaustu(),
        _ => antigravity(),
    }
}

fn klasor(degisken: &str, ad: &str) -> Option<PathBuf> {
    std::env::var_os(degisken).filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(ad)))
}

fn json_dosyasi(yol: PathBuf) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(yol).ok()?).ok()
}

fn getir(adres: &str, anahtar: Option<&str>, ek: Option<(&str, &str)>) -> Option<Value> {
    let f = HttpBaseProtocolFilter::new().ok()?;
    // Anahtar başka bir adrese yönlendirilmesin
    f.SetAllowAutoRedirect(false).ok()?;
    f.SetAllowUI(false).ok()?;
    f.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies).ok()?;
    f.CacheControl().ok()?.SetReadBehavior(HttpCacheReadBehavior::NoCache).ok()?;
    let istek = HttpRequestMessage::Create(&HttpMethod::Get().ok()?, &Uri::CreateUri(&HSTRING::from(adres)).ok()?).ok()?;
    let b = istek.Headers().ok()?;
    if let Some(a) = anahtar {
        b.TryAppendWithoutValidation(&"Authorization".into(), &format!("Bearer {a}").into()).ok()?;
    }
    b.TryAppendWithoutValidation(&"User-Agent".into(), &"Notch/0.1".into()).ok()?;
    if let Some((ad, deger)) = ek {
        b.TryAppendWithoutValidation(&ad.into(), &deger.into()).ok()?;
    }
    let yanit = HttpClient::Create(&f).ok()?.SendRequestAsync(&istek).ok()?.get().ok()?;
    if !yanit.IsSuccessStatusCode().ok()? {
        return None;
    }
    let metin = yanit.Content().ok()?.ReadAsStringAsync().ok()?.get().ok()?.to_string();
    serde_json::from_str(&metin).ok()
}

fn claude() -> Option<Kota> {
    let oku = || json_dosyasi(klasor("CLAUDE_CONFIG_DIR", ".claude")?.join(".credentials.json"));
    let mut v = oku()?;
    if v.pointer("/claudeAiOauth/expiresAt").and_then(Value::as_i64).is_some_and(|t| t / 1000 < simdi() + 60) {
        claude_yenilet();
        v = oku()?;
    }
    let anahtar = v.pointer("/claudeAiOauth/accessToken")?.as_str()?;
    claude_coz(&getir("https://api.anthropic.com/api/oauth/usage", Some(anahtar), Some(("anthropic-beta", "oauth-2025-04-20")))?)
}

/// Masaüstü uygulaması bu anahtarı kullanmadığı için süresi dolabilir. Anahtarı Notch değil, claude'un kendisi yeniler:
/// `/usage` modele gitmez, kota harcamaz. Ayarlar ve oturum kaydı kapalıdır ki kullanıcının kancaları çalışmasın.
fn claude_yenilet() {
    static SON: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    let mut son = SON.lock().unwrap();
    // Giriş gerçekten geçersizse her okumada yeniden denemesin
    if son.is_some_and(|t| t.elapsed() < Duration::from_secs(1200)) { return }
    *son = Some(Instant::now());
    let yol = |d: &str, y: &str| Some(PathBuf::from(std::env::var_os(d)?).join(y)).filter(|y| y.exists());
    let exe = yol("USERPROFILE", ".local\\bin\\claude.exe").or_else(|| yol("APPDATA", "npm\\node_modules\\@anthropic-ai\\claude-code\\bin\\claude.exe")).unwrap_or("claude".into());
    let _ = calistir(Command::new(exe).args(["-p", "/usage", "--setting-sources", "", "--strict-mcp-config", "--no-session-persistence"]).current_dir(std::env::temp_dir()), 45);
}

fn claude_coz(v: &Value) -> Option<Kota> {
    let p = |ad| {
        let w = v.get(ad)?;
        Some(Pencere { dolu: yuzde(w.get("utilization")?)?, sifirlanma: w.get("resets_at").and_then(Value::as_str).and_then(tarih) })
    };
    dolu_mu(p("five_hour"), p("seven_day"))
}

/// Claude uygulaması kendi hesabının doluluğunu 15 dakikada bir bu dosyaya yazar; içinde giriş anahtarı yoktur
fn claude_masaustu() -> Option<Kota> {
    const DOSYA: &str = "plan-usage-history.json";
    let kok = |d: &str, k: &str| Some(PathBuf::from(std::env::var_os(d)?).join(k));
    let mut yollar = vec![kok("APPDATA", "Claude")?.join(DOSYA)];
    if let Ok(l) = std::fs::read_dir(kok("LOCALAPPDATA", "Claude-Data")?) { yollar.extend(l.flatten().map(|d| d.path().join(DOSYA))) }
    let yol = yollar.into_iter().filter_map(|y| Some((std::fs::metadata(&y).ok()?.modified().ok()?, y))).max()?.1;
    masaustu_coz(&json_dosyasi(yol)?, simdi())
}

/// Dosyada sıfırlanma saati yoktur: pencere süresinden eski ölçüm artık bir şey söylemez
fn masaustu_coz(v: &Value, simdi: i64) -> Option<Kota> {
    let (t, son) = v.get("samples")?.as_array()?.iter().filter_map(|o| Some((o.get("t")?.as_i64()? / 1000, o))).max_by_key(|x| x.0)?;
    let yas = simdi - t;
    let p = |ad: &str, omur: i64| Some(Pencere { dolu: yuzde(son.get("u")?.get(ad)?)?, sifirlanma: None }).filter(|_| yas < omur);
    let k = dolu_mu(p("fh", 5 * 3600), p("sd", 7 * 86_400))?;
    // Uygulama kapalıyken yazmaz; üç ölçüm kaçtıysa eskidir
    Some(Kota { olcum: t, eski: yas > 2700, ..k })
}

fn codex() -> Option<Kota> {
    let v = json_dosyasi(klasor("CODEX_HOME", ".codex")?.join("auth.json"))?;
    let anahtar = v.pointer("/tokens/access_token")?.as_str()?;
    let hesap = v.pointer("/tokens/account_id").and_then(Value::as_str).filter(|h| !h.is_empty());
    codex_coz(&getir("https://chatgpt.com/backend-api/wham/usage", Some(anahtar), hesap.map(|h| ("ChatGPT-Account-ID", h)))?)
}

fn codex_coz(v: &Value) -> Option<Kota> {
    let (mut bes, mut hafta) = (None, None);
    for ad in ["primary_window", "secondary_window"] {
        let Some(w) = v.pointer(&format!("/rate_limit/{ad}")).filter(|w| !w.is_null()) else { continue };
        let p = Pencere { dolu: yuzde(w.get("used_percent")?)?, sifirlanma: w.get("reset_at").and_then(Value::as_i64) };
        // Bazı planlarda ilk pencere haftalıktır: ada değil süreye bakılır
        if w.get("limit_window_seconds").and_then(Value::as_i64).unwrap_or(0) > 86_400 { hafta = Some(p) } else { bes = Some(p) }
    }
    dolu_mu(bes, hafta)
}

/// Komutu penceresiz çalıştırır; süre aşılırsa kapatır
pub fn calistir(k: &mut Command, sn: u64) -> Option<String> {
    const PENCERESIZ: u32 = 0x0800_0000;
    let mut surec = k.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(PENCERESIZ).spawn().ok()?;
    let mut cikti = surec.stdout.take()?;
    let (gonder, al) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut s = String::new();
        let _ = gonder.send(cikti.read_to_string(&mut s).map(|_| s));
    });
    let son = Instant::now() + Duration::from_secs(sn);
    while surec.try_wait().ok()?.is_none() {
        if Instant::now() > son {
            let _ = surec.kill();
            let _ = surec.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    // Komut bitse de arkada bıraktığı süreç çıktıyı açık tutabilir: süresiz beklenmez
    al.recv_timeout(son.saturating_duration_since(Instant::now()).max(Duration::from_secs(1))).ok()?.ok()
}

fn antigravity() -> Option<Kota> {
    antigravity_coz(&serde_json::from_str(&calistir(Command::new("agy").args(["usage", "--json"]), 40)?).ok()?)
}

fn antigravity_coz(v: &Value) -> Option<Kota> {
    let gruplar = v.pointer("/command/data/groups")?.as_array()?;
    let p = |id: &str| {
        let k = gruplar.iter().filter_map(|g| g.get("buckets")?.as_array()).flatten().find(|b| b.get("id").and_then(Value::as_str) == Some(id))?;
        let kalan = k.get("remaining_fraction")?.as_f64()?;
        Some(Pencere { dolu: ((1.0 - kalan) * 100.0).clamp(0.0, 100.0) as f32, sifirlanma: k.get("reset_time").and_then(Value::as_str).and_then(tarih) })
    };
    dolu_mu(p("gemini-5h"), p("gemini-weekly"))
}

fn dolu_mu(bes_saat: Option<Pencere>, hafta: Option<Pencere>) -> Option<Kota> {
    (bes_saat.is_some() || hafta.is_some()).then_some(Kota { bes_saat, hafta, eski: false, olcum: simdi() })
}

fn yuzde(v: &Value) -> Option<f32> {
    v.as_f64().filter(|x| x.is_finite()).map(|x| x.clamp(0.0, 100.0) as f32)
}

/// "2026-12-23T01:00:00.5+00:00" ya da sonu "Z" -> Unix saniyesi
pub fn tarih(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, ay, g) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let sn = n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?;
    let son = s.get(19..)?.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let fark = match son {
        "Z" | "" => 0,
        _ => {
            let k = son.get(1..3)?.parse::<i64>().ok()? * 3600 + son.get(4..6)?.parse::<i64>().ok()? * 60;
            if son.starts_with('-') { -k } else { k }
        }
    };
    // Miladi takvim -> gün sayısı
    let (y, ay) = if ay <= 2 { (y - 1, ay + 9) } else { (y, ay - 3) };
    let (cag, yc) = (y.div_euclid(400), y.rem_euclid(400));
    let gun = cag * 146_097 + yc * 365 + yc / 4 - yc / 100 + (153 * ay + 2) / 5 + g - 1 - 719_468;
    Some(gun * 86_400 + sn - fark)
}

/// Kalan süre: "4 sa 12 dk", "22 dk", "3 gün"
pub fn kalan(sn: i64) -> String {
    let dk = (sn.max(0) + 59) / 60;
    match (dk / 1440, dk / 60, dk % 60) {
        (g, ..) if g > 0 => iki!(format!("{g} gün"), format!("{g} d")),
        (_, 0, d) => iki!(format!("{d} dk"), format!("{d} min")),
        (_, s, 0) => iki!(format!("{s} sa"), format!("{s} h")),
        (_, s, d) => iki!(format!("{s} sa {d} dk"), format!("{s} h {d} min")),
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use serde_json::json;

    #[test]
    fn tarih_cozulur() {
        assert_eq!(tarih("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(tarih("2026-12-23T01:00:00+00:00"), Some(1_797_987_600));
        assert_eq!(tarih("2026-12-23T04:00:00.123456+03:00"), Some(1_797_987_600));
        assert_eq!(tarih("2024-02-29T00:00:00Z"), Some(1_709_164_800));
        assert_eq!(tarih("bozuk"), None);
    }
    #[test]
    fn arkada_kalan_surec_bekletmez() {
        assert_eq!(calistir(Command::new("cmd").args(["/c", "echo tamam"]), 10).unwrap().trim(), "tamam");
        let t = Instant::now();
        assert_eq!(calistir(Command::new("cmd").args(["/c", "start /b ping -n 12 127.0.0.1"]), 2), None);
        assert!(t.elapsed() < Duration::from_secs(8), "{:?}", t.elapsed());
    }
    #[test]
    fn claude_yaniti() {
        let k = claude_coz(&json!({"five_hour": {"utilization": 67.0, "resets_at": "2026-12-23T01:00:00+00:00"}, "seven_day": {"utilization": 27.0, "resets_at": null}})).unwrap();
        assert_eq!(k.bes_saat, Some(Pencere { dolu: 67.0, sifirlanma: Some(1_797_987_600) }));
        assert_eq!(k.hafta, Some(Pencere { dolu: 27.0, sifirlanma: None }));
        assert_eq!(claude_coz(&json!({"error": 1})), None);
    }
    #[test]
    fn codex_penceresi_sureye_gore_ayrilir() {
        let k = codex_coz(&json!({"rate_limit": {"primary_window": {"used_percent": 40, "limit_window_seconds": 604800, "reset_at": 9}, "secondary_window": null}})).unwrap();
        assert_eq!((k.bes_saat, k.hafta), (None, Some(Pencere { dolu: 40.0, sifirlanma: Some(9) })));
    }
    #[test]
    fn antigravity_kalani_doluya_cevirir() {
        let k = antigravity_coz(&json!({"command": {"data": {"groups": [{"buckets": [{"id": "gemini-weekly", "remaining_fraction": 0.75}, {"id": "gemini-5h", "remaining_fraction": 1}]}]}}})).unwrap();
        assert_eq!((k.bes_saat.unwrap().dolu, k.hafta.unwrap().dolu), (0.0, 25.0));
    }
    /// `agy usage --json` çıktısının gerçek biçimi: başlığı "Remaining", değeri kalan paydır
    #[test]
    fn antigravity_yuzde_24_kaldiysa_76_doludur() {
        let v = json!({"command": {"data": {"groups": [
            {"name": "Gemini Models", "buckets": [{"id": "gemini-weekly", "name": "Weekly Limit Remaining", "window": "weekly", "remaining_fraction": 0.24, "reset_time": "2026-12-27T11:52:01Z"}]},
            {"name": "Claude and GPT models", "buckets": [{"id": "3p-weekly", "name": "Weekly Limit Remaining", "remaining_fraction": 0}]}]}}});
        assert_eq!(antigravity_coz(&v).unwrap().hafta.unwrap().dolu.round(), 76.0);
    }
    #[test]
    fn masaustu_son_olcumu_okur() {
        let v = json!({"version": 2, "samples": [{"t": 2_000_000_000, "u": {"fh": 62, "sd": 54}}, {"t": 1_000_000_000, "u": {"fh": 5, "sd": 6}}]});
        let k = masaustu_coz(&v, 2_000_600).unwrap();
        assert_eq!((k.bes_saat.unwrap().dolu, k.hafta.unwrap().dolu, k.eski, k.olcum), (62.0, 54.0, false, 2_000_000));
        assert!(masaustu_coz(&v, 2_003_000).unwrap().eski);
        let k = masaustu_coz(&v, 2_020_000).unwrap();
        assert_eq!((k.bes_saat, k.hafta.unwrap().dolu), (None, 54.0));
        assert_eq!(masaustu_coz(&v, 3_000_000), None);
        assert_eq!(masaustu_coz(&json!({"samples": []}), 0), None);
    }
    #[test]
    fn suresi_gecen_pencere_bilinmez() {
        let mut k = Kota { bes_saat: Some(Pencere { dolu: 80.0, sifirlanma: Some(10) }), hafta: Some(Pencere { dolu: 50.0, sifirlanma: Some(99) }), eski: false, olcum: 0 };
        k.guncelle(10);
        assert_eq!((k.bes_saat, k.hafta.unwrap().dolu), (None, 50.0));
    }
    #[test]
    fn kalan_sure_yazisi() {
        assert_eq!([kalan(30), kalan(3600), kalan(15_120), kalan(300_000)], ["1 dk", "1 sa", "4 sa 12 dk", "3 gün"]);
    }
    /// `cargo test canli -- --ignored --nocapture`: gerçek değerleri yazar
    #[test]
    #[ignore]
    fn canli() {
        for i in 0..SAYI { println!("{} {:?}", ADLAR[i], oku(i)); }
    }
}
