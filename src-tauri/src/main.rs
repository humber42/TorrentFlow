#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use librqbit::{AddTorrent, AddTorrentOptions, AddTorrentResponse, ManagedTorrent, Session};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, sync::Arc, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Mutex;
mod control;
mod health;
mod network;
type R<T> = Result<T, String>;
fn err(e: impl ToString) -> String {
    e.to_string()
}
#[derive(Clone, Serialize, Deserialize)]
struct Config {
    #[serde(default)]
    net: network::Options,
    dir: String,
    max: usize,
    down: u32,
    up: u32,
    start: bool,
    tray: bool,
    notify: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    name: String,
    size: u64,
    done: u64,
}
#[derive(Clone, Serialize, Deserialize)]
struct Job {
    id: String,
    name: String,
    files: Vec<Entry>,
    selected: Vec<usize>,
    dir: String,
    status: String,
    error: String,
    down: u64,
    up: u64,
    peers: usize,
    #[serde(default)]
    seen: usize,
    #[serde(default)]
    checking: bool,
    #[serde(skip)]
    handle: Option<Arc<ManagedTorrent>>,
}
struct Model {
    actual: network::Runtime,
    jobs: Vec<Job>,
    config: Config,
    db: Connection,
    preview: Option<(Job, Vec<u8>)>,
}
struct Engine {
    operations: Mutex<()>,
    monitors: Mutex<std::collections::HashMap<String, health::Monitor>>,
    session: Arc<Session>,
    model: Mutex<Model>,
    tray: std::sync::atomic::AtomicBool,
}
impl Model {
    fn store(&self) -> R<()> {
        let json = serde_json::to_string(&(&self.config, &self.jobs)).map_err(err)?;
        self.db
            .execute("insert or replace into state values(1,?)", [json])
            .map_err(err)?;
        Ok(())
    }
    fn view(&self, session: &Session) -> serde_json::Value {
        serde_json::json!({"mapping":self.actual.status(),"actual":self.actual,"dht":session.get_dht().map(|d|d.stats().routing_table_size),"dht6":session.get_dht().map(|d|d.stats().routing_table_size_v6),"config":self.config,"jobs":self.jobs,"free":fs2::available_space(&self.config.dir).unwrap_or_default()})
    }
}
#[tauri::command]
async fn snapshot(e: State<'_, Engine>) -> R<serde_json::Value> {
    Ok(e.model.lock().await.view(&e.session))
}
#[tauri::command]
fn space(dir: String) -> R<u64> {
    fs2::available_space(dir).map_err(err)
}
fn safe(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 201
        && !name.ends_with(['.', ' '])
        && !name.contains(['/', '\\', ':', '?', '*', '<', '>', '|', '"'])
        && !name.chars().any(char::is_control)
        && !matches!(
            name.split('.')
                .next()
                .unwrap()
                .trim()
                .to_uppercase()
                .as_str(),
            "NUL" | "CON" | "AUX" | "PRN"
        )
        && !name.to_uppercase().starts_with("COM1.")
        && !name.to_uppercase().starts_with("LPT1.")
}
#[tauri::command]
async fn inspect(e: State<'_, Engine>, source: String) -> R<Job> {
    let input = if source.starts_with("magnet:?") {
        AddTorrent::from_url(source)
    } else {
        if !source.to_lowercase().ends_with(".torrent")
            || fs::metadata(&source).map_err(err)?.len() > 32_000_000
        {
            return Err(err("Archivo .torrent inválido"));
        }
        AddTorrent::from_bytes(fs::read(source).map_err(err)?)
    };
    let response = tokio::time::timeout(
        Duration::from_secs(60),
        e.session.add_torrent(
            input,
            Some(AddTorrentOptions {
                list_only: true,
                ..Default::default()
            }),
        ),
    )
    .await
    .map_err(|_| err("Sin metadatos. Comprueba la conexión y vuelve a intentarlo."))?
    .map_err(err)?;
    let AddTorrentResponse::ListOnly(r) = response else {
        return Err(err("Torrent duplicado"));
    };
    let mut m = e.model.lock().await;
    let id = r.info_hash.as_string();
    if m.jobs.iter().any(|j| j.id == id) {
        return Err(err("El torrent ya está en la biblioteca"));
    }
    let mut files = vec![];
    let mut paths = std::collections::HashSet::new();
    for f in r.info.iter_file_details() {
        let parts = f.filename.to_vec();
        let name = parts.join("/");
        if parts.is_empty()
            || parts.len() > 64
            || !parts.iter().all(|s| safe(s))
            || !paths.insert(name.to_lowercase())
        {
            return Err(err("Ruta inválida o repetida"));
        }
        files.push(Entry {
            name,
            size: f.len,
            done: 0,
        })
    }
    let name = r
        .info
        .name()
        .map(|n| n.into_owned())
        .filter(|s| safe(s))
        .unwrap_or_else(|| id.clone());
    let j = Job {
        id,
        name,
        selected: (0..files.len()).collect(),
        files,
        dir: m.config.dir.clone(),
        status: err("En cola"),
        error: String::new(),
        down: 0,
        up: 0,
        peers: 0,
        handle: None,
        seen: 0,
        checking: false,
    };
    m.preview = Some((j.clone(), r.torrent_bytes.to_vec()));
    Ok(j)
}
#[tauri::command]
async fn add(e: State<'_, Engine>, id: String, dir: String, mut selected: Vec<usize>) -> R<()> {
    let mut m = e.model.lock().await;
    let (mut j, bytes) = m.preview.take().ok_or("Vuelve a abrir el torrent")?;
    selected.sort();
    selected.dedup();
    if j.id != id || selected.is_empty() || selected.iter().any(|i| *i >= j.files.len()) {
        return Err(err("Selección inválida"));
    }
    if selected
        .iter()
        .map(|i| j.files[*i].size as u128)
        .sum::<u128>()
        > space(dir.clone())? as u128
    {
        return Err(err("Espacio insuficiente"));
    }
    let path = Path::new(&dir).join(format!("{} [{}]", j.name, &id[..8]));
    fs::create_dir(&path).map_err(|x| format!("No se pudo crear una carpeta exclusiva. {x}"))?;
    j.dir = path.to_string_lossy().into_owned();
    j.selected = selected;
    m.db.execute(
        "insert or replace into meta values(?,?)",
        rusqlite::params![id, bytes],
    )
    .map_err(err)?;
    m.config.dir = dir;
    m.jobs.push(j);
    m.store()
}

