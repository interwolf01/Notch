//! Argus'un salt okunur bağlantısı. Notch dışına ölçüm ya da işlem adı yazılmaz.
use crate::{ek::Ortak, medya::Resim, sistem::Haber};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::CloseHandle;

use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, CREATE_NO_WINDOW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

pub const ARGUS: &str = r"C:\Program Files\Argus\argus.exe";

pub struct Satir {
    pub ad: String,
    pub deger: String,
    pub oran: f32,
    pub simge: Option<Arc<Resim>>,
}

pub struct Kart {
    pub model: String,
    pub bilgi: [(&'static str, String); 3],
    pub satirlar: Vec<Satir>,
    pub kalan: Option<(String, String)>,
}

struct Uc {
    surec: Child,
    yaz: ChildStdin,
    oku: BufReader<ChildStdout>,
    no: u64,
}
impl Uc {
    fn yeni() -> Option<Self> {
        let mut surec = Command::new(ARGUS)
            .arg("--mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .ok()?;
        let (yaz, oku) = (surec.stdin.take()?, BufReader::new(surec.stdout.take()?));
        let mut u = Self {
            surec,
            yaz,
            oku,
            no: 0,
        };
        u.sor("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "notch", "version": env!("CARGO_PKG_VERSION")}}))?;
        writeln!(
            u.yaz,
            "{}",
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
        )
        .ok()?;
        Some(u)
    }
    fn sor(&mut self, yontem: &str, p: Value) -> Option<Value> {
        self.no += 1;
        writeln!(
            self.yaz,
            "{}",
            json!({"jsonrpc": "2.0", "id": self.no, "method": yontem, "params": p})
        )
        .ok()?;
        loop {
            let mut s = String::new();
            if self.oku.read_line(&mut s).ok()? == 0 {
                return None;
            }
            let mut v: Value = serde_json::from_str(&s).ok()?;
            if v["id"] == self.no {
                return Some(v["result"].take()).filter(|r| !r.is_null());
            }
        }
    }
    fn arac(&mut self, ad: &str, p: Value) -> Option<Value> {
        let r = self.sor("tools/call", json!({"name": ad, "arguments": p}))?;
        if r["isError"] == true {
            return None;
        }
        serde_json::from_str(r["content"][0]["text"].as_str()?).ok()
    }
}
impl Drop for Uc {
    fn drop(&mut self) {
        let _ = self.surec.kill();
        let _ = self.surec.wait();
    }
}

fn surec_yolu(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(HSTRING::from_wide(&b[..n as usize]).ok()?.to_string())
    }
}

fn virgul(v: f64, basamak: usize) -> String {
    format!("{v:.basamak$}").replace('.', iki!(",", "."))
}
fn bellek(mib: f64) -> String {
    if mib >= 1000.0 {
        format!("{} GB", virgul(mib / 1024.0, 1))
    } else {
        format!("{mib:.0} MB")
    }
}
pub fn hiz(kib: f64) -> String {
    if kib >= 1000.0 {
        iki!(format!("{} MB/sn", virgul(kib / 1024.0, 1)), format!("{} MB/s", virgul(kib / 1024.0, 1)))
    } else {
        iki!(format!("{kib:.0} KB/sn"), format!("{kib:.0} KB/s"))
    }
}
fn yuzde(v: f64) -> String {
    crate::dil::yuzde(virgul(v, (v < 9.95) as usize))
}

/// Argus'un yanıtından kart; ayrıca satırların süreç numaraları (simge için)
fn kart(tur: usize, g: &Value, l: &Value) -> (Kart, Vec<u32>) {
    let birim = |v: &Value, b: usize, ad: &str| {
        v.as_f64()
            .map_or("–".into(), |v| format!("{} {ad}", virgul(v, b)))
    };
    let mib = |v: &Value| v.as_f64().map_or("–".into(), bellek);
    let metin = |v: &Value| v.as_str().unwrap_or("").to_string();
    let bos = vec![];
    let en = |d: &Value, f: fn(&Value) -> f64| {
        d.as_array()
            .unwrap_or(&bos)
            .iter()
            .max_by(|a, b| f(a).total_cmp(&f(b)))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let (model, bilgi) = match tur {
        0 => {
            let c = &g["cpu"];
            (
                metin(&c["name"]),
                [
                    (iki!("Sıcaklık", "Temperature"), birim(&c["packageCelsius"], 0, "°C")),
                    (
                        iki!("Saat hızı", "Clock speed"),
                        c["clockMHz"]
                            .as_f64()
                            .map_or("–".into(), |v| format!("{} GHz", virgul(v / 1000.0, 2))),
                    ),
                    (iki!("Güç", "Power"), birim(&c["packageWatts"], 0, "W")),
                ],
            )
        }
        1 => {
            let m = &g["memory"];
            (
                iki!(format!("Toplam {}", mib(&m["totalMiB"])), format!("{} total", mib(&m["totalMiB"]))),
                [
                    (iki!("Kullanılan", "In use"), mib(&m["usedMiB"])),
                    (iki!("Boş", "Available"), mib(&m["availableMiB"])),
                    (iki!("Ayrılan", "Committed"), mib(&m["committedMiB"])),
                ],
            )
        }
        2 => {
            let e = en(&g["gpus"], |x| x["usagePercent"].as_f64().unwrap_or(0.0));
            (
                metin(&e["name"]),
                [
                    (iki!("Sıcaklık", "Temperature"), birim(&e["celsius"], 0, "°C")),
                    (iki!("Ekran belleği", "Video memory"), mib(&e["dedicatedUsedMiB"])),
                    (iki!("Güç", "Power"), birim(&e["watts"], 0, "W")),
                ],
            )
        }
        _ => {
            let a = en(&g["networkAdapters"], |x| {
                x["receiveKiBps"].as_f64().unwrap_or(0.0) + x["sendKiBps"].as_f64().unwrap_or(0.0)
            });
            (
                metin(&a["description"]),
                [
                    (iki!("Yükleme", "Upload"), a["sendKiBps"].as_f64().map_or("–".into(), hiz)),
                    (iki!("Bağlantı", "Connection"), a["name"].as_str().unwrap_or("–").into()),
                    (iki!("Bağlantı hızı", "Link speed"), birim(&a["linkMbps"], 0, iki!("Mb/sn", "Mbps"))),
                ],
            )
        }
    };
    let alan = ["cpuPercent", "memoryMiB", "gpuPercent", "networkKiBps"][tur];
    // Aynı programın süreçleri toplanır; ad ve simge en yoğun sürecinden
    let mut gruplar: Vec<(&str, String, u32, usize, f64)> = vec![];
    for p in l["processes"].as_array().unwrap_or(&bos) {
        let (exe, v) = (
            p["name"].as_str().unwrap_or(""),
            p[alan].as_f64().unwrap_or(0.0),
        );
        if v <= 0.0 {
            continue;
        }
        match gruplar.iter_mut().find(|x| x.0 == exe) {
            Some(x) => {
                x.3 += 1;
                x.4 += v;
            }
            None => gruplar.push((
                exe,
                p["description"]
                    .as_str()
                    .filter(|d| !d.trim().is_empty())
                    .unwrap_or(exe)
                    .to_string(),
                p["pid"].as_u64().unwrap_or(0) as u32,
                1,
                v,
            )),
        }
    }
    gruplar.sort_by(|a, b| b.4.total_cmp(&a.4));
    let yaz = |v: f64| match tur {
        1 => bellek(v),
        3 => hiz(v),
        _ => yuzde(v),
    };
    let kalan = gruplar.split_off(gruplar.len().min(SATIR));
    let ust = gruplar.first().map_or(1.0, |x| x.4);
    let satirlar = gruplar
        .iter()
        .map(|x| Satir {
            ad: if x.3 > 1 {
                format!("{} ({})", x.1, x.3)
            } else {
                x.1.clone()
            },
            deger: yaz(x.4),
            oran: (x.4 / ust) as f32,
            simge: None,
        })
        .collect();
    let kalan = (!kalan.is_empty()).then(|| {
        (
            iki!(format!("{} program daha", kalan.len()), format!("{} more apps", kalan.len())),
            yaz(kalan.iter().map(|x| x.4).sum()),
        )
    });
    (
        Kart {
            model,
            bilgi,
            satirlar,
            kalan,
        },
        gruplar.iter().map(|x| x.2).collect(),
    )
}

const SATIR: usize = 5;
pub const AD: [&str; 4] = ["İşlemci", "Bellek", "Ekran kartı", "Ağ"];
#[derive(Default)]
pub struct Veri {
    pub an: [Option<f64>; 5],
    pub iz: std::collections::VecDeque<[Option<f64>; 5]>,
    pub ayrinti: Option<(usize, Kart)>,
    pub hata: bool,
}
fn degerler(g: &Value) -> [Option<f64>; 5] {
    let gpu = g["gpus"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["usagePercent"].as_f64())
        .max_by(f64::total_cmp);
    let ag = g["networkAdapters"]
        .as_array()
        .into_iter()
        .flatten()
        .max_by(|a, b| {
            let hiz = |x: &Value| {
                x["receiveKiBps"].as_f64().unwrap_or_default()
                    + x["sendKiBps"].as_f64().unwrap_or_default()
            };
            hiz(a).total_cmp(&hiz(b))
        });
    [
        g["cpu"]["usagePercent"].as_f64(),
        g["memory"]["usedPercent"].as_f64(),
        gpu,
        ag.and_then(|a| a["receiveKiBps"].as_f64()),
        ag.and_then(|a| a["sendKiBps"].as_f64()),
    ]
}

pub fn dongu(o: Arc<Mutex<Ortak>>, h: Haber, al: Receiver<Option<usize>>) {
    let mut bag = None;
    let mut iz = std::collections::VecDeque::with_capacity(60);
    let mut simgeler = HashMap::new();
    let mut tekrar = std::time::Instant::now();
    while let Ok(t) = al.recv() {
        let Some(t) = al.try_iter().last().unwrap_or(t) else {
            bag = None;
            simgeler.clear();
            iz.clear();
            o.lock().unwrap().argus = Default::default();
            continue;
        };
        if bag.is_none() {
            if std::time::Instant::now() < tekrar {
                continue;
            }
            bag = Uc::yeni();
        }
        let mut veri = Veri::default();
        if let Some(g) = bag.as_mut().and_then(|b| b.arac("get_overview", json!({}))) {
            veri.an = degerler(&g);
            if iz.len() == 60 {
                iz.pop_front();
            }
            iz.push_back(veri.an);
            veri.iz = iz.clone();
            if let Some(tr) = ["cpu", "memory", "gpu", "network"].get(t) {
                let l = bag
                    .as_mut()
                    .and_then(|b| b.arac("list_processes", json!({"sortBy":tr,"limit":100})))
                    .unwrap_or_default();
                let (mut k, pidler) = kart(t, &g, &l);
                if simgeler.len() > 80 {
                    simgeler.clear()
                }
                for (satir, pid) in k.satirlar.iter_mut().zip(pidler) {
                    if let Some(yol) = surec_yolu(pid) {
                        satir.simge = simgeler
                            .entry(yol.clone())
                            .or_insert_with(|| {
                                crate::arama::kabuk::simge(&yol, 32).ok().map(|px| {
                                    Arc::new(Resim {
                                        px,
                                        n: 32,
                                        renk: 0xffffffff,
                                    })
                                })
                            })
                            .clone();
                    }
                }
                veri.ayrinti = Some((t, k));
            }
        } else {
            bag = None;
            iz.clear();
            tekrar = std::time::Instant::now() + Duration::from_secs(10);
            veri.hata = true;
        }
        o.lock().unwrap().argus = Arc::new(veri);
        h.ver(0, 0);
    }
}

/// Önizleme ve testler için uydurma ölçüm; `tur` kartı doludur
pub fn ornek(tur: usize) -> Veri {
    let an = |t: f64| [Some(44. + t * 15.), Some(92. + t * 3.), Some(17. + t * 6.), Some(2400. + t * 900.), Some(84. + t * 40.)];
    let adlar = ["zen.exe", "claude.exe", "rustc.exe", "Microsoft Defender Antimalware Service", "Steam Client WebHelper", "notch.exe"];
    let surecler: Vec<_> = adlar.iter().enumerate().map(|(i, ad)| {
        let v = (6 - i) as f64;
        json!({"name": ad, "cpuPercent": v * 2., "memoryMiB": v * 230., "gpuPercent": v, "networkKiBps": v * 400.})
    }).collect();
    let g = json!({"cpu": {"name": "AMD Ryzen 7", "packageCelsius": 71, "clockMHz": 4210, "packageWatts": 38},
        "memory": {"totalMiB": 15670, "usedMiB": 12390, "availableMiB": 3280, "committedMiB": 25900},
        "networkAdapters": [{"description": "Wi-Fi 6E Kablosuz Ağ Bağdaştırıcısı 160MHz", "name": "Wi-Fi", "receiveKiBps": 2400, "sendKiBps": 84, "linkMbps": 1201}]});
    Veri { an: an(0.5), iz: (0..60).map(|i| an((i as f64 * 1.3).sin())).collect(), ayrinti: Some((tur, kart(tur, &g, &json!({"processes": surecler})).0)), hata: false }
}

#[cfg(test)]
mod testler {
    use super::*;
    #[test]
    fn olcum_ve_gruplama() {
        let g = json!({"cpu":{"usagePercent":17},"gpus":[{"usagePercent":3},{"usagePercent":52}],"networkAdapters":[{"receiveKiBps":9},{"receiveKiBps":7,"sendKiBps":5}]});
        assert_eq!(
            degerler(&g),
            [Some(17.), None, Some(52.), Some(7.), Some(5.)]
        );
        let (k, _) = kart(
            1,
            &g,
            &json!({"processes":[{"name":"A","memoryMiB":10},{"name":"B","memoryMiB":15},{"name":"A","memoryMiB":9}]}),
        );
        assert_eq!(k.satirlar[0].ad, "A (2)");
        assert_eq!(k.satirlar[0].deger, "19 MB");
    }
    #[test]
    #[ignore]
    fn canli_argus() {
        let mut b = Uc::yeni().unwrap();
        let g = b.arac("get_overview", json!({})).unwrap();
        assert!(degerler(&g).iter().all(Option::is_some));
        for t in ["cpu", "memory", "gpu", "network"] {
            let l = b
                .arac("list_processes", json!({"sortBy":t,"limit":100}))
                .unwrap();
            assert!(l["processes"].is_array());
        }
    }
}
