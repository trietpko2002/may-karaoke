use axum::{
    body::Body,
    extract::{ConnectInfo, Query, State},
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use directories::ProjectDirs;
use image::{DynamicImage, ImageFormat, Luma};
use qrcode::QrCode;
use rand::{distr::Alphanumeric, Rng};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    io::{self, Cursor, Write},
    net::{IpAddr, SocketAddr, TcpListener, UdpSocket},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{process::Command, time::{timeout, Duration}};
use tower_http::services::ServeDir;

const APP_NAME: &str = "Mây Karaoke";
const APP_VERSION: &str = "0.3.0";
const DEFAULT_PORT: u16 = 5080;
const CONTENT_SECURITY_POLICY: &str = "default-src 'self' data: blob:; script-src 'self' 'unsafe-inline' https://www.youtube.com https://s.ytimg.com; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https://i.ytimg.com https://*.ytimg.com; media-src 'self' blob:; connect-src 'self' http://127.0.0.1:* http://localhost:* https://www.youtube.com https://*.googlevideo.com; frame-src https://www.youtube.com https://www.youtube-nocookie.com; font-src 'self' data:";
const ALLOWED_LOCAL: &[&str] = &["mp4", "webm", "ogg", "mp3", "wav", "m4a", "flac", "aac"];

#[derive(RustEmbed)]
#[folder = "../frontend/"]
struct Frontend;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Song {
    id: String,
    kind: String,
    title: String,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    thumbnail: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    tone: i32,
    tempo: f64,
    volume: u8,
    normalize: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { tone: 0, tempo: 1.0, volume: 85, normalize: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Store {
    queue: Vec<Song>,
    current: usize,
    playing: bool,
    revision: u64,
    updated_at: f64,
    settings: Settings,
    favorites: Vec<Song>,
    lyrics: HashMap<String, String>,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            queue: Vec::new(), current: 0, playing: false, revision: 0,
            updated_at: now_seconds(), settings: Settings::default(),
            favorites: Vec::new(), lyrics: HashMap::new(),
        }
    }
}

struct AppState {
    store: Mutex<Store>,
    token: String,
    port: u16,
    data_dir: PathBuf,
    library_dir: PathBuf,
}

type Shared = Arc<AppState>;

#[derive(Deserialize, Default)]
struct TokenQuery {
    token: Option<String>,
}

fn now_seconds() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|x| x.as_secs_f64()).unwrap_or(0.0)
}

fn app_dirs() -> io::Result<(PathBuf, PathBuf)> {
    let dirs = ProjectDirs::from("vn", "May", "MayKaraoke")
        .ok_or_else(|| io::Error::other("Không xác định được thư mục dữ liệu ứng dụng"))?;
    let data = dirs.data_dir().to_path_buf();
    let library = data.join("library");
    fs::create_dir_all(&data)?;
    fs::create_dir_all(&library)?;
    Ok((data, library))
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

fn legacy_data_dir() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let beside_exe = exe_dir.join("data");
    if beside_exe.is_dir() { return Some(beside_exe); }
    let beside_working_dir = std::env::current_dir().ok()?.join("data");
    beside_working_dir.is_dir().then_some(beside_working_dir)
}