fn limits(s: &Session, c: &Config) {
    s.ratelimits
        .set_download_bps(std::num::NonZeroU32::new(c.down.saturating_mul(1024)));
    s.ratelimits
        .set_upload_bps(std::num::NonZeroU32::new(c.up.saturating_mul(1024)));
}
#[tauri::command]
async fn save(app: AppHandle, e: State<'_, Engine>, config: Config) -> R<()> {
    config.net.validate()?;
    if !(1..=100).contains(&config.max) {
        return Err(err("Elige entre 1 y 100 descargas"));
    }
    let mut m = e.model.lock().await;
    if config.start != m.config.start {
        let a = app.autolaunch();
        if config.start {
            a.enable()
        } else {
            a.disable()
        }
        .map_err(err)?
    }
    limits(&e.session, &config);
    e.tray
        .store(config.tray, std::sync::atomic::Ordering::Relaxed);
    m.config = config;
    m.store()
}
fn check(j: &Job) -> R<()> {
    let root = Path::new(&j.dir);
    if !root.is_dir() {
        return Err(err("Carpeta no disponible"));
    }
    for f in &j.files {
        for p in root.join(&f.name).ancestors() {
            if let Ok(md) = p.symlink_metadata() {
                use std::os::windows::fs::MetadataExt;
                if md.file_attributes() & 1024 != 0 {
                    return Err(err("Ruta redirigida"));
                }
            }
            if p == root {
                break;
            }
        }
    }
    Ok(())
}
#[tauri::command]
async fn action(e: State<'_, Engine>, id: String, op: control::Action) -> R<()> {
    control::action(&e, id, op).await
}
fn show(a: &AppHandle) {
    if let Some(w) = a.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn main() {
    network::init();
    tauri::Builder::default()
.plugin(tauri_plugin_single_instance::init(|a,_,_|show(a)))
.plugin(tauri_plugin_dialog::init()).plugin(tauri_plugin_notification::init())
.plugin(tauri_plugin_autostart::Builder::new().build())
.invoke_handler(tauri::generate_handler![network::probe,control::get_peer_details,control::get_piece_map,control::get_transfer_history,control::recover_download,control::export_diagnostics,control::set_connection_profile,control::get_port_mapping_status,control::run_network_diagnostics,snapshot,space,inspect,add,action,save])
.setup(|a|{
let base=a.path().app_local_data_dir()?;fs::create_dir_all(&base)?;
let db=Connection::open(base.join("flow.db"))?;
if db.query_row("PRAGMA user_version",[],|r|r.get::<_,i64>(0))?>1{return Err("Base de datos de una versión posterior".into())}
db.execute_batch("BEGIN IMMEDIATE; create table if not exists state(id integer primary key,json text);create table if not exists meta(id text primary key,bytes blob);PRAGMA user_version=1;COMMIT;")?;
use rusqlite::OptionalExtension;
let raw:Option<String>=db.query_row("select json from state where id=1",[],|r|r.get(0)).optional()?;
let dir=a.path().download_dir()?;
let (config,mut jobs):(Config,Vec<Job>)=if let Some(x)=raw{serde_json::from_str(&x)?}else{(Config{net:Default::default(),dir:dir.to_string_lossy().into_owned(),max:3,up:0,down:0,tray:true,start:false,notify:true},vec![])};
for j in &mut jobs{j.peers=0;j.down=0;j.up=0;j.seen=0;j.checking=j.status=="Activa";}
let (session,actual)=tauri::async_runtime::block_on(network::start(dir,config.net.clone()))?;
limits(&session,&config);
a.manage(Engine{operations:Default::default(),monitors:Default::default(),session,tray:config.tray.into(),model:Mutex::new(Model{actual,db,config,jobs,preview:None})});
use tauri::{menu::MenuBuilder,tray::TrayIconBuilder};
let menu=MenuBuilder::new(a).text("show","Abrir TorrentFlow").text("exit","Salir").build()?;
TrayIconBuilder::new().icon(a.default_window_icon().unwrap().clone()).menu(&menu).on_menu_event(|a,ev|if ev.id.as_ref()=="exit"{a.exit(0)}else{show(a)}).build(a)?;
let app=a.handle().clone();
tauri::async_runtime::spawn(network::observe(app.clone()));
tauri::async_runtime::spawn(async move{loop{if let Err(x)=control::tick(&app,&app.state::<Engine>()).await{eprintln!("{x}")}tokio::time::sleep(Duration::from_secs(1)).await;}});
Ok(())})
.on_window_event(|w,event|if let tauri::WindowEvent::CloseRequested{api,..}=event{if w.state::<Engine>().tray.load(std::sync::atomic::Ordering::Relaxed){api.prevent_close();let _=w.hide();}})
.build(tauri::generate_context!()).expect("Error al iniciar TorrentFlow").run(|app,event|{if matches!(event,tauri::RunEvent::Exit){
let e=app.state::<Engine>();tauri::async_runtime::block_on(async{let m=e.model.lock().await;let _=m.store();m.actual.stop();let mapped=!m.actual.status().is_empty();drop(m);if mapped{tokio::time::sleep(Duration::from_millis(500)).await;}})
}});
}

#[test]
fn windows_paths() {
    for bad in ["..", ".", "a/b", "a\\b", "C:", "NUL", "trailing."] {
        assert!(!safe(bad))
    }
    assert!(safe("Linux.iso"))
}
