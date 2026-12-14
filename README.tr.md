# OpenSky Desktop · Türkçe

[English](README.md) · [Geliştirme planı](docs/PLAN.md) · [Doğrulama durumu](docs/STATUS.md) · [MIT](LICENSE)

**OpenSky Desktop**, Windows, macOS ve Linux için Rust ve Tauri ile geliştirilen açık kaynaklı bir masaüstü yapay zekâ asistanıdır. Seçtiğiniz pencerede yazılı veya sesli komutla çalışmayı hedefler.

**Ön alfa.** Mevcut sürümün hangi özelliklerinin denendiğini [test raporundan](docs/STATUS.md) kontrol edin. İlk denemelerde boş bir belge kullanın.

## Nasıl çalışır?

- **Göster** hedefi işaretler ve belgeye dokunmaz.
- **Uygula** seçili düzenleyicide izinli işlemleri çalıştırır.
- **Durdur** yeni komutları bilgisayarınızda engeller. Ajanın yanıt vermesini beklemez.
- **Sistem** teması işletim sisteminin açık veya koyu görünümünü izler. Saydamlığı kapatabilirsiniz.

İlk hedef Türkçe bir haftalık plan hazırlamak ve işlem sürerken “Başlık kalsın, kalan maddeleri İngilizce yaz” diyebilmek. Codex oturumu komutları yönetir. Diğer ajanlar yerel MCP araçlarını kullanabilir. Çalışan bir görevi yönlendirme desteği ajana bağlıdır.

## Kaynaktan derleme

Kararlı Rust sürümünü ve [Tauri 2 sistem gereksinimlerini](https://v2.tauri.app/start/prerequisites/) kurun.

~~~sh
git clone https://github.com/hemreduru/opensky-desktop.git
cd opensky-desktop
cargo test --workspace --locked
cargo build --workspace --locked
cargo run --locked -p opensky-desktop
~~~

Yerel denetleyici bilgisayarınızda çalışır. İzin verdiğiniz içerikler seçtiğiniz çevrimiçi ajan veya ses sağlayıcısına iletilebilir. Bu proje OpenAI’dan bağımsızdır.