fn copy_directory_contents(source: &Path, destination: &Path) -> io::Result<()> {
    if !source.is_dir() { return Ok(()); }
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        if from.is_dir() {
            copy_directory_contents(&from, &to)?;
        } else if from.is_file() && !to.exists() {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    let tmp = path.with_extension("tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    if path.exists() { fs::remove_file(path)?; }
    fs::rename(tmp, path)
}

impl AppState {
    fn new(port: u16) -> io::Result<Self> {
        let (data_dir, library_dir) = app_dirs()?;
        let legacy_dir = legacy_data_dir();
        let legacy_library = std::env::current_exe().ok()
            .and_then(|path| path.parent().map(|parent| parent.join("library")));
        if fs::read_dir(&library_dir).map(|mut entries| entries.next().is_none()).unwrap_or(true) {
            if let Some(source) = legacy_library.as_ref() {
                if source.is_dir() { let _ = copy_directory_contents(source, &library_dir); }
            }
        }

        let new_state_path = data_dir.join("state.json");
        let legacy_state_path = legacy_dir.as_ref().map(|dir| dir.join("queue.json"));
        let mut store: Store = if new_state_path.is_file() {
            read_json(&new_state_path)
        } else if let Some(path) = legacy_state_path.as_ref().filter(|path| path.is_file()) {
            read_json(path)
        } else { Store::default() };

        let new_favorites = data_dir.join("favorites.json");
        let legacy_favorites = legacy_dir.as_ref().map(|dir| dir.join("favorites.json"));
        store.favorites = if new_favorites.is_file() { read_json::<Vec<Song>>(&new_favorites) }
            else if let Some(path) = legacy_favorites.as_ref().filter(|path| path.is_file()) { read_json::<Vec<Song>>(path) }
            else { Vec::new() };

        let new_lyrics = data_dir.join("lyrics.json");
        let legacy_lyrics = legacy_dir.as_ref().map(|dir| dir.join("lyrics.json"));
        store.lyrics = if new_lyrics.is_file() { read_json::<HashMap<String, String>>(&new_lyrics) }
            else if let Some(path) = legacy_lyrics.as_ref().filter(|path| path.is_file()) { read_json::<HashMap<String, String>>(path) }
            else { HashMap::new() };
        if store.queue.is_empty() {
            store.current = 0;
            store.playing = false;
        } else {
            store.current = store.current.min(store.queue.len() - 1);
        }
        let _ = write_json(&data_dir.join("state.json"), &store);
        let _ = write_json(&data_dir.join("favorites.json"), &store.favorites);
        let _ = write_json(&data_dir.join("lyrics.json"), &store.lyrics);
        Ok(Self {
            store: Mutex::new(store),
            token: rand::rng().sample_iter(&Alphanumeric).take(44).map(char::from).collect(),
            port,
            data_dir,
            library_dir,
        })
    }

    fn persist_store(&self, store: &Store) {
        let _ = write_json(&self.data_dir.join("state.json"), store);
        let _ = write_json(&self.data_dir.join("favorites.json"), &store.favorites);
        let _ = write_json(&self.data_dir.join("lyrics.json"), &store.lyrics);
    }

    fn touch_and_save(&self, store: &mut Store) {
        store.revision = store.revision.saturating_add(1);
        store.updated_at = now_seconds();
        self.persist_store(store);
    }

    fn snapshot(&self) -> Value {
        let store = self.store.lock().unwrap_or_else(|e| e.into_inner());
        let current_item = store.queue.get(store.current).cloned();
        let current_lyrics = current_item.as_ref()
            .and_then(|item| store.lyrics.get(&item.id)).cloned().unwrap_or_default();
        json!({
            "queue": store.queue,
            "current": store.current,
            "playing": store.playing,
            "revision": store.revision,
            "updated_at": store.updated_at,
            "settings": store.settings,
            "current_item": current_item,
            "current_lyrics": current_lyrics,
            "favorites": store.favorites,
            "app_name": APP_NAME,
            "app_version": APP_VERSION,
        })
    }
}

fn ok_json(value: Value) -> Response {
    (StatusCode::OK, Json(value)).into_response()
}

fn error_json(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(json!({"error": message.into()}))).into_response()
}

fn is_loopback(addr: SocketAddr) -> bool {
    addr.ip().is_loopback()
}

fn lan_ip() -> IpAddr {
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("192.0.2.1:80").is_ok() {
            if let Ok(address) = socket.local_addr() {
                if !address.ip().is_loopback() { return address.ip(); }
            }
        }
    }
    IpAddr::from([127, 0, 0, 1])
}

fn token_ok(state: &AppState, token: Option<&str>) -> bool {
    token.map(|value| value == state.token).unwrap_or(false)
}

