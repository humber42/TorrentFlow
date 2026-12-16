"""Pruebas de interoperabilidad de libtorrent con datos locales sintéticos."""
import hashlib
import http.server
import os
from pathlib import Path
import tempfile
import threading
import time
import libtorrent as lt


def session():
    return lt.session(dict(
        enable_upnp=False, enable_natpmp=False, enable_dht=False, enable_lsd=False,
        listen_interfaces="127.0.0.1:0", outgoing_interfaces="127.0.0.1",
        enable_incoming_utp=False, enable_outgoing_utp=False,
        in_enc_policy=0, out_enc_policy=0, prefer_rc4=True, allowed_enc_level=2,
        allow_multiple_connections_per_ip=True, download_rate_limit=1048576))


def add(client, info, path):
    opts=lt.add_torrent_params()
    opts.ti=info
    opts.save_path=str(path)
    opts.flags &= ~(lt.torrent_flags.auto_managed | lt.torrent_flags.paused)
    return client.add_torrent(opts)


def wait(job):
    start=time.monotonic()
    encrypted=False
    while not job.status().is_seeding:
        if time.monotonic()-start>25:
            raise TimeoutError(str(job.status().errc.message()))
        encrypted |= any(p.flags & lt.peer_info.rc4_encrypted for p in job.get_peer_info())
        time.sleep(0.02)
    return encrypted


def verify(job,path,sample):
    job.flush_cache()
    for _ in range(100):
        if path.is_file() and path.read_bytes()==sample:
            return
        time.sleep(.05)
    raise AssertionError("Los bytes persistidos no coinciden")


def test(root):
    name='sample.bin'
    sample=os.urandom(4*1024*1024)
    (root/name).write_bytes(sample)
    files=lt.file_storage()
    lt.add_files(files,str(root/name))
    torrent=lt.create_torrent(files,262144,lt.create_torrent.v1_only)
    lt.set_piece_hashes(torrent,str(root))
    info=lt.torrent_info(torrent.generate())
    seed,client=session(),session()
    server_job=add(seed,info,root)
    wait(server_job)
    job=add(client,info,root/'encrypted')
    job.connect_peer(('127.0.0.1',seed.listen_port()))
    assert wait(job), 'No se observó cifrado en el par'
    verify(job,root/'encrypted'/name,sample)
    print("MSE/PE OK",hashlib.sha256(sample).hexdigest(),flush=True)
    requests=[]
    class LocalSeed(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path!='/sample.bin':
                self.send_error(404)
                return
            interval=self.headers.get("Range")
            start,end=0,len(sample)-1
            if interval:
                lo,hi=interval.removeprefix("bytes=").split("-")
                start,end=int(lo),int(hi or end)
            if not 0<=start<=end<len(sample):
                self.send_error(416)
                return
            self.send_response(206 if interval else 200)
            if interval:
                self.send_header('Content-Range',f'bytes {start}-{end}/{len(sample)}')
            self.send_header('Content-Length',str(end-start+1))
            self.end_headers()
            requests.append((start,end))
            self.wfile.write(sample[start:end+1])
        def log_message(self,*args):
            pass
    with http.server.ThreadingHTTPServer(('127.0.0.1',0),LocalSeed) as server:
        client.remove_torrent(job)
        seed.remove_torrent(server_job)
        threading.Thread(target=server.serve_forever,daemon=True).start()
        httpclient=session()
        try:
            web=add(httpclient,info,root/'web')
            web.add_url_seed(f'http://127.0.0.1:{server.server_port}/sample.bin')
            wait(web)
            print('WebSeed stats',requests,web.status().total_done,web.status().total_payload_download,web.url_seeds(),flush=True)
            assert requests
            verify(web,root/'web'/name,sample)
            print("WebSeed OK",len(requests),hashlib.sha256(sample).hexdigest(),flush=True)
        finally:
            server.shutdown()


if __name__=='__main__':
    with tempfile.TemporaryDirectory(prefix='flow-interop-',ignore_cleanup_errors=True) as folder:
        test(Path(folder))
