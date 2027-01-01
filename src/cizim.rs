//! Direct2D ile çizim. `Sahne` neyin görüneceğini söyler; ölçü ve renkler `tema.rs`'den gelir.

use crate::dil::{ce, yuzde};
use crate::kota::{kalan, Kota, ADLAR, HESAPLAR, SAYI};
use crate::ayar::Oz;
use crate::ayna::{Hal, Kare};
use crate::ek::{Ajan, HavaHali, Olcum};
use crate::medya::{Parca, Resim};
use crate::mesaj::{App, Mesaj};
use crate::notlar::Not;
use crate::raf::Oge;
use crate::sistem::{Kanal, ANA_SES, SISTEM_SESI};
use crate::tema::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use windows::core::{Interface, Result, HSTRING};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

#[derive(Clone, Copy, PartialEq)]
pub enum KotaHali {
    Okunuyor,
    Yok,
    Var(Kota),
}

#[path = "sayfalar.rs"]
pub mod sayfalar;
#[path = "arama/gorunum.rs"]
mod arama_gorunumu;
#[path = "widget.rs"]
pub mod widget;
#[path = "iz.rs"]
mod iz;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sayfa {
    Ana,
    Raf,
    Pano,
    Notlar,
    Odak,
    Hava,
    Sistem,
    Ayna,
    Kota,
    Ayarlar,
    /// Çubukta yeri yok: kısayolla açılır
    Arama,
}
/// Yazı yazılabilen yerler
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alan {
    Not,
    Sehir,
}
/// Sayfa, simgesi, adı, kapatan ayar
pub const SAYFALAR: [(Sayfa, u16, &str, Option<Oz>); 10] = [
    (Sayfa::Ana, 0xE80F, "Ana", None), (Sayfa::Raf, 0xE8B7, "Raf", Some(Oz::Raf)), (Sayfa::Pano, 0xE77F, "Pano", Some(Oz::Pano)),
    (Sayfa::Notlar, 0xE70B, "Notlar", Some(Oz::Notlar)), (Sayfa::Odak, 0xE916, "Odak", Some(Oz::Odak)), (Sayfa::Hava, 0xE753, "Hava", Some(Oz::Hava)),
    (Sayfa::Sistem, 0xE950, "Sistem", Some(Oz::Sistem)), (Sayfa::Ayna, 0xE722, "Ayna", Some(Oz::Ayna)), (Sayfa::Kota, 0xE945, "Yapay zekâ", Some(Oz::Kota)),
    (Sayfa::Ayarlar, 0xE713, "Ayarlar", None),
];
/// Kapatılmamış sayfalar, kullanıcının çubuk sırasıyla
pub fn sayfalar<'a>(ayar: u32, duzen: &'a crate::duzen::Duzen) -> impl Iterator<Item = (Sayfa, u16, &'static str)> + 'a {
    duzen.sira().filter_map(move |s| {
        let x = SAYFALAR.iter().find(|x| x.0 == s)?;
        x.3.is_none_or(|o| o.var(ayar)).then_some((x.0, x.1, ce(x.2)))
    })
}

/// Tıklanabilen her şey. Çizilirken yeri de kaydedilir; tıklama son kareye göre bulunur.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hedef {
    Sekme(Sayfa),
    Onceki,
    Oynat,
    Sonraki,
    /// Müziğin geldiği uygulamayı değiştirir, sabitler
    Kaynak,
    Sar,
    /// Kanalın kimliği; liste değişse de aynı uygulamayı gösterir
    Kanal(u32),
    Sessiz(u32),
    /// Ses listesinin satır olmayan yeri
    Mikser,
    RafOge(usize),
    RafSil(usize),
    RafTemizle,
    PanoOge(usize),
    PanoTemizle,
    Sure(u32),
    OdakBasla,
    OdakSifirla,
    RafZip,
    Yaz(Alan),
    Not(usize),
    NotSil(usize),
    Denetim(usize),
    /// Sistem sayfasında düzenlemeyi açar, kapatır
    SistemDuzenle,
    /// Düzenlerken: tıklayınca gizlenir ya da görünür, sürükleyince taşınır
    SistemOge(crate::duzen::SistemOge),
    Parlaklik,
    Ayar(Oz),
    /// Ayarlar'ın soldaki bölümü, `ayar::GRUPLAR` sırası
    AyarBolum(usize),
    /// Arama sonucu
    Sonuc(usize),
    /// Kapalı çentik widget'ı
    Widget(crate::duzen::Widget),
    Olcum(usize),
    ArgusKart,
    ArgusAc,
    WidgetYer(crate::duzen::Yer),
    WidgetAyar(crate::duzen::Widget),
    WidgetSec(crate::duzen::Secim),
    /// Ayarlar'da bir yapay zekâ, `kota::ADLAR` sırası
    KotaAyar(usize),
    /// Ayarlar'daki sürüm satırının düğmesi: denetler ya da günceller
    Surum,
}

/// Kapalıyken kısa süre görünen canlı bildirim
#[derive(Clone, PartialEq, Debug)]
pub enum Bildirim {
    Ses(f32, bool),
    Parlaklik(f32),
    Pil(u8, bool),
    Aygit(String),
    Sarki,
    SureDoldu,
    Indirme(String),
    /// Ajanın adı, projesi
    Ajan(&'static str, String),
    /// Başarılıysa atlanan dosya sayısı; başarısızsa None
    Zip(Option<usize>),
    /// Caps, Num ya da Scroll Lock; açık mı
    Kilit(&'static str, bool),
    /// Güç modu: eskisi ve yenisi, `GUC_MODLARI` sırası
    Guc(usize, usize),
    Mesaj(Mesaj),
    /// Yeni sürümün numarası
    Surum(String),
}
impl Bildirim {
    /// Çentiğin bu bildirimdeki boyu; tek bakışlık olanlar tek satır kalır
    pub fn boy(&self) -> (f32, f32) {
        match self {
            Bildirim::Ses(..) | Bildirim::Parlaklik(_) | Bildirim::Kilit(..) | Bildirim::Guc(..) => (BILDIRIM_W, KAPALI.1),
            Bildirim::Sarki => (SARKI_W, GENIS_BILDIRIM.1),
            Bildirim::Mesaj(m) => (GENIS_BILDIRIM.0, GENIS_BILDIRIM.1 + m.satir.saturating_sub(1) as f32 * MESAJ_SATIR),
            _ => GENIS_BILDIRIM,
        }
    }
}
/// Mesaj metninin soldan başlangıcı ve eni; `genis` bildirimin yazısıyla aynı
const MESAJ_X: f32 = KUCUK_KENAR + 48.0;
fn mesaj_w(w: f32) -> f32 {
    w - KUCUK_KENAR - 12.0 - MESAJ_X
}
/// (Odessa'daki numarası, adı, simgesi), güçsüzden güçlüye
pub const GUC_MODLARI: [(usize, &str, u16); 5] = [(6, "Eco", 0xE8BE), (0, "Sessiz", 0xE708), (1, "Dengeli", 0xEC49), (4, "Performans", 0xEC4A), (5, "Turbo", 0xE945)];

#[derive(Clone, Copy)]
pub struct Odak {
    /// Seçilen süre, saniye
    pub toplam: u32,
    pub kalan: f32,
    pub calisiyor: bool,
}
impl Odak {
    pub fn surer(&self) -> bool {
        self.calisiyor || self.kalan < self.toplam as f32
    }
}

#[derive(Clone, Copy)]
pub struct Tarih {
    pub yil: u16,
    pub ay: u16,
    pub gun: u16,
    /// Pazartesi 0
    pub hafta_gunu: u16,
    pub saat: u16,
    pub dakika: u16,
}

/// Argus kartının geçişleri; `g` sıfırken kart yoktur
#[derive(Clone, Default)]
pub struct KartHali {
    pub tur: usize,
    /// Kartın görünürlüğü
    pub g: f32,
    /// Sistem sayfasında mı, kapalı çentiğin altında mı
    pub sayfada: bool,
    /// Seçili kutunun sırası (arada kayar)
    pub yer: f32,
    /// Ölçüm değişirken yeni içeriğin payı ve giden içerik
    pub ic: f32,
    pub eski: Option<(usize, Arc<crate::argus::Veri>)>,
}
impl KartHali {
    pub fn tam(tur: usize) -> Self {
        Self { tur, sayfada: false, g: 1.0, yer: tur as f32, ic: 1.0, eski: None }
    }
}

#[derive(Clone)]
pub struct Sahne {
    pub parca: Option<Parca>,
    pub eski_kapak: Option<Arc<Resim>>,
    pub kotalar: [KotaHali; SAYI],
    pub simdi: i64,
    pub tarih: Tarih,
    /// Gövde boyu
    pub w: f32,
    pub h: f32,
    /// 0 kapalı, 1 açık
    pub acik: f32,
    /// Kapalıyken müzik görünümü
    pub calan: f32,
    /// Açıkken müzik bölümü
    pub muzik: f32,
    /// Yeni kapağın eskisinin yerine geçişi
    pub gecis: f32,
    pub sayfa: Sayfa,
    pub eski_sayfa: Sayfa,
    /// Eski sayfadan yenisine geçiş
    pub sayfa_t: f32,
    /// Seçili sekme zemininin kaçıncı sekmede olduğu; geçerken arada durur
    pub sekme: f32,
    pub bildirim: Option<Bildirim>,
    pub bildirim_t: f32,
    /// Kilit bildirimi: 0 açık halka (kapalı), 1 kilitli (açık); sekerken aralığı aşar
    pub kilit_t: f32,
    /// Güç modu bildirimi: 0 eski mod, 1 yenisi; sekerken aşar
    pub guc_t: f32,
    /// Simgeden açılan halka, 0'dan 1'e
    pub guc_halka: f32,
    /// Yeni bildirimin simgesi, 0'dan 1'e; sekerken aşar
    pub belir: f32,
    /// Ses ya da parlaklık bildirimindeki çubuk
    pub seviye: f32,
    /// Gövde boy değiştiriyor: içerik dışına taşmasın
    pub kirp: bool,
    pub cubuk: [f32; 5],
    /// Üzerine gelinen öğelerin parlaklığı
    pub isik: Vec<(Hedef, f32)>,
    pub basili: Option<Hedef>,
    /// Basılan ya da yeni bırakılan öğe ve ne kadar içeri girdiği
    pub bas: Option<(Hedef, f32)>,
    pub kanallar: Vec<Kanal>,
    pub raf: Vec<Oge>,
    pub pano: Vec<crate::pano::Oge>,
    pub kopyalanan: Option<usize>,
    /// Raf ya da panonun yatay, ses listesinin dikey kayması
    pub kaydir: f32,
    pub odak: Odak,
    /// Ekrana dosya sürükleniyor
    pub suruklenen: bool,
    /// Açık özellikler
    pub ayar: u32,
    /// Cam efekti: pencerenin arkasının küçültülmüş görüntüsü
    pub arka: Option<Arc<Kare>>,
    /// 0 ekranın üstüne saklı, 1 yerinde
    pub cikik: f32,
    /// Çalan şarkının o anki satırı
    pub soz: Option<String>,
    pub yazan: Option<(Alan, String)>,
    pub notlar: Vec<Not>,
    pub hava: HavaHali,
    pub olcum: Olcum,
    pub argus: Arc<crate::argus::Veri>,
    pub kart: KartHali,
    /// Açık/kapalı düğmelerin hâli (`sayfalar::hal_yeri`); kullanılamıyorsa boş
    pub denetim: [Option<bool>; 8],
    /// Ekranın parlaklığı; ayarlanamayan ekranda yok
    pub parlak: Option<f32>,
    pub ajanlar: Vec<Ajan>,
    pub ayna: Hal,
    pub arama: crate::arama::Gorunus,
    pub duzen: crate::duzen::Duzen,
    pub pil: Option<(u8, bool)>,
    /// Ses düzeyi, sessiz mi
    pub ses: Option<(f32, bool)>,
    pub bekleyen_not: usize,
    pub calisan_ajan: usize,
    pub ustunde_widget: Option<crate::duzen::Widget>,
    pub suruklenen_ayar: Option<Hedef>,
    pub sistem_duzen: bool,
    pub ayar_bolum: usize,
    pub guncelleme: crate::guncelle::Durum,
}
impl Sahne {
    fn isik(&self, h: Hedef) -> f32 {
        self.isik.iter().find(|x| x.0 == h).map_or(0.0, |x| x.1)
    }
    fn basik(&self, h: Hedef) -> f32 {
        self.bas.filter(|b| b.0 == h).map_or(1.0, |b| 1.0 - 0.12 * b.1)
    }
    /// Ana sayfanın görünürlüğü
    fn ana(&self) -> f32 {
        let (gelen, giden) = self.sayfa_payi();
        f32::max(if self.sayfa == Sayfa::Ana { gelen } else { 0.0 }, if self.eski_sayfa == Sayfa::Ana { giden } else { 0.0 })
    }
    /// Gelen ve giden sayfanın görünürlüğü; biri diğerinin aynası. Ortada üst üste binerler ki gövde bir an boş kalmasın
    fn sayfa_payi(&self) -> (f32, f32) {
        (dilim(self.sayfa_t, 0.12, 0.95), 1.0 - dilim(self.sayfa_t, 0.05, 0.88))
    }
    /// Görünenin ne kadarı arama
    fn arama_payi(&self) -> f32 {
        match (self.sayfa, self.eski_sayfa) { (Sayfa::Arama, Sayfa::Arama) => 1.0, (Sayfa::Arama, _) => kis(self.sayfa_t), (_, Sayfa::Arama) => 1.0 - kis(self.sayfa_t), _ => 0.0 }
    }
    /// Gelen ve giden sayfanın yana kayması: sağdaki sekme sağdan gelir. Giden, gelenin aynası: yarıda geri dönünce ikisi de sıçramaz.
    /// Aramanın sekmesi yok, yerinde belirir
    fn kayma(&self) -> (f32, f32) {
        let yer = |s: Sayfa| sayfalar(self.ayar, &self.duzen).position(|x| x.0 == s);
        let (Some(yeni), Some(eski)) = (yer(self.sayfa), yer(self.eski_sayfa)) else { return (0.0, 0.0) };
        let (yol, t) = ((yeni as f32 - eski as f32).clamp(-1.0, 1.0) * SAYFA_KAYMA, kis(self.sayfa_t));
        ((1.0 - t) * yol, -t * yol)
    }
}

/// Ana sayfanın sütunları; müzik de yoksa takvim hep durur ki sayfa boş kalmasın
fn sutunlar(muzik: bool, ayar: u32) -> (bool, bool) {
    let m = Oz::Mikser.var(ayar);
    (m, Oz::Takvim.var(ayar) || !(muzik || m))
}

/// Kota sayfasında bir servisin eni; dördü ve ajan sütunu birlikteyken pencereye sığsın diye daralır
fn kota_bloku(n: usize, ajan: bool) -> f32 {
    ((ANA_W - 2.0 * KOTA_KENAR - if ajan { AJAN_W } else { 0.0 }) / n.max(1) as f32).min(KOTA_BLOK)
}
fn kota_sutunu(n: usize, ajan: bool) -> f32 {
    2.0 * KOTA_KENAR + if n == 0 { 280.0 } else { n as f32 * kota_bloku(n, ajan) }
}

pub fn sayfa_genisligi(s: Sayfa, muzik: bool, ayar: u32, duzen: &crate::duzen::Duzen, ajan: bool) -> f32 {
    match s {
        Sayfa::Ana => {
            let (m, t) = sutunlar(muzik, ayar);
            let w = [(muzik, METIN_X + METIN_W - KENAR), (m, MIKSER_W), (t, TAKVIM_W)].iter().filter(|x| x.0).map(|x| x.1 + 40.0).sum::<f32>();
            w - 40.0 + 2.0 * KENAR
        }
        Sayfa::Notlar => NOTLAR_W,
        Sayfa::Hava => HAVA_W,
        // Genişliği seçilen öğelere bağlı: `SistemYeri`
        Sayfa::Sistem => SISTEM_EN_AZ,
        Sayfa::Ayna => AYNA_BOY.0,
        Sayfa::Ayarlar => AYAR_W,
        Sayfa::Raf => RAF_W,
        Sayfa::Pano => PANO_W,
        Sayfa::Odak => ODAK_W,
        Sayfa::Arama => crate::arama::W,
        Sayfa::Kota => kota_sutunu(duzen.acik_servisler().len(), ajan) + if ajan { AJAN_W } else { 0.0 },
    }
}
pub fn sayfa_yuksekligi(s: Sayfa) -> f32 {
    match s {
        Sayfa::Notlar => UZUN_H,
        Sayfa::Ayarlar => AYAR_H,
        Sayfa::Ayna => AYNA_BOY.1,
        Sayfa::Arama => crate::arama::GIRIS_H,
        _ => ACIK_H,
    }
}

/// Raf, pano ya da notlarda en çok ne kadar kayılabilir
pub fn en_cok_kayma(s: Sayfa, n: usize) -> f32 {
    if s == Sayfa::Ana { return (n as f32 * SES_ADIM - KAPAK + SES_H).max(0.0) }
    if s == Sayfa::Notlar { return (n as f32 * NOT_H - (UZUN_H - UST - 52.0)).max(0.0) }
    let (kart, w) = if s == Sayfa::Raf { (RAF_KART, RAF_W) } else { (PANO_KART, PANO_W) };
    (n as f32 * (kart + 8.0) - 8.0 - (w - 2.0 * KENAR - 40.0)).max(0.0)
}

const GUNLER: [&str; 7] = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];
const AYLAR: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];

