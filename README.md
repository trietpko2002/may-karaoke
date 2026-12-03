# Mây Karaoke 0.3.0 — Rust + Tauri 2

Ứng dụng karaoke LAN độc lập cho Windows, viết lại lõi máy chủ bằng Rust/Axum và đóng gói desktop bằng Tauri 2. Giao diện Việt hóa của bản 0.2.0 được giữ lại để tiếp tục tương thích với màn hình máy tính, điều khiển điện thoại và màn hình TV.

## Tính năng trong bản Rust 0.3.0

- Ứng dụng Windows desktop Tauri 2, mở giao diện trong WebView2.
- Máy chủ Axum chạy LAN, tự dò cổng 5080–5090 và sinh token phiên ngẫu nhiên.
- QR kết nối điều khiển điện thoại cùng Wi-Fi.
- Tự tải và đóng gói `yt-dlp.exe` chính thức cùng bộ cài Windows; dùng để tìm kiếm và lấy metadata YouTube.
- Phát YouTube bằng YouTube IFrame Player chính thức; phát tệp trong thư viện bằng trình phát media cục bộ.
- Thư viện tệp audio/video riêng, có kiểm tra đường dẫn và hỗ trợ HTTP range qua `ServeDir`.
- Hàng chờ, phát/tạm dừng, bài trước/sau, xóa bài, lưu trạng thái.
- Yêu thích, lời LRC, thông số tone/tempo/volume/normalize được lưu bền vững.
- Giao diện TV đồng bộ tên bài và lời LRC.

## Công nghệ

- Rust stable, Tauri 2, Axum 0.8, Tokio.
- Serde/JSON cho dữ liệu.
- `rust-embed` để nhúng HTML/CSS/JS vào executable.
- `qrcode` + `image` để tạo mã QR PNG.
- `yt-dlp.exe` được tải tự động từ trang phát hành chính thức khi build, đóng gói cùng ứng dụng và gọi như tiến trình con để tìm metadata.

## Cài công cụ trên Windows 10/11 x64

1. Cài Rust bằng rustup: https://www.rust-lang.org/tools/install
2. Cài Visual Studio 2022 Build Tools, workload **Desktop development with C++**.
3. Cài Microsoft Edge WebView2 Runtime nếu máy chưa có: https://developer.microsoft.com/microsoft-edge/webview2/
4. Giải nén mã nguồn, nhấp đúp `build_windows.bat`. Script sẽ tự tải `yt-dlp.exe` cùng tài liệu giấy phép vào `src-tauri/resources/` trước khi build.

Lần build đầu cần Internet để tải crate Rust, Tauri CLI và yt-dlp từ nguồn chính thức. Nếu build thủ công, hãy tải yt-dlp trước bằng `powershell -ExecutionPolicy Bypass -File src-tauri/download-ytdlp.ps1`, sau đó chạy:

```powershell
cargo install tauri-cli --locked
cargo tauri build --bundles nsis,msi
```

Sau khi build, bộ cài ở:

- `src-tauri/target/release/bundle/nsis/`
- `src-tauri/target/release/bundle/msi/`

Executable nằm ở `src-tauri/target/release/may-karaoke.exe`.

## Chạy ngay từ Visual Studio 2022

1. Cài Rust stable bằng rustup và Visual Studio 2022 workload **Desktop development with C++**.
2. Giải nén dự án, mở Visual Studio 2022 → **Open a local folder** → chọn thư mục `MayKaraoke-Rust`.
3. Mở **View → Terminal** (chọn Developer PowerShell nếu có), chạy:

```powershell
cargo install tauri-cli --locked
cargo tauri dev
```

Lệnh cài Tauri CLI chỉ cần chạy một lần. Có thể nhấp đúp `run_dev_windows.bat` để tự kiểm tra Cargo/MSVC, cài Tauri CLI nếu thiếu và chạy ứng dụng ở chế độ phát triển. Lần chạy đầu cần Internet để tải thư viện và biên dịch.

Để tạo bộ cài và EXE release, chạy `build_windows.bat`; sau khi build xong dùng `run_windows.bat` để mở bản EXE đã build.

## Thư viện nhạc và dữ liệu

Ứng dụng tạo thư mục dữ liệu theo chuẩn hệ điều hành qua `directories::ProjectDirs`. Trên Windows, mở `%APPDATA%` và tìm thư mục ứng dụng `MayKaraoke`; trong đó có:

- `library/`: chép tệp audio/video của bạn vào đây (`.mp4`, `.webm`, `.ogg`, `.mp3`, `.wav`, `.m4a`, `.flac`, `.aac`).
- `state.json`: hàng chờ và thông số âm thanh.
- `favorites.json`: bài hát yêu thích.
- `lyrics.json`: nội dung LRC theo bài hát.

