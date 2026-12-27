import sys,re,collections
def load(p):
    fns=collections.defaultdict(list); errs=[]; out=[]; cur=None
    for l in open(p,encoding='utf8',errors='replace'):
        l=l.rstrip('\n')
        if l.startswith('fn '): cur=[l]; fns[l.split(' params=')[0]].append(cur)
        elif l.startswith('error '): errs.append(l); cur=None
        elif l.startswith('fuera '): out.append(l); cur=None
        elif cur is not None: cur.append(l.replace(' Bin.',' ',1) if ' Bin %' in l else l)
    return fns,errs,out
def compare(a,b,show=0):
    A,ea,fa=load(a);B,eb,_=load(b); same=diff=0; bad=[]
    for k in A:
        x=sorted('\n'.join(f) for f in A[k]); y=['\n'.join(f) for f in B.get(k,[])]
        for f in x:
            if f in y: y.remove(f); same+=1
            else: diff+=1; bad.append((k,f,y[0] if y else ''))
    miss=[k for k in B if len(B[k])>len(A.get(k,[]))]
    return same,diff,bad,miss,ea,eb,fa
if __name__=='__main__':
    s,d,bad,miss,ea,eb,fa=compare(sys.argv[1],sys.argv[2]); print('iguales',s,'distintas',d,'faltan',len(miss),'errores',sorted(set(ea))==sorted(set(eb)),len(set(ea)),len(set(eb)),'fuera',len(fa))
    n=int(sys.argv[3]) if len(sys.argv)>3 else 3
    for k,f,g in bad[:n]:
        print('==',k); F=f.split('\n');G=g.split('\n')
        import difflib
        for l in list(difflib.unified_diff(G,F,'rust','nexo',lineterm='',n=1))[2:14]: print('  ',l[:200])
    for k in miss[:n]: print('falta',k)
