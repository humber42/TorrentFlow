use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{LazyLock, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Clone, Serialize)]
struct Report {
    at: u64,
    host: String,
    status: &'static str,
    seeds: Option<u64>,
    leechers: Option<u64>,
    returned: usize,
}
#[derive(Clone, Default, Serialize)]
pub struct Diagnostics {
    counts: serde_json::Value,
    peers: BTreeMap<String, Peer>,
    failures: VecDeque<Peer>,
    trackers: BTreeMap<String, Report>,
    errors: VecDeque<Report>,
}
type Map = HashMap<String, Diagnostics>;
static DATA: LazyLock<Mutex<Map>> = LazyLock::new(Default::default);
pub fn detail(id: &str) -> Diagnostics {
    DATA.lock().unwrap().get(id).cloned().unwrap_or_default()
}
pub fn seeds(id: &str) -> Option<u64> {
    DATA.lock()
        .unwrap()
        .get(id)?
        .trackers
        .values()
        .filter_map(|r| r.seeds)
        .max()
}
#[cfg(test)]
pub fn snapshot() -> Map {
    DATA.lock().unwrap().clone()
}
pub fn reset(id: &str) {
    DATA.lock().unwrap().remove(id);
}
pub fn init() {
    librqbit::PEER_OBSERVER.set(peer).unwrap();
    librqbit_tracker_comms::OBSERVER.set(record).unwrap();
}
fn record(
    id: String,
    host: String,
    status: &'static str,
    seeds: Option<u64>,
    leechers: Option<u64>,
    returned: usize,
) {
    let mut map = DATA.lock().unwrap();
    if !map.contains_key(&id) && map.len() >= 512 {
        return;
    }
    let d = map.entry(id).or_default();
    let r = Report {
        at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        host: host.clone(),
        status,
        seeds,
        leechers,
        returned,
    };
    if !matches!(status, "Consultando" | "Respondió") {
        d.errors.push_front(r.clone());
        d.errors.truncate(100);
    }
    d.trackers.insert(host, r);
}
#[test]
fn updates_and_limits() {
    for _ in 0..110 {
        record(
            "test".into(),
            "udp://example.org:80".into(),
            "Tiempo agotado",
            None,
            None,
            0,
        )
    }
    record(
        "test".into(),
        "udp://example.org:80".into(),
        "Respondió",
        Some(0),
        None,
        1,
    );
    let d = &snapshot()["test"];
    assert_eq!(d.errors.len(), 100);
    assert_eq!(d.trackers.len(), 1);
    assert_eq!(d.trackers.values().next().unwrap().seeds, Some(0));
    reset("test");
    assert!(!snapshot().contains_key("test"));
}

