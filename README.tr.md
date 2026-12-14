# OpenSky Desktop

**Windows, macOS ve Linux için Rust tabanlı açık kaynak masaüstü asistanı.** Bir pencere seçip hedefi işaretleyebilir, yazılı veya sesli komut verebilir, Codex ya da MCP destekli bir ajanın önerdiği adımı inceleyebilirsin.

[English](README.md) · [Deneme paketleri](https://github.com/hemreduru/opensky-desktop/actions/workflows/pilot.yml) · [Kurulum](PILOT.md) · [Test raporu](docs/STATUS.md) · [MIT](LICENSE)

<p align="center">
  <img src="docs/panel-light.png" width="46%" align="top" alt="Açık temada Göster modu">
  <img src="docs/panel-dark.png" width="46%" align="top" alt="Koyu temada tek tıklama onayı">
</p>

*Panel testinde örnek bir takvim kullanıldı. İmzasız deneme sürümünü özel bilgi içermeyen pencerelerle dene.*

## Tarayıcıda nasıl kullanılır?

1. Tarayıcıda bir test sayfası aç. OpenSky panelinde **Pencere seç** ile tarayıcıyı seç.
2. **Göster** modunda sağdaki hedef simgesiyle önizlemeyi aç. Görüntüde bir nokta seçtiğinde mavi halka gerçek pencere üzerinde o noktayı gösterir.
3. İstersen “Arama düğmesi nerede?” yaz ve **Codex’e gönder** seçeneğine bas. Görüntü ve komut Codex hesabın üzerinden işlenir. **MCP ile paylaş** tek bir kareyi eşlediğin istemciye açar.
4. **Uygula** modunda önizlemeyi yeniden aç. Tıklama, çift tıklama, kaydırma, metin girişi veya kısayol seç. Öneriyi okuyup **Onayla** ile yalnızca o adımı gönder. Sonucu uygulamada kontrol et.
5. **Durdur** veya Ctrl+Shift+F8 ile bekleyen işi iptal et. Uygulamaya daha önce ulaşan işlemler geri alınmaz.

Genel pencere modu tarayıcı, dosya yöneticisi ve diğer görünür uygulama pencerelerini hedefler. Her uygulama için çalışma garantisi yok. Korumalı ekranlar, yüksek yetkiyle çalışan pencereler, özel çizilmiş metin alanları ve Wayland erişimi sınırlayabilir.

## Notlar, ses ve tema

- Ayarlardaki **Codex · Notlar** seçeneği desteklenen editörlerde yeni satırları önerir. Yazmayı onayladığında her satırın son durumu okunarak doğrulanır. Yazma sürerken düzeltme verirsen önce kalan işlemler durdurulur.
- **MCP istemcisi** seçili belgenin metnini okuyabilir. Bu modda Uygula izni verdiğinde eşlenen istemci doğrudan metin ekleyebilir. Genel pencere modundaki tek kare paylaşımında tüm girişler panel onayını bekler.
- **Mikrofon** düğmesini basılı tutup konuş. Bırakınca metni gözden geçir. Yerel kullanım için whisper.cpp ve çok dilli model gerekir. Çevrimiçi ses seçeneği ayrı bir API anahtarı kullanır.
- **Tema** varsayılan olarak sistemi izler. Açık veya koyu temayı sabitleyebilirsin. Windows ve macOS’ta desteklenen sistemlerde cam efekti, Linux’ta opak panel kullanılır.

## Kaynaktan çalıştırma

Kararlı Rust sürümünü, [Tauri 2 gereksinimlerini](https://v2.tauri.app/start/prerequisites/) ve [platform bağımlılıklarını](docs/GUIDE.md) kur.

~~~sh
git clone https://github.com/hemreduru/opensky-desktop.git
cd opensky-desktop
cargo build --workspace --locked
cargo test --workspace --locked
cargo run --locked -p opensky-desktop
~~~

OpenSky bağımsız bir projedir. OpenAI ile kurumsal bağlantısı yoktur. [MCP ve ses kurulumu](docs/GUIDE.md) · [Geliştirme planı](docs/PLAN.md)
