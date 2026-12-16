#![cfg(test)]
use librqbit::{AddTorrent, AddTorrentOptions, Session};
use std::{fs, time::Duration};
#[tokio::test]
async fn local_download() -> anyhow::Result<()> {
    for utp in [false, true] {
        transfer(utp).await?;
    }
    Ok(())
}
async fn transfer(utp: bool) -> anyhow::Result<()> {
    let mode = if utp {
        librqbit::ListenerMode::UtpOnly
    } else {
        librqbit::ListenerMode::TcpOnly
    };
    let listen = |port| {
        Some(librqbit::ListenerOptions {
            listen_addr: ([127, 0, 0, 1], port).into(),
            mode,
            ipv4_only: true,
            ..Default::default()
        })
    };
    use librqbit::{create_torrent, SessionOptions};
    let root = std::env::temp_dir().join(format!("torrentflow-test-{utp}-{}", std::process::id()));
    let dest = root.join("out");
    fs::create_dir_all(&dest)?;
    let file = root.join("sample.bin");
    let data = (0..4194304).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    fs::write(&file, &data)?;
    let torrent = create_torrent(
        &file,
        Default::default(),
        &librqbit::spawn_utils::BlockingSpawner::new(1),
    )
    .await?;
    let port = std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port();
    let seed = Session::new_with_opts(
        root.clone(),
        SessionOptions {
            dht: None,
            disable_local_service_discovery: true,
            listen: listen(port),
            ..Default::default()
        },
    )
    .await?;
    let client = Session::new_with_opts(
        dest.clone(),
        SessionOptions {
            listen: listen(0),
            connect: Some(librqbit::ConnectionOptions {
                enable_tcp: !utp,
                ..Default::default()
            }),
            dht: None,
            disable_local_service_discovery: true,
            ..Default::default()
        },
    )
    .await?;
    let h = seed
        .add_torrent(
            AddTorrent::from_bytes(torrent.as_bytes()?),
            Some(AddTorrentOptions {
                overwrite: true,
                ..Default::default()
            }),
        )
        .await?
        .into_handle()
        .unwrap();
    h.wait_until_initialized().await?;
    let source = if utp {
        AddTorrent::from_bytes(torrent.as_bytes()?)
    } else {
        AddTorrent::from_url(format!("magnet:?xt=urn:btih:{}", h.info_hash().as_string()))
    };
    client
        .ratelimits
        .set_download_bps(std::num::NonZeroU32::new(524288));
    let get = client
        .add_torrent(
            source,
            Some(AddTorrentOptions {
                initial_peers: Some(vec![([127, 0, 0, 1], port).into()]),
                ..Default::default()
            }),
        )
        .await?
        .into_handle()
        .unwrap();
    get.wait_until_initialized().await?;
    tokio::time::timeout(Duration::from_secs(15), async {
        while get.stats().progress_bytes == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await?;
    let partial = get.stats().progress_bytes;
    assert!(partial < data.len() as u64);
    let live = get.live().unwrap();
    let map = live.flow_map();
    assert!(map.contains(&3));
    assert!(live
        .flow_peers(&map)
        .iter()
        .any(|(_, p)| p.tcp != utp && p.received > 0 && p.requested > 0));
    drop(live);
    client.pause(&get).await?;
    assert!(get.is_paused());
    let paused = get.stats().progress_bytes;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(paused, get.stats().progress_bytes);
    client.ratelimits.set_download_bps(None);
    client.unpause(&get).await?;
    assert!(get.stats().progress_bytes >= partial);
    tokio::time::timeout(Duration::from_secs(25), get.wait_until_completed()).await??;
    assert!(
        get.stats()
            .live
            .unwrap()
            .snapshot
            .downloaded_and_checked_bytes
            > 0
    );
    assert_eq!(fs::read(dest.join("sample.bin"))?, data);
    client.delete(get.id().into(), false).await?;
    drop(get);
    // Deliberately invalidate a previously verified piece, then reopen the partial on disk.
    let path = dest.join("sample.bin");
    let mut damaged = data.clone();
    damaged[10] ^= 255;
    fs::write(&path, damaged)?;
    let retry = client
        .add_torrent(
            AddTorrent::from_bytes(torrent.as_bytes()?),
            Some(AddTorrentOptions {
                overwrite: true,
                initial_peers: Some(vec![([127, 0, 0, 1], port).into()]),
                ..Default::default()
            }),
        )
        .await?
        .into_handle()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(25), retry.wait_until_completed()).await??;
    assert_eq!(fs::read(&path)?, data);
    client.delete(retry.id().into(), false).await?;
    seed.delete(h.id().into(), false).await?;
    fs::remove_file(path)?;
    fs::remove_file(file)?;
    fs::remove_dir(dest)?;
    fs::remove_dir(root)?;
    Ok(())
}
