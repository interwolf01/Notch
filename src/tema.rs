//! Görünümün tamamı burada: ölçü, renk, yazı ve hareket. Beğenilmeyen bir şey önce burada değiştirilir.
//! Uzunluklar nokta (ekran ölçeğinden bağımsız), renkler 0xAARRGGBB.

pub const YAZI: &str = "Segoe UI Variable Text";
pub const YAZI_BASLIK: &str = "Segoe UI Variable Display";

// Kapalı gövde: boşta, sayaç müzikle birlikteyken, canlı bildirimde, yeni şarkıda
pub const KAPALI: (f32, f32) = (204.0, 32.0);
pub const KAPALI_SAYACLI: f32 = 236.0;
pub const BILDIRIM_W: f32 = 290.0;
/// İki satırlı bildirim: başlık, altında açıklama. Yeni şarkıda kapak da büyür
pub const GENIS_BILDIRIM: (f32, f32) = (340.0, 52.0);
/// Mesaj metninin bir satırı ve en çok kaç satır açıldığı
pub const MESAJ_SATIR: f32 = 16.0;
pub const MESAJ_EN_COK: u8 = 3;
pub const SARKI_W: f32 = 370.0;
pub const SARKI_KAPAK: f32 = 36.0;
pub const SOZ_W: f32 = 400.0;
/// Açık gövdenin yüksekliği ve sayfaların genişliği
pub const ACIK_H: f32 = 164.0;
/// Ana sayfanın en geniş hali; pencere buna göre açılır
pub const ANA_W: f32 = 796.0;
pub const RAF_W: f32 = 600.0;
pub const PANO_W: f32 = 600.0;
pub const ODAK_W: f32 = 408.0;
/// Bir servisin iki halkası (5 saat ve hafta); sığmazsa daralır
pub const KOTA_BLOK: f32 = 162.0;
/// Çalışan ajan varken kota sayfasına eklenen sütun
pub const AJAN_W: f32 = 196.0;
pub const NOTLAR_W: f32 = 460.0;
pub const NOT_H: f32 = 30.0;
pub const HAVA_W: f32 = 690.0;
/// Hava sayfasında bir saatlik tahminin genişliği
pub const SAAT_W: f32 = 54.0;
/// Sistem sayfasının en dar hali, bir düğmenin eni ve sağdaki düzenleme düğmesine ayrılan yer
pub const SISTEM_EN_AZ: f32 = 320.0;
pub const DENETIM_W: f32 = 70.0;
pub const DENETIM_H: f32 = 64.0;
pub const SISTEM_SAG: f32 = 60.0;
/// Parlaklık ve ses çubuğu: gösterge yokken eni, yüksekliği ve iki çubuk arası
pub const CUBUK_W: f32 = 240.0;
pub const CUBUK_H: f32 = 26.0;
pub const CUBUK_ADIM: f32 = 34.0;
pub const AYAR_W: f32 = 760.0;
pub const AYNA_BOY: (f32, f32) = (316.0, 190.0);
pub const UZUN_H: f32 = 248.0;
pub const AYAR_H: f32 = 474.0;
/// Ayarlar'da soldaki bölüm listesinin eni ve satırı; sağdaki anahtar listesinin ve widget listesinin başı ile satırı
pub const AYAR_BOLUM_W: f32 = 168.0;
pub const AYAR_BOLUM_H: f32 = 36.0;
pub const AYAR_LISTE_Y: f32 = 50.0;
pub const AYAR_SATIR: f32 = 44.0;
pub const WIDGET_LISTE_Y: f32 = 106.0;
pub const WIDGET_SATIR: f32 = 30.0;
pub const SISTEM_LISTE_Y: f32 = 78.0;
/// Sistem ayarlarında çubukların başı (göstergelerin altında) ve düğme listesinin bir sütunundaki satır
pub const CUBUK_LISTE_Y: f32 = SISTEM_LISTE_Y + 5.0 * WIDGET_SATIR + 38.0;
pub const DUGME_SUTUNU: usize = 7;
/// "Havada duran hap" açıkken ekranın üst kenarına uzaklık
pub const HAP_BOSLUK: f32 = 8.0;
/// Gövdenin altındaki sayfa çubuğu: aralık, yükseklik, simge payı
pub const SEKME_ARA: f32 = 8.0;
pub const SEKME_H: f32 = 32.0;
pub const SEKME_W: f32 = 38.0;
/// Üstte ekrana bağlanan kavis ve alt köşeler: (kapalı, açık)
pub const KULAK: (f32, f32) = (7.0, 16.0);
pub const KOSE: (f32, f32) = (13.0, 32.0);