/// Çevrilmesi gereken sabitler
#[cfg(test)]
pub fn sabit_yazilar() -> impl Iterator<Item = &'static str> {
    GUNLER.into_iter().chain(AYLAR).chain(sayfalar::sabitler())
}

fn ay_uzunlugu(y: u16, a: u16) -> i32 {
    match a {
        2 => if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) { 29 } else { 28 },
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
/// Bu haftanın pazartesiden pazara ayın kaçı olduğu
fn hafta(t: Tarih) -> [i32; 7] {
    let bu = ay_uzunlugu(t.yil, t.ay);
    let once = if t.ay == 1 { 31 } else { ay_uzunlugu(t.yil, t.ay - 1) };
    std::array::from_fn(|i| match t.gun as i32 - t.hafta_gunu as i32 + i as i32 {
        g if g < 1 => g + once,
        g if g > bu => g - bu,
        g => g,
    })
}

fn sayac(sn: f32) -> String {
    let s = sn.ceil() as u32;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn zip_bildirimi(atlanan: Option<usize>) -> (&'static str, String, u32) {
    match atlanan {
        Some(0) => (iki!("Zip hazır", "Zip ready"), iki!("İndirilenler'e kaydedildi", "Saved to Downloads").into(), BASARI),
        Some(n) => (iki!("Zip hazır", "Zip ready"), iki!(format!("{n} dosya bulunamadı, kalanı içinde"), format!("{n} files were missing, the rest is inside")), VURGU),
        None => (iki!("Zip yapılamadı", "Could not create the zip"), String::new(), TEHLIKE),
    }
}

fn soluk(c: u32, a: f32) -> u32 {
    (c & 0xFF_FFFF) | (((c >> 24) as f32 * kis(a)) as u32) << 24
}

/// İki dolu rengin arası
fn karis(a: u32, b: u32, t: f32) -> u32 {
    [16, 8, 0].iter().fold(0xFF, |r, k| r << 8 | ara((a >> k & 0xFF) as f32, (b >> k & 0xFF) as f32, t).round() as u32)
}

pub type Kutu = (f32, f32, f32, f32);

pub fn ara(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn kis(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
/// t'nin a-b arasını 0-1'e yayar
fn dilim(t: f32, a: f32, b: f32) -> f32 {
    let x = kis((t - a) / (b - a));
    x * x * (3.0 - 2.0 * x)
}

/// Gövdenin ekranın üstüne uzaklığı
pub fn bosluk(ayar: u32) -> f32 {
    if Oz::Hap.var(ayar) { HAP_BOSLUK } else { 0.0 }
}

pub fn pencere_boyu() -> (f32, f32) {
    (ANA_W + 2.0 * PAY, (AYAR_H + SEKME_ARA + SEKME_H + 24.0).max(crate::arama::EN_UZUN_H + PAY) + HAP_BOSLUK)
}

/// Önceki, oynat, sonraki düğmelerinin merkezi ve yarıçapı
fn dugmeler(sure_var: bool) -> [(f32, f32, f32); 3] {
    let (x, y) = (METIN_X + METIN_W / 2.0, if sure_var { UST + 95.0 } else { UST + 82.0 });
    [(x - 56.0, y, 17.0), (x, y, 20.0), (x + 56.0, y, 17.0)]
}

fn renk(c: u32, a: f32) -> D2D1_COLOR_F {
    let k = |s: u32| ((c >> s) & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: k(16), g: k(8), b: k(0), a: k(24) * a }
}
fn nokta(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}
fn dikdortgen((x, y, w, h): Kutu) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}
fn ozellik(cpu: bool, hedef: bool) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: match (cpu, hedef) {
            (true, _) => D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            (_, true) => D2D1_BITMAP_OPTIONS_TARGET,
            _ => D2D1_BITMAP_OPTIONS_NONE,
        },
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Hiza {
    Sol,
    Orta,
    Sag,
}

struct Ekran {
    zincir: IDXGISwapChain1,
    hedef: ID2D1Bitmap1,
    // Bırakılırsa görüntü kaybolur
    _dcomp: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual),
}

type GolgeAnahtar = (u32, u32, u32, u32, bool);

pub struct Cizer {
    fab: ID2D1Factory1,
    c: ID2D1DeviceContext,
    firca: ID2D1SolidColorBrush,
    yuvarlak: ID2D1StrokeStyle1,
    kesik: ID2D1StrokeStyle1,
    dw: IDWriteFactory,
    bicimler: HashMap<(u32, i32, Hiza, bool), IDWriteTextFormat>,
    olc_bicimler: RefCell<HashMap<(u32, i32), IDWriteTextFormat>>,
    paragraf_bicimler: HashMap<u32, IDWriteTextFormat>,
    resimler: Vec<(Arc<Resim>, ID2D1Bitmap1)>,
    /// Panodaki fotoğrafların küçükleri
    fotolar: Vec<(Arc<Kare>, ID2D1Bitmap1)>,
    golge_efekti: ID2D1Effect,
    bulanik_efekti: ID2D1Effect,
    opak_efekti: ID2D1Effect,
    /// Bulanıklaştırılmış arka cam önbelleği: her karede yeniden bulanıklaştırılmaz
    cam_onbellek: Option<(Arc<Kare>, ID2D1Bitmap1)>,
    /// Yarı çözünürlükte yeniden kullanılan gölge hedefi ve son çizilen anahtarı
    golge_bmp: Option<ID2D1Bitmap1>,
    golge_son: Option<(GolgeAnahtar, Kutu, (f32, f32))>,
    ekran: Option<Ekran>,
    olcek: f32,
    /// Son karedeki tıklanabilir yerler; gövdenin sol üstüne göre
    pub hedefler: Vec<(Kutu, Hedef)>,
}

unsafe fn zincir_hedefi(c: &ID2D1DeviceContext, zincir: &IDXGISwapChain1) -> Result<ID2D1Bitmap1> {
    let mut o = ozellik(false, true);
    o.bitmapOptions |= D2D1_BITMAP_OPTIONS_CANNOT_DRAW;
    c.CreateBitmapFromDxgiSurface(&zincir.GetBuffer::<IDXGISurface>(0)?, Some(&o))
}

impl Cizer {
    /// `hwnd` yoksa yalnızca dosyaya çizer
    pub fn yeni(hwnd: Option<HWND>, olcek: f32) -> Result<Self> {
        unsafe {
            let mut d3d = None;
            // Sürücü kendi iş parçacıklarını açmasın: bu kadar küçük çizimde yalnızca bellek harcar
            let bayrak = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
            // Tümleşik kart: NVIDIA'da kareler 60'ta takılıyordu, büyük kart da boşuna uyanıyordu
            let kart: Option<IDXGIAdapter> = CreateDXGIFactory1::<IDXGIFactory6>().and_then(|f| f.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER)).ok();
            D3D11CreateDevice(kart.as_ref(), if kart.is_some() { D3D_DRIVER_TYPE_UNKNOWN } else { D3D_DRIVER_TYPE_HARDWARE }, HMODULE::default(), bayrak, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None)?;
            let d3d = d3d.unwrap();
            let dxgi: IDXGIDevice = d3d.cast()?;
            let fab: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let c = fab.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            c.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let ekran = match hwnd {
                None => None,
                Some(hwnd) => {
                    let (w, h) = pencere_boyu();
                    let f: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
                    let zincir = f.CreateSwapChainForComposition(&d3d, &DXGI_SWAP_CHAIN_DESC1 {
                        Width: (w * olcek).ceil() as u32,
                        Height: (h * olcek).ceil() as u32,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                        BufferCount: 2,
                        Scaling: DXGI_SCALING_STRETCH,
                        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                        ..Default::default()
                    }, None)?;
                    let hedef = zincir_hedefi(&c, &zincir)?;
                    let dc: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
                    let t = dc.CreateTargetForHwnd(hwnd, true)?;
                    let v = dc.CreateVisual()?;
                    v.SetContent(&zincir)?;
                    t.SetRoot(&v)?;
                    dc.Commit()?;
                    Some(Ekran { zincir, hedef, _dcomp: (dc, t, v) })
                }
            };
            let golge_efekti = c.CreateEffect(&CLSID_D2D1Shadow)?;
            let _ = golge_efekti.SetValue(D2D1_SHADOW_PROP_OPTIMIZATION.0 as u32, D2D1_PROPERTY_TYPE_UNKNOWN, &D2D1_SHADOW_OPTIMIZATION_SPEED.0.to_ne_bytes());
            let bulanik_efekti = c.CreateEffect(&CLSID_D2D1GaussianBlur)?;
            let opak_efekti = c.CreateEffect(&CLSID_D2D1ColorMatrix)?;
            let mut z = Self {
                firca: c.CreateSolidColorBrush(&renk(!0, 1.0), None)?,
                yuvarlak: fab.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 {
                    startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default()
                }, None)?,
                kesik: fab.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 {
                    startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, dashStyle: D2D1_DASH_STYLE_CUSTOM, ..Default::default()
                }, Some(&[4.0, 4.0]))?,
                dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                bicimler: HashMap::new(),
                olc_bicimler: RefCell::new(HashMap::new()),
                paragraf_bicimler: HashMap::new(),
                resimler: Vec::new(),
                fotolar: Vec::new(),
                golge_efekti,
                bulanik_efekti,
                opak_efekti,
                cam_onbellek: None,
                golge_bmp: None,
                golge_son: None,
                ekran, fab, c, olcek, hedefler: vec![],
            };
            // İlk açılıştaki takılmayı önler: gölge, bulanıklık gölgelendiricileri ve yazı tipleri önceden ısınır
            if hwnd.is_some() { let _ = z.isit(); }
            Ok(z)
        }
    }

    /// Başka ölçekli ekrana geçiş: yalnız ölçeğe bağlı yüzeyler yenilenir. Hatada nesne yeniden kurulmalı.
    pub fn olcekle(&mut self, olcek: f32) -> Result<()> {
        self.olcek = olcek;
        (self.golge_bmp, self.golge_son, self.cam_onbellek) = (None, None, None);
        let Some(Ekran { zincir, hedef, _dcomp }) = self.ekran.take() else { return Ok(()) };
        // Eski yüzey tutulurken zincir boy değiştiremez
        drop(hedef);
        let (w, h) = pencere_boyu();
        unsafe {
            zincir.ResizeBuffers(0, (w * olcek).ceil() as u32, (h * olcek).ceil() as u32, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            let hedef = zincir_hedefi(&self.c, &zincir)?;
            self.ekran = Some(Ekran { zincir, hedef, _dcomp });
        }
        Ok(())
    }

    unsafe fn isit(&mut self) -> Result<()> {
        let boy = D2D_SIZE_U { width: 16, height: 16 };
        let gecici = self.c.CreateBitmap(boy, None, 0, &ozellik(false, true))?;
        let kaynak = self.c.CreateBitmap(boy, None, 0, &ozellik(false, false))?;
        self.c.SetTarget(&gecici);
        self.c.BeginDraw();
        self.c.Clear(Some(&renk(0, 0.0)));
        self.golge_efekti.SetInput(0, &kaynak, true);
        self.bas(&self.golge_efekti.GetOutput()?, (0.0, 0.0));
        self.golge_efekti.SetInput(0, None, true);
        self.bulanik_efekti.SetInput(0, &kaynak, true);
        self.opak_efekti.SetInput(0, &self.bulanik_efekti.GetOutput()?, true);
        self.bas(&self.opak_efekti.GetOutput()?, (0.0, 0.0));
        self.opak_efekti.SetInput(0, None, true);
        self.bulanik_efekti.SetInput(0, None, true);
        let _ = self.simge(0xE80F, (8.0, 8.0), 14.0, METIN);
        let _ = self.yazi("0", (0.0, 0.0, 16.0, 16.0), 12.0, 600, Hiza::Sol, false, METIN);
        let _ = self.yazi("0", (0.0, 0.0, 16.0, 16.0), 20.0, 600, Hiza::Sol, true, METIN);
        let _ = self.c.EndDraw(None, None);
        self.c.SetTarget(None);
        Ok(())
    }

    /// Ekrana çizer; tazelemeyi bekler. Hata ekran kartının değiştiğini gösterir: nesne yeniden kurulmalı.
    pub fn goster(&mut self, s: &Sahne) -> Result<()> {
        let Some(e) = &self.ekran else { return Ok(()) };
        let (hedef, zincir) = (e.hedef.clone(), e.zincir.clone());
        self.ciz(s, &hedef, None)?;
        unsafe {
            // Present(1) 180 Hz ekranda da 60'ta kalıyordu; masaüstünün kendi yenilemesi beklenir
            zincir.Present(0, DXGI_PRESENT(0)).ok()?;
            let bas = std::time::Instant::now();
            // Ekran kapalıyken beklemez: boşa dönmesin
            if DCompositionWaitForCompositorClock(None, 50) != 0 || bas.elapsed().as_micros() < 20 { std::thread::sleep(std::time::Duration::from_millis(4)) }
        }
        Ok(())
    }

    /// Ekranda göstermeden kare başına süre (ms): yalnız işlemci, ekran kartıyla birlikte
    pub fn hiz(&mut self, kareler: &[Sahne]) -> Result<(f32, f32)> {
        let (w, h) = pencere_boyu();
        let boy = D2D_SIZE_U { width: (w * self.olcek) as u32, height: (h * self.olcek) as u32 };
        unsafe {
            let hedef = self.c.CreateBitmap(boy, None, 0, &ozellik(false, true))?;
            let oku = self.c.CreateBitmap(boy, None, 0, &ozellik(true, false))?;
            for s in kareler { self.ciz(s, &hedef, None)? }
            let bas = std::time::Instant::now();
            for s in kareler { self.ciz(s, &hedef, None)? }
            let islemci = bas.elapsed().as_secs_f32();
            // Okuma, kuyruktaki bütün çizimin bitmesini bekletir
            oku.CopyFromBitmap(None, &hedef, None)?;
            oku.Map(D2D1_MAP_OPTIONS_READ)?;
            oku.Unmap()?;
            let n = kareler.len() as f32 / 1000.0;
            Ok((islemci / n, bas.elapsed().as_secs_f32() / n))
        }
    }

    /// Önizleme: BMP dosyasına çizer
    pub fn dosyaya(&mut self, s: &Sahne, zemin: u32, yol: &std::path::Path) -> Result<()> {
        let (w, h, px) = self.piksellere(s, Some(zemin))?;
        let mut b = b"BM".to_vec();
        for x in [54 + w * h * 4, 0, 54, 40, w, h.wrapping_neg(), 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { b.extend(x.to_le_bytes()) }
        b.extend(px);
        std::fs::write(yol, b).map_err(|e| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, e.to_string()))
    }

    /// Ekranda göstermeden çizer: en, boy (ekrandaki pencereninki), ön çarpımlı BGRA
    pub fn piksellere(&mut self, s: &Sahne, zemin: Option<u32>) -> Result<(u32, u32, Vec<u8>)> {
        let (w, h) = pencere_boyu();
        let boy = D2D_SIZE_U { width: (w * self.olcek).ceil() as u32, height: (h * self.olcek).ceil() as u32 };
        unsafe {
            let hedef = self.c.CreateBitmap(boy, None, 0, &ozellik(false, true))?;
            let oku = self.c.CreateBitmap(boy, None, 0, &ozellik(true, false))?;
            self.ciz(s, &hedef, zemin)?;
            oku.CopyFromBitmap(None, &hedef, None)?;
            let m = oku.Map(D2D1_MAP_OPTIONS_READ)?;
            let mut px = Vec::with_capacity((boy.width * boy.height * 4) as usize);
            for y in 0..boy.height { px.extend_from_slice(std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), boy.width as usize * 4)) }
            oku.Unmap()?;
            Ok((boy.width, boy.height, px))
        }
    }

    fn ciz(&mut self, s: &Sahne, hedef: &ID2D1Bitmap1, zemin: Option<u32>) -> Result<()> {
        let c = self.c.clone();
        let (pw, _) = pencere_boyu();
        let sol = (pw - s.w) / 2.0;
        let a = kis(s.acik);
        let ust = bosluk(s.ayar);
        // Havadaki hapın kapalıyken de hafif gölgesi olur
        let golge = if ust > 0.0 { a.max(0.5) } else { a };
        let cam = dilim(a, 0.35, 1.0);
        let k = 1.0 - dilim(a, 0.0, 0.35);
        let b = kis(s.bildirim_t);
        let kapali_opak = k * (1.0 - dilim(b, 0.0, 0.5));
        let kapali_bul = (1.0 - k) * 5.0 + b * 3.0;
        let bildirim_opak = if s.bildirim_t > 0.01 { k * dilim(b, 0.3, 1.0) } else { 0.0 };
        let bildirim_bul = (1.0 - k) * 5.0 + (1.0 - b) * 4.0;
        let gt = kis(s.sayfa_t);
        let g = dilim(a, 0.3, 0.95);
        let (acik_y, eski_y) = s.sayfa_payi();
        let acik_opak = if a > 0.01 { g * acik_y } else { 0.0 };
        let acik_bul = (1.0 - g) * 7.0 + (1.0 - acik_y) * 6.0;
        let acik_boy = ara(0.9, 1.0, a);
        let (gelen_x, giden_x) = s.kayma();
        let eski_opak = if a > 0.01 && gt < 0.99 { g * eski_y } else { 0.0 };
        let eski_bul = (1.0 - g) * 7.0 + (1.0 - eski_y) * 6.0;
        let cubuk = 1.0 - s.arama_payi();
        let sekme_g = if a > 0.01 && cubuk > 0.0 { dilim(a, 0.55, 1.0) * cubuk } else { 0.0 };
        let sekme_bul = (1.0 - sekme_g) * 4.0;
        let sekme_boy = ara(0.8, 1.0, a);
        let hap_g = 1.0 - dilim(a, 0.0, 0.45);
        let liste_gerek = |opak: f32, bul: f32, boy: f32| opak >= 0.004 && (opak < 0.996 || bul > 0.15 || (boy - 1.0).abs() > 0.001);

        let sonuc = unsafe {
            c.SetDpi(96.0, 96.0);
            let govde = self.govde(s, true)?;
            // Cam ve gölge önbellekleri ana çizimden önce güncellenir
            if let Some(arka) = s.arka.as_ref().filter(|_| cam > 0.0) {
                self.cam_hazirla(arka)?;
            } else if s.arka.is_none() {
                self.cam_onbellek = None;
            }
            if golge > 0.01 {
                self.golge_hazirla(s, &govde, a, golge)?;
            }
            // Yalnız bulanıklaşan, solan ya da ölçeklenen içerikler komut listesine gider; durağanlar doğrudan çizilir
            self.hedefler.clear();
            let kapali_cl = if liste_gerek(kapali_opak, kapali_bul, 1.0) { Some(self.liste(|z| z.kapali_icerik(s))?) } else { None };
            let bildirim_cl = if liste_gerek(bildirim_opak, bildirim_bul, 1.0) { Some(self.liste(|z| z.bildirim(s))?) } else { None };
            let eski_cl = if liste_gerek(eski_opak, eski_bul, acik_boy) {
                let l = self.liste(|z| z.sayfa(s, s.eski_sayfa))?;
                self.hedefler.clear();
                Some(l)
            } else { None };
            if a > 0.01 { self.hedefler.clear(); }
            let acik_cl = if liste_gerek(acik_opak, acik_bul, acik_boy) || acik_opak >= 0.004 && gelen_x.abs() > 0.02 { Some(self.liste(|z| z.sayfa(s, s.sayfa))?) } else { None };
            let sekmeler_cl = if liste_gerek(sekme_g, sekme_bul, sekme_boy) { Some(self.liste(|z| z.sekmeler(s))?) } else { None };

            let kart_g = kis(s.kart.g) * if s.kart.sayfada { dilim(a, 0.6, 1.0) } else { hap_g * (1.0 - kis(s.bildirim_t)) };
            let kart_yeri = if kart_g >= 0.004 { widget::kart_yeri(&s.duzen, s, |m| self.olc(m, 12.0, 600)) } else { None };
            let kart_cl = match kart_yeri {
                Some(((x, _, w), _)) if kart_g < 0.996 => {
                    let tut = self.hedefler.len();
                    let l = self.liste(|z| z.iz_kart(s, (x, w)))?;
                    self.hedefler.truncate(tut);
                    Some(l)
                }
                _ => None,
            };

            c.SetTarget(hedef);
            c.BeginDraw();
            c.Clear(Some(&zemin.map_or(renk(0, 0.0), |z| renk(z, 1.0))));
            let ust_y = ust + (kis(s.cikik) - 1.0) * (s.h + 8.0 + ust);
            let yer = Matrix3x2 { M11: self.olcek, M12: 0.0, M21: 0.0, M22: self.olcek, M31: sol * self.olcek, M32: ust_y * self.olcek };
            c.SetTransform(&yer);
            if golge > 0.01 {
                if let (Some(bmp), Some((_, dst, src))) = (&self.golge_bmp, self.golge_son) {
                    let dy = ara(2.0, 6.0, a);
                    c.DrawBitmap(bmp, Some(&dikdortgen((dst.0, dst.1 + dy, dst.2, dst.3))), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, Some(&dikdortgen((0.0, 0.0, src.0, src.1))), None);
                }
            }
            c.FillGeometry(&govde, self.renkle(ZEMIN, 1.0), None);
            if cam > 0.0 && self.cam_onbellek.is_some() { self.cam(s, &govde, cam, sol, ust_y)? }
            // Koyu pencerelerin üstünde gövde kaybolmasın
            c.DrawGeometry(&self.govde(s, false)?, self.renkle(KENAR_CIZGISI, 1.0), 1.0, None);

            // Gövde dışına taşabilecek geçişlerde kırpma katmanı açılır; durağan açık/kapalı karelerde sıfır katman maliyeti
            let kirp = s.kirp || (a > 0.01 && a < 0.99) || gt < 0.99 || (s.bildirim_t > 0.01 && s.bildirim_t < 0.99);
            let mut maske = kirp.then(|| D2D1_LAYER_PARAMETERS1 {
                contentBounds: D2D_RECT_F { left: -KULAK.1 - 2.0, top: -2.0, right: s.w + KULAK.1 + 2.0, bottom: s.h + 2.0 },
                geometricMask: std::mem::ManuallyDrop::new(govde.cast().ok()),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                ..Default::default()
            });
            if let Some(m) = &maske { c.PushLayer(m, None); }
            if let Some(l) = &kapali_cl {
                self.katman(l, kapali_opak, kapali_bul, 1.0, (s.w / 2.0, 0.0), 0.0)?;
            } else if kapali_opak >= 0.004 {
                self.kapali_icerik(s)?;
            }
            if let Some(l) = &bildirim_cl {
                self.katman(l, bildirim_opak, bildirim_bul, 1.0, (s.w / 2.0, 0.0), 0.0)?;
            } else if bildirim_opak >= 0.004 {
                self.bildirim(s)?;
            }
            if let Some(l) = &acik_cl {
                self.katman(l, acik_opak, acik_bul, acik_boy, (s.w / 2.0, 0.0), gelen_x)?;
            } else if acik_opak >= 0.004 {
                self.sayfa(s, s.sayfa)?;
            }
            if let Some(e) = &eski_cl {
                self.katman(e, eski_opak, eski_bul, acik_boy, (s.w / 2.0, 0.0), giden_x)?;
            } else if eski_opak >= 0.004 {
                let tut = self.hedefler.len();
                self.sayfa(s, s.eski_sayfa)?;
                self.hedefler.truncate(tut);
            }
            self.ortak_icerik(s)?;
            if let Some(m) = maske.take() {
                c.PopLayer();
                drop(std::mem::ManuallyDrop::into_inner(m.geometricMask));
            }
            if hap_g > 0.004 {
                self.yan_haplar(s, ust, hap_g)?;
            }
            if let Some(l) = &sekmeler_cl {
                self.katman(l, sekme_g, sekme_bul, sekme_boy, (s.w / 2.0, s.h), 0.0)?;
            } else if sekme_g >= 0.004 {
                self.sekmeler(s)?;
            }
            // Kart en üsttedir: hem çizimi hem tıklanan yerleri sayfanın ve sekmelerin önüne geçer
            if let Some(((x, y, w), orta)) = kart_yeri {
                let dy = y - (KAPALI.1 + 5.0);
                c.SetTransform(&(Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: dy } * yer));
                let tut = self.hedefler.len();
                if let Some(l) = &kart_cl {
                    // Üstüne gelinen kutunun altından büyür
                    self.katman(l, kart_g, (1.0 - kart_g) * 5.0, ara(0.9, 1.0, s.kart.g), (orta, KAPALI.1 + 5.0), 0.0)?;
                    self.kart_hedefleri(x, w);
                } else {
                    self.iz_kart(s, (x, w))?;
                }
                self.hedefler[tut..].iter_mut().for_each(|h| h.0.1 += dy);
            }
            c.SetTransform(&Matrix3x2::identity());
            let sonuc = c.EndDraw(None, None);
            c.SetTarget(None);
            sonuc
        };
        // Başka sahibi kalmayan önbellek resimlerini bırak
        self.resimler.retain(|(r, _)| Arc::strong_count(r) > 1);
        self.fotolar.retain(|(r, _)| Arc::strong_count(r) > 1);
        sonuc
    }

    /// Arka plan görüntüsünü bir kez bulanıklaştırıp önbelleğe alır
    unsafe fn cam_hazirla(&mut self, k: &Arc<Kare>) -> Result<()> {
        if self.cam_onbellek.as_ref().is_some_and(|(e, _)| Arc::ptr_eq(e, k)) { return Ok(()) }
        let c = &self.c;
        let src = c.CreateBitmap(D2D_SIZE_U { width: k.w, height: k.h }, Some(k.px.as_ptr().cast()), k.w * 4, &ozellik(false, false))?;
        let dst = c.CreateBitmap(D2D_SIZE_U { width: k.w, height: k.h }, None, 0, &ozellik(false, true))?;
        self.bulanik_efekti.SetInput(0, &src, true);
        self.bulanik_efekti.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_UNKNOWN, &(CAM_BULANIK * self.olcek / CAM_KUCULT as f32).to_ne_bytes())?;
        self.bulanik_efekti.SetValue(D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32, D2D1_PROPERTY_TYPE_UNKNOWN, &D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0.to_ne_bytes())?;
        // Kenarlar saydama değil kendi rengine bulanıklaşır
        self.bulanik_efekti.SetValue(D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_UNKNOWN, &D2D1_BORDER_MODE_HARD.0.to_ne_bytes())?;
        c.SetTarget(&dst);
        c.BeginDraw();
        c.SetTransform(&Matrix3x2::identity());
        c.Clear(Some(&renk(0, 0.0)));
        self.bas(&self.bulanik_efekti.GetOutput()?, (0.0, 0.0));
        let r = c.EndDraw(None, None);
        c.SetTarget(None);
        self.bulanik_efekti.SetInput(0, None, true);
        r?;
        self.cam_onbellek = Some((k.clone(), dst));
        Ok(())
    }

    /// Gölgeyi yarı çözünürlükte önbelleğe alır; gövde boyu sabitken sıfır bulanıklık maliyeti
    unsafe fn golge_hazirla(&mut self, s: &Sahne, govde: &ID2D1PathGeometry1, a: f32, golge: f32) -> Result<()> {
        let anahtar: GolgeAnahtar = ((s.w * 2.0).round() as u32, (s.h * 2.0).round() as u32, (a * 100.0).round() as u32, (golge * 100.0).round() as u32, Oz::Hap.var(s.ayar));
        if self.golge_son.is_some_and(|x| x.0 == anahtar) && self.golge_bmp.is_some() { return Ok(()) }
        let s_olcek = (self.olcek * 0.5).max(0.5);
        let (pw, ph) = pencere_boyu();
        if self.golge_bmp.is_none() {
            let boy = D2D_SIZE_U { width: (pw * s_olcek).ceil() as u32, height: ((ph + 16.0) * s_olcek).ceil() as u32 };
            self.golge_bmp = Some(self.c.CreateBitmap(boy, None, 0, &ozellik(false, true))?);
        }
        let bmp = self.golge_bmp.as_ref().unwrap().clone();
        let (ox, oy) = (-PAY, -16.0);
        let (bw, bh) = ((s.w + 2.0 * PAY).min(pw), (s.h + PAY + 16.0).min(ph + 16.0));
        let kaynak = self.liste(|z| {
            z.c.FillGeometry(govde, z.renkle(ZEMIN, 1.0), None);
            Ok(())
        })?;
        self.golge_efekti.SetInput(0, &kaynak, true);
        self.golge_efekti.SetValue(D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_UNKNOWN, &ara(5.0, 11.0, a).to_ne_bytes())?;
        let r: Vec<u8> = [0.0f32, 0.0, 0.0, 0.5 * golge].iter().flat_map(|x| x.to_ne_bytes()).collect();
        self.golge_efekti.SetValue(D2D1_SHADOW_PROP_COLOR.0 as u32, D2D1_PROPERTY_TYPE_UNKNOWN, &r)?;
        self.c.SetTarget(&bmp);
        self.c.BeginDraw();
        self.c.SetTransform(&Matrix3x2::identity());
        self.c.Clear(Some(&renk(0, 0.0)));
        self.c.SetTransform(&Matrix3x2 { M11: s_olcek, M12: 0.0, M21: 0.0, M22: s_olcek, M31: -ox * s_olcek, M32: -oy * s_olcek });
        self.bas(&self.golge_efekti.GetOutput()?, (0.0, 0.0));
        let res = self.c.EndDraw(None, None);
        self.c.SetTarget(None);
        self.golge_efekti.SetInput(0, None, true);
        res?;
        self.golge_son = Some((anahtar, (ox, oy, bw, bh), (bw * s_olcek, bh * s_olcek)));
        Ok(())
    }

    /// Gövdenin altına doğru beliren önbellekli bulanık arka plan; katmansız doğrudan gövdeye doldurulur
    unsafe fn cam(&self, s: &Sahne, govde: &ID2D1PathGeometry1, cam: f32, sol: f32, ust_y: f32) -> Result<()> {
        let Some((_, bmp)) = &self.cam_onbellek else { return Ok(()) };
        let c = &self.c;
        let n = CAM_KUCULT as f32 / self.olcek;
        let bf = c.CreateBitmapBrush(bmp, Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
        }), Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: Matrix3x2 { M11: n, M12: 0.0, M21: 0.0, M22: n, M31: -sol, M32: -ust_y } }))?;
        c.FillGeometry(govde, &bf, None);
        let d = c.CreateGradientStopCollection(&[D2D1_GRADIENT_STOP { position: CAM_BASI, color: renk(ZEMIN, 1.0) }, D2D1_GRADIENT_STOP { position: 1.0, color: renk(ZEMIN, 1.0 - (1.0 - CAM_SIYAH) * cam) }],
            D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED)?;
        let f = c.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: nokta(0.0, 0.0), endPoint: nokta(0.0, s.h) }, None, &d)?;
        c.FillGeometry(govde, &f, None);
        Ok(())
    }

    fn liste(&mut self, f: impl FnOnce(&mut Self) -> Result<()>) -> Result<ID2D1Image> {
        unsafe {
            let l = self.c.CreateCommandList()?;
            self.c.SetTarget(&l);
            self.c.BeginDraw();
            self.c.SetTransform(&Matrix3x2::identity());
            let r = f(self);
            self.c.EndDraw(None, None)?;
            self.c.SetTarget(None);
            r?;
            l.Close()?;
            l.cast()
        }
    }

    unsafe fn bas(&self, r: &ID2D1Image, (x, y): (f32, f32)) {
        self.c.DrawImage(r, Some(&nokta(x, y)), None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
    }

    /// `boy` ölçeği `(mx, my)` çevresinde; `kay` yana kaydırır
    unsafe fn katman(&self, r: &ID2D1Image, opak: f32, bulanik: f32, boy: f32, (mx, my): (f32, f32), kay: f32) -> Result<()> {
        if opak < 0.004 {
            return Ok(());
        }
        let mut once = Matrix3x2::default();
        self.c.GetTransform(&mut once);
        self.c.SetTransform(&(Matrix3x2 { M11: boy, M12: 0.0, M21: 0.0, M22: boy, M31: mx * (1.0 - boy) + kay, M32: my * (1.0 - boy) } * once));
        let katmanli = opak < 0.996;
        let bul = bulanik > 0.15;
        if bul {
            self.bulanik_efekti.SetInput(0, r, true);
            self.bulanik_efekti.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_UNKNOWN, &bulanik.to_ne_bytes())?;
            self.bulanik_efekti.SetValue(D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32, D2D1_PROPERTY_TYPE_UNKNOWN, &D2D1_GAUSSIANBLUR_OPTIMIZATION_SPEED.0.to_ne_bytes())?;
            self.bulanik_efekti.SetValue(D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_UNKNOWN, &D2D1_BORDER_MODE_SOFT.0.to_ne_bytes())?;
        }
        if katmanli {
            let mat: [f32; 20] = [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, opak,
                0.0, 0.0, 0.0, 0.0,
            ];
            let bayt: Vec<u8> = mat.iter().flat_map(|x| x.to_ne_bytes()).collect();
            self.opak_efekti.SetValue(D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0 as u32, D2D1_PROPERTY_TYPE_UNKNOWN, &bayt)?;
            if bul {
                self.opak_efekti.SetInput(0, &self.bulanik_efekti.GetOutput()?, true);
            } else {
                self.opak_efekti.SetInput(0, r, true);
            }
            self.bas(&self.opak_efekti.GetOutput()?, (0.0, 0.0));
            self.opak_efekti.SetInput(0, None, true);
        } else if bul {
            self.bas(&self.bulanik_efekti.GetOutput()?, (0.0, 0.0));
        } else {
            self.bas(r, (0.0, 0.0));
        }
        if bul { self.bulanik_efekti.SetInput(0, None, true); }
        self.c.SetTransform(&once);
        Ok(())
    }

    unsafe fn renkle(&self, c: u32, a: f32) -> &ID2D1SolidColorBrush {
        self.firca.SetColor(&renk(c, a));
        &self.firca
    }

    /// Üstte dışa kavisle ekrana bağlanan, altta sürekli eğrili gövde; hap ayarında dört köşesi de yuvarlak
    unsafe fn govde(&self, s: &Sahne, kapali_yol: bool) -> Result<ID2D1PathGeometry1> {
        let a = kis(s.acik);
        // İki satırlı bildirimde gövde uzadıkça köşe de yumuşar
        let kose = ara(KOSE.0, 20.0, kis((s.h - KAPALI.1) / (GENIS_BILDIRIM.1 - KAPALI.1)));
        let (k, r) = (ara(KULAK.0, KULAK.1, a), ara(kose, KOSE.1, a).min(s.h * 0.45));
        let (w, h) = (s.w, s.h);
        if Oz::Hap.var(s.ayar) {
            let g = self.fab.CreatePathGeometry()?;
            let y = g.Open()?;
            let egri = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| y.AddBezier(&D2D1_BEZIER_SEGMENT { point1: nokta(p1.0, p1.1), point2: nokta(p2.0, p2.1), point3: nokta(p3.0, p3.1) });
            // Kapalıyken tam yarım daire, açılırken yumuşak köşe
            let l = ara(h / 2.0, KOSE.1 * 1.3, a).min(h / 2.0);
            let t = l * ara(0.448, 0.32, a);
            y.BeginFigure(nokta(l, 0.0), if kapali_yol { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
            egri((t, 0.0), (0.0, t), (0.0, l));
            y.AddLine(nokta(0.0, h - l));
            egri((0.0, h - t), (t, h), (l, h));
            y.AddLine(nokta(w - l, h));
            egri((w - t, h), (w, h - t), (w, h - l));
            y.AddLine(nokta(w, l));
            egri((w, t), (w - t, 0.0), (w - l, 0.0));
            y.EndFigure(D2D1_FIGURE_END_CLOSED);
            y.Close()?;
            return Ok(g);
        }
        self.centik_yolu(w, h, k, r, kapali_yol)
    }

    /// Üst kenara kavisle bağlanan gövde; `x` 0-`w`, kavisler `k` kadar dışarı taşar
    unsafe fn centik_yolu(&self, w: f32, h: f32, k: f32, r: f32, kapali_yol: bool) -> Result<ID2D1PathGeometry1> {
        let g = self.fab.CreatePathGeometry()?;
        let y = g.Open()?;
        let egri = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| y.AddBezier(&D2D1_BEZIER_SEGMENT { point1: nokta(p1.0, p1.1), point2: nokta(p2.0, p2.1), point3: nokta(p3.0, p3.1) });
        // Köşe daireden uzun başlar: Apple'daki yumuşak köşe
        let (l, t) = (r * 1.3, r * 1.3 * 0.32);
        y.BeginFigure(nokta(-k, 0.0), if kapali_yol { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
        egri((-k * 0.4, 0.0), (0.0, k * 0.4), (0.0, k));
        y.AddLine(nokta(0.0, (h - l).max(k)));
        egri((0.0, h - t), (t, h), (l, h));
        y.AddLine(nokta(w - l, h));
        egri((w - t, h), (w, h - t), (w, (h - l).max(k)));
        y.AddLine(nokta(w, k));
        egri((w, k * 0.4), (w + k * 0.4, 0.0), (w + k, 0.0));
        y.EndFigure(if kapali_yol { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        y.Close()?;
        Ok(g)
    }

    fn yazi(&mut self, t: &str, k: Kutu, boy: f32, kalin: i32, hiza: Hiza, baslik: bool, c: u32) -> Result<()> {
        let anahtar = ((boy * 10.0) as u32, kalin, hiza, baslik);
        unsafe {
            if !self.bicimler.contains_key(&anahtar) {
                let f = self.dw.CreateTextFormat(&HSTRING::from(if baslik { YAZI_BASLIK } else { YAZI }), None, DWRITE_FONT_WEIGHT(kalin), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, boy, windows::core::w!("tr-TR"))?;
                f.SetTextAlignment(match hiza { Hiza::Sol => DWRITE_TEXT_ALIGNMENT_LEADING, Hiza::Orta => DWRITE_TEXT_ALIGNMENT_CENTER, Hiza::Sag => DWRITE_TEXT_ALIGNMENT_TRAILING })?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &self.dw.CreateEllipsisTrimmingSign(&f)?)?;
                self.bicimler.insert(anahtar, f);
            }
            let u: Vec<u16> = t.encode_utf16().collect();
            self.c.DrawText(&u, &self.bicimler[&anahtar], &dikdortgen(k), self.renkle(c, 1.0), D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
        }
        Ok(())
    }

    /// Fluent simgesi; `x, y` ortası
    fn simge(&mut self, kod: u16, (x, y): (f32, f32), boy: f32, c: u32) -> Result<()> {
        let anahtar = ((boy * 10.0) as u32, 0, Hiza::Orta, false);
        unsafe {
            if !self.bicimler.contains_key(&anahtar) {
                let f = self.dw.CreateTextFormat(windows::core::w!("Segoe Fluent Icons"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, boy, windows::core::w!(""))?;
                f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                self.bicimler.insert(anahtar, f);
            }
            self.c.DrawText(&[kod], &self.bicimler[&anahtar], &dikdortgen((x - boy, y - boy, boy * 2.0, boy * 2.0)), self.renkle(c, 1.0), D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
        Ok(())
    }

    /// Kutuya sığdığı kadar satır
    fn paragraf(&mut self, t: &str, k: Kutu, boy: f32, c: u32) -> Result<()> {
        let anahtar = (boy * 10.0) as u32;
        unsafe {
            if !self.paragraf_bicimler.contains_key(&anahtar) {
                let f = self.dw.CreateTextFormat(&HSTRING::from(YAZI), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, boy, windows::core::w!("tr-TR"))?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)?;
                f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &self.dw.CreateEllipsisTrimmingSign(&f)?)?;
                self.paragraf_bicimler.insert(anahtar, f);
            }
            let u: Vec<u16> = t.encode_utf16().collect();
            let d = self.dw.CreateTextLayout(&u, &self.paragraf_bicimler[&anahtar], k.2, k.3)?;
            self.c.DrawTextLayout(nokta(k.0, k.1), &d, self.renkle(c, 1.0), D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
        Ok(())
    }

    pub(super) fn olc_bicim(&self, boy: f32, kalin: i32) -> Result<IDWriteTextFormat> {
        let anahtar = ((boy * 10.0) as u32, kalin);
        if let Some(f) = self.olc_bicimler.borrow().get(&anahtar) { return Ok(f.clone()) }
        unsafe {
            let f = self.dw.CreateTextFormat(&HSTRING::from(YAZI), None, DWRITE_FONT_WEIGHT(kalin), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, boy, windows::core::w!("tr-TR"))?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            self.olc_bicimler.borrow_mut().insert(anahtar, f.clone());
            Ok(f)
        }
    }

    pub fn yazi_olc(&self, t: &str) -> f32 {
        self.olc(t, 12.0, 600)
    }

    fn genislik(&self, t: &str, boy: f32) -> f32 {
        self.olc(t, boy, 600)
    }
    /// Mesaj metninin kaç satır tuttuğu; metin yoksa 0
    pub fn mesaj_satiri(&self, t: &str) -> u8 {
        if t.is_empty() { return 0 }
        let u: Vec<u16> = t.encode_utf16().collect();
        let mut o = DWRITE_TEXT_METRICS::default();
        unsafe {
            let n = self.olc_bicim(12.0, 400).and_then(|f| {
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)?;
                self.dw.CreateTextLayout(&u, &f, mesaj_w(GENIS_BILDIRIM.0), 1000.0)?.GetMetrics(&mut o)
            }).map_or(1, |_| o.lineCount);
            n.clamp(1, MESAJ_EN_COK as u32) as u8
        }
    }

    fn olc(&self, t: &str, boy: f32, kalin: i32) -> f32 {
        let u: Vec<u16> = t.encode_utf16().collect();
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            let _ = self.olc_bicim(boy, kalin)
                .and_then(|f| self.dw.CreateTextLayout(&u, &f, 1e5, 40.0)).and_then(|d| d.GetMetrics(&mut m));
        }
        m.widthIncludingTrailingWhitespace
    }

    unsafe fn kutu(&self, k: Kutu, r: f32, c: u32) {
        self.c.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(k), radiusX: r, radiusY: r }, self.renkle(c, 1.0));
    }

    /// Yuvarlak simge düğmesi
    fn dugme(&mut self, s: &Sahne, h: Hedef, kod: u16, (x, y): (f32, f32), r: f32) -> Result<()> {
        let b = s.basik(h);
        unsafe { self.kutu((x - r * b, y - r * b, 2.0 * r * b, 2.0 * r * b), r * b, soluk(METIN, 0.08 + 0.12 * s.isik(h))) }
        self.simge(kod, (x, y), r * 0.85 * b, METIN)?;
        self.hedefler.push(((x - r, y - r, 2.0 * r, 2.0 * r), h));
        Ok(())
    }

    fn resim(&mut self, r: &Arc<Resim>, k: Kutu, kose: f32, opak: f32) -> Result<()> {
        unsafe {
            let i = match self.resimler.iter().position(|(x, _)| Arc::ptr_eq(x, r)) {
                Some(i) => i,
                None => {
                    let b = self.c.CreateBitmap(D2D_SIZE_U { width: r.n, height: r.n }, Some(r.px.as_ptr().cast()), r.n * 4, &ozellik(false, false))?;
                    if self.resimler.len() >= 16 {
                        self.resimler.remove(0);
                    }
                    self.resimler.push((r.clone(), b));
                    self.resimler.len() - 1
                }
            };
            let o = k.2 / r.n as f32;
            let f = self.c.CreateBitmapBrush(&self.resimler[i].1, Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
            }), Some(&D2D1_BRUSH_PROPERTIES { opacity: opak, transform: Matrix3x2 { M11: o, M12: 0.0, M21: 0.0, M22: o, M31: k.0, M32: k.1 } }))?;
            self.c.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(k), radiusX: kose, radiusY: kose }, &f);
        }
        Ok(())
    }

    /// Kutuyu doldurur, taşan kenarlar kesilir
    fn foto(&mut self, r: &Arc<Kare>, k: Kutu, kose: f32) -> Result<()> {
        unsafe {
            let b = match self.fotolar.iter().find(|(x, _)| Arc::ptr_eq(x, r)) {
                Some((_, b)) => b.clone(),
                None => {
                    let b = self.c.CreateBitmap(D2D_SIZE_U { width: r.w, height: r.h }, Some(r.px.as_ptr().cast()), r.w * 4, &ozellik(false, false))?;
                    self.fotolar.push((r.clone(), b.clone()));
                    b
                }
            };
            let o = (k.2 / r.w as f32).max(k.3 / r.h as f32);
            let f = self.c.CreateBitmapBrush(&b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
            }), Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: Matrix3x2 { M11: o, M12: 0.0, M21: 0.0, M22: o, M31: k.0 + (k.2 - r.w as f32 * o) / 2.0, M32: k.1 + (k.3 - r.h as f32 * o) / 2.0 } }))?;
            self.c.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(k), radiusX: kose, radiusY: kose }, &f);
        }
        Ok(())
    }

    unsafe fn hap(&self, (x, y, w, h): Kutu, c: u32, a: f32) {
        let r = w.min(h) / 2.0;
        self.c.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen((x, y, w, h)), radiusX: r, radiusY: r }, self.renkle(c, a));
    }

    /// Tepeden başlayan halka; `oran` kadarı dolu
    unsafe fn halka(&self, (x, y): (f32, f32), r: f32, kal: f32, oran: f32, c: u32) -> Result<()> {
        let tam = D2D1_ELLIPSE { point: nokta(x, y), radiusX: r, radiusY: r };
        self.c.DrawEllipse(&tam, self.renkle(c, 0.2), kal, None);
        if oran >= 0.995 {
            self.c.DrawEllipse(&tam, self.renkle(c, 1.0), kal, None);
        } else if oran > 0.004 {
            let aci = oran * std::f32::consts::TAU;
            let g = self.fab.CreatePathGeometry()?;
            let yol = g.Open()?;
            yol.BeginFigure(nokta(x, y - r), D2D1_FIGURE_BEGIN_HOLLOW);
            yol.AddArc(&D2D1_ARC_SEGMENT {
                point: nokta(x + r * aci.sin(), y - r * aci.cos()), size: D2D_SIZE_F { width: r, height: r }, rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: if oran > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
            });
            yol.EndFigure(D2D1_FIGURE_END_OPEN);
            yol.Close()?;
            self.c.DrawGeometry(&g, self.renkle(c, 1.0), kal, &self.yuvarlak);
        }
        Ok(())
    }

    /// Köşeleri yumuşak, sağa (yon = 1) ya da sola bakan üçgen; `x` sırtı
    unsafe fn ucgen(&self, x: f32, y: f32, w: f32, h: f32, yon: f32, c: u32) -> Result<()> {
        const YUM: f32 = 2.4;
        let (i, w) = (YUM / 2.0, w - YUM);
        let g = self.fab.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(nokta(x + i * yon, y - h / 2.0 + i), D2D1_FIGURE_BEGIN_FILLED);
        s.AddLine(nokta(x + (i + w) * yon, y));
        s.AddLine(nokta(x + i * yon, y + h / 2.0 - i));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        self.c.FillGeometry(&g, self.renkle(c, 1.0), None);
        self.c.DrawGeometry(&g, self.renkle(c, 1.0), YUM, &self.yuvarlak);
        Ok(())
    }

    // ---- İçerik ----

    /// Boştayken tarih ve saat; sayaç çalışıyorsa kalan süre
    fn kapali_icerik(&mut self, s: &Sahne) -> Result<()> {
        let (a, y) = (1.0 - s.calan, (0.0, s.h - 1.0));
        if s.odak.surer() {
            let c = if s.odak.calisiyor { VURGU } else { METIN_2 };
            // Müzik çalarken kapak solda, çubuklar sağda; sayaç aralarında
            let x = ara(KUCUK_KENAR + 9.0, s.w / 2.0 - 22.0, s.calan);
            unsafe { self.halka((x, s.h / 2.0), 6.5, 2.6, s.odak.kalan / s.odak.toplam as f32, c)? }
            self.yazi(&sayac(s.odak.kalan), (x + 14.0, y.0, 60.0, y.1), 12.0, 600, Hiza::Sol, false, METIN)?;
            return self.yazi(iki!("Odak", "Focus"), (s.w - KUCUK_KENAR - 84.0, y.0, 80.0, y.1), 12.0, 600, Hiza::Sag, false, soluk(METIN_2, a));
        }
        if let Some(m) = &s.soz {
            return self.yazi(m, (KUCUK_KENAR + KUCUK_KAPAK + 10.0, y.0, s.w - 2.0 * KUCUK_KENAR - KUCUK_KAPAK - 48.0, y.1), 12.0, 600, Hiza::Orta, false, soluk(METIN, s.calan));
        }
        if a >= 0.01 {
            let t = s.tarih;
            let ay: String = ce(AYLAR[(t.ay as usize - 1) % 12]).chars().take(3).collect();
            self.yazi(&iki!(format!("{} {}", t.gun, ay), format!("{ay} {}", t.gun)), (KUCUK_KENAR + 4.0, y.0, 56.0, y.1), 12.0, 600, Hiza::Sol, false, soluk(METIN_2, a))?;
            self.yazi(&format!("{:02}:{:02}", t.saat, t.dakika), (s.w - KUCUK_KENAR - 48.0, y.0, 44.0, y.1), 12.0, 600, Hiza::Sag, false, soluk(METIN, a))?;
        }
        if s.duzen.yer == crate::duzen::Yer::Icinde {
            // Müzik çalarken tarih ve saatin yerini kapak ve çubuklar alır, widget ortada kalır
            let wg = 1.0 - kis(s.bildirim_t);
            let (ogeler, _) = widget::ic_yerlesim(&s.duzen, s, s.ustunde_widget, |m| self.olc(m, 12.0, 600));
            if !ogeler.is_empty() && wg > 0.01 {
                let top_w: f32 = ogeler.iter().map(|x| x.2).sum::<f32>() + (ogeler.len().saturating_sub(1) as f32) * 2.0;
                let mut wx = (s.w - top_w) / 2.0;
                if s.w > KAPALI.0 + 16.0 {
                    unsafe {
                        self.hap((wx - 5.0, 10.0, 1.0, s.h - 20.0), AYIRICI, wg * a);
                        self.hap((wx + top_w + 4.0, 10.0, 1.0, s.h - 20.0), AYIRICI, wg * a);
                    }
                }
                for (w, ic, en) in ogeler {
                    let h = Hedef::Widget(w);
                    if w == crate::duzen::Widget::Argus {
                        self.iz_seridi(s, (wx, 2.0, en), false, wg)?;
                        wx += en + 2.0;
                        continue;
                    }
                    self.widget_ciz(&ic, (wx, 2.0, en, s.h - 4.0), false, s.isik(h), wg)?;
                    if s.acik < 0.05 { self.hedefler.push(((wx, 0.0, en, s.h), h)); }
                    wx += en + 2.0;
                }
            }
        }
        Ok(())
    }

    /// Çentiğin yanındaki widget'lar: ayrı haplar ya da üst kenara bağlı ortak küçük çentik
    fn yan_haplar(&mut self, s: &Sahne, ust: f32, g: f32) -> Result<()> {
        let haplar = widget::yan_yerlesim(&s.duzen, s, s.ustunde_widget, |m| self.olc(m, 12.0, 600));
        let Some((sol, sag)) = widget::yan_sinir(&s.duzen, &haplar) else { return Ok(()) };
        let bagli = s.duzen.bicim == crate::duzen::Bicim::Centik;
        // Bağlı çentik ana çentik havada dursa da ekranın kenarındadır; açılırken yukarı çekilir
        let (py, ph, kayma) = if bagli { (2.0 - ust - (1.0 - g) * (KAPALI.1 + 2.0), KAPALI.1 - 4.0, 0.0) }
            else if ust > 0.0 { (0.0, KAPALI.1, (1.0 - g) * 14.0) } else { (2.0, KAPALI.1 - 4.0, (1.0 - g) * 14.0) };
        let kayma = if s.duzen.taraf == crate::duzen::Taraf::Sol { -kayma } else { kayma };
        if bagli {
            unsafe {
                let mut once = Matrix3x2::default();
                self.c.GetTransform(&mut once);
                self.c.SetTransform(&(Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: sol, M32: py - 2.0 } * once));
                let yol = |dolu| self.centik_yolu(sag - sol, KAPALI.1, KULAK.0, KOSE.0, dolu);
                self.c.FillGeometry(&yol(true)?, self.renkle(ZEMIN, 1.0), None);
                self.c.DrawGeometry(&yol(false)?, self.renkle(KENAR_CIZGISI, 1.0), 1.0, None);
                self.c.SetTransform(&once);
            }
        }
        for (w, ic, x, en) in haplar {
            let h = Hedef::Widget(w);
            if w == crate::duzen::Widget::Argus { self.iz_seridi(s, (x - kayma, py, en), !bagli, g)?; continue }
            self.widget_ciz(&ic, (x - kayma, py, en, ph), !bagli, s.isik(h), g)?;
            if s.acik < 0.05 { self.hedefler.push(((x, if bagli { -ust } else { 0.0 }, en, KAPALI.1), h)); }
        }
        Ok(())
    }

    /// Asma kilit; `x, y` ortası. Açıkken halka sağ ayağından döner, kapanınca gövde hafifçe çöker
    unsafe fn asma_kilit(&self, (x, y): (f32, f32), t: f32, c: u32) -> Result<()> {
        let acik = 1.0 - t;
        let y = y + (t - 1.0).max(0.0) * 4.0;
        self.kutu((x - 6.0, y - 0.5, 12.0, 9.0), 2.6, c);
        let (s, k) = (0.45 * acik).sin_cos();
        let (mx, my) = (x + 3.6, y);
        let yer = |a: f32, b: f32| nokta(mx + (a - 3.6) * k - b * s, my + (a - 3.6) * s + b * k - 1.8 * acik.max(0.0));
        let g = self.fab.CreatePathGeometry()?;
        let yol = g.Open()?;
        yol.BeginFigure(yer(-3.6, 0.0), D2D1_FIGURE_BEGIN_HOLLOW);
        for i in 0..=16 {
            let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0);
            yol.AddLine(yer(3.6 * a.cos(), -3.6 + 3.6 * a.sin()));
        }
        yol.AddLine(yer(3.6, 0.0));
        yol.EndFigure(D2D1_FIGURE_END_OPEN);
        yol.Close()?;
        self.c.DrawGeometry(&g, self.renkle(c, 1.0), 1.9, &self.yuvarlak);
        // Anahtar deliği
        self.hap((x - 1.0, y + 2.4, 2.0, 3.4), ZEMIN, 1.0);
        Ok(())
    }

    /// `o` ortalı başlık ve altında açıklama; açıklama yoksa başlık ortada
    fn iki_satir(&mut self, ad: &str, alt: &str, (x, w): (f32, f32), o: f32) -> Result<()> {
        let y = if alt.is_empty() { o - 9.0 } else { o - 18.0 };
        self.yazi(ad, (x, y, w, 18.0), 13.0, 600, Hiza::Sol, false, METIN)?;
        self.yazi(alt, (x, o, w, 17.0), 12.0, 400, Hiza::Sol, false, METIN_2)
    }

    fn bildirim(&mut self, s: &Sahne) -> Result<()> {
        let Some(b) = &s.bildirim else { return Ok(()) };
        // Mesaj aşağı uzarken simge ve gönderen yerinde kalır
        let o = if matches!(b, Bildirim::Mesaj(_)) { s.h.min(GENIS_BILDIRIM.1) } else { s.h } / 2.0;
        let sag = s.w - KUCUK_KENAR - 4.0;
        let duzey = |z: &mut Self, kod: u16, v: f32, c: u32| -> Result<()> {
            z.simge(kod, (KUCUK_KENAR + 12.0, o), 15.0, METIN)?;
            let (x, w) = (KUCUK_KENAR + 32.0, s.w - 2.0 * KUCUK_KENAR - 76.0);
            unsafe {
                z.hap((x, o - 3.0, w, 6.0), IZ, 1.0);
                // Çubuk yeni değere akar, sayı hemen yazar
                let v = kis(s.seviye);
                if v > 0.002 { z.hap((x, o - 3.0, (w * v).max(6.0), 6.0), c, 1.0) }
            }
            z.yazi(&yuzde(format!("{:.0}", v * 100.0)), (sag - 40.0, 0.0, 40.0, s.h - 1.0), 12.0, 600, Hiza::Sag, false, METIN)
        };
        // Renkli dairede simge, başlık, altında açıklama; sağda varsa sayı
        let genis = |z: &mut Self, kod: u16, ad: &str, alt: &str, son: &str, c: u32| -> Result<()> {
            let (x, r) = (KUCUK_KENAR + 20.0, 16.0);
            let b = ara(0.4, 1.0, s.belir);
            unsafe { z.hap((x - r * b, o - r * b, 2.0 * r * b, 2.0 * r * b), c, 0.2) }
            z.simge(kod, (x, o), 16.0 * b, c)?;
            let n = if son.is_empty() { 0.0 } else { z.olc(son, 15.0, 600).ceil() + 2.0 };
            let (sol, w) = (x + r + 12.0, sag - n - 8.0 - x - r - 12.0);
            z.iki_satir(ad, alt, (sol, w), o)?;
            z.yazi(son, (sag - n, 0.0, n, s.h - 1.0), 15.0, 600, Hiza::Sag, false, c)
        };
        match b {
            Bildirim::Ses(_, true) => {
                self.simge(0xE74F, (KUCUK_KENAR + 12.0, o), 15.0, METIN_2)?;
                self.yazi(iki!("Ses kapalı", "Muted"), (KUCUK_KENAR + 30.0, 0.0, 160.0, s.h - 1.0), 12.0, 600, Hiza::Sol, false, METIN)
            }
            Bildirim::Ses(v, _) => duzey(self, if *v < 0.34 { 0xE993 } else if *v < 0.67 { 0xE994 } else { 0xE995 }, *v, METIN),
            Bildirim::Parlaklik(v) => duzey(self, 0xE706, *v, METIN),
            Bildirim::Pil(p, true) => genis(self, 0xEA93, iki!("Şarj oluyor", "Charging"), iki!("Şarj aleti takıldı", "Charger connected"), &yuzde(p), BASARI),
            Bildirim::Pil(p, false) if *p <= 20 => genis(self, 0xE851, iki!("Pil azaldı", "Battery low"), iki!("Şarj aletini tak", "Plug in your charger"), &yuzde(p), TEHLIKE),
            Bildirim::Pil(p, false) => genis(self, 0xE859, iki!("Pille çalışıyor", "On battery"), iki!("Şarj aleti çıkarıldı", "Charger unplugged"), &yuzde(p), METIN),
            Bildirim::Aygit(ad) => genis(self, 0xE7F6, ad, iki!("Ses artık buradan çıkıyor", "Sound now plays here"), "", VURGU),
            Bildirim::SureDoldu => genis(self, 0xE916, iki!("Süre doldu", "Time's up"), iki!("Odak sayacı bitti", "Focus timer finished"), &iki!(format!("{} dk", s.odak.toplam / 60), format!("{} min", s.odak.toplam / 60)), VURGU),
            Bildirim::Indirme(ad) => genis(self, 0xE896, ad, iki!("İndirme bitti", "Download finished"), "", BASARI),
            Bildirim::Surum(no) => genis(self, 0xE777, iki!("Yeni sürüm hazır", "New version available"), &iki!(format!("{no} · Ayarlar'dan güncelle"), format!("{no} · Update from Settings")), "", VURGU),
            Bildirim::Ajan(ad, p) => genis(self, 0xE945, if p.is_empty() { ad } else { p }, &iki!(format!("{ad} işini bitirdi"), format!("{ad} has finished")), "", BASARI),
            Bildirim::Mesaj(m) => {
                let (kod, c) = match m.app { App::WhatsApp => (0xE8BD, BASARI), App::Discord => (0xE8F2, DISCORD), App::Steam => (0xE7FC, STEAM), App::Telefon => (0xE8EA, VURGU), App::Claude | App::Codex => (0xE945, UYARI) };
                let alt = match m.app { App::Steam => iki!("Bildirim", "Notification").into(), App::Telefon => iki!("Telefondan", "From your phone").into(), a if a.ajan() => m.metin.clone(), a => iki!(format!("{} mesajı", a.ad()), format!("{} message", a.ad())) };
                if m.satir == 0 { return genis(self, kod, &m.gonderen, &alt, "", c) }
                // Boş olmayan açıklama gönderenin yerini korur; metin altına yazılır
                genis(self, kod, &m.gonderen, " ", "", c)?;
                self.paragraf(&m.metin, (MESAJ_X, o, mesaj_w(s.w), m.satir as f32 * MESAJ_SATIR), 12.0, METIN)
            }
            Bildirim::Zip(atlanan) => {
                let (ad, alt, c) = zip_bildirimi(*atlanan);
                genis(self, 0xF012, ad, &alt, "", c)
            }
            Bildirim::Kilit(ad, acik) => {
                let t = kis(s.kilit_t);
                unsafe {
                    self.asma_kilit((KUCUK_KENAR + 12.0, o), s.kilit_t, karis(METIN_2, VURGU, t))?;
                    // Ayarlardaki anahtarın küçüğü: kilitle birlikte kayar, sekerken yuvasından taşmaz
                    let (x, y) = (sag - 28.0, o - 8.0);
                    self.hap((x, y, 28.0, 16.0), karis(PASIF, VURGU, t), 1.0);
                    self.hap((x + 2.0 + 12.0 * t, y + 2.0, 12.0, 12.0), METIN, 1.0);
                }
                self.yazi(ad, (KUCUK_KENAR + 30.0, 0.0, 110.0, s.h - 1.0), 12.0, 600, Hiza::Sol, false, METIN)?;
                self.yazi(if *acik { iki!("Açık", "On") } else { iki!("Kapalı", "Off") }, (sag - 96.0, 0.0, 60.0, s.h - 1.0), 12.0, 600, Hiza::Sag, false, karis(METIN_2, METIN, t))
            }
            Bildirim::Guc(eski, yeni) => {
                let (t, x) = (s.guc_t, KUCUK_KENAR + 12.0);
                let renk = karis(MOD_RENGI[*eski], MOD_RENGI[*yeni], kis(t));
                let r = 12.0 * (0.5 + 0.5 * t);
                unsafe {
                    self.hap((x - r, o - r, 2.0 * r, 2.0 * r), renk, 0.2);
                    // Simgeden dışa açılıp sönen halka
                    if s.guc_halka < 0.99 {
                        let r = ara(6.0, 15.0, s.guc_halka);
                        self.c.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen((x - r, o - r, 2.0 * r, 2.0 * r)), radiusX: r, radiusY: r }, self.renkle(renk, 0.9 * (1.0 - s.guc_halka)), 1.6, None);
                    }
                }
                self.yazi(iki!("Güç modu", "Power mode"), (KUCUK_KENAR + 32.0, 0.0, 90.0, s.h - 1.0), 12.0, 600, Hiza::Sol, false, METIN)?;
                // Eskisi yukarı kayıp söner, yenisi alttan yaylanarak gelir
                for (mod_, dy, g, boy) in [(*eski, -12.0 * t, 1.0 - dilim(t, 0.0, 0.5), 1.0 - 0.4 * kis(t)), (*yeni, 12.0 * (1.0 - t), dilim(t, 0.25, 0.8), 0.6 + 0.4 * t)] {
                    if g < 0.01 { continue }
                    let (_, ad, kod) = GUC_MODLARI[mod_];
                    self.simge(kod, (x, o + dy), 14.0 * boy, soluk(MOD_RENGI[mod_], g))?;
                    self.yazi(ce(ad), (sag - 110.0, dy, 110.0, s.h - 1.0), 12.0, 600, Hiza::Sag, false, soluk(MOD_RENGI[mod_], g))?;
                }
                Ok(())
            }
            Bildirim::Sarki => {
                let Some(p) = &s.parca else { return Ok(()) };
                let sol = KUCUK_KENAR + SARKI_KAPAK + 12.0;
                self.iki_satir(&p.baslik, &p.sanatci, (sol, s.w - sol - KUCUK_KENAR - 40.0), o)
            }
        }
    }

    /// Kapak ve ses çubukları: iki görünümde de var, aralarında taşınır
    fn ortak_icerik(&mut self, s: &Sahne) -> Result<()> {
        let Some(p) = &s.parca else { return Ok(()) };
        // Aramada kapak yeri yok: açıkken de çentikte de yerinde solar, arada görünmeden taşınır
        let arama = s.arama_payi();
        let t = s.acik * (1.0 - arama * (1.0 - dilim(s.acik, 0.35, 1.0)));
        // Yeni şarkı bildiriminde kapak büyür, çubuklar uzayan gövdenin ortasına iner
        let (ortulu, buyu) = if s.bildirim == Some(Bildirim::Sarki) { (0.0, kis(s.bildirim_t)) } else { (dilim(s.bildirim_t, 0.0, 0.5), 0.0) };
        let (kucuk, orta) = (ara(KUCUK_KAPAK, SARKI_KAPAK, buyu), ara(KAPALI.1, GENIS_BILDIRIM.1, buyu) / 2.0);
        let kapali = s.calan * (1.0 - ortulu);
        let g = kis(ara(ara(kapali, s.muzik * kis(s.ana()), kis(s.acik)), kapali * (1.0 - dilim(s.acik, 0.0, 0.35)), arama));
        if g < 0.01 {
            return Ok(());
        }
        let boy = ara(kucuk, KAPAK, t);
        // Kapak ana sayfayla birlikte kayar
        let (gelen, giden) = s.kayma();
        let kay = t * if s.sayfa == Sayfa::Ana { gelen } else if s.eski_sayfa == Sayfa::Ana { giden } else { 0.0 };
        let (x, y) = (ara(KUCUK_KENAR, KENAR, t) + kay, ara(orta - kucuk / 2.0, UST, t));
        let kose = ara(6.0, KAPAK_KOSE, kis(t));
        let c = p.kapak.as_ref().map_or(METIN_2, |k| k.renk);
        // Duraklatınca kapak biraz küçülür
        let k = ara(ara(1.0, 0.94, kis(t)), 1.0, kis(s.calan)) * ara(0.86, 1.0, s.gecis);
        let kutu = (x + boy * (1.0 - k) / 2.0, y + boy * (1.0 - k) / 2.0, boy * k, boy * k);
        if s.gecis < 0.99 {
            if let Some(e) = &s.eski_kapak { self.resim(e, (x, y, boy, boy), kose, g * (1.0 - s.gecis))? }
        }
        match &p.kapak {
            Some(r) => self.resim(r, kutu, kose, g * s.gecis)?,
            None => unsafe {
                self.c.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(kutu), radiusX: kose, radiusY: kose }, self.renkle(IZ, g));
                let b = boy * 0.36;
                self.simge(0xEC4F, (x + boy / 2.0, y + boy / 2.0), b, soluk(METIN_2, g))?;
            },
        }
        if let (Some(r), true) = (&p.simge, t > 0.5) {
            let a = g * dilim(t, 0.6, 1.0);
            let b = 28.0 * ara(0.6, 1.0, kis(t));
            let (bx, by) = (x + boy - b + 7.0, y + boy - b + 7.0);
            unsafe {
                self.c.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen((bx - 2.5, by - 2.5, b + 5.0, b + 5.0)), radiusX: 9.5, radiusY: 9.5 }, self.renkle(ZEMIN, a));
            }
            self.resim(r, (bx, by, b, b), 7.0, a)?;
        }
        let (en, ara_) = (2.6, 2.2);
        let top = 5.0 * en + 4.0 * ara_;
        // Kapalıyken gövdenin sağında, açıkken başlığın hizasında. Gövde ondan hızlı genişler: çubuklar hizayı aşıp geri dönmesin
        let (hiza, kapali, k) = (METIN_X + METIN_W, s.w - KUCUK_KENAR - 3.0, 1.0 - kis(t));
        let sag = hiza + (kapali - hiza) * if kapali > hiza { k.powi(4) } else { k } + kay;
        let orta = ara(orta, UST + 11.0, t);
        for (i, v) in s.cubuk.iter().enumerate() {
            let h = en + v * ara(12.0, 14.0, kis(t));
            unsafe { self.hap((sag - top + i as f32 * (en + ara_), orta - h / 2.0, en, h), c, g) }
        }
        Ok(())
    }

    fn sayfa(&mut self, s: &Sahne, hangi: Sayfa) -> Result<()> {
        match hangi {
            Sayfa::Ana => self.ana(s),
            Sayfa::Raf => self.raf(s),
            Sayfa::Pano => self.pano(s),
            Sayfa::Odak => self.odak(s),
            Sayfa::Notlar => self.notlar(s),
            Sayfa::Hava => self.hava(s),
            Sayfa::Sistem => self.sistem(s),
            Sayfa::Ayna => self.ayna(s),
            Sayfa::Ayarlar => self.ayarlar(s),
            Sayfa::Arama => self.arama(s),
            Sayfa::Kota => {
                let v = s.duzen.acik_servisler();
                let ajan = !s.ajanlar.is_empty();
                let blok = kota_bloku(v.len(), ajan);
                if v.is_empty() {
                    self.yazi(iki!("Yapay zekâ seçilmedi", "No AI selected"), (KENAR, UST + 30.0, 272.0, 20.0), 13.0, 600, Hiza::Orta, false, METIN)?;
                    self.yazi(iki!("Ayarlar'daki Yapay zekâ bölümünden ekle", "Add one in Settings, under AI"), (KENAR, UST + 52.0, 272.0, 18.0), 12.0, 400, Hiza::Orta, false, METIN_2)?;
                }
                for (sira, &i) in v.iter().enumerate() { self.kota(s, i, (KOTA_KENAR + sira as f32 * blok, blok), sira > 0)? }
                self.ajanlar(s, kota_sutunu(v.len(), ajan))
            }
        }
    }

    fn sekmeler(&mut self, s: &Sahne) -> Result<()> {
        let secim = |x: Sayfa| if x == s.sayfa { kis(s.sayfa_t) } else if x == s.eski_sayfa { 1.0 - kis(s.sayfa_t) } else { 0.0 };
        let ad = |x: Sayfa, ad: &str| if x == Sayfa::Raf && !s.raf.is_empty() { format!("{ad}  {}", s.raf.len()) } else { ad.to_string() };
        let en: Vec<f32> = sayfalar(s.ayar, &s.duzen).map(|x| {
            let v = secim(x.0);
            SEKME_W + if v > 0.001 { v * (self.genislik(&ad(x.0, x.2), 12.0) + 8.0) } else { 0.0 }
        }).collect();
        let top: f32 = en.iter().sum::<f32>() + 8.0;
        let y = s.h + SEKME_ARA;
        let mut x = (s.w - top) / 2.0;
        unsafe {
            self.hap((x, y, top, SEKME_H), ZEMIN, 1.0);
            self.c.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen((x + 0.5, y + 0.5, top - 1.0, SEKME_H - 1.0)), radiusX: SEKME_H / 2.0, radiusY: SEKME_H / 2.0 }, self.renkle(KENAR_CIZGISI, 1.0), 1.0, None);
        }
        x += 4.0;
        // Seçimin zemini tek parçadır, sekmeden sekmeye kayar
        let i = (s.sekme.max(0.0) as usize).min(en.len().saturating_sub(2));
        if let [a, b, ..] = en[i..] {
            let (t, bas) = (s.sekme - i as f32, x + en[..i].iter().sum::<f32>());
            let w = ara(a, b, kis(t));
            unsafe { self.hap(((bas + a * t).clamp(x, x + top - 8.0 - w), y + 4.0, w, SEKME_H - 8.0), METIN, 0.15) }
        }
        for ((sayfa, kod, isim), w) in sayfalar(s.ayar, &s.duzen).zip(en) {
            let (v, h) = (secim(sayfa), Hedef::Sekme(sayfa));
            unsafe { self.hap((x, y + 4.0, w, SEKME_H - 8.0), METIN, 0.075 * s.isik(h) * (1.0 - v)) }
            self.simge(kod, (x + SEKME_W / 2.0, y + SEKME_H / 2.0), 14.0, karis(METIN_2, METIN, v.max(s.isik(h))))?;
            if v > 0.02 {
                self.yazi(&ad(sayfa, isim), (x + SEKME_W - 6.0, y, w - SEKME_W + 4.0, SEKME_H - 1.0), 12.0, 600, Hiza::Sol, false, soluk(METIN, v * v))?;
            }
            self.hedefler.push(((x, y - SEKME_ARA / 2.0, w, SEKME_H + SEKME_ARA), h));
            x += w;
        }
        Ok(())
    }

    fn ana(&mut self, s: &Sahne) -> Result<()> {
        if let (Some(p), true) = (s.parca.clone(), s.muzik > 0.5) {
            self.muzik(s, &p)?;
        }
        let (m, t) = sutunlar(s.parca.is_some(), s.ayar);
        // Müzik gelince sütunlar sağa kayar
        let x = ara(KENAR, METIN_X + METIN_W + 40.0, s.muzik);
        unsafe {
            if m || t { self.hap((x - 20.0, UST + 4.0, 1.0, KAPAK - 8.0), AYIRICI, kis(s.muzik)) }
            if m && t { self.hap((x + MIKSER_W + 20.0, UST + 4.0, 1.0, KAPAK - 8.0), AYIRICI, 1.0) }
        }
        if m { self.mikser(s, x)? }
        if t { self.takvim(s, if m { x + MIKSER_W + 40.0 } else { x })? }
        Ok(())
    }

    fn mikser(&mut self, s: &Sahne, x: f32) -> Result<()> {
        let Some((ana, uygulamalar)) = s.kanallar.split_first() else {
            return self.yazi(iki!("Ses aygıtı yok", "No audio device"), (x, UST, MIKSER_W, KAPAK), 12.0, 400, Hiza::Orta, false, METIN_2);
        };
        self.hedefler.push(((x, UST - 2.0, MIKSER_W, KAPAK + 4.0), Hedef::Mikser));
        self.kanal(s, ana, x, UST, (UST, SES_H))?;
        let (y0, boy) = (UST + SES_ADIM, KAPAK - SES_ADIM);
        let top: f32 = uygulamalar.iter().map(|k| k.gor).sum();
        if top < 1.0 {
            for (i, t) in [iki!("Şu an ses çıkaran", "No app is"), iki!("uygulama yok", "playing sound")].into_iter().enumerate() {
                self.yazi(t, (x, y0 + 24.0 + i as f32 * 17.0, MIKSER_W, 17.0), 12.0, 400, Hiza::Orta, false, soluk(METIN_2, 1.0 - top))?;
            }
        }
        unsafe { self.c.PushAxisAlignedClip(&dikdortgen((x, y0, MIKSER_W, boy)), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) }
        let mut y = y0 - s.kaydir;
        for k in uygulamalar {
            if y + SES_H > y0 && y < y0 + boy { self.kanal(s, k, x, y, (y0, boy))? }
            y += SES_ADIM * k.gor;
        }
        unsafe { self.c.PopAxisAlignedClip() }
        let tum = top * SES_ADIM - (SES_ADIM - SES_H);
        if tum > boy + 1.0 {
            // Sığmayan satır var: ince kaydırma çubuğu
            let h = boy * boy / tum;
            unsafe { self.hap((x + MIKSER_W + 5.0, y0 + (boy - h) * kis(s.kaydir / (tum - boy)), 3.0, h), PASIF, 1.0) }
        }
        Ok(())
    }

    /// Bir ses satırı; yalnızca `gorunen` aralığında (y, boy) kalan kısmı tıklanır
    fn kanal(&mut self, s: &Sahne, k: &Kanal, x: f32, y: f32, gorunen: (f32, f32)) -> Result<()> {
        let (h, sus, g) = (Hedef::Kanal(k.id), Hedef::Sessiz(k.id), kis(k.gor));
        let kutu = (x, y, SES_W, SES_H);
        unsafe {
            self.hap(kutu, YUZEY, g);
            // Dolu kısım kutunun yuvarlak ucunu korur
            self.c.PushAxisAlignedClip(&dikdortgen((x, y, SES_W * k.duzey, SES_H)), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            self.hap(kutu, METIN, g * if k.sessiz { 0.08 } else { 0.24 + 0.08 * s.isik(h).max((s.basili == Some(h)) as u8 as f32) });
            self.c.PopAxisAlignedClip();
        }
        let mut ad_x = x + 29.0;
        match &k.simge {
            Some(r) => self.resim(r, (x + 7.0, y + 4.0, 16.0, 16.0), 4.0, g)?,
            None if k.id == ANA_SES => ad_x = x + 11.0,
            None => self.simge(if k.id == SISTEM_SESI { 0xEA8F } else { 0xE8D6 }, (x + 15.0, y + SES_H / 2.0), 13.0, soluk(METIN, g))?,
        }
        self.yazi(&k.ad, (ad_x, y, x + SES_W - 45.0 - ad_x, SES_H - 1.0), 12.0, 600, Hiza::Sol, false, soluk(METIN, g))?;
        self.yazi(&if k.sessiz { iki!("sessiz", "muted").into() } else { yuzde(format!("{:.0}", k.duzey * 100.0)) }, (x + SES_W - 52.0, y, 43.0, SES_H - 1.0), 11.0, 500, Hiza::Sag, false, soluk(METIN_2, g))?;
        let r = SES_H / 2.0;
        let (cx, b) = (x + MIKSER_W - r, r * s.basik(sus));
        unsafe { self.kutu((cx - b, y + r - b, 2.0 * b, 2.0 * b), b, soluk(METIN, g * (0.08 + 0.12 * s.isik(sus)))) }
        self.simge(if k.sessiz { 0xE74F } else { 0xE767 }, (cx, y + r), 12.0, soluk(if k.sessiz { TEHLIKE } else { METIN }, g))?;
        // Çıkmakta olan satır tıklanmaz
        let (ust, alt) = ((y - 2.0).max(gorunen.0 - 2.0), (y + SES_H + 2.0).min(gorunen.0 + gorunen.1 + 2.0));
        if alt > ust && g > 0.5 {
            self.hedefler.push(((x, ust, SES_W, alt - ust), h));
            self.hedefler.push(((x + SES_W, ust, MIKSER_W - SES_W, alt - ust), sus));
        }
        Ok(())
    }

    fn takvim(&mut self, s: &Sahne, x: f32) -> Result<()> {
        let t = s.tarih;
        self.yazi(ce(GUNLER[t.hafta_gunu as usize % 7]), (x, UST - 1.0, TAKVIM_W, 16.0), 12.0, 600, Hiza::Sol, false, VURGU)?;
        self.yazi(&iki!(format!("{} {}", t.gun, AYLAR[(t.ay as usize - 1) % 12]), format!("{} {}", ce(AYLAR[(t.ay as usize - 1) % 12]), t.gun)), (x, UST + 16.0, TAKVIM_W, 26.0), 20.0, 600, Hiza::Sol, true, METIN)?;
        self.yazi(&format!("{:02}:{:02}", t.saat, t.dakika), (x, UST - 1.0, TAKVIM_W, 16.0), 12.0, 500, Hiza::Sag, false, METIN_2)?;
        let w = TAKVIM_W / 7.0;
        for (i, g) in hafta(t).into_iter().enumerate() {
            let (gx, bugun) = (x + i as f32 * w, i == t.hafta_gunu as usize);
            let harf: String = ce(GUNLER[i]).chars().take(1).collect();
            self.yazi(&harf, (gx, UST + 60.0, w, 14.0), 11.0, 500, Hiza::Orta, false, METIN_2)?;
            if bugun { unsafe { self.kutu((gx + w / 2.0 - 11.0, UST + 81.0, 22.0, 22.0), 11.0, VURGU) } }
            self.yazi(&g.to_string(), (gx, UST + 81.0, w, 21.0), 12.0, if bugun { 600 } else { 500 }, Hiza::Orta, false, if bugun { METIN } else if i > 4 { METIN_2 } else { METIN })?;
        }
        Ok(())
    }

    /// Boş raf ve pano: kesik çizgili alan
    fn bos_alan(&mut self, w: f32, kod: u16, t: &str, vurgulu: bool) -> Result<()> {
        let c = if vurgulu { VURGU } else { PASIF };
        unsafe {
            let k = D2D1_ROUNDED_RECT { rect: dikdortgen((KENAR, UST - 4.0, w - 2.0 * KENAR, KAPAK + 8.0)), radiusX: 18.0, radiusY: 18.0 };
            if vurgulu { self.c.FillRoundedRectangle(&k, self.renkle(VURGU, 0.12)) }
            self.c.DrawRoundedRectangle(&k, self.renkle(c, 1.0), 1.5, &self.kesik);
        }
        let o = w / 2.0;
        self.simge(kod, (o, UST + 40.0), 26.0, if vurgulu { VURGU } else { METIN_2 })?;
        self.yazi(t, (KENAR, UST + 62.0, w - 2.0 * KENAR, 20.0), 13.0, 500, Hiza::Orta, false, if vurgulu { METIN } else { METIN_2 })
    }

    fn raf(&mut self, s: &Sahne) -> Result<()> {
        if s.raf.is_empty() || s.suruklenen {
            return self.bos_alan(RAF_W, 0xE896, if s.suruklenen { iki!("Rafa bırak", "Drop on the shelf") } else { iki!("Dosyaları buraya sürükle, sonra istediğin yere taşı", "Drag files here, then drop them wherever you need") }, s.suruklenen);
        }
        let (x0, gorunen) = (KENAR, RAF_W - 2.0 * KENAR - 40.0);
        unsafe { self.c.PushAxisAlignedClip(&dikdortgen((x0, 0.0, gorunen, ACIK_H)), D2D1_ANTIALIAS_MODE_ALIASED) }
        for (i, o) in s.raf.iter().enumerate() {
            let x = x0 + i as f32 * (RAF_KART + 8.0) - s.kaydir;
            if x + RAF_KART < x0 || x > x0 + gorunen { continue }
            let (h, sil) = (Hedef::RafOge(i), Hedef::RafSil(i));
            let isik = s.isik(h).max(s.isik(sil));
            unsafe { self.kutu((x, UST, RAF_KART, KAPAK), 14.0, soluk(METIN, 0.07 + 0.07 * isik)) }
            let r = (x + (RAF_KART - 56.0) / 2.0, UST + 11.0, 56.0, 56.0);
            match &o.resim {
                Some(k) => self.resim(k, r, 6.0, 1.0)?,
                None => self.simge(0xE8A5, (r.0 + 28.0, r.1 + 28.0), 30.0, METIN_2)?,
            }
            self.yazi(&o.ad, (x + 6.0, UST + 72.0, RAF_KART - 12.0, 18.0), 11.0, 600, Hiza::Orta, false, METIN)?;
            let boy = o.boy.map_or(String::new(), |b| sayfalar::boyut(b.max(1000) as f64));
            self.yazi(&boy, (x + 6.0, UST + 88.0, RAF_KART - 12.0, 16.0), 11.0, 400, Hiza::Orta, false, METIN_2)?;
            self.gorunur_hedef((x, UST, RAF_KART, KAPAK), h, x0, gorunen);
            if isik > 0.02 {
                let (cx, cy) = (x + RAF_KART - 13.0, UST + 13.0);
                unsafe { self.kutu((cx - 9.0, cy - 9.0, 18.0, 18.0), 9.0, soluk(if s.isik(sil) > 0.5 { TEHLIKE } else { PASIF }, isik)) }
                self.simge(0xE711, (cx, cy), 9.0, soluk(METIN, isik))?;
                self.gorunur_hedef((cx - 12.0, cy - 12.0, 24.0, 24.0), sil, x0, gorunen);
            }
        }
        unsafe { self.c.PopAxisAlignedClip() }
        self.dugme(s, Hedef::RafZip, 0xF012, (RAF_W - KENAR - 14.0, UST + KAPAK / 2.0 - 21.0), 15.0)?;
        self.dugme(s, Hedef::RafTemizle, 0xE74D, (RAF_W - KENAR - 14.0, UST + KAPAK / 2.0 + 21.0), 15.0)
    }

    fn pano(&mut self, s: &Sahne) -> Result<()> {
        if s.pano.is_empty() {
            return self.bos_alan(PANO_W, 0xE77F, iki!("Kopyaladığın yazılar ve fotoğraflar burada birikir", "Text and images you copy collect here"), false);
        }
        let (x0, gorunen) = (KENAR, PANO_W - 2.0 * KENAR - 40.0);
        unsafe { self.c.PushAxisAlignedClip(&dikdortgen((x0, 0.0, gorunen, ACIK_H)), D2D1_ANTIALIAS_MODE_ALIASED) }
        for (i, m) in s.pano.iter().enumerate() {
            let x = x0 + i as f32 * (PANO_KART + 8.0) - s.kaydir;
            if x + PANO_KART < x0 || x > x0 + gorunen { continue }
            let (h, tamam) = (Hedef::PanoOge(i), s.kopyalanan == Some(i));
            unsafe { self.kutu((x, UST, PANO_KART, KAPAK), 14.0, soluk(METIN, 0.07 + 0.07 * s.isik(h))) }
            let bilgi = match m {
                crate::pano::Oge::Yazi(m) => {
                    let kisa: String = m.trim().chars().take(400).collect();
                    self.paragraf(&kisa, (x + 12.0, UST + 10.0, PANO_KART - 24.0, 66.0), 12.0, METIN)?;
                    iki!(format!("{} karakter", m.chars().count()), format!("{} characters", m.chars().count()))
                }
                crate::pano::Oge::Foto(f) => {
                    self.foto(&f.kucuk, (x + 6.0, UST + 6.0, PANO_KART - 12.0, KAPAK - 36.0), 10.0)?;
                    iki!(format!("Fotoğraf · {} × {}", f.w, f.h), format!("Image · {} × {}", f.w, f.h))
                }
            };
            let alt = if tamam { iki!("Kopyalandı", "Copied").to_string() } else { bilgi };
            self.yazi(&alt, (x + 12.0, UST + KAPAK - 25.0, PANO_KART - 24.0, 16.0), 11.0, if tamam { 600 } else { 400 }, Hiza::Sol, false, if tamam { BASARI } else { METIN_2 })?;
            self.gorunur_hedef((x, UST, PANO_KART, KAPAK), h, x0, gorunen);
        }
        unsafe { self.c.PopAxisAlignedClip() }
        self.dugme(s, Hedef::PanoTemizle, 0xE74D, (PANO_W - KENAR - 14.0, UST + KAPAK / 2.0), 15.0)
    }

    /// Kayan listede yalnızca görünen kısım tıklanır
    fn gorunur_hedef(&mut self, k: Kutu, h: Hedef, x0: f32, w: f32) {
        let (a, b) = (k.0.max(x0), (k.0 + k.2).min(x0 + w));
        if b > a { self.hedefler.push(((a, k.1, b - a, k.3), h)) }
    }

    fn odak(&mut self, s: &Sahne) -> Result<()> {
        let (o, r) = (s.odak, KAPAK / 2.0);
        let c = if o.calisiyor { VURGU } else { METIN_2 };
        unsafe { self.halka((KENAR + r, UST + r), r - 4.0, 7.0, o.kalan / o.toplam as f32, c)? }
        self.yazi(&sayac(o.kalan), (KENAR, UST + r - 16.0, KAPAK, 30.0), 24.0, 600, Hiza::Orta, true, METIN)?;
        let x = KENAR + KAPAK + 24.0;
        for (i, dk) in [5u32, 15, 25, 45].into_iter().enumerate() {
            let (h, secili) = (Hedef::Sure(dk), o.toplam == dk * 60);
            let k = (x + i as f32 * 57.0, UST + 6.0, 51.0, 30.0);
            unsafe { self.kutu(k, 15.0, if secili { VURGU } else { soluk(METIN, 0.1 + 0.08 * s.isik(h)) }) }
            self.yazi(&iki!(format!("{dk} dk"), format!("{dk} min")), (k.0, k.1, k.2, k.3 - 1.0), 12.0, 600, Hiza::Orta, false, METIN)?;
            self.hedefler.push((k, h));
        }
        self.dugme(s, Hedef::OdakBasla, if o.calisiyor { 0xF8AE } else { 0xF5B0 }, (x + 20.0, UST + 80.0), 20.0)?;
        self.dugme(s, Hedef::OdakSifirla, 0xE72C, (x + 64.0, UST + 80.0), 16.0)?;
        let hal = if o.calisiyor { iki!("Odaklanıyorsun", "Focusing") } else if o.surer() { iki!("Duraklatıldı", "Paused") } else { iki!("Başlamaya hazır", "Ready to start") };
        self.yazi(hal, (x + 94.0, UST + 70.0, 130.0, 20.0), 13.0, 500, Hiza::Sol, false, METIN_2)
    }

    fn muzik(&mut self, s: &Sahne, p: &Parca) -> Result<()> {
        let c = p.kapak.as_ref().map_or(METIN, |k| k.renk);
        self.yazi(&p.baslik, (METIN_X, UST - 1.0, METIN_W - 34.0, 22.0), 16.0, 600, Hiza::Sol, true, METIN)?;
        self.yazi(&p.sanatci, (METIN_X, UST + 21.0, METIN_W - 34.0, 18.0), 13.0, 400, Hiza::Sol, false, METIN_2)?;
        let sure_var = p.sure > 1.0;
        unsafe {
            if sure_var {
                let k = p.konum();
                let y = UST + 51.0;
                // Üstüne gelince kalınlaşır: sarılabilir
                let b = 1.5 * s.isik(Hedef::Sar);
                self.hap((METIN_X, y - b, METIN_W, 5.0 + 2.0 * b), IZ, 1.0);
                self.hedefler.push(((METIN_X, y - 8.0, METIN_W, 18.0), Hedef::Sar));
                self.hap((METIN_X, y - b, (METIN_W * (k / p.sure) as f32).max(5.0), 5.0 + 2.0 * b), c, 1.0);
                let dk = |x: f64| { let x = x as i64; if x >= 3600 { format!("{}:{:02}:{:02}", x / 3600, x / 60 % 60, x % 60) } else { format!("{}:{:02}", x / 60, x % 60) } };
                self.yazi(&dk(k), (METIN_X, y + 8.0, 70.0, 14.0), 11.0, 500, Hiza::Sol, false, METIN_2)?;
                self.yazi(&format!("-{}", dk(p.sure - k)), (METIN_X + METIN_W - 70.0, y + 8.0, 70.0, 14.0), 11.0, 500, Hiza::Sag, false, METIN_2)?;
            }
            if p.cok_kaynak {
                let (h, (x, y, r)) = (Hedef::Kaynak, (METIN_X + 11.0, dugmeler(sure_var)[0].1, 12.0));
                let b = s.basik(h);
                self.kutu((x - r * b, y - r * b, 2.0 * r * b, 2.0 * r * b), r * b, soluk(METIN, 0.08 + 0.12 * s.isik(h)));
                self.simge(if p.sabit { 0xE840 } else { 0xE8AB }, (x, y), 12.0 * b, if p.sabit { VURGU } else { METIN })?;
                self.hedefler.push(((x - r, y - r, 2.0 * r, 2.0 * r), h));
            }
            for (i, (x, y, r)) in dugmeler(sure_var).into_iter().enumerate() {
                let etkin = [p.onceki, true, p.sonraki][i];
                let h = [Hedef::Onceki, Hedef::Oynat, Hedef::Sonraki][i];
                let (u, b) = (s.isik(h) * etkin as u8 as f32, s.basik(h));
                if etkin { self.hedefler.push(((x - r - 3.0, y - r - 3.0, 2.0 * r + 6.0, 2.0 * r + 6.0), h)) }
                self.hap((x - r * b, y - r * b, 2.0 * r * b, 2.0 * r * b), METIN, 0.13 * u);
                let renk = if etkin { METIN } else { PASIF };
                match i {
                    // Duraklat ve oynat birbirine dönüşür
                    1 => {
                        let o = dilim(s.calan, 0.0, 1.0);
                        if o > 0.01 {
                            let b = b * ara(0.5, 1.0, o);
                            let (w, h) = (5.6 * b, 20.0 * b);
                            for sx in [-7.8 * b, 2.2 * b] {
                                self.c.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen((x + sx, y - h / 2.0, w, h)), radiusX: 1.8, radiusY: 1.8 }, self.renkle(renk, o));
                            }
                        }
                        if o < 0.99 {
                            let b = b * ara(1.0, 0.5, o);
                            self.ucgen(x - 6.8 * b, y, 18.0 * b, 21.0 * b, 1.0, soluk(renk, 1.0 - o))?
                        }
                    }
                    _ => {
                        let yon = if i == 0 { -1.0 } else { 1.0 };
                        for k in [-10.8, 0.2] { self.ucgen(x + k * yon * b, y, 11.0 * b, 13.0 * b, yon, renk)? }
                    }
                }
            }
        }
        Ok(())
    }

    /// Bir servis: üstte adı, altında 5 saatlik ve haftalık sınır ayrı halkalarda
    fn kota(&mut self, s: &Sahne, i: usize, (x, blok): (f32, f32), cizgi: bool) -> Result<()> {
        const R: f32 = 27.0;
        let dolum = dilim(s.acik, 0.3, 1.0);
        let k = match s.kotalar[i] { KotaHali::Var(k) => k, _ => Kota::default() };
        if cizgi { unsafe { self.hap((x - 0.5, UST + 4.0, 1.0, KAPAK - 8.0), AYIRICI, 1.0) } }
        // Dar blokta başlığın yanına sığmaz: sorun varsa altta, hesabın yerinde yazar
        let dar = blok < KOTA_BLOK - 1.0;
        let durum = match s.kotalar[i] {
            KotaHali::Okunuyor => Some(iki!("okunuyor", "loading").to_string()),
            KotaHali::Yok => Some(iki!("okunamıyor", "unavailable").into()),
            KotaHali::Var(k) if k.eski => Some(iki!(format!("{} önce", kalan(s.simdi - k.olcum)), format!("{} ago", kalan(s.simdi - k.olcum)))),
            KotaHali::Var(_) => None,
        };
        let ek = &match (&durum, s.kotalar[i]) {
            _ if dar => String::new(),
            (Some(d), _) => format!("  {d}"),
            (None, KotaHali::Var(k)) => format!("  {}", crate::saat(k.olcum)),
            _ => String::new(),
        };
        // Eski değer güncelmiş gibi durmasın
        let g = if k.eski { 0.45 } else { 1.0 };
        // Nokta, ad ve durum birlikte ortalanır
        let (ad_w, ek_w) = (self.olc(ce(ADLAR[i]), 13.0, 600), self.olc(ek, 11.0, 400));
        let ax = x + (blok - ad_w - ek_w - 13.0) / 2.0;
        unsafe { self.hap((ax, UST - 1.5, 7.0, 7.0), KOTA_RENGI[i], 1.0) }
        self.yazi(ce(ADLAR[i]), (ax + 13.0, UST - 8.0, ad_w + 2.0, 19.0), 13.0, 600, Hiza::Sol, false, METIN)?;
        self.yazi(ek, (ax + 13.0 + ad_w, UST - 7.0, ek_w + 2.0, 19.0), 11.0, 400, Hiza::Sol, false, METIN_2)?;
        for (j, (p, ad)) in [(k.bes_saat, iki!("5 saat", "5 hours")), (k.hafta, iki!("Hafta", "Week"))].into_iter().enumerate() {
            let en = (blok - 18.0) / 2.0;
            let sx = x + 9.0 + j as f32 * en;
            let (orta, y) = (sx + en / 2.0, UST + 20.0 + R);
            let dolu = p.is_some_and(|p| p.dolu >= DOLU);
            let v = p.map_or(0.0, |p| p.goster(s.duzen.kalan));
            unsafe { self.halka((orta, y), R - 2.75, 5.5, v / 100.0 * dolum, soluk(if dolu { TEHLIKE } else { KOTA_RENGI[i] }, g))? }
            // Sayının ne olduğu halkanın içinde yazar: "kaldı" ile "doldu" karışmasın
            if p.is_some() { self.yazi(crate::kota::yuzde_eki(s.duzen.kalan), (orta - 22.0, y + 2.0, 44.0, 13.0), 10.0, 500, Hiza::Orta, false, soluk(METIN_2, g))? }
            self.yazi(&p.map_or("–".into(), |_| yuzde(format!("{v:.0}"))), (orta - 22.0, y - if p.is_some() { 16.0 } else { 11.0 }, 44.0, 21.0), 13.0, 600, Hiza::Orta, true, soluk(if dolu { TEHLIKE } else { METIN }, g))?;
            self.yazi(ad, (sx, y + R + 5.0, en, 16.0), 12.0, 600, Hiza::Orta, false, METIN)?;
            let sifir = p.and_then(|p| p.sifirlanma).map_or(String::new(), |t| format!("↻ {}", kalan(t - s.simdi)));
            self.yazi(&sifir, (sx - 2.0, y + R + 20.0, en + 4.0, 16.0), 11.0, 400, Hiza::Orta, false, METIN_2)?;
        }
        self.yazi(durum.as_deref().filter(|_| dar).unwrap_or(ce(HESAPLAR[i])), (x + 4.0, ACIK_H - 24.0, blok - 8.0, 16.0), 11.0, 400, Hiza::Orta, false, METIN_2)?;
        Ok(())
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    #[test]
    fn argus_hedefleri() {
        let mut s = ornek_sahne();
        s.duzen.yer = crate::duzen::Yer::Icinde;
        let mut c = Cizer::yeni(None,1.0).unwrap();
        s.argus = Arc::new(crate::argus::ornek(1));
        s.kart = KartHali::tam(1);
        s.w = widget::ic_yerlesim(&s.duzen, &s, None, |m| c.yazi_olc(m)).1;
        c.piksellere(&s,None).unwrap();
        assert_eq!(c.hedefler.iter().filter(|x|matches!(x.1,Hedef::Olcum(_))).count(),4);
        assert!(c.hedefler.iter().any(|x|x.1==Hedef::ArgusAc));
        assert!(c.hedefler.iter().any(|x|x.1==Hedef::Widget(crate::duzen::Widget::Kota)));
    }

    #[test]
    fn argus_karti_sistem_sayfasinda() {
        let mut s = ornek_sahne();
        (s.acik, s.sayfa, s.eski_sayfa) = (1.0, Sayfa::Sistem, Sayfa::Sistem);
        s.argus = Arc::new(crate::argus::ornek(1));
        let y = sayfalar::SistemYeri::yeni(&s.duzen, false);
        (s.w, s.h) = (y.w, y.h);
        let mut c = Cizer::yeni(None, 1.0).unwrap();
        for g in [0.5, 1.0] {
            s.kart = KartHali { sayfada: true, g, ..KartHali::tam(1) };
            c.piksellere(&s, None).unwrap();
            // Disk dışındaki dört kutu kart açar
            assert_eq!(c.hedefler.iter().filter(|x| matches!(x.1, Hedef::Olcum(_))).count(), 4);
            // Kart çubukların ve sekmelerin önündedir, pencereye sığar
            let n = c.hedefler.len();
            assert!(c.hedefler[n - 2].1 == Hedef::ArgusKart && c.hedefler[n - 1].1 == Hedef::ArgusAc);
            let k = c.hedefler[n - 2].0;
            assert!(k.0 >= 0.0 && k.0 + k.2 <= s.w && k.1 + k.3 + HAP_BOSLUK <= pencere_boyu().1, "{k:?}");
        }
    }

    #[test]
    fn argus_dar_yerde_kaybolmaz() {
        use crate::duzen::{Bicim, Duzen, Widget, Yer};
        let mut s = ornek_sahne();
        let c = Cizer::yeni(None, 1.0).unwrap();
        for (yer, pil) in [(Yer::Yaninda, false), (Yer::Icinde, false), (Yer::Icinde, true)] {
            s.duzen = Duzen { yer, bicim: Bicim::Hap, pilde: pil, servisler: [true, false, false, false], ..Default::default() };
            s.pil = pil.then_some((82, false));
            s.w = widget::ic_yerlesim(&s.duzen, &s, None, |m| c.yazi_olc(m)).1;
            let v = widget::yan_yerlesim(&s.duzen, &s, None, |m| c.yazi_olc(m));
            let (x, w) = widget::argus_yeri(&s.duzen, &s, |m| c.yazi_olc(m)).expect("şerit görünmeli");
            assert!((pencere_boyu().0 - s.w) / 2.0 + x + w <= pencere_boyu().0, "pencereye sığmalı");
            // Yerleşim ayarına uyar: `İçinde` gövdenin içinde, `Yanında` dışında
            assert_eq!(v.iter().any(|h| h.0 == Widget::Argus), yer == Yer::Yaninda);
            assert_eq!(x >= 0.0 && x + w <= s.w, yer == Yer::Icinde);
        }
    }

    #[test]
    fn icindeki_widget_muzikte_de_gorunur() {
        let mut c = Cizer::yeni(None, 1.0).unwrap();
        let mut s = ornek_sahne();
        s.duzen.yer = crate::duzen::Yer::Icinde;
        // Gövde gerçekte de seçilen widget kadar genişler (`boy`)
        s.w = widget::ic_yerlesim(&s.duzen, &s, None, |m| c.yazi_olc(m)).1;
        s.parca = Some(Parca::ornek("a", "b", 100.0, None));
        for calan in [0.0, 1.0] {
            s.calan = calan;
            c.piksellere(&s, None).unwrap();
            let (k, _) = *c.hedefler.iter().find(|x| x.1 == Hedef::Widget(crate::duzen::Widget::Kota)).expect("widget yok");
            // Kapağa ve ses çubuklarına değmez
            assert!(k.0 > KUCUK_KENAR + KUCUK_KAPAK && k.0 + k.2 < s.w - KUCUK_KENAR - 25.0, "{k:?}");
        }
    }
    /// Gizli pencerede: ekran değişince zincir kart nesnesi kurulmadan boy değiştirir
    #[test]
    fn olcek_degisince_cizim_surer() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe {
            let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, windows::core::w!("STATIC"), None, WS_POPUP, 0, 0, 8, 8, None, None, None, None).unwrap();
            let mut c = Cizer::yeni(Some(h), 1.0).unwrap();
            let s = ornek_sahne();
            for o in [2.0f32, 1.0, 2.0] {
                c.goster(&s).unwrap();
                let bas = std::time::Instant::now();
                c.olcekle(o).unwrap();
                println!("olcekle {:.2} ms", bas.elapsed().as_secs_f32() * 1000.0);
                c.goster(&s).unwrap();
                assert_eq!(c.ekran.as_ref().unwrap().zincir.GetDesc1().unwrap().Width, (pencere_boyu().0 * o).ceil() as u32);
            }
            let _ = DestroyWindow(h);
        }
    }
    #[test]
    fn hafta_ay_sinirini_asar() {
        let t = |yil, ay, gun, hafta_gunu| hafta(Tarih { yil, ay, gun, hafta_gunu, saat: 0, dakika: 0 });
        assert_eq!(t(2026, 12, 23, 2), [21, 22, 23, 24, 25, 26, 27]);
        assert_eq!(t(2027, 1, 1, 4), [28, 29, 30, 31, 1, 2, 3]);
        assert_eq!(t(2028, 2, 29, 1), [28, 29, 1, 2, 3, 4, 5]);
    }
    pub(super) fn ornek_sahne() -> Sahne {
        sahne(Sayfa::Ana, Sayfa::Ana, 1.0, 0.0, KAPALI)
    }

    fn sahne(sayfa: Sayfa, eski_sayfa: Sayfa, sayfa_t: f32, acik: f32, (w, h): (f32, f32)) -> Sahne {
        let mut duzen = crate::duzen::Duzen::default();
        duzen.yer = crate::duzen::Yer::Kapali;
        let sekme = sayfalar(!(1 << Oz::Hap as u32), &duzen).position(|x| x.0 == sayfa).unwrap_or(0) as f32;
        Sahne {
            parca: None, eski_kapak: None, kotalar: [KotaHali::Yok; SAYI], simdi: 0, tarih: Tarih { yil: 2026, ay: 12, gun: 23, hafta_gunu: 2, saat: 14, dakika: 5 },
            w: ara(KAPALI.0, w, acik), h: ara(KAPALI.1, h, acik), acik, calan: 0.0, muzik: 0.0, gecis: 1.0, sayfa, eski_sayfa, sayfa_t, bildirim: None, bildirim_t: 0.0, kilit_t: 0.0, guc_t: 1.0, guc_halka: 1.0,
            sekme, belir: 1.0, seviye: 0.0, kirp: false,
            cubuk: [0.0; 5], isik: vec![], basili: None, bas: None, kanallar: vec![], raf: vec![], pano: vec![], kopyalanan: None, kaydir: 0.0,
            odak: Odak { toplam: 1500, kalan: 1500.0, calisiyor: false }, suruklenen: false, ayar: !(1 << Oz::Hap as u32), arka: None, cikik: 1.0, soz: None, yazan: None, notlar: vec![],
            hava: HavaHali::SehirYok, olcum: Default::default(), argus: Default::default(), kart: Default::default(), denetim: [None; 8], parlak: None, ajanlar: vec![], ayna: Hal::Aciliyor, arama: Default::default(),
            duzen, pil: None, ses: None, bekleyen_not: 0, calisan_ajan: 0, ustunde_widget: None, suruklenen_ayar: None, sistem_duzen: false, ayar_bolum: 0, guncelleme: crate::guncelle::Durum::Bakilmadi,
        }
    }

    /// Her ölçek kendi iş parçacığında
    fn olceklerde(f: impl Fn(&mut Cizer, f32) + Sync) {
        let f = &f;
        std::thread::scope(|k| for o in [1.0, 1.25, 1.5, 2.0] { k.spawn(move || f(&mut Cizer::yeni(None, o).unwrap(), o)); });
    }

    #[test]
    fn simge_piksel_piksel_cizilir() {
        olceklerde(|c, o| {
            let n = (crate::arama::SIMGE * o).round() as usize;
            // Her pikseli komşusundan farklı, opak
            let r = Arc::new(Resim { px: (0..n * n).flat_map(|i| [(i * 37 % 251) as u8, (i * 91 % 241) as u8, (i % 2 * 255) as u8, 255]).collect(), n: n as u32, renk: 0 });
            let mut s = sahne(Sayfa::Arama, Sayfa::Arama, 1.0, 1.0, (640.0, 60.0 + 16.0 + 7.0 * 44.0));
            (s.arama.sorgu, s.arama.secili) = ("a".into(), 9.0);
            s.arama.satirlar = vec![(String::new(), String::new(), crate::arama::Simge::Resim(r.clone())); 7];
            let (w, _, px) = c.piksellere(&s, None).unwrap();
            let x = (((pencere_boyu().0 - 640.0) / 2.0 + KENAR) * o).round() as usize;
            for satir in 0..7 {
                let y = ((60.0 + 8.0 + satir as f32 * 44.0 + 6.0) * o).round() as usize;
                for (j, beklenen) in r.px.chunks(n * 4).enumerate() {
                    let i = ((y + j) * w as usize + x) * 4;
                    assert!(px[i..i + n * 4].iter().zip(beklenen).all(|(a, b)| a.abs_diff(*b) <= 1), "x{o} satır {satir}, sıra {j}");
                }
            }
        });
    }

    #[test]
    fn seklin_disi_saydam() {
        let cam = Arc::new(Kare { w: 221, h: 109, px: [212, 212, 212, 255].repeat(221 * 109) });
        olceklerde(|c, o| {
            let mut dene = |ad: &str, s: Sahne| {
                let (w, h, px) = c.piksellere(&s, None).unwrap();
                let alfa = |x: u32, y: u32| px[((y * w + x) * 4 + 3) as usize];
                for y in 0..h { assert_eq!((alfa(0, y), alfa(w - 1, y)), (0, 0), "{ad} x{o} kenar sütunu, satır {y}") }
                // Kapalıyken gölge yok: gövde ve kulağından öteye hiçbir şey taşmaz
                let pay = if s.acik > 0.01 { PAY } else { KULAK.0 + 1.0 };
                let en = pencere_boyu().0;
                let (sol, sag) = ((en - s.w) / 2.0 - pay, (en + s.w) / 2.0 + pay);
                let alt = s.h + if s.acik > 0.01 { PAY } else { 1.0 } + if s.arama_payi() < 1.0 { SEKME_ARA + SEKME_H } else { 0.0 };
                for y in 0..h { for x in 0..w {
                    let (nx, ny) = (x as f32 / o, y as f32 / o);
                    if nx + 1.0 / o < sol || nx > sag || ny > alt { assert_eq!(alfa(x, y), 0, "{ad} x{o} ({nx}, {ny})") }
                } }
            };
            // 1.02: yay hedefi biraz aşar
            for t in [0.0, 0.02, 0.2, 0.45, 0.75, 1.0, 1.02] {
                dene("açılış", Sahne { arka: Some(cam.clone()), ..sahne(Sayfa::Arama, Sayfa::Arama, 1.0, t, (640.0, 384.0)) });
                dene("sayfadan aramaya", Sahne { arka: Some(cam.clone()), w: ara(ANA_W, 640.0, t), ..sahne(Sayfa::Arama, Sayfa::Ana, t, 1.0, (640.0, 60.0)) });
                dene("ana sayfa", sahne(Sayfa::Ana, Sayfa::Ana, 1.0, t, (ANA_W, ACIK_H)));
            }
        });
    }

    /// Sayfa geçişi yarıda geri çevrilince (`Yay::cevir`) iki sayfa da olduğu yerde kalır
    #[test]
    fn sayfa_gecisi_yarida_doner() {
        for (a, b) in [(Sayfa::Ana, Sayfa::Pano), (Sayfa::Kota, Sayfa::Raf)] {
            for t in [0.0, 0.2, 0.5, 0.9] {
                let (x, y) = (sahne(b, a, t, 1.0, (600.0, 164.0)), sahne(a, b, 1.0 - t, 1.0, (600.0, 164.0)));
                let ((gx, ex), (gy, ey)) = (x.kayma(), y.kayma());
                assert!((gx - ey).abs() < 0.01 && (ex - gy).abs() < 0.01 && (x.ana() - y.ana()).abs() < 0.01);
            }
        }
        let k = |yeni, eski| sahne(yeni, eski, 0.0, 1.0, (600.0, 164.0)).kayma().0;
        assert!(k(Sayfa::Ayarlar, Sayfa::Ana) > 0.0 && k(Sayfa::Ana, Sayfa::Ayarlar) < 0.0 && k(Sayfa::Arama, Sayfa::Ana) == 0.0);
    }

    /// Geçişteki her piksel, iki sayfanın keskin hâlinde yakınındaki en parlak pikselin opaklığıyla sınırlıdır
    #[test]
    fn geciste_parlak_nokta_yok() {
        // Öğeler geçişte biraz kayar: çevredeki en parlak değer
        let yay = |px: &[u8], w: usize, r: usize| {
            let bir = |a: &[u8], adim: usize| (0..a.len()).map(|i| (0..=2 * r).filter_map(|d| (i + d * adim).checked_sub(r * adim).and_then(|j| a.get(j))).copied().max().unwrap()).collect::<Vec<u8>>();
            bir(&bir(px, 4), w * 4)
        };
        olceklerde(|c, o| for eski in [Sayfa::Ana, Sayfa::Notlar, Sayfa::Ayarlar] {
            let r = (12.0 * o) as usize;
            let mut kare = |sayfa, eski, t| {
                let mut s = sahne(sayfa, eski, t, 1.0, (640.0, 160.0));
                s.kanallar = (0..3).map(|i| Kanal { id: i * 2, ad: "Uygulama".into(), duzey: 0.4, sessiz: false, calan: true, simge: None, gor: 1.0 }).collect();
                s.notlar = vec![Not { metin: "Kargoyu al, sekizde kapanıyor".into(), bitti: false }];
                (s.arama.sorgu, s.arama.imlec) = ("odessa".into(), 6);
                s.arama.satirlar = vec![("Odessa".into(), "Uygulama".into(), crate::arama::Simge::Glif(0xE713)); 2];
                let (w, _, px) = c.piksellere(&s, None).unwrap();
                (w as usize, px[..w as usize * 4 * (160.0 * o) as usize].to_vec())
            };
            let sinir_len = (150.0 * o) as usize;
            let (w, yeni) = kare(Sayfa::Arama, Sayfa::Arama, 1.0);
            let ham = (yeni, kare(eski, eski, 1.0).1);
            let (yeni, once) = (yay(&ham.0, w, r), yay(&ham.1, w, r));
            for t in [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9] {
                let (a, b) = sahne(Sayfa::Arama, eski, t, 1.0, (640.0, 160.0)).sayfa_payi();
                for (i, p) in kare(Sayfa::Arama, eski, t).1[..w * 4 * sinir_len].iter().copied().enumerate().filter(|x| x.0 % 4 < 3) {
                    // İki sayfada da duran piksel (gövdenin kenar çizgisi) solmaz
                    let sabit = ham.0[i].min(ham.1[i]) as f32;
                    let sinir = (a * yeni[i] as f32 + b * once[i] as f32 + sabit * (1.0 - a - b).max(0.0)).max(yeni[i].min(once[i]) as f32) + 6.0;
                    assert!(p as f32 <= sinir, "{eski:?} x{o} t{t} ({}, {}): {p} > {sinir}", i / 4 % w, i / 4 / w);
                }
            }
        });
    }

    #[test]
    fn ayarlar_sigar_ve_surukleme_tutar() {
        let mut c = Cizer::yeni(None, 1.0).unwrap();
        for bolum in 0..crate::ayar::GRUPLAR.len() {
            let mut s = sahne(Sayfa::Ayarlar, Sayfa::Ayarlar, 1.0, 1.0, (AYAR_W, AYAR_H));
            s.ayar_bolum = bolum;
            // En kalabalık hâli: bütün widget'lar açık, çentiğin yanında
            s.duzen.yer = crate::duzen::Yer::Yaninda;
            s.duzen.widgetler.iter_mut().for_each(|x| x.1 = true);
            c.piksellere(&s, None).unwrap();
            assert_eq!(c.hedefler.iter().any(|x| x.1 == Hedef::Surum), bolum == crate::ayar::DAVRANIS_BOLUMU);
            let (mut sayfa, mut widget, mut kota, mut olcu, mut dugme, mut cubuk) = (0, 0, 0, 0, 0, 0);
            let tasma = |k: &Kutu| assert!(k.1 + k.3 <= AYAR_H - 16.0 && k.0 + k.2 <= AYAR_W - 16.0, "{k:?} taşıyor");
            for (k, h) in &c.hedefler {
                let (bas, satir, sira) = match h {
                    Hedef::Ayar(_) => (AYAR_LISTE_Y, AYAR_SATIR, &mut sayfa),
                    Hedef::WidgetAyar(_) => (WIDGET_LISTE_Y, WIDGET_SATIR, &mut widget),
                    Hedef::KotaAyar(_) => (AYAR_LISTE_Y, AYAR_SATIR, &mut kota),
                    Hedef::SistemOge(crate::duzen::SistemOge::Olcu(_)) => { assert_eq!(sayfalar::sistem_ayar_sirasi(crate::duzen::SistemOge::Olcu(0), (k.0 + k.2 / 2.0, k.1 + k.3 / 2.0)), olcu); olcu += 1; tasma(k); continue }
                    Hedef::SistemOge(o) => {
                        let n = if matches!(o, crate::duzen::SistemOge::Cubuk(_)) { &mut cubuk } else { &mut dugme };
                        assert_eq!(sayfalar::sistem_ayar_sirasi(*o, (k.0 + k.2 / 2.0, k.1 + k.3 / 2.0)), *n);
                        *n += 1;
                        tasma(k);
                        continue
                    }
                    Hedef::WidgetSec(_) | Hedef::WidgetYer(_) | Hedef::AyarBolum(_) | Hedef::Surum => { assert!(k.1 + k.3 <= AYAR_H - 16.0, "{h:?} taşıyor"); continue }
                    _ => continue,
                };
                assert!(k.1 + k.3 <= AYAR_H - 16.0, "{h:?} taşıyor");
                // `cek` sırayı bu ölçülerle bulur
                assert_eq!(((k.1 + k.3 / 2.0 - bas) / satir).floor() as i32, *sira);
                *sira += 1;
            }
            assert_eq!(sayfa as usize, crate::ayar::GRUPLAR[bolum].3.len());
            assert_eq!(widget, if bolum == crate::ayar::WIDGET_BOLUMU { 9 } else { 0 });
            assert_eq!(kota as usize, if bolum == crate::ayar::YAPAY_ZEKA_BOLUMU { SAYI } else { 0 });
            assert_eq!((olcu, dugme, cubuk), if bolum == crate::ayar::SISTEM_BOLUMU { (5, crate::duzen::DUGME_SAYISI, 2) } else { (0, 0, 0) });
        }
    }

    #[test]
    fn kota_sayfasi_pencereye_sigar() {
        let mut d = crate::duzen::Duzen::default();
        for n in (0..=SAYI).rev() {
            d.yapayzeka.iter_mut().enumerate().for_each(|(i, x)| x.1 = i < n);
            for ajan in [false, true] { assert!(sayfa_genisligi(Sayfa::Kota, false, 0, &d, ajan) <= ANA_W + 0.01, "{n} {ajan}") }
        }
    }

    #[test]
    fn sayac_yazisi() {
        assert_eq!([sayac(1500.0), sayac(59.2), sayac(0.0)], ["25:00", "01:00", "00:00"]);
    }

    #[test]
    fn zip_bildirim_yazisi() {
        assert_eq!(zip_bildirimi(Some(0)), ("Zip hazır", String::from("İndirilenler'e kaydedildi"), BASARI));
        assert_eq!(zip_bildirimi(Some(2)), ("Zip hazır", String::from("2 dosya bulunamadı, kalanı içinde"), VURGU));
        assert_eq!(zip_bildirimi(None), ("Zip yapılamadı", String::new(), TEHLIKE));
    }

    #[test]
    fn sahipsiz_kapaklar_onbellekte_birikmez() {
        let mut c = Cizer::yeni(None, 1.0).unwrap();
        let sabit = Arc::new(Resim { px: [200u8, 100, 50, 255].repeat(4), n: 2, renk: 0xFFFF_FFFF });
        for i in 0..10u8 {
            let kapak = Arc::new(Resim { px: [i, 0, 0, 255].repeat(4), n: 2, renk: 0xFFFF_FFFF });
            let mut s = sahne(Sayfa::Ana, Sayfa::Ana, 1.0, 1.0, (ANA_W, ACIK_H));
            s.muzik = 1.0;
            let mut p = Parca::ornek("Şarkı", "Sanatçı", 180.0, Some(kapak));
            if i == 0 { p.simge = Some(Arc::clone(&sabit)); }
            s.parca = Some(p);
            c.piksellere(&s, None).unwrap();
        }
        assert!(c.resimler.len() <= 2, "önbellek boyu: {}", c.resimler.len());
        assert!(c.resimler.iter().any(|(r, _)| Arc::ptr_eq(r, &sabit)));
    }
}
