mod logic;

use logic::{incoming_url, resolve, theme_name, title_of, Tabs, HOME};
use std::{
    collections::{hash_map::RandomState, HashMap},
    fs,
    hash::{BuildHasher, Hasher},
    path::PathBuf,
    sync::Mutex,
    time::Duration,
};
use tauri::{webview::PageLoadEvent, AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

/// GitHub repo that publishes the updates. CI sets it from GITHUB_REPOSITORY.
const REPO: &str = match option_env!("GITHUB_REPOSITORY") {
    Some(r) => r,
    None => "asgcvc6-create/Why-s",
};
const OVERLAY: &str = include_str!("overlay.js");
const USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";

#[cfg(target_os = "android")]
const HOME_URL: &str = "http://tauri.localhost/";
#[cfg(not(target_os = "android"))]
const HOME_URL: &str = "tauri://localhost/";

struct Shared {
    tabs: Mutex<Tabs>,
    /// Secret that proves a command came from our own toolbar and not from a website.
    nonce: String,
    /// Toolbar script; `__THEME__` is filled in each time it is injected.
    script: String,
    theme: Mutex<String>,
    update_url: Mutex<Option<String>>,
    file: PathBuf,
}

/// Links sent by other apps can arrive before the window exists, so they wait here.
struct Inbox {
    app: Option<AppHandle>,
    pending: Vec<String>,
}
static INBOX: Mutex<Inbox> = Mutex::new(Inbox { app: None, pending: Vec::new() });

/// Opens a link from another app in a new tab (or in the current one when the tab limit is reached).
fn open_in_new_tab(app: &AppHandle, url: &str) {
    let st = app.state::<Shared>();
    {
        let mut t = st.tabs.lock().unwrap();
        t.open_new();
        t.set_current(url.to_string());
    }
    save(&st);
    go_to(app, url);
}

#[allow(dead_code)] // only called from the Android entry point below
fn incoming(raw: &str) {
    let Some(url) = incoming_url(raw) else { return };
    let app = {
        let mut inbox = INBOX.lock().unwrap();
        match inbox.app.clone() {
            Some(app) => app,
            None => {
                inbox.pending.push(url);
                return;
            }
        }
    };
    open_in_new_tab(&app, &url);
}

fn attach_inbox(app: &AppHandle) {
    let pending = {
        let mut inbox = INBOX.lock().unwrap();
        inbox.app = Some(app.clone());
        std::mem::take(&mut inbox.pending)
    };
    for url in pending {
        open_in_new_tab(app, &url);
    }
}

/// Called from `MainActivity` when another app asks us to open a link.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_mybrowser_app_MainActivity_nativeOpenUrl<'local>(
    mut env: jni::JNIEnv<'local>,
    _this: jni::objects::JObject<'local>,
    url: jni::objects::JString<'local>,
) {
    if let Ok(s) = env.get_string(&url) {
        let s = s.to_string_lossy().to_string();
        std::thread::spawn(move || incoming(&s));
    }
}

fn current_version() -> u32 {
    option_env!("MB_VERSION").and_then(|v| v.parse().ok()).unwrap_or(0)
}

fn random_nonce() -> String {
    let part = |salt: u8| {
        let mut h = RandomState::new().build_hasher();
        h.write_u8(salt);
        h.finish()
    };
    format!("{:016x}{:016x}", part(1), part(2))
}

/// Maps a real URL to what a tab remembers: the start page becomes `home`.
fn norm(u: &Url) -> Option<String> {
    match u.scheme() {
        "tauri" => Some(HOME.to_string()),
        "http" | "https" => {
            if u.host_str() == Some("tauri.localhost") {
                Some(HOME.to_string())
            } else {
                Some(u.as_str().to_string())
            }
        }
        _ => None,
    }
}

fn save(st: &Shared) {
    let t = st.tabs.lock().unwrap();
    let theme = st.theme.lock().unwrap().clone();
    let v = serde_json::json!({ "urls": t.urls, "active": t.active, "theme": theme });
    let _ = fs::write(&st.file, v.to_string());
}

