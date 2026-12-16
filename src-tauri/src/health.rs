use crate::{network, Job};
use futures::StreamExt;
use librqbit::{ManagedTorrent, Session};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Default, Serialize)]
pub struct Summary {
    pub phase: String,
    pub idle: u64,
    pub received: u64,
    pub verified: u64,
    pub useful: usize,
    pub productive: usize,
    pub pending: usize,
    pub blocked: usize,
    pub eta: Option<u64>,
    pub warning: String,
    pub announced: Option<u64>,
}
#[derive(Default)]
pub struct Monitor {
    last: Option<Instant>,
    tick: Option<Instant>,
    last_search: Option<Instant>,
    stage: u8,
    restarts: VecDeque<Instant>,
    previous: HashMap<String, (u64, u64, Instant)>,
    pub samples: VecDeque<(u64, u64, u64)>,
    pub events: VecDeque<(u64, String)>,
    pub rows: Vec<Value>,
    pub pieces: Vec<u8>,
    pub summary: Summary,
    pub manual: bool,
    avg: f64,
}
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn stage(idle: u64) -> u8 {
    match idle {
        0..=29 => 0,
        30..=59 => 1,
        60..=119 => 2,
        120..=179 => 3,
        180..=299 => 4,
        _ => 5,
    }
}
fn phase(s: &Summary, connected: usize, connecting: usize, unknown: bool) -> &'static str {
    if s.idle < 4 && s.productive > 0 {
        return "Descargando";
    }
    if s.idle >= 120 {
        return "Estancada";
    }
    if connected == 0 {
        return if connecting > 0 {
            "Conectando"
        } else {
            "Buscando pares"
        };
    }
    if s.pending > 0 {
        return "Solicitando bloques";
    }
    if s.useful > 0 && s.blocked == s.useful {
        return "Esperando autorización";
    }
    if s.useful == 0 && !unknown {
        return "Sin piezas disponibles";
    }
    "Esperando datos"
}
impl Monitor {
    pub fn record(&mut self, msg: &str) {
        self.events.push_front((now(), msg.to_owned()));
        self.events.truncate(100);
    }
    pub fn reset(&mut self) {
        self.last = None;
        self.tick = None;
        self.stage = 0;
        self.manual = false;
        self.avg = 0.;
        self.previous.clear();
        self.rows.clear();
        self.summary = Summary::default();
    }
    pub fn sample(
        &mut self,
        session: &Arc<Session>,
        h: &Arc<ManagedTorrent>,
        j: &Job,
        received: u64,
        verified: u64,
        connecting: usize,
        limited: bool,
    ) -> bool {
        let Some(live) = h.live() else { return false };
        let t = Instant::now();
        let elapsed = self
            .tick
            .replace(t)
            .map(|p| t.duration_since(p).as_secs_f64())
            .unwrap_or(1.)
            .max(0.1);
        if elapsed > 15. {
            self.last = Some(t);
            self.stage = 0;
            self.record("Sesión reactivada");
            self.manual = true
        }
        self.pieces = live.flow_map();
        let mut s = Summary {
            received,
            verified,
            announced: network::seeds(&j.id),
            ..Default::default()
        };
        let mut next = HashMap::new();
        let mut unknown = false;
        let mut rotate = None;
        self.rows.clear();
        for (addr, p) in live.flow_peers(&self.pieces) {
            let label = network::label(&j.id, addr);
            let (prev, up, stamp) = self.previous.get(&label).copied().unwrap_or((0, 0, t));
            let delta = p.received.saturating_sub(prev);
            let last = if delta > 0 { t } else { stamp };
            let age = t.duration_since(last).as_secs();
            if delta > 0 {
                s.productive += 1;
            }
            if p.useful == Some(true) {
                s.useful += 1;
                s.blocked += usize::from(p.choked)
            }
            if p.useful.is_none() {
                unknown = true
            }
            if age >= 180 && p.useful == Some(false) && !p.seed && p.pending == 0 && !p.wants {
                rotate = Some((addr, p.received));
            }
            s.pending += p.pending;
            self.rows.push(json!({"label":label,"flow":p,"age":age,"down":(delta as f64/elapsed) as u64,"up":(p.sent.saturating_sub(up) as f64/elapsed) as u64}));
            next.insert(label, (p.received, p.sent, last));
        }
        self.previous = next;
        let progress = received > self.summary.received || verified > self.summary.verified;
        if progress || (limited && j.down > 0) || received < self.summary.received {
            if self.stage >= 2 && progress {
                self.record("Transferencia reanudada")
            }
            self.last = Some(t);
            self.stage = 0;
        }
        s.idle = t.duration_since(*self.last.get_or_insert(t)).as_secs();
        s.phase = phase(&s, j.peers, connecting, unknown).into();
        if progress && s.productive == 0 {
            s.phase = if received > self.summary.received {
                "Descargando"
            } else {
                "Verificando piezas"
            }
            .into()
        }
        if limited && j.down > 0 {
            s.phase = "Descargando".into()
        }
        self.avg = self.avg * 0.8 + j.down as f64 * 0.2;
        let remaining: u64 = j
            .selected
            .iter()
            .map(|&i| j.files[i].size.saturating_sub(j.files[i].done))
            .sum();
        if self.avg > 1. && s.idle < 10 && j.down > 0 {
            s.eta = Some((remaining as f64 / self.avg).ceil() as u64)
        }
        self.samples.push_back((now(), j.down, j.up));
        if self.samples.len() > 1800 {
            self.samples.pop_front();
        }
        let step = stage(s.idle);
        if step >= 1 {
            s.warning = format!("{} s sin bloques nuevos", s.idle)
        }
        if step >= 2 {
            s.warning.push_str(if j.peers == 0 {
                " · Sin pares conectados"
            } else if s.blocked > 0 && s.blocked == s.useful {
                " · Fuentes útiles en espera"
            } else if s.pending > 0 {
                " · Peticiones sin respuesta"
            } else {
                " · Sin bloques disponibles"
            })
        }
        if self.summary.phase != s.phase {
            self.record(&s.phase)
        }
        let manual = std::mem::take(&mut self.manual);
        let mut restart = false;
        if step > self.stage || manual {
            self.stage = step;
            if step == 1 || step == 2 {
                self.record(&s.warning)
            }
            if step >= 3 || manual {
                live.flow_wake();
                if !live.info().info().private
                    && self
                        .last_search
                        .is_none_or(|x| x.elapsed().as_secs() >= 120)
                {
                    if let Some(dht) = session.get_dht() {
                        let mut stream = dht.get_peers(h.info_hash(), None);
                        let weak = Arc::downgrade(&live);
                        tokio::spawn(async move {
                            let _ = tokio::time::timeout(Duration::from_secs(30), async move {
                                while let Some(a) = stream.next().await {
                                    let Some(l) = weak.upgrade() else { break };
                                    l.flow_candidate(a);
                                }
                            })
                            .await;
                        });
                        self.last_search = Some(t);
                        self.record("Búsqueda adicional por DHT");
                    }
                }
                if manual {
                    self.record("Comprobación manual de pares y solicitudes")
                }
            }
            if step >= 4 && !limited {
                if let Some((addr, n)) = rotate {
                    if live.flow_retire(addr, n) {
                        self.record("Rotación de un par sin piezas útiles")
                    }
                }
            }
            self.restarts.retain(|x| x.elapsed().as_secs() < 3600);
            if step == 5 && j.peers == 0 && connecting == 0 && self.restarts.len() < 2 && !limited {
                self.restarts.push_back(t);
                restart = true;
                self.last = Some(t);
                self.stage = 0;
                self.record("Reinicio de búsqueda sin conexiones activas");
            }
            if restart || manual {
                s.phase = "Recuperando conexión".into()
            }
        }
        self.summary = s;
        restart
    }
}
#[test]
fn thresholds() {
    assert_eq!(
        [0, 29, 30, 60, 120, 180, 300].map(stage),
        [0, 0, 1, 2, 3, 4, 5]
    )
}
#[test]
fn blocked_is_not_missing() {
    let mut s = Summary {
        useful: 1,
        blocked: 1,
        ..Default::default()
    };
    assert_eq!(phase(&s, 1, 0, false), "Esperando autorización");
    s.blocked = 0;
    s.pending = 1;
    assert_eq!(phase(&s, 1, 0, false), "Solicitando bloques");
    s.idle = 120;
    assert_eq!(phase(&s, 1, 0, false), "Estancada");
}
