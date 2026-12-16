"""Windows-only isolated engine comparison. Uses the native libtorrent Python bindings."""
import libtorrent as lt
from pathlib import Path
import hashlib,time,sys,tempfile,subprocess,json,statistics,os
ROOT=Path.cwd()
RUST=ROOT/'src-tauri/target/release/examples/bench.exe'
def session(proto):
    return lt.session(dict(enable_upnp=False,enable_natpmp=False,enable_dht=False,enable_lsd=False,
        listen_interfaces='127.0.0.1:0',enable_incoming_tcp=proto=='tcp',enable_outgoing_tcp=proto=='tcp',
        enable_incoming_utp=proto=='utp',enable_outgoing_utp=proto=='utp',allow_multiple_connections_per_ip=True))
def add(s,path,folder):
    p=lt.add_torrent_params()
    p.ti=lt.torrent_info(str(path))
    p.save_path=str(folder)
    p.flags&=~(lt.torrent_flags.auto_managed|lt.torrent_flags.paused)
    return s.add_torrent(p)
def client(path,dest,proto,port):
    s=session(proto)
    t=time.monotonic()
    h=add(s,path,dest)
    h.connect_peer(('127.0.0.1',int(port)))
    peer=block=piece=None
    while True:
        st=h.status()
        ms=int((time.monotonic()-t)*1000)
        if ms>60000:raise TimeoutError('timeout')
        if st.num_peers:peer=peer or ms
        if st.total_payload_download:block=block or ms
        if st.total_done:piece=piece or ms
        if st.is_seeding:
            print(peer or ms,block or ms,piece or ms,ms,sep=',')
            return
        time.sleep(.005)
def run():
    out=[]
    with tempfile.TemporaryDirectory(prefix='flow-lab-',ignore_cleanup_errors=True) as temp:
        root=Path(temp)
        source=root/'sample.bin'
        source.write_bytes(os.urandom(16*1024*1024))
        expected=hashlib.sha256(source.read_bytes()).digest()
        fs=lt.file_storage()
        lt.add_files(fs,str(source))
        ct=lt.create_torrent(fs,262144,lt.create_torrent.v1_only)
        lt.set_piece_hashes(ct,str(root))
        torrent=root/'test.torrent'
        torrent.write_bytes(lt.bencode(ct.generate()))
        for proto in ['tcp','utp']:
            s=session(proto)
            h=add(s,torrent,root)
            for _ in range(300):
                if h.status().is_seeding and s.listen_port():break
                time.sleep(.05)
            assert h.status().is_seeding
            for i in range(5):
                for engine in (['rust','lt'] if i%2==0 else ['lt','rust']):
                    dest=root/(proto+str(i)+engine)
                    dest.mkdir()
                    cmd=[str(RUST)] if engine=='rust' else [sys.executable,__file__,'client']
                    proc=subprocess.run(cmd+[str(torrent),str(dest),proto,str(s.listen_port())],capture_output=True,text=True,timeout=75)
                    row=dict(proto=proto,round=i,engine=engine,success=False)
                    if proc.returncode==0:
                        first,block,piece,total=map(int,proc.stdout.strip().splitlines()[-1].split(','))
                        row.update(success=hashlib.sha256((dest/'sample.bin').read_bytes()).digest()==expected,first=first,block=block,piece=piece,total=total)
                    else: row['error']=proc.stderr[-180:]
                    print(row,flush=True)
                    out.append(row)
                    (ROOT/'lab/results.json').write_text(json.dumps(out,indent=2))
                    if i==1 and not any(x['success'] for x in out if x['proto']==proto and x['engine']==engine):raise RuntimeError('two consecutive failures')
            s.remove_torrent(h)
    for proto in ['tcp','utp']:
        for engine in ['lt','rust']:
            rows=[v['total'] for v in out if v['proto']==proto and v['engine']==engine and v['success']]
            print(proto,engine,len(rows),statistics.median(rows) if rows else None)
if __name__=='__main__':
    if len(sys.argv)>1:client(*sys.argv[2:])
    else:run()
