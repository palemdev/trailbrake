#!/usr/bin/python3 -I
"""Makes S2 larger in a clone of HEAD, to see how proofs scale, and times the build.

    scale.py whole N    N copies of every crate, all called by one program
    scale.py crate N    s2_powertrain with N copies of its modules

`whole` also times an edited body and a new public function in the lowest crate of one copy."""
import os,re,shutil,subprocess,sys,time
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import planted
E=str(planted.CLONE); P=E+"/spikes/big"; SALT=str(int(time.time())%9000)
L=["s2_math","s2_tyre","s2_powertrain","s2_chassis","s2_sim","s2_data"]
def write(f,t):
    os.makedirs(os.path.dirname(f),exist_ok=True); open(f,"w").write(t)
def whole(n):
    for k in range(1,n+1):
        def ren(t,k=k): return re.sub(r"\b(s2_(?:math|tyre|powertrain|chassis|sim|data))\b",r"\1_%d"%k,t)
        for c in L+["s2_simlab"]:
            src=E+"/spikes/s2/"+c; dst=P+"/"+(c+"_%d"%k)
            for r,_,fs in os.walk(src+"/src"):
                for f in fs:
                    if f=="stock.rs": continue
                    t=ren(open(os.path.join(r,f)).read()); g=os.path.relpath(os.path.join(r,f),src)
                    if c=="s2_simlab":
                        if f=="main.rs": g="src/lib.rs"; t=t.replace("fn main() -> ExitCode","pub fn entry() -> ExitCode")
                    # each copy differs a little, so that nothing can be shared
                    t=t.replace("1e-12","1.%02d%se-12"%(k,SALT))
                    write(dst+"/"+g,t)
            deps=L if c=="s2_simlab" else [d for d in L if d!=c and '"//spikes/s2/%s"'%d in open(src+"/BUILD.bazel").read()]
            own='"//elementary", ' if '"//elementary"' in open(src+"/BUILD.bazel").read() else ""
            write(dst+"/BUILD.bazel",'load("@rattle//bazel:rules.bzl", "rattle_library")\n\nrattle_library(name = "%s_%d", deps = [%s"@rattle//library/std"])\n'%(c,k,own+"".join('"//spikes/big/%s_%d", '%(d,k) for d in deps)))
    write(P+"/top/src/main.rs","fn main() {\n"+"".join("    let _ = s2_simlab_%d::entry();\n"%k for k in range(1,n+1))+"}\n")
    write(P+"/top/BUILD.bazel",'load("@rattle//bazel:rules.bzl", "rattle_binary")\n\nrattle_binary(name = "top", o3 = True, deps = [%s"@rattle//library/std"])\n'%"".join('"//spikes/big/s2_simlab_%d", '%k for k in range(1,n+1)))
def crate(n):
    src=E+"/spikes/s2/s2_powertrain/src"
    for k in range(2,n+1):
        for r,_,fs in os.walk(src):
            for f in fs:
                g=os.path.relpath(os.path.join(r,f),src)
                if g=="all.rs" or g.startswith("all/"):
                    t=open(os.path.join(r,f)).read().replace("SWEEPS: usize = 20","SWEEPS: usize = %d"%(20+k))
                    write(P+"/tmp/"+re.sub("^all","all%d"%k,g),t)
    if n>1:
        for x in os.listdir(P+"/tmp"): shutil.move(P+"/tmp/"+x,src+"/"+x)
        shutil.rmtree(P)
    open(src+"/lib.rt","a").write("".join("pub mod all%d;\n"%k for k in range(2,n+1)))
def build(what,target):
    watch=subprocess.Popen([sys.executable,"-I",str(planted.HERE/"memory.py")],stdout=subprocess.PIPE,text=True)
    start=time.time(); done=subprocess.run([E+"/tools/rbuild","build",target],cwd=E,text=True,capture_output=True)
    wall=time.time()-start; watch.terminate(); seen=watch.communicate()[0].splitlines()
    print("%-10s exit %d  %.1f s"%(what,done.returncode,wall)); print(done.stderr[-1500:] if done.returncode else "",end="")
    steps=sorted((l for l in seen if "peak" in l),key=lambda l:-int(l.split("peak")[1].split()[0]))
    print("".join("    "+l+"\n" for l in steps[:3]),end="",flush=True)
if __name__=="__main__":
    kind,n=sys.argv[1],int(sys.argv[2]); planted.clone()
    if kind=="crate":
        crate(n); f=E+"/spikes/s2/s2_powertrain/src/all/friction.rs"; t=open(f).read(); open(f,"w").write(t.replace("SWEEPS: usize = 20","SWEEPS: usize = 2"+SALT)); build("all","//spikes/s2/s2_simlab")
    else:
        whole(n); build("all","//spikes/big/top"); f=P+"/s2_math_1/src/all.rs"
        t=open(f).read(); open(f,"w").write(t.replace("> 1e-9","> 1."+SALT+"e-9",1)); build("body","//spikes/big/top")
        open(f,"a").write("\npub fn spare_%s(x: f64) -> f64 { x }\n"%SALT); build("signature","//spikes/big/top")
