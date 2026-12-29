//! El C de los bloques de `std.mem`. Lo común está en `rt/nx_raw.h`.
use super::*;

impl Gen<'_> {
    /// Elemento `index` de un bloque: comprueba que tiene valor.
    pub(super) fn raw_at(&mut self, step: &Proj, o: &Opnd, at: &str, text: &str, index: &str) -> String {
        if matches!(step, Proj::Index(_)) {
            let sum = self.waiting.iter().find(|w| *o == Opnd::Local(w.0)).map_or("", |w| w.1.as_str());
            let fail = self.fail(format!("nx_fail_raw({at},{index},{text}.c);"));
            let _ = write!(self.o, "if(NX_UNLIKELY({sum}((nx_u64)({index})>=(nx_u64){text}.n&&!nx_raw_has({text}.p,{text}.c,{index})))){fail}");
            self.waiting.retain(|w| *o != Opnd::Local(w.0));
        }
        format!("{text}.p[{index}]")
    }
    pub(super) fn raw_drop(&mut self, e: T) -> String {
        let each = self.drop(e, "a->p[i]");
        if each.is_empty() { return "nx_raw_close(a->p);".into(); }
        format!("nx_i64 i;if(!a->p)return;if(NX_RAW(a->p)->loose)for(i=a->c;i-->a->n;)if(nx_raw_has(a->p,a->c,i)){{{each}}}for(i=a->n;i-->0;){{{each}}}nx_raw_close(a->p);")
    }
    pub(super) fn raw(&mut self, l: L, op: RawOp, p: Option<&Place>, v: &[Opnd], at: &str) -> String {
        let (d, dt) = (self.base(l), self.local(l).ty);
        let (p, t) = match p { Some(p) if op.of_type() => (String::new(), self.local(p.base).ty), Some(p) => self.place(p, at), None => (String::new(), dt) };
        let e = match self.def(t) { TyDef::Raw(e) => *e, TyDef::List(e) if matches!(op, RawOp::TryRoom) => *e, _ => t };
        let (c, n) = (self.c(e).to_owned(), |g: &mut Self, i: usize| { let t = g.opnd_type(&v[i]); g.val(&v[i], t).text });
        match op {
            RawOp::Empty => format!("{d}.p=0;{d}.n={d}.c=0;"),
            RawOp::Reserve => { let (k, a) = (n(self, 0), n(self, 1)); format!("{{void* q;{d}=nx_raw_open(&q,&{p}.n,&{p}.c,sizeof({c}),{k},{a});{p}.p=({c}*)q;}}") }
            RawOp::Resize => { let k = n(self, 0); format!("{{void* q={p}.p;{d}=nx_raw_resize({at},&q,&{p}.n,&{p}.c,sizeof({c}),{k});{p}.p=({c}*)q;}}") }
            RawOp::Release => format!("nx_raw_free({at},{p}.p,{p}.n);{}{d}=0;", self.clear(t, &p)),
            RawOp::Capacity => format!("{d}={p}.c;"),
            RawOp::TryRoom => { let k = n(self, 0); format!("{{nx_i64 k={k};{d}=k<={p}.c-{p}.n||nx_array_try((void**)&{p}.p,&{p}.c,{p}.n,k,sizeof({c}));}}") }
            RawOp::IsLive => { let i = n(self, 0); format!("{d}=(nx_u64)({i})<(nx_u64){p}.n||nx_raw_has({p}.p,{p}.c,{i});") }
            RawOp::Filled => format!("{d}={p}.n;"),
            RawOp::Init => {
                let i = n(self, 0);
                let v = self.val(&v[1], e);
                format!("if(NX_UNLIKELY(({i})!={p}.n||({i})>={p}.c||NX_RAW({p}.p)->loose))nx_raw_put({at},{p}.p,&{p}.n,{p}.c,sizeof({c}),{i});else {p}.n++;{p}.p[{i}]={};{}{d}=0;", v.text, self.emptied(&v))
            }
            RawOp::Take => { let i = n(self, 0); format!("if(NX_UNLIKELY(({i})!={p}.n-1||({i})<0||NX_RAW({p}.p)->loose))nx_raw_out({at},{p}.p,&{p}.n,{p}.c,sizeof({c}),{i});else {p}.n--;{d}={p}.p[{i}];") }
            RawOp::Span => { let (a, z) = (n(self, 0), n(self, 1)); format!("if(NX_UNLIKELY(({a})<0||({z})<({a})||({z})>{p}.n))nx_raw_span({at},{p}.p,{p}.n,{p}.c,{a},{z});{d}=0;") }
            RawOp::Source => format!("{d}={p}.p?NX_RAW({p}.p)->source:0;"),
            RawOp::Mark => { let k = n(self, 0); format!("if({p}.p)NX_RAW({p}.p)->source={k};{d}=0;") }
            RawOp::Offset(i) => { let at = offset(&self.p.types, t, i); format!("NX_SAME_SIZE(offsetof({c},f{i}),{at});{d}={at};") }
            RawOp::Disown => format!("{d}=nx_raw_disown({p}.p,{p}.n,{p}.c);{}", self.clear(t, &p)),
            RawOp::Age => { let i = n(self, 0); format!("{d}=nx_raw_age({i});") }
            RawOp::Adopt => { let (i, age) = (n(self, 0), n(self, 1)); format!("{{void* q=nx_raw_adopt({at},{i},{age},&{p}.n,&{p}.c);{p}.p=({c}*)q;}}{d}=0;") }
            RawOp::Lend(edit) => { let (i, age) = (n(self, 0), n(self, 1)); format!("{{void* q=nx_raw_lend({at},{i},{age},{},&{p}.n,&{p}.c);{p}.p=({c}*)q;}}{d}=0;", u8::from(edit)) }
            RawOp::Return(edit) => { let i = n(self, 0); format!("nx_raw_return({i},{},{p}.p,{p}.n,{p}.c);{}{d}=0;", u8::from(edit), self.clear(t, &p)) }
            RawOp::Fence => format!("NX_FENCE();{d}=0;"),
            RawOp::AtomLoad | RawOp::AtomStore | RawOp::AtomCas | RawOp::AtomAdd | RawOp::AtomSub => {
                let TyDef::Int(k) = self.def(t) else { unreachable!("atómico") };
                let (k, args) = (k.name(), (0..v.len()).map(|i| format!(",{}", self.val(&v[i], t).text)).collect::<String>());
                match op {
                    RawOp::AtomLoad => format!("{d}=nx_atom_load_{k}(&{p});"),
                    RawOp::AtomStore => format!("nx_atom_store_{k}(&{p}{args});{d}=0;"),
                    RawOp::AtomCas => format!("{d}=nx_atom_cas_{k}(&{p}{args});"),
                    _ => { let (f, verb) = if op == RawOp::AtomAdd { ("add", "sumar") } else { ("sub", "restar") }; format!("{{{} was;if(NX_UNLIKELY(nx_atom_{f}_{k}(&{p}{args},&was)))nx_fail({at},\"desbordamiento al {verb}\");{d}=was;}}", self.c(t)) }
                }
            }
            RawOp::Size | RawOp::Align => {
                let (size, align) = layout(&self.p.types, t);
                format!("NX_SAME_SIZE(sizeof({c}),{size});NX_SAME_SIZE(_Alignof({c}),{align});{d}={};", if op == RawOp::Size { size } else { align })
            }
        }
    }
}