#[derive(Clone, Serialize, serde::Deserialize, PartialEq)]
pub struct Options {
    #[serde(default)]
    pub profile: Profile,
    #[serde(default)]
    pub lan: bool,
    port: u16,
    listen: bool,
    utp: bool,
    upnp: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            profile: Default::default(),
            lan: false,
            port: 0,
            listen: true,
            utp: true,
            upnp: false,
        }
    }
}
#[derive(Clone, Copy, Default, Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Low,
    #[default]
    Balanced,
    High,
}
impl Profile {
    pub fn limits(self) -> (usize, usize, u32, usize) {
        match self {
            Self::Low => (64, 150, 5, 2),
            Self::Balanced => (128, 400, 10, 3),
            Self::High => (256, 800, 20, 5),
        }
    }
}
impl Options {
    pub fn validate(&self) -> Result<(), String> {
        if self.port > 0 && self.port < 1024 {
            return Err("Usa 0 o un puerto entre 1024 y 65535".into());
        }
        if !self.listen && (self.utp || self.upnp) {
            return Err("Activa la escucha para usar µTP o UPnP".into());
        }
        Ok(())
    }
}
#[derive(Serialize, Default)]
pub struct Runtime {
    requested: Options,
    port: Option<u16>,
    utp: bool,
    warning: String,
    #[serde(skip)]
    mappings: Vec<(&'static str, portmapper::Client)>,
}
pub async fn start(
    dir: std::path::PathBuf,
    requested: Options,
) -> anyhow::Result<(std::sync::Arc<librqbit::Session>, Runtime)> {
    use librqbit::{ListenerMode, ListenerOptions, Session, SessionOptions};
    let (per, total, rate, _) = requested.profile.limits();
    librqbit::configure_flow(total, rate);
    let mut warning = String::new();
    let mut listener = ListenerOptions {
        mode: if requested.utp {
            ListenerMode::TcpAndUtp
        } else {
            ListenerMode::TcpOnly
        },
        enable_upnp_port_forwarding: false,
        ..Default::default()
    };
    listener.listen_addr.set_port(requested.port);
    let session = match Session::new_with_opts(
        dir.clone(),
        SessionOptions {
            listen: requested.listen.then_some(listener),
            disable_local_service_discovery: !requested.lan,
            peer_limit: Some(per),
            ..Default::default()
        },
    )
    .await
    {
        Ok(s) => s,
        Err(e) if requested.listen => {
            warning = format!("No se pudo iniciar la escucha ({e}). Solo TCP saliente.");
            Session::new_with_opts(
                dir,
                SessionOptions {
                    disable_local_service_discovery: !requested.lan,
                    peer_limit: Some(per),
                    ..Default::default()
                },
            )
            .await?
        }
        Err(e) => return Err(e.into()),
    };
    let port = session.listen_addr().map(|a| a.port());
    let utp = session.utp_active();
    if requested.utp && !utp && port.is_some() {
        warning = "UDP no disponible. Se mantiene TCP.".into()
    }
    let mut mappings = Vec::new();
    if requested.upnp {
        if let Some(p) = port.and_then(std::num::NonZeroU16::new) {
            for (name, protocol) in [
                ("TCP", portmapper::Protocol::Tcp),
                ("UDP", portmapper::Protocol::Udp),
            ] {
                if name == "UDP" && !utp {
                    continue;
                }
                let client = portmapper::Client::new(portmapper::Config {
                    protocol,
                    ..Default::default()
                });
                client.update_local_port(p);
                mappings.push((name, client));
            }
        }
    }
    Ok((
        session,
        Runtime {
            requested,
            port,
            utp,
            warning,
            mappings,
        },
    ))
}
#[tauri::command]
pub async fn probe(e: tauri::State<'_, crate::Engine>) -> Result<Vec<String>, String> {
    use tokio::{
        net::{lookup_host, TcpStream},
        time::{timeout, Duration},
    };
    let port = e.session.listen_addr().map(|a| a.port());
    let local = async {
        match port {
            Some(p) => {
                if matches!(
                    timeout(Duration::from_secs(2), TcpStream::connect(("127.0.0.1", p))).await,
                    Ok(Ok(_))
                ) {
                    format!("TCP local correcto · {p}")
                } else {
                    "Falló TCP local".into()
                }
            }
            None => "Sin escucha local".into(),
        }
    };
    let remote = async {
        let target = ("www.debian.org", 443);
        if !matches!(
            timeout(Duration::from_secs(5), lookup_host(target)).await,
            Ok(Ok(_))
        ) {
            return "DNS sin respuesta".to_string();
        }
        match timeout(Duration::from_secs(6), TcpStream::connect(target)).await {
            Ok(Ok(_)) => "DNS y TCP saliente correctos · Debian:443".into(),
            _ => "DNS correcto · Falló TCP saliente a Debian:443".into(),
        }
    };
    let family = |ipv6: bool| async move {
        let name = if ipv6 { "IPv6" } else { "IPv4" };
        let test = async {
            for addr in lookup_host(("www.debian.org", 443))
                .await
                .ok()?
                .filter(|a| a.is_ipv6() == ipv6)
                .take(2)
            {
                if TcpStream::connect(addr).await.is_ok() {
                    return Some(());
                }
            }
            None
        };
        if matches!(timeout(Duration::from_secs(6), test).await, Ok(Some(()))) {
            format!("{name} · salida disponible")
        } else {
            format!("{name} · salida sin confirmar")
        }
    };
    let (a, b, c, d) = tokio::join!(local, remote, family(false), family(true));
    Ok(vec![a, b, c, d])
}
#[derive(Clone, Serialize)]
struct Peer {
    label: String,
    at: u64,
    status: String,
    retry: Option<u64>,
}
pub fn counts(id: &str, counts: serde_json::Value) {
    let mut map = DATA.lock().unwrap();
    map.entry(id.to_owned()).or_default().counts = counts;
}
fn classify(e: &librqbit::Error) -> &'static str {
    use librqbit::Error::*;
    match e {
        WrongInfoHash => "Identificador de torrent incorrecto",
        WriteHandshake(_)
        | ReadHandshake(_)
        | PeerDisconnectedReadingHandshake
        | DeserializeHandshake(_) => "Fallo de negociación BitTorrent",
        Timeout(stage) if stage.contains("handshake") => "Tiempo agotado en negociación",
        Timeout(_) => "Tiempo agotado",
        PeerDisconnected => "Desconexión remota",
        _ => {
            let msg = format!("{e:#}").to_lowercase();
            if msg.contains("10061") || msg.contains("refused") {
                "Conexión rechazada"
            } else if msg.contains("10060") || msg.contains("timed out") {
                "Tiempo agotado"
            } else if msg.contains("handshake") {
                "Fallo de negociación BitTorrent"
            } else if msg.contains("10054") || msg.contains("reset by peer") {
                "Conexión reiniciada"
            } else if msg.contains("connect") {
                "Fallo de conexión"
            } else {
                "Error de comunicación"
            }
        }
    }
}
fn peer(
    id: String,
    addr: std::net::SocketAddr,
    state: &str,
    error: Option<&librqbit::Error>,
    after: Option<u64>,
) {
    let label = label(&id, addr);
    store_peer(id, label, state, error, after);
}
pub fn label(id: &str, addr: std::net::SocketAddr) -> String {
    use std::hash::{BuildHasher, RandomState};
    static SALT: LazyLock<RandomState> = LazyLock::new(RandomState::new);
    format!("Par {:08X}", SALT.hash_one((id, addr)) as u32)
}
fn store_peer(
    id: String,
    label: String,
    state: &str,
    error: Option<&librqbit::Error>,
    after: Option<u64>,
) {
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let p = Peer {
        label: label.clone(),
        at,
        status: error.map(classify).unwrap_or(state).into(),
        retry: after.map(|n| at + n),
    };
    let mut map = DATA.lock().unwrap();
    let d = map.entry(id).or_default();
    if error.is_some() {
        d.failures.push_front(p.clone());
        d.failures.truncate(100);
    }
    if d.peers.len() >= 500 && !d.peers.contains_key(&label) {
        if let Some(key) = d
            .peers
            .values()
            .min_by_key(|p| p.at)
            .map(|p| p.label.clone())
        {
            d.peers.remove(&key);
        }
    }
    d.peers.insert(label, p);
}

