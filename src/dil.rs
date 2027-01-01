//! Arayüz dili: Windows Türkçeyse Türkçe, değilse İngilizce. Yerinde yazılanlar `iki!`, sabit tablolardakiler `ce` ile çevrilir.
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

static INGILIZCE: AtomicBool = AtomicBool::new(false);

/// Türkçesi, İngilizcesi; yalnız seçilen hesaplanır
macro_rules! iki {
    ($tr:expr, $en:expr) => {
        if $crate::dil::ingilizce() { $en } else { $tr }
    };
}

pub fn sec(ingilizce: bool) {
    INGILIZCE.store(ingilizce, Ordering::Relaxed);
}
pub fn ingilizce() -> bool {
    INGILIZCE.load(Ordering::Relaxed)
}
pub fn windows_turkce() -> bool {
    // Alt 10 bit ana dildir: LANG_TURKISH
    unsafe { GetUserDefaultUILanguage() & 0x3FF == 0x1F }
}

/// "%40" ya da "40%"
pub fn yuzde(v: impl std::fmt::Display) -> String {
    iki!(format!("%{v}"), format!("{v}%"))
}

/// Sabit tablolardaki Türkçe yazının seçili dildeki karşılığı
pub fn ce(tr: &'static str) -> &'static str {
    iki!(tr, CEVIRI.iter().find(|x| x.0 == tr).map_or(tr, |x| x.1))
}

const CEVIRI: [(&str, &str); 159] = [
    ("Ana", "Home"),
    ("Raf", "Shelf"),
    ("Pano", "Clipboard"),
    ("Notlar", "Notes"),
    ("Odak", "Focus"),
    ("Hava", "Weather"),
    ("Sistem", "System"),
    ("Ayna", "Mirror"),
    ("Yapay zekâ", "AI"),
    ("Ayarlar", "Settings"),
    ("Eco", "Eco"),
    ("Sessiz", "Quiet"),
    ("Dengeli", "Balanced"),
    ("Performans", "Performance"),
    ("Turbo", "Turbo"),
    ("Pazartesi", "Monday"),
    ("Salı", "Tuesday"),
    ("Çarşamba", "Wednesday"),
    ("Perşembe", "Thursday"),
    ("Cuma", "Friday"),
    ("Cumartesi", "Saturday"),
    ("Pazar", "Sunday"),
    ("Ocak", "January"),
    ("Şubat", "February"),
    ("Mart", "March"),
    ("Nisan", "April"),
    ("Mayıs", "May"),
    ("Haziran", "June"),
    ("Temmuz", "July"),
    ("Ağustos", "August"),
    ("Eylül", "September"),
    ("Ekim", "October"),
    ("Kasım", "November"),
    ("Aralık", "December"),
    ("Claude terminal", "Claude terminal"),
    ("Codex", "Codex"),
    ("Antigravity", "Antigravity"),
    ("Claude masaüstü", "Claude desktop"),
    ("Terminal", "Terminal"),
    ("Masaüstü", "Desktop"),
    ("claude komutunun hesabı", "claude command"),
    ("Codex'e girili hesap", "signed-in account"),
    ("yalnız Gemini payı", "Gemini share only"),
    ("15 dk'da bir ölçülür", "updated every 15 min"),
    ("Terminaldeki claude komutunun hesabı", "Account used by the claude command in your terminal"),
    ("Codex'e giriş yapılmış hesap", "Account signed in to Codex"),
    ("Yalnız Gemini modellerinin payı", "Share of the Gemini models only"),
    ("Claude uygulamasının hesabı. Uygulama açıkken 15 dakikada bir yenilenir", "Claude app account. Updates every 15 minutes while the app is open"),
    ("İşlemci", "Processor"),
    ("Bellek", "Memory"),
    ("Disk", "Disk"),
    ("Ekran kartı", "Graphics"),
    ("Ağ", "Network"),
    ("Wi-Fi", "Wi-Fi"),
    ("Bluetooth", "Bluetooth"),
    ("Mikrofon", "Microphone"),
    ("Uyanık tut", "Keep awake"),
    ("Alıntı", "Snip"),
    ("Altyazı", "Captions"),
    ("Kilitle", "Lock"),
    ("Uçak modu", "Airplane"),
    ("Etkin nokta", "Hotspot"),
    ("Gece ışığı", "Night light"),
    ("Tasarruf", "Saver"),
    ("Yayınla", "Cast"),
    ("Ekran seç", "Project"),
    ("Parlaklık", "Brightness"),
    ("Ses", "Volume"),
    ("Dosya rafı", "File shelf"),
    ("Dosyaları bırakıp sonra başka yere sürüklediğin yer", "Drop files here, drag them somewhere else later"),
    ("Pano geçmişi", "Clipboard history"),
    ("Son kopyaladığın yazılar ve resimler", "Text and images you copied recently"),
    ("Kısa notlar ve yapılacaklar", "Short notes and to-dos"),
    ("Odak sayacı", "Focus timer"),
    ("Geri sayan çalışma sayacı", "A countdown while you work"),
    ("Hava durumu", "Weather"),
    ("Şehrindeki hava ve tahmin", "Conditions and forecast, Turkey only"),
    ("İşlemci, bellek, disk, ağ ve hızlı düğmeler", "Processor, memory, disk, network and quick buttons"),
    ("Kameradan kendine bak", "Check yourself on camera"),
    ("Yapay zekâ kotası", "AI usage"),
    ("Claude, Codex ve Antigravity kullanım hakkın", "What is left on Claude, Codex and Antigravity"),
    ("Uygulama sesleri", "App volumes"),
    ("Her uygulamanın sesini ayrı ayrı ayarla", "Set the volume of each app separately"),
    ("Takvim", "Calendar"),
    ("Bu ayın takvimi", "Today and this week"),
    ("Şarkı sözleri", "Lyrics"),
    ("Çentikte çalan satırı gösterir. Şarkının adı lrclib.net sitesine gönderilir", "Shows the current line. Sends the song title to lrclib.net"),
    ("Klavye kısayolları", "Keyboard shortcuts"),
    ("Ctrl+Shift+1…9 ile sayfaları aç", "Open pages with Ctrl+Shift+1…9"),
    ("Tam ekranda da göster", "Show in full screen"),
    ("Kapalıysa oyunda ve videoda gizlenir", "When off, it hides in games and videos"),
    ("Çentiği gizle", "Hide the notch"),
    ("Fareyi ekranın üst kenarına bastırınca çıkar", "Push the mouse against the top edge to reveal it"),
    ("Kenardan ayrı dursun", "Float below the edge"),
    ("Çentik ekranın üstüne yapışmaz, biraz altında durur", "Leaves a small gap between the notch and the screen edge"),
    ("Fareyi takip et", "Follow the mouse"),
    ("Çentik, farenin bulunduğu ekrana geçer", "Moves to the monitor your mouse is on"),
    ("Buzlu cam", "Frosted glass"),
    ("Çentik açılınca arkasındaki pencere bulanık görünür", "Blurs the window behind the open notch"),
    ("Yapay zekâ bitince ya da beklerken", "AI finished or waiting"),
    ("Claude ya da Codex işini bitirdiğinde, izin ya da cevap beklediğinde", "When Claude or Codex finishes, or needs your answer"),
    ("İndirme bitince", "Download finished"),
    ("İndirilenler klasörüne yeni dosya geldiğinde", "When a new file lands in Downloads"),
    ("Ses ve parlaklık", "Volume and brightness"),
    ("Sesi ya da ekran parlaklığını değiştirdiğinde", "When you change the volume or screen brightness"),
    ("Pil", "Battery"),
    ("Şarj takılınca, çıkarılınca ve %20'ye inince", "Plugged in, unplugged, and down to 20%"),
    ("Kulaklık ve hoparlör", "Headphones and speakers"),
    ("Ses çıkışı değiştiğinde", "When the sound output changes"),
    ("Yeni şarkı", "New song"),
    ("Çalan şarkı değiştiğinde", "When the song changes"),
    ("Caps, Num ve Scroll Lock", "Caps, Num and Scroll Lock"),
    ("Bu tuşlardan birini açıp kapattığında", "When you toggle one of these keys"),
    ("Güç modu", "Power mode"),
    ("Odessa güç modunu değiştirdiğinde", "When Odessa changes the power mode"),
    ("Mesajlar", "Messages"),
    ("WhatsApp, Discord, Steam ya da telefondan mesaj geldiğinde", "From WhatsApp, Discord, Steam or your phone"),
    ("Sayfalar", "Pages"),
    ("Alttaki çubukta görünen sayfalar. Sürükleyerek sırala", "Pages in the bottom bar. Drag to reorder"),
    ("Ana sayfa", "Home"),
    ("Müziğin yanında görünenler", "What appears next to the music"),
    ("Widget'lar", "Widgets"),
    ("Çentik kapalıyken de görünen küçük göstergeler", "Small indicators that stay visible while the notch is closed"),
    ("Widget görünümü", "Widget style"),
    ("Widget'ların yeri, şekli ve rengi", "Position, shape and color of the widgets"),
    ("Kullanmadığını kapat, hiçbir yerde görünmez. Sürükleyerek sırala", "Turn off what you don't use and it disappears everywhere. Drag to reorder"),
    ("Sistem sayfasında görünenler. Sürükleyerek sırala", "What the System page shows. Drag to reorder"),
    ("Bildirimler", "Notifications"),
    ("Çentikte ne zaman kısa bildirim çıksın?", "When should the notch show a short notification?"),
    ("Görünüm ve davranış", "Look and behavior"),
    ("Çentiğin duruşu ve nasıl açıldığı", "Where the notch sits and how it opens"),
    ("Açık", "Clear"),
    ("Az bulutlu", "Mostly clear"),
    ("Parçalı bulutlu", "Partly cloudy"),
    ("Çok bulutlu", "Cloudy"),
    ("Puslu", "Hazy"),
    ("Sisli", "Foggy"),
    ("Dumanlı", "Smoky"),
    ("Hafif yağmurlu", "Light rain"),
    ("Yağmurlu", "Rain"),
    ("Kuvvetli yağmurlu", "Heavy rain"),
    ("Yağışlı", "Rainy"),
    ("Hafif sağanak yağışlı", "Light showers"),
    ("Sağanak yağışlı", "Showers"),
    ("Kuvvetli sağanak yağışlı", "Heavy showers"),
    ("Mevzi sağanak yağışlı", "Scattered showers"),
    ("Gökgürültülü sağanak yağışlı", "Thunderstorms"),
    ("Kuvvetli gökgürültülü sağanak yağışlı", "Severe thunderstorms"),
    ("Dolu", "Hail"),
    ("Kar yağışlı", "Snow"),
    ("Hafif kar yağışlı", "Light snow"),
    ("Yoğun kar yağışlı", "Heavy snow"),
    ("Karla karışık yağmurlu", "Sleet"),
    ("Rüzgarlı", "Windy"),
    ("Güneyli kuvvetli rüzgar", "Strong south wind"),
    ("Kuzeyli kuvvetli rüzgar", "Strong north wind"),
    ("Toz veya kum fırtınası", "Dust or sand storm"),
    ("Sıcak", "Hot"),
    ("Soğuk", "Cold"),
];

#[cfg(test)]
mod testler {
    use super::*;

    /// Tabloya eklenen yazının çevirisi unutulmasın
    #[test]
    fn hepsi_cevrili() {
        let var = |t: &str| assert!(CEVIRI.iter().any(|x| x.0 == t), "İngilizcesi yok: {t}");
        crate::ayar::LISTE.iter().for_each(|x| { var(x.2); var(x.3) });
        crate::ayar::GRUPLAR.iter().for_each(|x| { var(x.0); var(x.2) });
        crate::cizim::SAYFALAR.iter().for_each(|x| var(x.2));
        crate::cizim::GUC_MODLARI.iter().for_each(|x| var(x.1));
        crate::cizim::sabit_yazilar().for_each(var);
        crate::ek::MGM.iter().for_each(|x| var(x.1));
        crate::kota::ADLAR.iter().chain(&crate::kota::HESAPLAR).chain(&crate::duzen::KISA_ADLAR).chain(&crate::argus::AD).for_each(|x| var(x));
        assert!(CEVIRI.iter().enumerate().all(|(i, x)| CEVIRI[i + 1..].iter().all(|y| y.0 != x.0)), "aynı yazı iki kez");
    }
}
