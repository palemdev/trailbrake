#!/usr/bin/python3 -I
"""Prints the peak memory and the time of each rattle process in the build trees, once it is terminated.

It looks every 10 ms, so it misses shorter processes."""
import os,sys,time,glob,signal
base="/sys/fs/cgroup/user.slice/user-%d.slice/user@%d.service/trailbrake.slice"%(os.getuid(),os.getuid())
seen={}; groups=[]; last=0; stop=[False]
signal.signal(signal.SIGTERM,lambda *a:stop.__setitem__(0,True))
mx={}
while not stop[0]:
    now=time.time()
    if now-last>0.5:
        groups=[p for p in glob.glob(base+"/trailbrake-tree*.slice/**/cgroup.procs",recursive=True)]; last=now
    tot={}
    for g in groups:
        try: pids=open(g).read().split()
        except OSError: continue
        tree=g.split("trailbrake-tree")[1][0]
        for p in pids:
            try:
                st=open("/proc/%s/status"%p).read()
                if not st.startswith("Name:\trattle\n"): continue
                hw=int(st.split("VmHWM:")[1].split()[0]); rs=int(st.split("VmRSS:")[1].split()[0])
                if (tree,p) not in seen:
                    w=open("/proc/%s/cmdline"%p,'rb').read().split(b"\0")
                    n=w[w.index(b"--crate-name")+1].decode() if b"--crate-name" in w else "?"
                    t="+tests" if b"--tests" in w else ""
                    seen[(tree,p)]=[w[1].decode(),n+t,hw,now,now]
                e=seen[(tree,p)]; e[2]=max(e[2],hw); e[4]=now
                tot[tree]=tot.get(tree,0)+rs
            except (OSError,IndexError,ValueError): pass
    for t,v in tot.items(): mx[t]=max(mx.get(t,0),v)
    time.sleep(0.01)
for (t,p),e in sorted(seen.items(),key=lambda x:x[1][3]): print("tree%s %-9s %-22s peak %5d MB  seen %.2f s"%(t,e[0],e[1],e[2]//1000,e[4]-e[3]))
for t,v in mx.items(): print("tree%s all rattle processes at once: %d MB"%(t,v//1000))
