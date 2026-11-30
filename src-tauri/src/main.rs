#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod server;

use tauri::{webview::WebviewWindowBuilder, WebviewUrl};
use url::Url;

fn main() {
    let port = server::start().unwrap_or_else(|error| {
        eprintln!("Khong the khoi dong may chu May Karaoke: {error}");
        std::process::exit(1);
    });

    tauri::Builder::default()
        .setup(move |app| {
            let url = Url::parse(&format!("http://127.0.0.1:{port}/"))?;
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .on_new_window(|url, _features| {
                    if url.scheme() == "http" && url.host_str() == Some("127.0.0.1") {
                        tauri::webview::NewWindowResponse::Allow
                    } else {
                        tauri::webview::NewWindowResponse::Deny
                    }
                })
                .title("Mây Karaoke")
                .inner_size(1440.0, 920.0)
                .min_inner_size(1024.0, 700.0)
                .center()
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Loi khi chay Mây Karaoke");
}
