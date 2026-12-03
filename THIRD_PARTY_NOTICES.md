# Third-party notices

Mây Karaoke uses these third-party open-source crates and services. Their licenses and terms remain separate from the application's MIT license. Cargo resolves exact crate versions in the generated `Cargo.lock` when built.

- Tauri 2 — https://github.com/tauri-apps/tauri
- Axum — https://github.com/tokio-rs/axum
- Tokio — https://github.com/tokio-rs/tokio
- tower-http — https://github.com/tower-rs/tower-http
- Serde / serde_json — https://serde.rs/
- rust-embed — https://github.com/pyros2097/rust-embed
- directories — https://github.com/dirs-dev/directories-rs
- qrcode — https://github.com/kennytm/qrcode-rust
- image — https://github.com/image-rs/image
- mime_guess — https://github.com/abonander/mime_guess
- rand — https://github.com/rust-random/rand
- url / urlencoding — https://github.com/servo/rust-url and https://github.com/OGKevin/urlencoding
- yt-dlp — https://github.com/yt-dlp/yt-dlp. The Windows `yt-dlp.exe` release binary is downloaded from the official upstream release during packaging and distributed as a separate executable resource. The upstream README states that PyInstaller-bundled release executables include GPLv3+ components; the package therefore keeps the corresponding upstream source archive, GPL-3.0 text, and upstream third-party license notices in the Tauri resources directory. See https://github.com/yt-dlp/yt-dlp#licensing and https://github.com/yt-dlp/yt-dlp/releases/latest.
- YouTube IFrame Player API — https://developers.google.com/youtube/iframe_api_reference (external service, subject to YouTube terms)

Do not remove the yt-dlp source archive or its license materials when redistributing the installer. Verify the exact upstream release and its complete corresponding-source obligations for each packaged build.
