use librqbit::{
    AddTorrent, AddTorrentOptions, ConnectionOptions, ListenerMode, ListenerOptions, Session,
    SessionOptions,
};
use std::{
    env, fs,
    time::{Duration, Instant},
};
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<_> = env::args().collect();
    let data = fs::read(&args[1])?;
    let public = args[3] == "debian";
    let utp = args[3] == "utp";
    let addr = if public {
        None
    } else {
        Some(vec![([127, 0, 0, 1], args[4].parse::<u16>()?).into()])
    };
    let mut opts = SessionOptions {
        dht: None,
        disable_local_service_discovery: true,
        listen: Some(ListenerOptions {
            mode: if public {
                ListenerMode::TcpAndUtp
            } else if utp {
                ListenerMode::UtpOnly
            } else {
                ListenerMode::TcpOnly
            },
            ..Default::default()
        }),
        connect: Some(ConnectionOptions {
            enable_tcp: !utp,
            ..Default::default()
        }),
        ..Default::default()
    };
    if public {
        opts.dht = Some(librqbit::DhtSessionConfig {
            persistence: None,
            ..Default::default()
        });
    }
    let session = Session::new_with_opts(args[2].clone().into(), opts).await?;
    let start = Instant::now();
    let job = session
        .add_torrent(
            AddTorrent::from_bytes(data),
            Some(AddTorrentOptions {
                initial_peers: addr,
                overwrite: public && args.get(4).is_some_and(|a| a == "--resume"),
                ..Default::default()
            }),
        )
        .await?
        .into_handle()
        .unwrap();
    job.wait_until_initialized().await?;
    let mut peer = None;
    let mut block = None;
    let mut piece = None;
    let mut elapsed = 0;
    loop {
        let st = job.stats();
        let t = start.elapsed().as_millis();
        if let Some(err) = st.error {
            anyhow::bail!(err)
        }
        if let Some(l) = st.live {
            if l.snapshot.peer_stats.live > 0 {
                peer.get_or_insert(t);
            }
            if l.snapshot.fetched_bytes > 0 {
                block.get_or_insert(t);
            }
            if l.snapshot.downloaded_and_checked_bytes > 0 {
                piece.get_or_insert(t);
            }
            if public && t / 5000 > elapsed {
                elapsed = t / 5000;
                println!(
                    "{} ms {} bytes {} peers",
                    t, l.snapshot.downloaded_and_checked_bytes, l.snapshot.peer_stats.live
                );
            }
        }
        if st.finished {
            println!(
                "{},{},{},{}",
                peer.unwrap_or(t),
                block.unwrap_or(t),
                piece.unwrap_or(t),
                t
            );
            break;
        }
        if t > if public { 5400000 } else { 60000 } {
            anyhow::bail!("timeout")
        }
        tokio::time::sleep(Duration::from_millis(if public { 250 } else { 5 })).await;
    }
    session.delete(job.id().into(), false).await?;
    Ok(())
}
