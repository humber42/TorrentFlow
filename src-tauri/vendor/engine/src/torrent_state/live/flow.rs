// Added by TorrentFlow contributors, 2026. SPDX-License-Identifier: Apache-2.0
//! TorrentFlow extensions. Never hold a torrent guard while locking the peer table.
use super::*;
use std::sync::OnceLock;
static BUDGET: OnceLock<(
    Arc<Semaphore>,
    tokio::sync::Mutex<tokio::time::Instant>,
    Duration,
)> = OnceLock::new();

pub fn configure(total: usize, per_second: u32) {
    let _ = BUDGET.set((
        Arc::new(Semaphore::new(total)),
        tokio::sync::Mutex::new(tokio::time::Instant::now()),
        Duration::from_secs_f64(1. / per_second.max(1) as f64),
    ));
}
pub(super) fn incoming() -> Result<Option<OwnedSemaphorePermit>, ()> {
    BUDGET
        .get()
        .map(|b| b.0.clone().try_acquire_owned().map_err(|_| ()))
        .transpose()
}
pub(super) async fn outgoing() -> Option<OwnedSemaphorePermit> {
    let (pool, clock, step) = BUDGET.get()?;
    let permit = pool.clone().acquire_owned().await.ok()?;
    let mut next = clock.lock().await;
    tokio::time::sleep_until(*next).await;
    *next = tokio::time::Instant::now() + *step;
    Some(permit)
}
#[derive(serde::Serialize, Default)]
pub struct FlowPeer {
    pub tcp: bool,
    pub ipv6: bool,
    pub incoming: bool,
    pub seed: bool,
    pub choked: bool,
    pub interested: bool,
    pub wants: bool,
    pub useful: Option<bool>,
    pub pending: usize,
    pub requested: u64,
    pub blocks: u32,
    pub received: u64,
    pub sent: u64,
    pub verified: u32,
    pub rejected: u32,
}
impl TorrentStateLive {
    pub fn flow_map(&self) -> Vec<u8> {
        let g = self.lock_read("flow_map");
        let Ok(pt) = g.get_pieces() else {
            return vec![];
        };
        self.lengths
            .iter_piece_infos()
            .map(|i| {
                let p = i.piece_index;
                if !pt.chunks().get_selected_pieces()[p.get_usize()] {
                    0
                } else if pt.chunks().is_piece_have(p) {
                    3
                } else if pt.is_inflight(p) {
                    2
                } else {
                    1
                }
            })
            .collect()
    }
    pub fn flow_peers(&self, pieces: &[u8]) -> Vec<(SocketAddr, FlowPeer)> {
        let needed: Vec<_> = pieces
            .iter()
            .enumerate()
            .filter_map(|(i, &x)| matches!(x, 1 | 2).then_some(i))
            .collect();
        self.peers
            .states
            .iter()
            .filter_map(|slot| {
                let live = slot.get_live()?;
                let c = &slot.stats.counters;
                let useful = if live.bitfield.is_empty() || needed.is_empty() {
                    None
                } else {
                    Some(
                        live.seeder
                            || needed
                                .iter()
                                .any(|&i| live.bitfield.get(i).is_some_and(|b| *b)),
                    )
                };
                Some((
                    *slot.key(),
                    FlowPeer {
                        tcp: matches!(live.connection_kind, ConnectionKind::Tcp),
                        ipv6: slot.key().is_ipv6(),
                        incoming: c.flow_incoming.load(Ordering::Relaxed),
                        seed: live.seeder,
                        choked: !c.flow_open.load(Ordering::Relaxed),
                        interested: c.flow_interest.load(Ordering::Relaxed),
                        wants: live.peer_interested,
                        useful,
                        pending: live.requested_inflight_count(),
                        requested: c.flow_requested.load(Ordering::Relaxed),
                        blocks: c.fetched_chunks.load(Ordering::Relaxed),
                        received: c.fetched_bytes.load(Ordering::Relaxed),
                        sent: c.uploaded_bytes.load(Ordering::Relaxed),
                        verified: c.downloaded_and_checked_pieces.load(Ordering::Relaxed),
                        rejected: c.flow_bad.load(Ordering::Relaxed),
                    },
                ))
            })
            .collect()
    }
    pub fn flow_wake(&self) {
        self.new_pieces_notify.notify_waiters();
    }
    pub fn flow_candidate(&self, addr: SocketAddr) -> bool {
        self.add_peer_if_not_seen(addr).unwrap_or(false)
    }
    pub fn flow_retire(&self, addr: SocketAddr, bytes: u64) -> bool {
        self.peers
            .with_peer(addr, |peer| {
                if peer.stats.counters.fetched_bytes.load(Ordering::Relaxed) != bytes {
                    return false;
                }
                peer.get_live().is_some_and(|p| {
                    !p.seeder
                        && p.tx
                            .send(WriterRequest::Disconnect(Err(anyhow::anyhow!(
                                "Inactive peer"
                            ))))
                            .is_ok()
                })
            })
            .unwrap_or(false)
    }
    pub(super) fn pick_candidate(
        &self,
        queue: &mut std::collections::VecDeque<SocketAddr>,
        round: u32,
    ) -> SocketAddr {
        // Keep FIFO for at least 15% of starts, even with many previously productive peers.
        if round % 20 < 3 || queue.len() == 1 {
            return queue.pop_front().unwrap();
        }
        let mut best = 0;
        let mut high = i64::MIN;
        for (i, a) in queue.iter().take(32).enumerate() {
            let score = self
                .peers
                .with_peer(*a, |p| {
                    let c = &p.stats.counters;
                    let get = |x: &std::sync::atomic::AtomicU32| x.load(Ordering::Relaxed) as i64;
                    get(&c.downloaded_and_checked_pieces).min(50) * 4
                        + get(&c.fetched_chunks).min(20)
                        - get(&c.errors) * 3
                        - get(&c.flow_bad) * 30
                        - (c.total_time_connecting_ms.load(Ordering::Relaxed) / 1000).min(60) as i64
                })
                .unwrap_or(0);
            if score > high {
                high = score;
                best = i;
            }
        }
        queue.remove(best).unwrap()
    }
}