fn video_id_ok(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn safe_title(value: Option<&Value>, fallback: &str) -> String {
    value.and_then(Value::as_str).unwrap_or(fallback).chars().take(240).collect()
}

fn validate_song(raw: &Value, state: &AppState) -> Result<Song, String> {
    let kind = raw.get("kind").and_then(Value::as_str).unwrap_or("");
    match kind {
        "youtube" => {
            let id = raw.get("id").and_then(Value::as_str).unwrap_or("");
            if !video_id_ok(id) { return Err("Mã video YouTube không hợp lệ.".into()); }
            Ok(Song {
                id: id.to_owned(), kind: "youtube".into(), title: safe_title(raw.get("title"), "Bài hát YouTube"),
                duration: raw.get("duration").and_then(Value::as_f64),
                thumbnail: format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
                url: format!("https://www.youtube.com/watch?v={id}"), path: String::new(),
            })
        }
        "local" => {
            let rel = raw.get("path").and_then(Value::as_str).unwrap_or("");
            validate_library_path(&state.library_dir, rel).map(|path| {
                let root = state.library_dir.canonicalize().unwrap_or_else(|_| state.library_dir.clone());
                song_from_path(&root, &path)
            })
        }
        _ => Err("Loại bài hát không được hỗ trợ.".into()),
    }
}

fn validate_library_path(root: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.trim().is_empty() { return Err("Đường dẫn thư viện không hợp lệ.".into()); }
    let root = root.canonicalize().map_err(|_| "Không tìm thấy thư mục thư viện.")?;
    let candidate = root.join(rel).canonicalize().map_err(|_| "Tệp trong thư viện không tồn tại.")?;
    if !candidate.starts_with(&root) || !candidate.is_file() {
        return Err("Đường dẫn thư viện không hợp lệ.".into());
    }
    let extension = candidate.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
    if !ALLOWED_LOCAL.contains(&extension.as_str()) {
        return Err("Định dạng tệp chưa được hỗ trợ.".into());
    }
    Ok(candidate)
}

fn song_from_path(root: &Path, full: &Path) -> Song {
    let rel = full.strip_prefix(root).unwrap_or(full).to_string_lossy().replace('\\', "/");
    let encoded_rel = rel.split('/')
        .map(|part| urlencoding::encode(part).into_owned())
        .collect::<Vec<_>>().join("/");
    Song {
        id: format!("local:{rel}"), kind: "local".into(),
        title: full.file_stem().and_then(|x| x.to_str()).unwrap_or("Tệp nhạc").to_owned(),
        duration: None, thumbnail: String::new(),
        url: format!("/media/{encoded_rel}"), path: rel,
    }
}

fn collect_library(root: &Path, current: &Path, items: &mut Vec<Song>) {
    let Ok(entries) = fs::read_dir(current) else { return; };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(canonical) = path.canonicalize() else { continue; };
        if !canonical.starts_with(root) { continue; }
        if canonical.is_dir() {
            collect_library(root, &canonical, items);
        } else if canonical.is_file() {
            let extension = canonical.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
            if ALLOWED_LOCAL.contains(&extension.as_str()) {
                items.push(song_from_path(root, &canonical));
            }
        }
    }
}

fn library_items(state: &AppState) -> Vec<Song> {
    let mut items = Vec::new();
    let root = state.library_dir.canonicalize().unwrap_or_else(|_| state.library_dir.clone());
    collect_library(&root, &root, &mut items);
    items.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    items
}

async fn index() -> Response { embedded_file("index.html") }

async fn remote(Query(query): Query<TokenQuery>, State(state): State<Shared>) -> Response {
    if !token_ok(&state, query.token.as_deref()) {
        return (StatusCode::FORBIDDEN, "Liên kết điều khiển không hợp lệ.").into_response();
    }
    embedded_file("remote.html")
}

async fn tv() -> Response { embedded_file("tv.html") }

