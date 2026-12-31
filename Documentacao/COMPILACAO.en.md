# Build and testing

[Ler em português](COMPILACAO.md)

[Traduções / Translations](TRADUCOES.md)

## Windows

Install Rust for `x86_64-pc-windows-msvc`, Visual Studio Build Tools with C++ support, and the Windows SDK. From the repository root:

```powershell
cargo test --locked --manifest-path Kuba-Audio-Windows/Cargo.toml
cargo build --release --locked --manifest-path Kuba-Audio-Windows/Cargo.toml
```

Output: `Kuba-Audio-Windows/target/release/KUBA_Audio_Nativo.exe`. The Rust support library is in this repository.

## Android

Use JDK 17 or later, Gradle 8.9, Android SDK API 35, and Build Tools 35. Run in `Kuba-Control-Android`:

```powershell
gradle :app:assembleDebug :app:assembleRelease :app:testDebugUnitTest :app:lintDebug
python tests/VERIFICAR_PROJETO.py
python tests/verify_sdk_packaging.py app/build/outputs/apk/release/app-release.apk
```

You can also start a local build with `COMPILAR_APK_WINDOWS.bat`. The distributed APK is the `release` build, signed with a development key. A build signed with another key has a different certificate and cannot directly update that installation.

## Website

GitHub Pages publishes `docs/` on `main`. The site has no build step. Run the protocol tests with Node.js 22 or later from the repository root:

```powershell
node --test tests/*.test.mjs
python -m http.server 8000 --directory docs
```

Open `http://localhost:8000/controles/?lang=en` in Chrome. The panel requires a secure context such as localhost or HTTPS. Pair the earbuds in your system settings, then select their SPP port. Automated tests use a simulated transport. Repeat on physical earbuds on each platform and verify gain changes separately.

## Hardware testing

Pair the earbuds through your system. Exercise all three modes and read the gains after applying each change. Turn on **Remember settings** in the native app, reconnect, and compare the values. Test media and volume. On Android, check the background connection notification, both directions of the animation, and the confirmation before diagnostic export. On Windows, check battery availability and ANC data export. Record the model, OS, and revision when comparing different units.

## UI test without a phone

After building the debug APK, run `node tests/controls-browser.cjs` from the repository root with Google Chrome and the Node module `playwright-core` available. The test opens the website and Gradle's merged assets in Portuguese and English. It simulates the Android bridge and checks the controls, reconnection, injected script blocking and page widths from 320 to 1100 px. It does not access the earbuds or measure phone power consumption.
