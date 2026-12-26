# Escribe a la vez el enum de Nexo, su lector y el volcado de Rust: así no se desparejan.
# l,t,f,n: número; c: constante; p: lugar; o: operando; P,O,A: listas; b: bool; s: texto; ?p, ?n: opcional; B,U,R: Bin, Un, RawOp por su nombre
V = """Const lc|Copy lp|Take lp|Store po|Ref lp|Peek lp|Slice lpoo|Gather lP|Wrap lnp|Scatter Pl|Drop p|Bin lBoot|Un lUot|Cast lot|Trunc lot|Eq lpp|Cmp lpp|Hash lp|Format lp|Concat lP|MakeStruct lO|MakeEnum lnO|MakeList lO|MakeClosure lA|MakeGen lA|MakeFuture lfA?|Poll lp|Finish lp|Keep oo|Fetch lo|Runs ?bn|Lock lp|Last lp|Live lp|Tag lp|Call lfA|Static lf|CallExt lsA|CallC lnA|Next lp|Len lp|Push po|Extend pp|OpenRegion lo|MakeRegional lp|Room lpo|Raw lRqO|Unique p|Alone lp|Left lp|Pop lp|Print p|Jump n|Br onn|Ret o|Yield o|Fault o""".split('|')
TY = {'l':'I64','t':'I64','f':'I64','n':'I64','c':'Value','p':'Place','o':'Opnd','P':'List<Place>','O':'List<Opnd>','A':'List<Arg>','b':'Bool','s':'String','?':'Option<I64>','q':'Option<Place>','B':'Bin','U':'Bool','R':'String'}
RD = {'l':'edit r.Num()?','t':'edit r.Num()?','f':'edit r.Num()?','n':'edit r.Num()?','c':'edit r.Value()?','p':'edit r.Place()?','o':'edit r.Opnd()?','P':'edit r.Places()?','O':'edit r.Opnds()?','A':'edit r.Args()?','b':'edit r.Num()? == 1','s':'edit r.Text()?','?':'edit r.Maybe()?','q':'edit r.MaybePlace()?','B':'edit r.Bin()?','U':'edit r.Num()? == 1','R':'edit r.Text()?'}
nx = open('ir_inst.n','w')
nx.write('// Escrito por ir/gen_ir.py.\nuse super.ir.{Arg, Bin, Opnd, Place, Reader, Value};\n\npub enum Inst {\n')
nx.write(',\n'.join('    %s(%s)' % (v.split()[0], ', '.join(TY[c] for c in v.split()[1])) for v in V) + '\n}\n\n')
nx.write('pub fn Read(r: edit Reader) -> Result<Inst, I64> with no_io {\n    let name = edit r.Text()?;\n    return Ok(match name {\n')
for v in V:
    n, a = v.split()
    # Los argumentos se evalúan de izquierda a derecha.
    nx.write('        "%s" => { value: Inst.%s(%s); },\n' % (n, n, ', '.join(RD[c] for c in a)))
nx.write('        _ => { return Err(-1); }\n    });\n}\n')
WR = {'l':'num(o,*{0} as i64)','t':'num(o,*{0} as i64)','f':'num(o,*{0} as i64)','n':'num(o,*{0} as i64)','c':'konst(o,{0})','p':'place(o,{0})','o':'opnd(o,{0})','P':'many(o,{0},place)','O':'many(o,{0},opnd)','A':'many(o,{0},arg)','b':'num(o,*{0} as i64)','s':'text(o,{0})','?':'num(o,{0}.map_or(-1,|x| x as i64))','q':'match {0} {{ Some(p) => {{ num(o,1); place(o,p); }} None => num(o,0) }}','B':'num(o,*{0} as i64)','U':'num(o,(*{0}==Un::Not) as i64)','R':'text(o,&format!("{{:?}}",{0}))'}
rs = open('referencia/src/inst.rs','w')
rs.write('// Escrito por ir/gen_ir.py.\nuse crate::irtext::*;\nuse nexo::ir::*;\npub fn inst(o: &mut String, i: &Inst) {\n    match i {\n')
for v in V:
    n, a = v.split()
    names = ['a%d' % k for k in range(len(a))]
    rs.write('        Inst::%s(%s) => { o.push_str("%s"); %s }\n' % (n, ', '.join(names), n, ' '.join(WR[c].format(x) + ';' for c, x in zip(a, names))))
rs.write('    }\n}\n')
