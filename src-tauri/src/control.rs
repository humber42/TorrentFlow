use super::*;
use librqbit::storage::{filesystem::SelectedStorageFactory, StorageFactoryExt};
use serde_json::{json, Value};
#[derive(Deserialize, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Open,
    Toggle,
    Forget,
    Delete,
}
fn clear(j: &mut Job) {
    j.peers = 0;
    j.up = 0;
    j.down = 0;
    j.seen = 0;
    j.checking = false
}
async fn detach(s: &Session, j: &mut Job) -> R<()> {
    if let Some(h) = &j.handle {
        s.delete(h.id().into(), false).await.map_err(err)?;
        j.handle = None
    }
    clear(j);
    Ok(())
}
async fn pause(s: &Session, j: &mut Job) -> R<()> {
    if let Some(h) = &j.handle {
        if !h.is_paused() {
            if h.live().is_some() {
                s.pause(h).await.map_err(err)?
            } else {
                detach(s, j).await?
            }
        }
    }
    clear(j);
    Ok(())
}
pub async fn action(e: &Engine, id: String, op: Action) -> R<()> {
    let _serial = e.operations.lock().await;
    let mut j = e
        .model
        .lock()
        .await
        .jobs
        .iter()
        .find(|j| j.id == id)
        .cloned()
        .ok_or("No encontrada")?;
    if op == Action::Open {
        std::process::Command::new("explorer.exe")
            .arg(&j.dir)
            .spawn()
            .map_err(err)?;
        return Ok(());
    }
    if op == Action::Toggle {
        if matches!(j.status.as_str(), "Activa" | "En cola") {
            pause(&e.session, &mut j).await?;
            j.status = err("Pausada")
        } else if matches!(j.status.as_str(), "Pausada" | "Error") {
            j.status = err("En cola");
            j.error.clear()
        } else {
            return Err(err("Tarea finalizada"));
        }
        if let Some(mon) = e.monitors.lock().await.get_mut(&id) {
            mon.reset();
            mon.record(&j.status)
        }
        network::reset(&id);
        let mut m = e.model.lock().await;
        *m.jobs
            .iter_mut()
            .find(|x| x.id == id)
            .ok_or("Descarga ausente")? = j;
        return m.store();
    }
    if op == Action::Delete {
        check(&j)?
    }
    detach(&e.session, &mut j).await?;
    if op == Action::Delete {
        for &i in &j.selected {
            let p = Path::new(&j.dir).join(&j.files[i].name);
            if p.is_file() {
                if let Err(x) = fs::remove_file(p) {
                    j.status = err("Error");
                    j.error = err(x);
                    let mut m = e.model.lock().await;
                    let message = j.error.clone();
                    *m.jobs
                        .iter_mut()
                        .find(|x| x.id == id)
                        .ok_or("Descarga ausente")? = j;
                    m.store()?;
                    return Err(message);
                }
            }
        }
    }
    network::reset(&id);
    e.monitors.lock().await.remove(&id);
    let mut m = e.model.lock().await;
    let jobs = m
        .jobs
        .iter()
        .filter(|x| x.id != id)
        .cloned()
        .collect::<Vec<_>>();
    let json = serde_json::to_string(&(&m.config, &jobs)).map_err(err)?;
    let tx = m.db.transaction().map_err(err)?;
    tx.execute("delete from meta where id=?", [id])
        .map_err(err)?;
    tx.execute("insert or replace into state values(1,?)", [json])
        .map_err(err)?;
    tx.commit().map_err(err)?;
    m.jobs = jobs;
    Ok(())
}
async fn run_job(e: &Engine, j: &mut Job, config: &Config) -> R<()> {
    if let Some(h) = &j.handle {
        if h.is_paused() {
            check(j)?;
            e.session.unpause(h).await.map_err(err)?
        }
    } else {
        check(j)?;
        let bytes: Vec<u8> = e
            .model
            .lock()
            .await
            .db
            .query_row("select bytes from meta where id=?", [&j.id], |r| r.get(0))
            .map_err(err)?;
        let r = e
            .session
            .add_torrent(
                AddTorrent::from_bytes(bytes),
                Some(AddTorrentOptions {
                    overwrite: true,
                    only_files: Some(j.selected.clone()),
                    storage_factory: Some(SelectedStorageFactory(j.selected.clone()).boxed()),
                    output_folder: Some(j.dir.clone()),
                    ..Default::default()
                }),
            )
            .await
            .map_err(err)?;
        j.handle = r.into_handle();
    }
    j.status = err("Activa");
    let h = j.handle.clone().ok_or("Motor sin identificador")?;
    let st = h.stats();
    if let Some(x) = st.error {
        return Err(x);
    }
    for (f, n) in j.files.iter_mut().zip(st.file_progress) {
        f.done = n.min(f.size)
    }
    j.checking = st.live.is_none();
    if let Some(l) = st.live {
        let stats = l.snapshot;
        network::counts(
            &j.id,
            serde_json::to_value(&stats.peer_stats).unwrap_or_default(),
        );
        j.seen = stats.peer_stats.seen as usize;
        j.peers = stats.peer_stats.live as usize;
        j.down = l.download_speed.as_bytes();
        j.up = l.upload_speed.as_bytes();
        let restart = e
            .monitors
            .lock()
            .await
            .entry(j.id.clone())
            .or_default()
            .sample(
                &e.session,
                &h,
                j,
                stats.fetched_bytes,
                stats.downloaded_and_checked_bytes,
                stats.peer_stats.connecting as usize,
                config.down > 0,
            );
        if restart
            && !st.finished
            && h.stats()
                .live
                .is_some_and(|x| x.snapshot.peer_stats.live == 0)
        {
            e.session.pause(&h).await.map_err(err)?;
            e.session.unpause(&h).await.map_err(err)?;
        }
    }
    if st.finished {
        detach(&e.session, j).await?;
        j.status = err("Completada");
        for &i in &j.selected {
            j.files[i].done = j.files[i].size;
        }
    }
    Ok(())
}
pub async fn tick(app: &AppHandle, e: &Engine) -> R<()> {
    let _serial = e.operations.lock().await;
    let (config, jobs) = {
        let m = e.model.lock().await;
        (
            m.config.clone(),
            m.jobs
                .iter()
                .filter(|j| matches!(j.status.as_str(), "Activa" | "En cola"))
                .cloned()
                .collect::<Vec<_>>(),
        )
    };
    let mut active = 0;
    let mut dirty = false;
    for mut j in jobs {
        let old = j.status.clone();
        if active >= config.max {
            if j.status == "En cola" {
                continue;
            }
            pause(&e.session, &mut j).await?;
            j.status = err("En cola");
        } else {
            if let Err(x) = run_job(e, &mut j, &config).await {
                detach(&e.session, &mut j).await?;
                j.error = x;
                j.status = err("Error");
            }
            if j.status == "Activa" {
                active += 1
            }
        }
        if old != j.status {
            dirty = true;
            if j.status == "Completada" && config.notify {
                let _ = app
                    .notification()
                    .builder()
                    .title("Descarga completada")
                    .body(&j.name)
                    .show();
            }
            if let Some(d) = e.monitors.lock().await.get_mut(&j.id) {
                d.record(&j.status)
            }
            if j.status == "Error" {
                let _ = app.emit("transfer-error", &j.id);
            }
        }
        let mut m = e.model.lock().await;
        if let Some(target) = m.jobs.iter_mut().find(|x| x.id == j.id) {
            *target = j
        }
    }
    let mut view = {
        let m = e.model.lock().await;
        if dirty || health::now() % 15 == 0 && active > 0 {
            m.store()?
        }
        m.view(&e.session)
    };
    let monitors = e.monitors.lock().await;
    view["health"] = Value::Object(
        monitors
            .iter()
            .map(|(k, d)| (k.clone(), json!(d.summary)))
            .collect(),
    );
    drop(monitors);
    app.emit("stats", view).map_err(err)
}
#[tauri::command]
pub async fn recover_download(e: State<'_, Engine>, id: String) -> R<()> {
    let _serial = e.operations.lock().await;
    let m = e.model.lock().await;
    let j = m
        .jobs
        .iter()
        .find(|j| j.id == id)
        .ok_or("Descarga ausente")?;
    if j.status != "Activa" || j.checking {
        return Err(err("La tarea debe estar activa y verificada"));
    }
    drop(m);
    e.monitors.lock().await.entry(id).or_default().manual = true;
    Ok(())
}
#[tauri::command]
pub async fn get_peer_details(e: State<'_, Engine>, id: String) -> R<Value> {
    let d = e.monitors.lock().await;
    Ok(
        json!({"network":network::detail(&id),"live":d.get(&id).map(|s|&s.rows),"events":d.get(&id).map(|s|&s.events)}),
    )
}
#[tauri::command]
pub async fn get_transfer_history(e: State<'_, Engine>, id: String) -> R<Value> {
    Ok(json!(e.monitors.lock().await.get(&id).map(|s| &s.samples)))
}
#[tauri::command]
pub async fn get_piece_map(e: State<'_, Engine>, id: String) -> R<Value> {
    let d = e.monitors.lock().await;
    let Some(mon) = d.get(&id) else {
        return Ok(Value::Null);
    };
    let mut count = [0usize; 4];
    for &p in &mon.pieces {
        count[p as usize] += 1
    }
    let stride = mon.pieces.len().div_ceil(480).max(1);
    let bins = mon
        .pieces
        .chunks(stride)
        .map(|b| {
            if b.contains(&2) {
                2
            } else if b.contains(&1) {
                1
            } else if b.contains(&3) {
                3
            } else {
                0
            }
        })
        .collect::<Vec<_>>();
    Ok(json!({"count":count,"bins":bins,"stride":stride}))
}
#[tauri::command]
pub async fn export_diagnostics(app: AppHandle, e: State<'_, Engine>, id: String) -> R<String> {
    use std::io::Write;
    let dest = app
        .path()
        .download_dir()
        .map_err(err)?
        .join(format!("TorrentFlow-red-{}.json", health::now()));
    let payload = {
        let d = e.monitors.lock().await;
        let mon = d.get(&id).ok_or("Sin estadísticas disponibles")?;
        json!({"version":env!("CARGO_PKG_VERSION"),"health":mon.summary,"peers":mon.rows,"events":mon.events,"samples":mon.samples,"errors":network::anonymous(&id)})
    };
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .map_err(err)?;
    file.write_all(&serde_json::to_vec_pretty(&payload).map_err(err)?)
        .map_err(err)?;
    Ok(dest.display().to_string())
}
#[tauri::command]
pub async fn set_connection_profile(e: State<'_, Engine>, profile: network::Profile) -> R<()> {
    let mut m = e.model.lock().await;
    m.config.net.profile = profile;
    m.config.max = profile.limits().3;
    m.store()
}
#[tauri::command]
pub async fn run_network_diagnostics(e: State<'_, Engine>) -> R<Vec<String>> {
    network::probe(e).await
}
#[tauri::command]
pub async fn get_port_mapping_status(e: State<'_, Engine>) -> R<Value> {
    Ok(json!(e.model.lock().await.actual.status()))
}
#[test]
fn reject_unknown() {
    assert!(serde_json::from_str::<Action>(r#""remove""#).is_err());
}

#[cfg(test)]
mod lifecycle {
    use super::*;
    use librqbit::{ListenerMode, ListenerOptions, SessionOptions};
    #[tokio::test]
    async fn selected_file_recovery_and_stop() -> anyhow::Result<()> {
        tokio::time::timeout(Duration::from_secs(35), exercise()).await?
    }
    async fn exercise() -> anyhow::Result<()> {
        let root =
            std::env::temp_dir().join(format!("flow-{}-{}", std::process::id(), health::now()));
        let source = root.join("source");
        let target = root.join("target");
        fs::create_dir(&root)?;
        fs::create_dir(&source)?;
        fs::create_dir(&target)?;
        let data = vec![17; 2097141];
        fs::write(source.join("chosen.bin"), &data)?;
        fs::write(source.join("omit.bin"), vec![42; 2097131])?;
        let torrent = librqbit::create_torrent(
            &source,
            Default::default(),
            &librqbit::spawn_utils::BlockingSpawner::new(1),
        )
        .await?;
        let options = || SessionOptions {
            dht: None,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions {
                listen_addr: ([127, 0, 0, 1], 0).into(),
                mode: ListenerMode::TcpOnly,
                ipv4_only: true,
                enable_upnp_port_forwarding: false,
                ..Default::default()
            }),
            ..Default::default()
        };
        let seed = Session::new_with_opts(source.clone(), options()).await?;
        let seed_job = seed
            .add_torrent(
                AddTorrent::from_bytes(torrent.as_bytes()?),
                Some(AddTorrentOptions {
                    overwrite: true,
                    output_folder: Some(source.display().to_string()),
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .unwrap();
        seed_job.wait_until_initialized().await?;
        let session = Session::new_with_opts(target.clone(), options()).await?;
        let AddTorrentResponse::ListOnly(list) = session
            .add_torrent(
                AddTorrent::from_bytes(torrent.as_bytes()?),
                Some(AddTorrentOptions {
                    list_only: true,
                    ..Default::default()
                }),
            )
            .await?
        else {
            panic!()
        };
        let files = list
            .info
            .iter_file_details()
            .map(|f| Entry {
                name: f.filename.to_vec().join("/"),
                size: f.len,
                done: 0,
            })
            .collect::<Vec<_>>();
        let idx = files.iter().position(|f| f.name == "chosen.bin").unwrap();
        let id = list.info_hash.as_string();
        let mut j = Job {
            id: id.clone(),
            files,
            selected: vec![idx],
            name: "sample".into(),
            dir: target.display().to_string(),
            status: "En cola".into(),
            error: String::new(),
            peers: 0,
            down: 0,
            up: 0,
            seen: 0,
            checking: false,
            handle: None,
        };
        let config = Config {
            dir: j.dir.clone(),
            net: Default::default(),
            max: 3,
            down: 0,
            up: 0,
            start: false,
            tray: true,
            notify: false,
        };
        let db = Connection::open_in_memory()?;
        db.execute_batch("create table state(id integer primary key,json text);create table meta(id text primary key,bytes blob);")?;
        db.execute(
            "insert into meta values(?,?)",
            rusqlite::params![id, torrent.as_bytes()?.to_vec()],
        )?;
        let engine = Engine {
            session,
            model: Mutex::new(Model {
                config: config.clone(),
                db,
                jobs: vec![j.clone()],
                preview: None,
                actual: Default::default(),
            }),
            monitors: Default::default(),
            operations: Default::default(),
            tray: true.into(),
        };
        let fail = |s: String| anyhow::anyhow!(s);
        run_job(&engine, &mut j, &config).await.map_err(fail)?;
        let handle = j.handle.clone().unwrap();
        handle.wait_until_initialized().await?;
        run_job(&engine, &mut j, &config).await.map_err(fail)?;
        assert_eq!(
            engine.monitors.lock().await[&id].summary.phase,
            "Buscando pares"
        );
        engine.model.lock().await.jobs[0] = j;
        action(&engine, id.clone(), Action::Toggle)
            .await
            .map_err(fail)?;
        let raw: String =
            engine
                .model
                .lock()
                .await
                .db
                .query_row("select json from state", [], |r| r.get(0))?;
        let (_, rows): (Config, Vec<Job>) = serde_json::from_str(&raw)?;
        assert_eq!(rows[0].status, "Pausada");
        action(&engine, id.clone(), Action::Toggle)
            .await
            .map_err(fail)?;
        let mut j = engine.model.lock().await.jobs[0].clone();
        run_job(&engine, &mut j, &config).await.map_err(fail)?;
        assert!(handle
            .live()
            .unwrap()
            .flow_candidate(seed.listen_addr().unwrap()));
        handle.wait_until_completed().await?;
        run_job(&engine, &mut j, &config).await.map_err(fail)?;
        assert_eq!(j.status, "Completada");
        assert!(engine.session.get(handle.id().into()).is_none());
        assert_eq!(fs::read(target.join("chosen.bin"))?, data);
        assert!(!target.join("omit.bin").exists());
        seed.delete(seed_job.id().into(), false).await?;
        drop(handle);
        drop(seed_job);
        drop(engine);
        for p in [
            target.join("chosen.bin"),
            source.join("chosen.bin"),
            source.join("omit.bin"),
        ] {
            fs::remove_file(p)?;
        }
        for p in [source, target, root] {
            fs::remove_dir(p)?;
        }
        Ok(())
    }
}