#[test]
fn legacy_defaults_and_ports() {
    let c: crate::Config = serde_json::from_str(
        r#"{"dir":"D","max":3,"down":0,"up":0,"start":false,"notify":true,"tray":true}"#,
    )
    .unwrap();
    assert!(c.net.listen && c.net.utp && !c.net.upnp);
    assert!(Options {
        port: 80,
        ..Default::default()
    }
    .validate()
    .is_err());
    assert!(Options {
        listen: false,
        upnp: true,
        ..Default::default()
    }
    .validate()
    .is_err());
}
#[test]
fn handshake_retry_is_anonymous() {
    let addr = "192.0.2.1:4000".parse().unwrap();
    let error = librqbit::Error::PeerDisconnectedReadingHandshake;
    peer("sample".into(), addr, "", Some(&error), Some(12));
    let diag = &snapshot()["sample"];
    assert!(diag.failures[0].status.contains("BitTorrent"));
    assert_eq!(diag.failures[0].retry, Some(diag.failures[0].at + 12));
    peer("sample".into(), addr, "TCP", None, None);
    let diag = &snapshot()["sample"];
    assert_eq!(diag.peers.len(), 1);
    assert!(diag.peers.values().next().unwrap().retry.is_none());
    assert!(!serde_json::to_string(diag).unwrap().contains("192.0.2.1"));
    reset("sample");
}
pub fn anonymous(id: &str) -> serde_json::Value {
    let d = detail(id);
    serde_json::json!({"peers":d.failures,"trackers":d.errors.iter().map(|e|(e.at,e.status)).collect::<Vec<_>>()})
}

impl Runtime {
    pub fn status(&self) -> Vec<String> {
        self.mappings
            .iter()
            .map(|(name, c)| {
                let addr = *c.watch_external_address().borrow();
                match addr {
                    None => format!("{name} · mapeo sin confirmar"),
                    Some(a) if Some(a.port()) != self.port => {
                        format!("{name} · puerto externo {} distinto al anunciado", a.port())
                    }
                    Some(a) => format!("{name} · router confirmó el puerto {}", a.port()),
                }
            })
            .collect()
    }
    pub fn stop(&self) {
        for (_, c) in &self.mappings {
            c.deactivate()
        }
    }
}
fn adapters() -> Option<Vec<std::net::IpAddr>> {
    use network_interface::{NetworkInterface, NetworkInterfaceConfig};
    let mut ips = NetworkInterface::show()
        .ok()?
        .into_iter()
        .flat_map(|i| i.addr)
        .map(|a| a.ip())
        .filter(|a| !a.is_loopback())
        .collect::<Vec<_>>();
    ips.sort();
    Some(ips)
}
pub async fn observe(app: tauri::AppHandle) {
    use tauri::Manager;
    let mut last = None;
    loop {
        if let Ok(Some(current)) = tokio::task::spawn_blocking(adapters).await {
            let online = !current.is_empty();
            if last.as_ref().is_some_and(|v| v != &current) && online {
                let e = app.state::<crate::Engine>();
                let m = e.model.lock().await;
                for (_, c) in &m.actual.mappings {
                    c.procure_mapping()
                }
                let ids = m
                    .jobs
                    .iter()
                    .filter(|j| j.status == "Activa" && !j.checking && j.down == 0)
                    .map(|j| j.id.clone())
                    .collect::<Vec<_>>();
                drop(m);
                let mut monitors = e.monitors.lock().await;
                for id in ids {
                    if let Some(mon) = monitors.get_mut(&id) {
                        mon.record("Cambio de red detectado");
                        mon.manual = true;
                    }
                }
            }
            last = Some(current);
        }
        tokio::time::sleep(std::time::Duration::from_secs(10)).await;
    }
}
