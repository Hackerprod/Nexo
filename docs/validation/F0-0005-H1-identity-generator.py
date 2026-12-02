import argparse, concurrent.futures, json, subprocess, tempfile, time
from pathlib import Path

OPS = ["+", "-", "*", "/", "%", "<", "<=", ">", ">=", "==", "!="]
LOGICAL = ["and", "or"]

def gen(i, right):
    if right:
        slot=i%10000
        op=OPS[slot%len(OPS)]
        place=(slot//len(OPS))%4
        logic=LOGICAL[(slot//(len(OPS)*4))%2]
        depth=(slot//(len(OPS)*4*2))%4
        lhs=1+(slot%19)
        direct_range=place==3 and slot%31<2
        if place==3 and op in ("<","<=",">",">=","==","!="):
            # Keep the for endpoint's own expression I64-producing. A nested
            # comparison already has a published range-context diagnostic on
            # base; its changed primary span is covered by the exact pair tests.
            op="+"
        t=f"t{i}"
        inner=f"{t} {logic} {t}"
        rhs="("*depth+inner+")"*depth
        if place==0:
            return f"fn Main(){{let {t}=true;let x{i}={lhs}{op}({rhs});}}"
        if place==1 or place==2:
            if op in ["+","-","*","/","%"]:
                pred=f"({lhs}{op}({rhs}))==-100000"
            else:
                pred=f"({lhs}{op}({rhs}))and false"
            kw="if" if place==1 else "while"
            body="{}" if kw=="if" else "{break;}"
            return f"fn Main(){{let {t}=true;{kw} {pred}{body}}}"
        if direct_range:
            rop="..<" if slot%2==0 else "..="
            return f"fn Main(){{let {t}=true;for i in 0{rop}({rhs}){{}}}}"
        return f"fn Main(){{let {t}=true;for i in 0..<({lhs}{op}({rhs})){{}}}}"
    slot=i%10000
    op=OPS[slot%len(OPS)]
    lhs=1+(slot%23); rhs=1+((slot*7)%23)
    t=f"t{i}"
    place=(slot//len(OPS))%5
    if place==0:
        return f"fn Main(){{let x{i}={lhs}{op}{rhs};}}"
    if place==1:
        return f"fn Main(){{let {t}=true;let x{i}=({t} and {t})+{lhs};}}"
    if place==2:
        return f"fn Main(){{let unused{i}=0;let x{i}=1+(not false);}}"
    if place==3:
        return f"fn Main(){{let {t}=true;if {t} and {t}{{}}}}"
    return f"fn Main(){{let x{i}=1{('..<','..=')[slot%2]}{rhs};}}"

def run(exe, source, root, n):
    with tempfile.TemporaryDirectory(prefix=f"src-{n}-",dir=root) as temp:
        td=Path(temp)
        (td/"case.n").write_text(source,encoding="utf-8",newline="\n")
        p=subprocess.run([str(exe),"check","case.n","--profile","f0-0005-b-v1","--format","json"],cwd=td,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=20)
        try: payload=json.loads(p.stdout)
        except Exception as e: raise RuntimeError(f"invalid JSON exe={exe} source={source!r} exit={p.returncode} stdout={p.stdout!r} stderr={p.stderr!r}") from e
        return p.returncode,payload,p.stderr

def expected_diagnostic(source, i):
    slot=i%10000
    op=OPS[slot%len(OPS)]
    place=(slot//len(OPS))%4
    direct_range=place==3 and slot%31<2
    if direct_range:
        op=None
    elif place==3 and op in ("<","<=",">",">=","==","!="):
        op="+"
    logical=f"t{i} {LOGICAL[(slot//(len(OPS)*4))%2]} t{i}"
    start=source.index(logical); end=start+len(logical)
    primary={"file":"case.n","start":start,"end":end}
    related=[]
    if op in ("<","<=",">",">=","==","!="):
        lhs=1+(slot%19)
        operator=source.index(f"{lhs}{op}(")
        related.append({"role":"expected_type","span":{"file":"case.n","start":operator,"end":operator+len(str(lhs))}})
    related.append({"role":"found_type","span":primary})
    return {
        "schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1",
        "code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch",
        "explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types",
        "message":"Invalid name, call or type in the proposed profile.","operation":"types.check",
        "primary_span":primary,"related_spans":related,"cause_chain":[],"feature_id":None,
        "unexpected_token":None,"expected_tokens":[],"expected_tokens_kind":None,"parser_context":None,
        "recognized_prefix":None,"repair":[],"data":{"expected_type":"I64","found_type":"Bool"}}

def validate_right(base,fixed,source,i):
    if base == fixed:
        return True,"unchanged"
    baseline={"schema_version":1,"profile_id":"f0-0005-b-v1","outcome":{"kind":"driver_error","reason":"internal_error"},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[]}
    if base[0]!=2 or base[1]!=baseline or base[2]!="":
        return False,"baseline was not internal_error"
    expected={"schema_version":1,"profile_id":"f0-0005-b-v1","outcome":{"kind":"rejected"},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[expected_diagnostic(source,i)]}
    if fixed[0]!=1 or fixed[1]!=expected or fixed[2]!="":
        return False,"fixed output not one rejection diagnostic"
    return True,"internal_error->NX-E0102(I64,Bool)"

def main():
    ap=argparse.ArgumentParser(); ap.add_argument("--base",required=True); ap.add_argument("--fixed",required=True); ap.add_argument("--out",required=True); ap.add_argument("--jobs",type=int,default=4)
    a=ap.parse_args(); base=Path(a.base).resolve(); fixed=Path(a.fixed).resolve(); out=Path(a.out).resolve(); out.mkdir(parents=True,exist_ok=True)
    root=out/"generated"; root.mkdir(exist_ok=True)
    jobs=[]
    for i in range(20000): jobs.append((i,False,gen(i,False)))
    for i in range(20000): jobs.append((20000+i,True,gen(i,True)))
    summary={"total":len(jobs),"unchanged":0,"right":0,"right_equal":0,"right_changed":0,"mismatches":[],"start":time.time()}
    def one(item):
        n,is_right,source=item
        b=run(base,source,root,n); f=run(fixed,source,root,n)
        if not is_right:
            good=(b[0]==f[0] and b[1]==f[1] and b[2]==f[2])
            return n,is_right,good,"outputs_equal" if good else "unexpected_difference",source,b,f
        good,why=validate_right(b,f,source,n-20000)
        return n,is_right,good,why,source,b,f
    with concurrent.futures.ThreadPoolExecutor(max_workers=a.jobs) as pool:
        for j,(n,is_right,good,why,source,b,f) in enumerate(pool.map(one,jobs),1):
            if good:
                if not is_right:
                    summary["unchanged"]+=1
                else:
                    summary["right"]+=1
                    summary["right_equal" if why=="unchanged" else "right_changed"]+=1
            else:
                summary["mismatches"].append({"n":n,"right":is_right,"why":why,"source":source,"base":{"exit":b[0],"stderr":b[2],"json":b[1]},"fixed":{"exit":f[0],"stderr":f[2],"json":f[1]}})
            if j%1000==0:
                print(f"completed={j}/{len(jobs)} unchanged={summary['unchanged']} right={summary['right']} mismatches={len(summary['mismatches'])}",flush=True)
    summary["elapsed_seconds"]=round(time.time()-summary.pop("start"),2)
    (out/"identity-40k.json").write_text(json.dumps(summary,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")
    print(json.dumps({k:v for k,v in summary.items() if k!="mismatches"},ensure_ascii=False))
    if summary["mismatches"]:
        print(json.dumps(summary["mismatches"][:5],indent=2,ensure_ascii=False))
        raise SystemExit(1)
if __name__=="__main__": main()