fn embedded_file(path: &str) -> Response {
    match Frontend::get(path) {
        Some(file) => {
            let content_type = mime_guess::from_path(path).first_or_octet_stream().to_string();
            Response::builder().status(StatusCode::OK)
                .header(header::CONTENT_TYPE, content_type)
                .header(header::CACHE_CONTROL, "no-store")
                .header("Content-Security-Policy", CONTENT_SECURITY_POLICY)
                .header("Permissions-Policy", "speaker-selection=(self)")
                .body(Body::from(file.data.into_owned())).unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn static_asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.is_empty() { return embedded_file("index.html"); }
    embedded_file(path)
}

async fn api_state(State(state): State<Shared>, Query(query): Query<TokenQuery>) -> Response {
    if query.token.is_some() && !token_ok(&state, query.token.as_deref()) {
        return error_json(StatusCode::FORBIDDEN, "Mã điều khiển không hợp lệ.");
    }
    ok_json(state.snapshot())
}

async fn api_favorites(State(state): State<Shared>) -> Response {
    let store = state.store.lock().unwrap_or_else(|e| e.into_inner());
    ok_json(json!({"items": store.favorites}))
}

async fn api_library(State(state): State<Shared>, Query(query): Query<TokenQuery>) -> Response {
    if query.token.is_some() && !token_ok(&state, query.token.as_deref()) {
        return error_json(StatusCode::FORBIDDEN, "Mã điều khiển không hợp lệ.");
    }
    let items = library_items(&state);
    ok_json(json!({"items": items}))
}

async fn api_info(State(state): State<Shared>, ConnectInfo(remote): ConnectInfo<SocketAddr>) -> Response {
    if !is_loopback(remote) {
        return error_json(StatusCode::FORBIDDEN, "Thông tin ghép nối chỉ có trên máy tính chủ.");
    }
    let ip = lan_ip();
    let remote_url = format!("http://{}:{}/remote?token={}", ip, state.port, state.token);
    ok_json(json!({"name": APP_NAME, "version": APP_VERSION, "port": state.port, "ip": ip.to_string(), "remote_url": remote_url, "library_dir": state.library_dir.to_string_lossy()}))
}

async fn api_qr(State(state): State<Shared>, ConnectInfo(remote): ConnectInfo<SocketAddr>) -> Response {
    if !is_loopback(remote) {
        return error_json(StatusCode::FORBIDDEN, "Chỉ máy tính chủ mới được lấy mã QR.");
    }
    let ip = lan_ip();
    let url = format!("http://{}:{}/remote?token={}", ip, state.port, state.token);
    let Ok(code) = QrCode::new(url.as_bytes()) else {
        return error_json(StatusCode::INTERNAL_SERVER_ERROR, "Không tạo được mã QR.");
    };
    let image = code.render::<Luma<u8>>().quiet_zone(true).module_dimensions(8, 8).build();
    let mut cursor = Cursor::new(Vec::new());
    if DynamicImage::ImageLuma8(image).write_to(&mut cursor, ImageFormat::Png).is_err() {
        return error_json(StatusCode::INTERNAL_SERVER_ERROR, "Không mã hóa được ảnh QR.");
    }
    Response::builder().status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/png")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(cursor.into_inner())).unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn yt_dlp_executable() -> PathBuf {
    let executable_name = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };

    // Tauri places Windows bundle resources alongside the application executable.
    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            let bundled = directory.join(executable_name);
            if bundled.is_file() {
                return bundled;
            }
        }
    }

    // Development fallback: allow running from the source tree after downloading
    // yt-dlp into src-tauri/resources.
    let development_copy = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join(executable_name);
    if development_copy.is_file() {
        return development_copy;
    }

    // Final fallback: resolve from PATH for developers who installed yt-dlp themselves.
    PathBuf::from(executable_name)
}

async fn api_search(State(state): State<Shared>, Json(body): Json<Value>) -> Response {
    if !token_ok(&state, body.get("token").and_then(Value::as_str)) {
        return error_json(StatusCode::FORBIDDEN, "Mã điều khiển không hợp lệ.");
    }
    let query = body.get("q").and_then(Value::as_str).unwrap_or("").trim();
    if query.is_empty() { return ok_json(json!({"items": []})); }
    if query.chars().count() > 200 { return error_json(StatusCode::BAD_REQUEST, "Từ khóa tìm kiếm quá dài."); }

    let yt_dlp = yt_dlp_executable();
    let output = timeout(Duration::from_secs(30), Command::new(&yt_dlp)
        .args(["--no-warnings", "--no-progress", "--skip-download", "--flat-playlist", "--dump-single-json", "--ignore-errors"])
        .arg(format!("ytsearch8:{query}"))
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).output()).await;

    let output = match output {
        Ok(Ok(output)) if output.status.success() => output,
        Ok(Ok(output)) => {
            let message = String::from_utf8_lossy(&output.stderr);
            let short = message.lines().last().unwrap_or("yt-dlp không tìm được bài.").chars().take(300).collect::<String>();
            return error_json(StatusCode::BAD_REQUEST, format!("Không tìm kiếm được YouTube: {short}."));
        }
        Ok(Err(error)) if error.kind() == io::ErrorKind::NotFound => {
            return error_json(
                StatusCode::BAD_REQUEST,
                format!("Không tìm thấy yt-dlp.exe tại {} hoặc trong PATH. Hãy dùng bộ cài Mây Karaoke đầy đủ.", yt_dlp.display()),
            );
        }
        Ok(Err(error)) => return error_json(StatusCode::BAD_REQUEST, format!("Không khởi chạy được yt-dlp: {error}")),
        Err(_) => return error_json(StatusCode::GATEWAY_TIMEOUT, "Tìm kiếm YouTube hết thời gian chờ."),
    };

    let parsed: Value = match serde_json::from_slice(&output.stdout) {
        Ok(value) => value,
        Err(_) => return error_json(StatusCode::BAD_GATEWAY, "yt-dlp trả về dữ liệu không hợp lệ."),
    };
    let entries = parsed.get("entries").and_then(Value::as_array).cloned()
        .unwrap_or_else(|| vec![parsed]);
    let mut items = Vec::new();
    for entry in entries.into_iter().take(8) {
        let Some(id) = entry.get("id").and_then(Value::as_str) else { continue; };
        if !video_id_ok(id) { continue; }
        items.push(Song {
            id: id.to_owned(), kind: "youtube".into(), title: safe_title(entry.get("title"), "Bài hát YouTube"),
            duration: entry.get("duration").and_then(Value::as_f64),
            thumbnail: entry.get("thumbnail").and_then(Value::as_str).map(str::to_owned)
                .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
            url: format!("https://www.youtube.com/watch?v={id}"), path: String::new(),
        });
    }
    ok_json(json!({"items": items}))
}

