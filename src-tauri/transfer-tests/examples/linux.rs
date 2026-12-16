use librqbit::{AddTorrent, AddTorrentOptions, Session, SessionOptions};
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    librqbit_tracker_comms::OBSERVER
        .set(|_, url, status, s, p, n| println!("{url} {status} {s:?} {p:?} {n}"))
        .unwrap();
    let path = std::env::args().nth(1).unwrap();
    let data = std::fs::read(&path)?;
    let dir = std::env::temp_dir().join(format!("flow-linux-{}", std::process::id()));
    std::fs::create_dir(&dir)?;
    let session = Session::new_with_opts(
        dir.clone(),
        SessionOptions {
            dht: Some(librqbit::DhtSessionConfig {
                persistence: None,
                ..Default::default()
            }),
            listen: Some(librqbit::ListenerOptions {
                mode: librqbit::ListenerMode::TcpAndUtp,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await?;
    let h = session
        .add_torrent(
            AddTorrent::from_bytes(data),
            Some(AddTorrentOptions::default()),
        )
        .await?
        .into_handle()
        .unwrap();
    h.wait_until_initialized().await?;
    for i in 1..=24 {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        let st = h.stats();
        println!(
            "{}s nodes {:?} verified {} peers {:?} error {:?}",
            5 * i,
            session.get_dht().map(|d| d.stats().routing_table_size),
            st.live
                .as_ref()
                .map_or(0, |l| l.snapshot.downloaded_and_checked_bytes),
            st.live.as_ref().map(|l| &l.snapshot.peer_stats),
            st.error
        );
        if st
            .live
            .as_ref()
            .map_or(0, |l| l.snapshot.downloaded_and_checked_bytes)
            > 0
        {
            break;
        }
    }
    let ok = h
        .stats()
        .live
        .map_or(0, |l| l.snapshot.downloaded_and_checked_bytes)
        > 0;
    session.delete(h.id().into(), true).await?;
    if !ok {
        anyhow::bail!("No verified pieces in 120s")
    }
    Ok(())
}