fn load(file: &PathBuf) -> Tabs {
    fs::read_to_string(file)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| {
            let urls: Vec<String> = v["urls"]
                .as_array()?
                .iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect();
            Some(Tabs::from_parts(urls, v["active"].as_u64().unwrap_or(0) as usize))
        })
        .unwrap_or_else(Tabs::new)
}

fn load_theme(file: &PathBuf) -> String {
    fs::read_to_string(file)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v["theme"].as_str().and_then(theme_name).map(String::from))
        .unwrap_or_else(|| "system".to_string())
}

fn script_for(st: &Shared) -> String {
    st.script.replace("__THEME__", &st.theme.lock().unwrap())
}

fn eval(app: &AppHandle, js: String) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.eval(js);
    }
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

fn toast(app: &AppHandle, msg: &str) {
    eval(app, format!("window.__mb&&window.__mb.toast({})", js_str(msg)));
}

fn push_state(app: &AppHandle) {
    let st = app.state::<Shared>();
    let json = {
        let t = st.tabs.lock().unwrap();
        serde_json::json!({
            "tabs": t.urls.iter().map(|u| serde_json::json!({ "url": u, "title": title_of(u) })).collect::<Vec<_>>(),
            "active": t.active,
            "theme": st.theme.lock().unwrap().clone(),
            "version": current_version(),
        })
        .to_string()
    };
    eval(app, format!("window.__mb&&window.__mb.set({json})"));
}

fn go_to(app: &AppHandle, target: &str) {
    let url = if target == HOME { HOME_URL } else { target };
    match Url::parse(url) {
        Ok(u) => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.navigate(u);
            }
        }
        Err(_) => toast(app, "رابط غير صالح"),
    }
}

fn fetch_latest() -> Result<(u32, String), String> {
    let body: serde_json::Value = ureq::get(&format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .set("User-Agent", "MyBrowser")
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(10))
        .call()
        .map_err(|e| e.to_string())?
        .into_json()
        .map_err(|e| e.to_string())?;
    let tag = body["tag_name"].as_str().ok_or("no tag")?;
    let digits: String = tag.chars().filter(char::is_ascii_digit).collect();
    let version: u32 = digits.parse().map_err(|_| "bad tag".to_string())?;
    let apk = body["assets"]
        .as_array()
        .and_then(|list| {
            list.iter().find_map(|a| {
                let name = a["name"].as_str()?;
                if name.ends_with(".apk") {
                    a["browser_download_url"].as_str().map(String::from)
                } else {
                    None
                }
            })
        })
        .ok_or("no apk")?;
    Ok((version, apk))
}

fn check_update(app: &AppHandle, manual: bool) {
    let app = app.clone();
    std::thread::spawn(move || {
        let current = current_version();
        match fetch_latest() {
            Ok((latest, apk)) if latest > current => {
                *app.state::<Shared>().update_url.lock().unwrap() = Some(apk);
                eval(&app, format!("window.__mb&&window.__mb.update({latest})"));
            }
            Ok(_) if manual => toast(&app, &format!("أنت على آخر نسخة ({current})")),
            Err(e) if manual => toast(&app, &format!("تعذر فحص التحديث: {e}")),
            _ => {}
        }
    });
}