fn require_string<'a>(body: &'a Value, key: &str) -> Result<&'a str, String> {
    body.get(key).and_then(Value::as_str).ok_or_else(|| format!("Thiếu trường {key}."))
}

fn handle_action(state: &AppState, body: &Value) -> Result<Value, (StatusCode, String)> {
    let action = body.get("action").and_then(Value::as_str).unwrap_or("");
    let mut store = state.store.lock().unwrap_or_else(|e| e.into_inner());

    match action {
        "settings" => {
            let incoming = body.get("settings").unwrap_or(&Value::Null);
            let tone = incoming.get("tone").and_then(Value::as_f64).unwrap_or(store.settings.tone as f64).round() as i32;
            let tempo = incoming.get("tempo").and_then(Value::as_f64).unwrap_or(store.settings.tempo);
            let volume = incoming.get("volume").and_then(Value::as_f64).unwrap_or(store.settings.volume as f64).round() as i32;
            store.settings.tone = tone.clamp(-6, 6);
            store.settings.tempo = (tempo.clamp(0.75, 1.25) * 100.0).round() / 100.0;
            store.settings.volume = volume.clamp(0, 100) as u8;
            store.settings.normalize = incoming.get("normalize").and_then(Value::as_bool).unwrap_or(store.settings.normalize);
            state.touch_and_save(&mut store);
        }
        "favorite" | "unfavorite" => {
            let raw = body.get("item").unwrap_or(&Value::Null);
            let item = validate_song(raw, state).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
            let existing = store.favorites.iter().position(|x| x.id == item.id);
            if action == "favorite" && existing.is_none() {
                store.favorites.push(item);
            } else if action == "unfavorite" {
                if let Some(index) = existing { store.favorites.remove(index); }
            }
            state.touch_and_save(&mut store);
        }
        "lyrics_save" => {
            let target = require_string(body, "item_id").map_err(|e| (StatusCode::BAD_REQUEST, e))?;
            let text = body.get("text").and_then(Value::as_str).unwrap_or("");
            if text.len() > 300_000 { return Err((StatusCode::PAYLOAD_TOO_LARGE, "Tệp lời quá lớn (tối đa 300 KB).".into())); }
            let known_in_queue = store.queue.iter().any(|song| song.id == target);
            let known_in_favorites = store.favorites.iter().any(|song| song.id == target);
            let known_in_library = library_items(state).iter().any(|song| song.id == target);
            if !known_in_queue && !known_in_favorites && !known_in_library {
                return Err((StatusCode::BAD_REQUEST, "Không tìm thấy bài hát để lưu lời.".into()));
            }
            store.lyrics.insert(target.to_owned(), text.to_owned());
            state.touch_and_save(&mut store);
        }
        "lyrics_clear" => {
            let target = require_string(body, "item_id").map_err(|e| (StatusCode::BAD_REQUEST, e))?;
            store.lyrics.remove(target);
            state.touch_and_save(&mut store);
        }
        "add" => {
            let item = validate_song(body.get("item").unwrap_or(&Value::Null), state)
                .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
            store.queue.push(item);
            if store.queue.len() == 1 { store.current = 0; store.playing = true; }
            state.touch_and_save(&mut store);
        }
        "next" => {
            if !store.queue.is_empty() && store.current < store.queue.len() - 1 {
                store.current += 1;
                store.playing = true;
            } else { store.playing = false; }
            state.touch_and_save(&mut store);
        }
        "previous" => {
            if !store.queue.is_empty() {
                store.current = store.current.saturating_sub(1);
                store.playing = true;
                state.touch_and_save(&mut store);
            }
        }
        "play" => {
            if !store.queue.is_empty() { store.playing = true; state.touch_and_save(&mut store); }
        }
        "pause" => { store.playing = false; state.touch_and_save(&mut store); }
        "remove" => {
            let index = body.get("index").and_then(Value::as_i64).unwrap_or(-1);
            if index >= 0 && (index as usize) < store.queue.len() {
                let index = index as usize;
                store.queue.remove(index);
                if store.queue.is_empty() { store.current = 0; store.playing = false; }
                else if index < store.current { store.current -= 1; }
                else if index == store.current { store.current = store.current.min(store.queue.len() - 1); store.playing = true; }
                state.touch_and_save(&mut store);
            }
        }
        "clear" => {
            store.queue.clear(); store.current = 0; store.playing = false;
            state.touch_and_save(&mut store);
        }
        _ => return Err((StatusCode::BAD_REQUEST, "Lệnh không hợp lệ.".into())),
    }

    let current_item = store.queue.get(store.current).cloned();
    let current_lyrics = current_item.as_ref().and_then(|song| store.lyrics.get(&song.id)).cloned().unwrap_or_default();
    Ok(json!({
        "queue": store.queue,
        "current": store.current,
        "playing": store.playing,
        "revision": store.revision,
        "updated_at": store.updated_at,
        "settings": store.settings,
        "current_item": current_item,
        "current_lyrics": current_lyrics,
        "favorites": store.favorites,
        "app_name": APP_NAME,
        "app_version": APP_VERSION,
    }))
}