// Açık düzen
pub const KENAR: f32 = 24.0;
pub const UST: f32 = 26.0;
pub const KAPAK: f32 = 112.0;
pub const KAPAK_KOSE: f32 = 16.0;
pub const METIN_X: f32 = KENAR + KAPAK + 18.0;
pub const METIN_W: f32 = 200.0;
/// Ana sayfa sütunları
pub const MIKSER_W: f32 = SES_W + 28.0;
/// Ses çubuğunun eni, satır yüksekliği ve iki satır arası; sağındaki yer sessize alma düğmesinin
pub const SES_W: f32 = 156.0;
pub const SES_H: f32 = 24.0;
pub const SES_ADIM: f32 = 29.33;
pub const TAKVIM_W: f32 = 154.0;
/// Raf ve pano kartlarının genişliği: sayfaya tam 5 ve 3 kart sığar
pub const RAF_KART: f32 = 96.0;
pub const PANO_KART: f32 = 165.33;
/// Kota bölümünün gövde kenarına uzaklığı
pub const KOTA_KENAR: f32 = 20.0;
pub const HALKA: f32 = 58.0;

// Kapalı düzen
pub const KUCUK_KAPAK: f32 = 20.0;
pub const KUCUK_KENAR: f32 = 10.0;

// Renkler
pub const ZEMIN: u32 = 0xFF00_0000;
/// Cam efekti: gövde bu orandan aşağıda saydamlaşmaya başlar, en altta siyahın bu kadarı kalır. Azaldıkça daha saydam.
pub const CAM_BASI: f32 = 0.4;
pub const CAM_SIYAH: f32 = 0.52;
/// Bulanıklık (nokta) ve arka görüntünün kaçta kaç küçük alındığı
pub const CAM_BULANIK: f32 = 14.0;
pub const CAM_KUCULT: i32 = 4;
/// Buz: arka renklerine eklenen aydınlık (0-255) ve kalan renk payı. Koyu pencerede cam belli olur, beyazda yazı okunur
pub const CAM_BUZ: (f32, f32) = (85.0, 0.5);
pub const METIN: u32 = 0xFFF5_F5F7;
pub const METIN_2: u32 = 0xFFA1_A1A6;
pub const IZ: u32 = 0xFF2C_2C2E;
pub const YUZEY: u32 = 0xFF1C_1C1E;
pub const VURGU: u32 = 0xFF00_91FF;
pub const BASARI: u32 = 0xFF30_D158;
/// Kullanılamayan düğme
pub const PASIF: u32 = 0xFF48_484A;
pub const AYIRICI: u32 = 0xFF26_2628;
pub const KENAR_CIZGISI: u32 = 0x1FFF_FFFF;
pub const TEHLIKE: u32 = 0xFFFF_4245;
/// `kota::ADLAR` sırası; iki Claude aynı rengin iki tonu
pub const KOTA_RENGI: [u32; 4] = [0xFFE0_8461, 0xFFE8_E8ED, 0xFF00_91FF, 0xFFF5_BFA3];
/// Güçsüzden güçlüye: Eco, Sessiz, Dengeli, Performans, Turbo
pub const MOD_RENGI: [u32; 5] = [BASARI, 0xFF8E_8E93, VURGU, 0xFFFF_D600, TEHLIKE];
pub const DISCORD: u32 = 0xFF8C_96FF;
pub const STEAM: u32 = 0xFF66_C0F4;
pub const UYARI: u32 = 0xFFFF_D600;
/// Bu yüzdeden sonra halka tehlike rengine döner
pub const DOLU: f32 = 90.0;