Khi chạy lần đầu, Mây Karaoke sẽ thử nhập hàng chờ, yêu thích, lời và thư viện từ thư mục `data/` và `library/` cạnh file EXE của bản Python cũ (nếu các thư mục này còn tồn tại).

Sao lưu thư mục dữ liệu này trước khi chuyển máy hoặc cài lại Windows.

## Mạng LAN và điều khiển điện thoại

Máy tính và điện thoại phải cùng Wi-Fi/LAN. Trong ứng dụng chọn **Điều khiển điện thoại**, quét QR. Khi Windows Firewall hỏi, cho phép ứng dụng trên mạng Private. Nếu router bật AP/client isolation thì điện thoại không truy cập được máy tính.

Mặc định ứng dụng dùng cổng 5080; nếu bận, tự dò đến 5090. Để tắt ứng dụng, đóng cửa sổ desktop.

## Âm thanh — phạm vi hiện tại

Bản này đã chuyển backend, lưu trữ và máy chủ LAN sang Rust. Lớp phát/hiệu ứng âm thanh hiện tiếp tục dùng media pipeline của WebView (HTMLMediaElement/Web Audio) đang có trong giao diện: tone cho tệp cục bộ, tempo, volume, compressor/auto-level và chọn thiết bị đầu ra theo khả năng WebView. Chưa tích hợp bộ giải mã/phát native CPAL/Rodio vào Rust; đây là hạng mục riêng cần thiết kế và kiểm thử audio buffer trước khi thay thế pipeline hiện tại.

YouTube chạy trong iframe cross-origin nên ứng dụng không được đọc hoặc xử lý trực tiếp luồng âm thanh YouTube. Tốc độ YouTube chỉ chọn được trong các mức trình phát cung cấp; tone và auto-level không áp dụng được vào iframe.

## YouTube và yt-dlp

`yt-dlp` được dùng ở backend Rust để tìm kiếm và lấy metadata. Bộ cài Windows tự mang theo `yt-dlp.exe`; người dùng không cần cài riêng hoặc tự thêm PATH. Khi build từ mã nguồn, `download-ytdlp.ps1` tải binary cùng source archive và các thông báo giấy phép từ dự án upstream.

Khi chọn một kết quả YouTube, Mây Karaoke phát qua YouTube IFrame Player chính thức. `yt-dlp` không trích xuất URL audio/video trực tiếp để thay thế trình phát YouTube. Video có thể không cho nhúng, bị giới hạn khu vực, có quảng cáo hoặc bị YouTube chặn phát. Không có chức năng vượt DRM, paywall, xác thực trả phí hay hạn chế sao chép.

`yt-dlp.exe` là binary phát hành độc lập của dự án yt-dlp; README upstream ghi nhận executable PyInstaller chứa thành phần GPLv3+. Bộ cài giữ riêng source archive và tài liệu giấy phép trong thư mục resources cạnh executable. Xem `THIRD_PARTY_NOTICES.md` và tài liệu kèm theo trước khi tái phân phối.

Chỉ sử dụng nội dung theo quyền và điều khoản áp dụng. Điều khoản YouTube cho phép xem/nghe qua dịch vụ và trình phát nhúng nhưng hạn chế truy cập tự động, tải hoặc sử dụng nội dung ngoài phạm vi được cho phép.

## Bảo mật

- API thay đổi trạng thái yêu cầu token ngẫu nhiên của phiên.
- Liên kết điều khiển điện thoại chứa token; không chia sẻ QR cho người ngoài phòng hát.
- Media path được canonicalize và kiểm tra nằm trong thư viện trước khi chấp nhận làm bài hát.
- Dịch vụ LAN lắng nghe trên mọi giao diện mạng để điện thoại cùng Wi-Fi có thể truy cập. Chỉ cho phép trên mạng Private của Windows Firewall.

## Trạng thái kiểm thử

Mã nguồn Rust, manifest Tauri và workflow Windows đã được tạo. Môi trường tạo gói này không có `rustc`/`cargo` và không có Windows WebView2, do đó chưa thể chạy `cargo check`, build MSI/NSIS hoặc kiểm thử thiết bị âm thanh thực tế tại đây. Workflow GitHub Actions và `build_windows.bat` được cung cấp để build trên Windows. Không coi đây là bản phát hành ổn định cho đến khi CI compile thành công và kiểm thử phát nhạc trên máy Windows.

## Giấy phép

Mã nguồn Mây Karaoke: MIT. Các thư viện Rust và dịch vụ bên ngoài có giấy phép/điều khoản riêng; xem `THIRD_PARTY_NOTICES.md`.