/// Runs a command sent by the toolbar as `mb://c/<name>?k=<nonce>&...`.
fn command(app: &AppHandle, url: &Url) {
    let st = app.state::<Shared>();
    let q: HashMap<String, String> = url.query_pairs().into_owned().collect();
    if q.get("k").map(String::as_str) != Some(st.nonce.as_str()) {
        return;
    }
    // The page may have changed its address without a full load (single page apps).
    if let Some(cur) = q.get("cur").and_then(|c| Url::parse(c).ok()).and_then(|c| norm(&c)) {
        st.tabs.lock().unwrap().set_current(cur);
    }
    let arg = |k: &str| q.get(k).cloned().unwrap_or_default();
    match url.path().trim_start_matches('/') {
        "go" => {
            let target = resolve(&arg("u"));
            st.tabs.lock().unwrap().set_current(target.clone());
            save(&st);
            go_to(app, &target);
        }
        "home" => {
            st.tabs.lock().unwrap().set_current(HOME.to_string());
            save(&st);
            go_to(app, HOME);
        }
        "new" => {
            let opened = st.tabs.lock().unwrap().open_new();
            if opened {
                save(&st);
                go_to(app, HOME);
            } else {
                toast(app, "وصلت الحد الأقصى للتبويبات");
            }
        }
        "tab" => {
            let i: usize = arg("i").parse().unwrap_or(usize::MAX);
            let target = {
                let mut t = st.tabs.lock().unwrap();
                if t.switch(i) { Some(t.current().to_string()) } else { None }
            };
            if let Some(target) = target {
                save(&st);
                go_to(app, &target);
            }
        }
        "close" => {
            let i: usize = arg("i").parse().unwrap_or(usize::MAX);
            let (changed, target) = {
                let mut t = st.tabs.lock().unwrap();
                let changed = t.close(i);
                (changed, t.current().to_string())
            };
            save(&st);
            if changed {
                go_to(app, &target);
            } else {
                push_state(app);
            }
        }
        "theme" => {
            if let Some(name) = theme_name(&arg("v")) {
                *st.theme.lock().unwrap() = name.to_string();
                save(&st);
                push_state(app);
            }
        }
        "update" => check_update(app, true),
        "install" => {
            let link = st.update_url.lock().unwrap().clone();
            match link {
                Some(link) => {
                    if app.opener().open_url(link, None::<&str>).is_err() {
                        toast(app, "تعذر فتح رابط التحديث");
                    }
                }
                None => toast(app, "افحص التحديث أولاً"),
            }
        }
        _ => {}
    }
}

fn page_event(app: &AppHandle, url: &Url, finished: bool) {
    let st = app.state::<Shared>();
    if let Some(n) = norm(url) {
        st.tabs.lock().unwrap().set_current(n);
        save(&st);
    }
    // Make sure the toolbar exists in this document (the script ignores repeats).
    eval(app, script_for(&st));
    if finished {
        push_state(app);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            fs::create_dir_all(&dir)?;
            let file = dir.join("session.json");
            let tabs = load(&file);
            let theme = load_theme(&file);
            let start = tabs.current().to_string();
            let nonce = random_nonce();
            let script = OVERLAY.replace("__NONCE__", &nonce);
            let first_script = script.replace("__THEME__", &theme);
            app.manage(Shared {
                tabs: Mutex::new(tabs),
                nonce,
                script,
                theme: Mutex::new(theme),
                update_url: Mutex::new(None),
                file,
            });

            let first = if start == HOME {
                WebviewUrl::App("index.html".into())
            } else {
                WebviewUrl::External(Url::parse(&start)?)
            };
            let handle = app.handle().clone();
            let nav = handle.clone();
            let loaded = handle.clone();
            WebviewWindowBuilder::new(app, "main", first)
                .user_agent(USER_AGENT)
                .initialization_script(first_script)
                .on_navigation(move |u| match u.scheme() {
                    "mb" => {
                        let (a, u) = (nav.clone(), u.clone());
                        std::thread::spawn(move || command(&a, &u));
                        false
                    }
                    "tel" | "mailto" | "sms" | "geo" | "market" => {
                        let _ = nav.opener().open_url(u.as_str(), None::<&str>);
                        false
                    }
                    _ => true,
                })
                .on_page_load(move |_, p| {
                    page_event(&loaded, p.url(), matches!(p.event(), PageLoadEvent::Finished));
                })
                .build()?;
            attach_inbox(&handle);
            check_update(&handle, false);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the browser");
}