async fn api_action(State(state): State<Shared>, Json(body): Json<Value>) -> Response {
    if !token_ok(&state, body.get("token").and_then(Value::as_str)) {
        return error_json(StatusCode::FORBIDDEN, "Mã điều khiển không hợp lệ.");
    }
    match handle_action(&state, &body) {
        Ok(snapshot) => ok_json(snapshot),
        Err((status, message)) => error_json(status, message),
    }
}

fn build_router(state: Shared) -> Router {
    let library_dir = state.library_dir.clone();
    Router::new()
        .route("/", get(index))
        .route("/remote", get(remote))
        .route("/tv", get(tv))
        .route("/api/state", get(api_state))
        .route("/api/favorites", get(api_favorites))
        .route("/api/library", get(api_library))
        .route("/api/info", get(api_info))
        .route("/api/qr", get(api_qr))
        .route("/api/search", post(api_search))
        .route("/api/action", post(api_action))
        .nest_service("/media", ServeDir::new(library_dir))
        .fallback(get(static_asset))
        .with_state(state)
}

pub fn start() -> io::Result<u16> {
    let mut listener = None;
    let mut port = DEFAULT_PORT;
    for candidate in DEFAULT_PORT..=DEFAULT_PORT + 10 {
        match TcpListener::bind(("0.0.0.0", candidate)) {
            Ok(bound) => { listener = Some(bound); port = candidate; break; }
            Err(error) if error.kind() == io::ErrorKind::AddrInUse => continue,
            Err(error) => return Err(error),
        }
    }
    let listener = listener.ok_or_else(|| io::Error::new(io::ErrorKind::AddrNotAvailable, "Không tìm được cổng trống từ 5080 đến 5090."))?;
    listener.set_nonblocking(true)?;
    let state = Arc::new(AppState::new(port)?);
    let app = build_router(state);

    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    thread::Builder::new().name("may-karaoke-http".into()).spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()
            .expect("Không tạo được Tokio runtime");
        runtime.block_on(async move {
            let listener = match tokio::net::TcpListener::from_std(listener) {
                Ok(listener) => listener,
                Err(error) => { eprintln!("Lỗi listener Mây Karaoke: {error}"); return; }
            };
            let _ = ready_tx.send(());
            if let Err(error) = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await {
                eprintln!("Máy chủ Mây Karaoke đã dừng: {error}");
            }
        });
    })?;
    ready_rx.recv_timeout(std::time::Duration::from_secs(10))
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "Máy chủ Mây Karaoke khởi động quá thời gian"))?;

    Ok(port)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_id_validation_accepts_only_eleven_safe_characters() {
        assert!(video_id_ok("dQw4w9WgXcQ"));
        assert!(!video_id_ok("short"));
        assert!(!video_id_ok("dQw4w9WgXcQ/"));
    }

    #[test]
    fn settings_have_safe_defaults() {
        let settings = Settings::default();
        assert_eq!(settings.tone, 0);
        assert_eq!(settings.tempo, 1.0);
        assert_eq!(settings.volume, 85);
        assert!(settings.normalize);
    }

    #[test]
    fn titles_are_limited_to_240_characters() {
        let value = Value::String("a".repeat(300));
        assert_eq!(safe_title(Some(&value), "fallback").chars().count(), 240);
    }
}
