#!/usr/bin/python3 -I
"""Times a rebuild of S2 with its verdict after each kind of edit, in a clone of HEAD.

    recheck.py ROUNDS [CASE]...

Each edit is new in every run, so that Bazel's cache can't answer it."""
import os, re, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import planted
from planted import sub
# A number that no earlier run has used, for each edit.
NUMBER = int(time.time()) % 9000
def n():
    global NUMBER
    NUMBER += 1
    return NUMBER
def files(): return subprocess.run("grep -rlE 'fn|::' --include=*.rs .",shell=True,capture_output=True,text=True).stdout.split()
def everywhere(rx,to,skip=()):
    for f in files():
        t=open(f).read(); u=re.sub(rx,to,t)
        if u!=t: open(f,"w").write(u)
def math_body(k): sub("s2_math/src/all.rs","> 1e-12","> 1e-12 * %d.0"%k)
def math_sig(k):
    everywhere(r"divide_or\((?!a: )","divide_or([1u8; %d], "%k); sub("s2_math/src/all.rs","divide_or(a: f64","divide_or(_spare: [u8; %d], a: f64"%k)
def math_new(k): open("s2_math/src/all.rs","a").write("\npub fn spare_%d(x: f64) -> f64 { x * %d.0 }\n"%(k,k))
def chassis_body(k): sub("s2_chassis/src/all/suspension.rs","    rate * speed","    rate * speed * 1.0%04d"%k)
def chassis_sig(k):
    everywhere(r"wheel_centres\((?!params: )","wheel_centres([1u8; %d], "%k); sub("s2_chassis/src/all.rs","fn wheel_centres(params: ","fn wheel_centres(_spare: [u8; %d], params: "%k) if "fn wheel_centres(params: " in open("s2_chassis/src/all.rs").read() else everywhere(r"fn wheel_centres\(params: ","fn wheel_centres(_spare: [u8; %d], params: "%k)
def sim_body(k): sub("s2_sim/src/all/compose.rs","    -tyre.forward * contact.rolling_radius","    -tyre.forward * contact.rolling_radius * 1.0%04d"%k)
def sim_new(k): open("s2_sim/src/all.rs","a").write("\npub fn spare_%d(car: &Car) -> f64 { car.chassis.steering_lock * %d.0 }\n"%(k,k))
def top_body(k): sub("s2_simlab/src/replay.rs","BATCH: usize = 20","BATCH: usize = %d"%(21+k%1000))
def everything(k):
    for f in (math_body,chassis_body,sim_body,top_body): f(k)
    sub("s2_tyre/src/all/slip.rs","RELEASE_SPEED: f64 = 5.0","RELEASE_SPEED: f64 = 5.0%04d"%k)
    sub("s2_powertrain/src/all/friction.rs","SWEEPS: usize = 20","SWEEPS: usize = %d"%(20+k))
    sub("s2_math/src/all.rs","> 1e-9","> 1.0%04de-9"%k)
CASES=[math_body,math_sig,math_new,chassis_body,chassis_sig,sim_body,sim_new,top_body,everything]
if __name__=="__main__":
    planted.clone()
    want=sys.argv[2:]
    for r in range(int(sys.argv[1])):
        for c in CASES:
            if want and c.__name__ not in want: continue
            planted.reset(); c(n())
            w=subprocess.Popen([sys.executable,"-I",str(planted.HERE / "memory.py")],stdout=subprocess.PIPE,text=True)
            t=time.time(); p=subprocess.run([str(planted.CLONE / "tools/rbuild"),"build","//spikes/s2/s2_simlab"],capture_output=True,text=True,cwd=planted.CLONE); d=time.time()-t
            w.terminate(); m=w.communicate()[0]
            log=open(os.path.expanduser("~/.cache/trailbrake/log.tsv")).readlines()[-1].split("\t")
            steps=re.findall(r"tree(\d) +(\S+) +(\S+) +peak +(\d+) MB +seen ([\d.]+)",m); mine=[s for s in steps if s[0]==log[1]]
            proofs=[s for s in mine if s[1] in("contracts","theorem","typing","verdict")]
            big=max(proofs,key=lambda s:int(s[3])) if proofs else None; slow=max(proofs,key=lambda s:float(s[4])) if proofs else None
            print("%-13s exit %d  wall %5.1f s  bazel %s s  waited %s  tree peak %s MB  steps %d  biggest %s  slowest %s  others %d  load %s"%(c.__name__,p.returncode,d,log[3],log[2],log[4],len(proofs),big and "%s %s %s MB"%big[1:4],slow and "%s %s %s s"%(slow[1],slow[2],slow[4]),len(steps)-len(mine),open("/proc/loadavg").read().split()[0]),flush=True)
            if p.returncode: print(p.stderr[-1500:])
    planted.reset()
