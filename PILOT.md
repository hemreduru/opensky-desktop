# OpenSky Desktop 0.1.0 · Deneme sürümü

[Source and setup](https://github.com/hemreduru/opensky-desktop) · [Test report](https://github.com/hemreduru/opensky-desktop/blob/main/docs/STATUS.md)

Uncertified, unsigned pilot for disposable test windows. No auto-update. Check the source before granting permissions. Use a standard user session. Keep secrets and consequential operations out of the selected window.

- Windows x64 requires WebView2. Keep the files together and open opensky-desktop.exe.
- macOS 14+ on Apple Silicon uses OpenSky.app. The pilot has an ad hoc signature and lacks Apple notarization. Accessibility and Screen Recording are separate permissions. If blocked by your Mac, use a trusted local source build.
- Ubuntu 24.04 x64 requires X11, WebKitGTK 4.1, GTK 3, ALSA, AT-SPI, Python 3 GI, Xlib and Pillow. Launch ./opensky-desktop from a graphical session.

## İlk kullanım

1. Arşivi çıkar. İşletim sistemine uygun masaüstü uygulamasını aç. opensky-mcp ayrı bir ajan bağlantısı içindir.
2. Özel veri içermeyen bir test penceresi aç. Panelden **Pencere seç** ile bu pencereyi seç. **Göster** modunda sağdaki hedef simgesiyle görüntüyü aç.
3. Görüntüdeki bir noktayı seç. Mavi halka ilgili yeri gösterir. **Uygula** modunda önizlemeyi yeniden aç. Eylemi seç, öneriyi incele ve yalnızca beklediğin adım için **Onayla** düğmesini kullan.
4. **Durdur** veya Ctrl+Shift+F8 bekleyen işlemleri iptal eder. Daha önce uygulamaya ulaşmış bir işlemi geri almaz.
5. Yerel denemede hesap gerekmez. **Codex’e gönder** komutu ve seçilen görüntüyü Codex’e iletir. Bunun için kurulu ve oturum açılmış Codex CLI gerekir. **MCP ile paylaş** seçili kareyi eşleme koduna sahip istemciye açar. Kodu özel tut.
6. Mikrofon isteğe bağlıdır. Yerel ses tanıma için OPENSKY_WHISPER_BIN ve OPENSKY_WHISPER_MODEL değişkenlerine whisper-cli ve çok dilli modelin tam yollarını ver. OpenAI ses hizmeti ayrı API hesabı gerektirir. Ses tanıma araçları bu pakete dahil değildir.