// Hareket: yayın (süresi, sönümü). Sönüm 1'den küçükse hafif sekme olur.
pub const AC: (f32, f32) = (0.42, 0.78);
pub const KAPA: (f32, f32) = (0.38, 1.0);
/// Gövde açılırken boyu eninden biraz geç ve daha esnek gelir, kapanırken eni hafifçe toparlanır: sıvı gibi durur
pub const AC_BOY: (f32, f32) = (0.47, 0.74);
pub const KAPA_EN: (f32, f32) = (0.40, 0.84);
/// Sayfa geçişi ve sayfanın yana kaydığı yol
pub const SAYFA: (f32, f32) = (0.36, 1.0);
pub const SAYFA_KAYMA: f32 = 40.0;
/// Seçili sekmenin zemini
pub const SEKME: (f32, f32) = (0.38, 0.8);
/// Basılan düğme: hızlı içeri, bırakınca sekerek geri
pub const BAS: (f32, f32) = (0.14, 1.0);
pub const BIRAK: (f32, f32) = (0.34, 0.5);
/// Bildirim simgesinin belirmesi; ses ve parlaklık çubuğunun yeni değere akması
pub const BELIR: (f32, f32) = (0.42, 0.58);
pub const DUZEY: (f32, f32) = (0.22, 1.0);
pub const YUMUSAK: (f32, f32) = (0.30, 1.0);
/// Kilit bildirimi: belirgin seker
pub const KILIT: (f32, f32) = (0.46, 0.5);
/// Güç modu bildirimi: mod geçişi ve simgeden açılan halka
pub const GUC: (f32, f32) = (0.55, 0.58);
pub const GUC_HALKA: (f32, f32) = (0.9, 1.0);
/// Pilde ya da tam ekranda, yalnızca müzik çubukları oynarken iki kare arası; prizde her ekran tazelemesinde çizilir
pub const CUBUK_MS: u32 = 16;
pub const BILDIRIM_MS: u32 = 1700;
pub const UZUN_BILDIRIM_MS: u32 = 3000;
pub const ACILMA_GECIKMESI_MS: u32 = 50;
/// "Üste bastırınca çık": farenin ekran kenarını itmesi gereken miktar (fare adımı). Büyüdükçe daha çok bastırmak gerekir.
pub const BASKI: i32 = 140;
pub const KAPANMA_GECIKMESI_MS: u32 = 260;
/// Ses listesi açıkken kaç ms'de bir bakılır
pub const SES_BAK_MS: u32 = 250;
/// Susan uygulama listede bu kadar kalır; sesi elle ayarlanan daha uzun
pub const SES_KALIR: std::time::Duration = std::time::Duration::from_secs(4);
pub const SES_DOKUNULAN_KALIR: std::time::Duration = std::time::Duration::from_secs(30);

// Gölge payı; pencere gövdeden bu kadar geniştir
pub const PAY: f32 = 44.0;

// Argus şeridi, kartı ve Sistem sayfası aynı ölçüm renklerini kullanır.
pub const IZ_RENK: [u32;5] = [0xFF46CFF4,0xFFB69CFF,0xFFFF7AA8,0xFF4FD18B,0xFF73AFFF];
pub const IZ_EN: f32 = 296.0;
/// Yer darsa şerit buraya kadar daralır, daha azında çizilmez
pub const IZ_EN_AZ: f32 = 252.0;
pub const IZ_BOY: f32 = 374.0;
/// Sistem sayfasında kart, fare kutuda bu kadar durunca açılır: alttaki çubuklara geçerken önü kapanmasın
pub const KART_GECIKMESI_MS: u32 = 220;
