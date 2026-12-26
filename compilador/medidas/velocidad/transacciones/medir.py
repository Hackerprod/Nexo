#!/usr/bin/env python3
"""medir_app.py EXE DATOS CONSULTAS HILOS [batch|http] [CLIENTES] : una vuelta. Segundos hasta estar listo, de consultas y en total, memoria y resumen de la salida."""
import http.client,hashlib,json,os,socket,subprocess,sys,threading,time
exe,data,queries,n=sys.argv[1:5];kind=sys.argv[5] if len(sys.argv)>5 else 'batch';clients=int(sys.argv[6]) if len(sys.argv)>6 else 16
t0=time.perf_counter()
def rss(pid):
    try:
        for l in open(f'/proc/{pid}/status'):
            if l.startswith('VmHWM'): return int(l.split()[1])/2**20
    except OSError: return 0
if kind=='batch':
    p=subprocess.Popen([exe,'batch','--data',data,'--queries',queries,'--threads',n],stdout=subprocess.PIPE)
    first=p.stdout.readline();ready=time.perf_counter()-t0;h=hashlib.sha256();rows=0
    for l in p.stdout:h.update(l);rows+=1
    q=time.perf_counter()-t0-ready;_,s,ru=os.wait4(p.pid,0);wall=time.perf_counter()-t0
    print(json.dumps(dict(kind=kind,hilos=int(n),exe=os.path.basename(exe),listo=round(ready,3),consultas=round(q,3),total=round(wall,3),GiB=round(ru.ru_maxrss/2**20,3),cpu=round(ru.ru_utime+ru.ru_stime,2),filas=rows,salida=h.hexdigest()[:16],estado=s)))
else:
    s=socket.socket();s.bind(('127.0.0.1',0));port=s.getsockname()[1];s.close()
    p=subprocess.Popen([exe,'serve','--data',data,'--threads',n,'--port',str(port)],stdout=subprocess.PIPE)
    while True:
        try:
            c=http.client.HTTPConnection('127.0.0.1',port,timeout=60);c.request('GET','/health');r=c.getresponse();r.read();c.close();break
        except OSError:
            if p.poll() is not None:sys.exit('no arranca')
            time.sleep(.02)
    ready=time.perf_counter()-t0
    def load(path):
        qs=open(path,'rb').read().split(b'\n')[:-1];out=[None]*len(qs);lat=[0]*len(qs);it=iter(range(len(qs)));lock=threading.Lock()
        def go():
            while True:
                with lock:i=next(it,None)
                if i is None:return
                t=time.perf_counter();c=socket.create_connection(('127.0.0.1',port),timeout=120)
                c.sendall(b'POST /query HTTP/1.1\r\nHost: a\r\nContent-Type: application/json\r\nContent-Length: %d\r\nConnection: close\r\n\r\n'%len(qs[i])+qs[i])
                b=[]
                while True:
                    d=c.recv(1<<20)
                    if not d:break
                    b.append(d)
                c.close();lat[i]=time.perf_counter()-t;out[i]=b''.join(b).split(b'\r\n\r\n',1)[1]
        T=[threading.Thread(target=go) for _ in range(clients)];t=time.perf_counter()
        for x in T:x.start()
        for x in T:x.join()
        return time.perf_counter()-t,lat,hashlib.sha256(b'\n'.join(out)+b'\n').hexdigest()[:16]
    load(queries.replace('http','warmup'))
    w,lat,h=load(queries);lat.sort();mem=rss(p.pid);p.terminate();p.wait()
    print(json.dumps(dict(kind=kind,hilos=int(n),clientes=clients,exe=os.path.basename(exe),listo=round(ready,3),por_segundo=round(len(lat)/w,1),p50=round(lat[len(lat)//2]*1000,2),p95=round(lat[int(len(lat)*.95)]*1000,2),p99=round(lat[int(len(lat)*.99)]*1000,2),GiB=round(mem,3),salida=h)))
