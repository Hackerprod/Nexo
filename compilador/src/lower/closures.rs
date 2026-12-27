//! Closures: capturas y cuerpo.
use super::*;

pub(super) const LENT: &str = "una closure lo tiene prestado";

pub(super) struct ExpectedSig { pub params: Vec<(Mode, Option<T>)>, pub ret: Option<T> }

impl Lower<'_> {
    pub(super) fn closure(&mut self, c: &Closure, sig: Option<ExpectedSig>, s: Span) -> Out<Val> {
        let mut free = vec![];
        let mut bound: Vec<String> = c.params.iter().map(|p| p.name.name.clone()).collect();
        let mut gone = vec![];
        names_block(&c.body, &mut bound, &mut Seen { free: &mut free, gone: &mut gone });
        free.retain(|n| self.var(&n.name).is_some());
        let list: Vec<(CapKind, Ident)> = match &c.captures {
            Some(l) => {
                if let Some(n) = free.iter().find(|n| !l.iter().any(|c| c.1.name == n.name)) {
                    return self.err(n.span, "NX-E1101", format!("la closure usa `{}` y no lo captura", n.name)).help2(&format!("añádelo a la lista: `fn [view {}]`", n.name));
                }
                l.clone()
            }
            None => free.into_iter().map(|n| (CapKind::View, n)).collect(),
        };
        let mut caps = vec![];
        let mut args = vec![];
        let mut kinds = vec![];
        let mut calls = if c.is_async { Calls::Once } else { Calls::Many };
        let mut back = vec![];
        let mut looks = vec![];
        let mut heavy = false;
        for (k, n) in &list {
            let Some(v) = self.var(&n.name).cloned() else { return self.err(n.span, "NX-E0101", format!("no existe la variable `{}`", n.name)); };
            let p = Place::local(v.local);
            let scalar = self.c.types.scalar(v.ty);
            self.at = n.span;
            let mode = match k {
                // Un escalar que no cambia se puede copiar sin que se note.
                CapKind::View if scalar && matches!(v.kind, VarKind::Let) => CapMode::Own,
                CapKind::View => { self.can_read(&p, n.span)?; CapMode::Ref }
                CapKind::Edit => { self.can_edit(&p, n.span)?; calls = calls.max(Calls::Edit); CapMode::Ref }
                CapKind::Copy | CapKind::Move => { if !scalar && gone.contains(&n.name) { calls = Calls::Once; } CapMode::Own }
            };
            if c.is_async && mode == CapMode::Ref && self.row_at(&p) { return self.err(n.span, "NX-E1205", "una fila de esta tabla no existe entera en memoria, y el trabajo la usaría después").help2("dale una copia: `var fila = tabla.Row(i)`"); }
            if mode == CapMode::Ref {
                if *k == CapKind::View { looks.push((p.clone(), n.span)); }
                self.borrows.push(Borrow { place: Place::local(v.local), excl: *k == CapKind::Edit, why: LENT, owner: None });
                // De una fila repartida en columnas captura una montada aparte.
                if self.row_at(&p) {
                    let l = self.local(v.ty, true, None);
                    self.emit(Inst::Gather(l, vec![p.clone()]));
                    if *k == CapKind::Edit { back.push((l, p)); }
                    args.push(IArg::Ref(Place::local(l)));
                } else { args.push(IArg::Ref(p)); }
            } else {
                heavy |= *k == CapKind::Copy && crate::own::deep(self.c, v.ty);
                let e = Expr { kind: ExprKind::Name(n.name.clone()), span: n.span };
                let e = if *k == CapKind::Move && !scalar { Expr { kind: ExprKind::Access(Mode::Move, Box::new(e)), span: n.span } } else { e };
                let x = self.expr(&e, None)?;
                let o = self.held(x, true, n.span)?;
                args.push(IArg::Val(o));
            }
            caps.push((n.name.clone(), mode, v.ty));
            kinds.push(match k { CapKind::Edit => VarKind::Edit, CapKind::View => VarKind::View, _ => VarKind::Own });
        }
        let mut params = vec![];
        for (i, p) in c.params.iter().enumerate() {
            let hint = sig.as_ref().and_then(|s| s.params.get(i)).and_then(|x| x.1);
            let t = match (&p.ty, hint) {
                (Some(t), _) => self.ty(t)?,
                (None, Some(t)) => t,
                _ => return self.err(p.name.span, "NX-E0113", format!("no sé de qué tipo es `{}`", p.name.name)).help2(&format!("escríbelo: `{}: {} Tipo`", p.name.name, mode_name(p.mode))),
            };
            params.push((p.name.name.clone(), p.mode, t));
        }
        let ret = match &c.ret { Some(t) => Some(self.ty(t)?), None => match (c.is_async, sig.and_then(|s| s.ret)) {
            (true, Some(t)) => if let Ty::Future(t, ..) = *self.c.types.get(t) { Some(t) } else { None },
            (_, t) => t,
        } };
        // En una `async`, su cuerpo es otra función: la que hace el trabajo.
        let job = if c.is_async { Some(self.job(c, &caps, &kinds, &params, ret, s)?) } else { None };
        let ret = if let Some((_, _, t, _)) = &job { Some(*t) } else { ret };
        let id = self.c.closures.len();
        let func = self.c.funcs.len() as F;
        self.c.funcs.push(None);
        self.c.closures.push(ClosureInfo { params: params.iter().map(|p| (p.1, p.2)).collect(), ret: ret.unwrap_or(UNIT), caps: caps.clone(), calls, heavy, func, makes: None, flow: Flow::default() });
        let ct = self.c.types.add(Ty::Closure(id));
        self.loans.extend(looks.into_iter().map(|(p, s)| (id, p, s)));
        for (l, p) in back { self.held.push((id, l, p)); }
        if let Some((g, node, ret, flow)) = job { self.c.closures[id].flow = flow; self.starts(id, g, node, ret, s); } else { self.closure_body(c, id, &kinds, &params, ret, s)?; }
        for a in &args { if let IArg::Val(o) = a { self.release(o); } }
        self.at = s;
        let l = self.owned_tmp(ct);
        let modes = kinds.iter().map(|k| if *k == VarKind::Edit { Mode::Edit } else { Mode::View }).collect();
        self.emit_call(Inst::MakeClosure(l, args), modes, Flow::default());
        Ok(self.val(ct, l))
    }
    /// Lo que dicen sus cláusulas, si tiene alguna. Sin ellas se sabe por su cuerpo.
    fn closure_flow(&mut self, c: &Closure, params: &[(String, Mode, T)], calls: Calls, later: bool) -> Out<Option<Flow>> {
        if c.origins.is_empty() { return Ok(None); }
        let me = if calls == Calls::Edit { Mode::Edit } else { Mode::View };
        let who: Vec<_> = std::iter::once((Some("self"), me)).chain(params.iter().map(|p| (Some(p.0.as_str()), p.1))).collect();
        let mut f = self.c.flow(&c.origins, &who, later, self.module)?;
        for l in [&mut f.from, &mut f.later] { l.get_or_insert_default(); }
        Ok(Some(f))
    }
    /// El cuerpo de una closure que no es `async`: recibe lo que capturó y sus parámetros.
    fn closure_body(&mut self, c: &Closure, id: usize, kinds: &[VarKind], params: &[(String, Mode, T)], ret: Option<T>, s: Span) -> Out<()> {
        let (caps, calls, func) = (self.c.closures[id].caps.clone(), self.c.closures[id].calls, self.c.closures[id].func);
        let ct = self.c.types.add(Ty::Closure(id));
        let written = self.closure_flow(c, params, calls, ret.is_some_and(|t| matches!(self.c.types.get(t), Ty::Future(..))))?;
        let said = written.as_ref().map(|f| loans::Said { flow: f.clone(), written: f.clone(), copies: false, names: std::iter::once("self".into()).chain(params.iter().map(|p| p.0.clone())).collect(), at: s });
        let mut w = Lower::new(self.c, self.module, self.env.clone());
        w.at = s;
        w.ret = ret;
        w.tainted = self.tainted;
        w.local(ct, true, None);
        w.params(params, false);
        // Los nombres capturados quedan por debajo de los parámetros: estos ganan.
        let own: Vec<_> = w.vars.drain(..).collect();
        for (i, ((n, _, t), kind)) in caps.iter().zip(kinds).enumerate() {
            let p = Place { base: 0, proj: vec![Proj::Field(i as u32)] };
            // La que se entrega al llamarla se lo lleva todo: es suyo, y lo suelta al acabar.
            if calls == Calls::Once && *kind == VarKind::Own {
                let l = w.local(*t, false, Some(n.clone()));
                w.emit(if w.c.types.scalar(*t) { Inst::Copy(l, p) } else { Inst::Take(l, p) });
                if w.needs_drop(*t) { w.cleanup.push(l); }
                w.vars.push(Var { name: n.clone(), local: l, ty: *t, kind: VarKind::Var });
                continue;
            }
            let by_value = *kind == VarKind::View && w.c.types.scalar(*t);
            let l = w.local(*t, !by_value, Some(n.clone()));
            w.emit(if by_value { Inst::Copy(l, p) } else { Inst::Ref(l, p) });
            if *kind == VarKind::Edit && w.c.is_slice(*t) { w.cutters.insert(l); }
            w.vars.push(Var { name: n.clone(), local: l, ty: *t, kind: if by_value { VarKind::Let } else { *kind } });
        }
        w.captured = w.vars.len();
        w.vars.extend(own);
        let changes = w.changes_own.clone();
        let open = w.env.open;
        w.facts.looks = kinds.iter().map(|k| *k == VarKind::View).collect();
        w.facts.edits = kinds.iter().map(|k| *k == VarKind::Edit).collect();
        w.facts.said = said;
        let (mut f, draft, flow) = w.body(&c.body, params.len() as u32 + 1)?;
        f.name = format!("closure#{id}");
        if open { self.c.drafts.insert(Node::Closure(id), draft); }
        if let Some(x) = &c.with {
            self.c.promises.push(Promise { who: Node::Closure(id), mask: crate::own::mask(Some(x)), at: At::With(self.module, x.clone()) });
            self.keeps(x, id);
        }
        if changes.get() { self.c.closures[id].calls = calls.max(Calls::Edit); }
        self.c.closures[id].ret = f.ret;
        self.c.closures[id].flow = written.unwrap_or(flow);
        self.c.funcs[func as usize] = Some(f);
        Ok(())
    }
    /// Lo que el contrato de una closure promete de crearla, copiarla y soltarla.
    fn keeps(&mut self, w: &With, id: usize) {
        let ct = self.c.types.add(Ty::Closure(id));
        for (op, items) in &w.ops {
            let mut to = vec![];
            let bits = match op.name.as_str() {
                "create" => if self.c.closures[id].heavy { crate::own::ALLOC } else { 0 },
                "copy" => if self.c.copyable(ct) && crate::own::deep(self.c, ct) { crate::own::ALLOC } else { 0 },
                "drop" => crate::own::closing(self.c, ct, &mut vec![], &mut to),
                _ => continue,
            };
            let w = With { items: items.clone(), ops: vec![], span: w.span };
            to.retain(|n| !self.env.open || !matches!(n, Node::Made(_)));
            for who in to.into_iter().chain([Node::Bits(bits)]) { self.c.promises.push(Promise { who, mask: crate::own::mask(Some(&w)), at: At::With(self.module, w.clone()) }); }
        }
    }
    /// La función que hace el trabajo de una closure `async`: primero lo que capturó, y detrás sus parámetros. Da
    /// también su resultado, ya dentro de un `Future`.
    fn job(&mut self, c: &Closure, caps: &[(String, CapMode, T)], kinds: &[VarKind], params: &[(String, Mode, T)], ret: Option<T>, s: Span) -> Out<(F, Node, T, Flow)> {
        let (id, func) = (self.c.closures.len(), self.c.funcs.len() as F);
        self.c.funcs.push(None);
        // Se apunta como otra closure para poder preguntar qué hace.
        self.c.closures.push(ClosureInfo { params: vec![], ret: UNIT, caps: vec![], calls: Calls::Once, heavy: false, func, makes: None, flow: Flow::default() });
        let mut w = Lower::new(self.c, self.module, self.env.clone());
        w.at = s;
        w.ret = ret;
        w.tainted = self.tainted;
        for ((n, m, t), kind) in caps.iter().zip(kinds) {
            let l = w.local(*t, *m == CapMode::Ref, Some(n.clone()));
            let kind = match kind { VarKind::Own => VarKind::Var, VarKind::View if *m == CapMode::Own => VarKind::Let, k => *k };
            if *m == CapMode::Own && w.needs_drop(*t) { w.cleanup.push(l); }
            w.vars.push(Var { name: n.clone(), local: l, ty: *t, kind });
        }
        w.captured = w.vars.len();
        let n = w.params(params, false);
        w.task = Some(w.local(ret.unwrap_or(UNIT), false, None));
        let open = w.env.open;
        let (mut f, draft, flow) = w.body(&c.body, n)?;
        f.name = format!("closure#{id}");
        let t = f.locals[n as usize].ty;
        self.c.funcs[func as usize] = Some(f);
        if open { self.c.drafts.insert(Node::Closure(id), draft); }
        if let Some(x) = &c.with { promise(self.c, x, Node::Closure(id), (!open).then_some(func), self.module); }
        let mut held = params.iter().any(|(_, m, t)| by_ref(&self.c.types, *m, *t));
        for (m, t) in caps.iter().map(|x| (x.1, x.2)).chain(params.iter().map(|x| (CapMode::Own, x.2))) { held |= m == CapMode::Ref || self.c.has_refs(t) || self.c.region_in(t, &|_| true).is_some(); }
        // Lo que capturó pasa a ser de quien la llama: de la closure solo queda lo que tenía prestado.
        let k = caps.len() as u32;
        let shift = |o: &Origin| if o.who < k { Origin { who: 0, deep: false } } else { Origin { who: o.who - k + 1, ..*o } };
        let open = self.env.open;
        let mut all: Vec<_> = if caps.iter().any(|(_, m, t)| *m == CapMode::Ref || self.c.lends(*t, open)) { vec![Origin { who: 0, deep: false }] } else { vec![] };
        let given: Vec<_> = params.iter().map(|p| (p.1, p.2)).collect();
        all.extend(self.c.kept(&given, open).into_iter().map(|o| Origin { who: o.who + 1, ..o }));
        let mut flow = Flow { from: Some(all), later: Some(flow.later.iter().flatten().map(shift).collect()), retains: flow.retains.iter().map(|(o, d)| (shift(o), if *d < k { 0 } else { d - k + 1 })).collect() };
        if let Some(said) = self.closure_flow(c, params, Calls::Many, true)? {
            // `from` no hace falta decirlo; lo demás, si se escribe, tiene que estar entero.
            if let Some(x) = flow.excess(&Flow { from: flow.from.clone(), ..said.clone() }) {
                let name = |i: u32| if i == 0 { "self".to_owned() } else { params[i as usize - 1].0.clone() };
                let what = match x { loans::Excess::Retains(o, d) => format!("retains({}, in: {})", name(o), name(d)), loans::Excess::Later(o) | loans::Excess::From(o) => format!("result_from({})", name(o)) };
                return self.err(s, "NX-E1320", format!("falta algo en lo que dice esta closure: también hace `{what}`")).help2("escríbelo, o quita las cláusulas: en una closure se saben sin escribirlas");
            }
            flow.later = said.later;
            flow.retains = said.retains;
        }
        Ok((func, Node::Closure(id), self.c.types.add(Ty::Future(t, held, None)), flow))
    }
    /// Lo que hace llamar a una closure `async`: pasar lo que tiene, y sus argumentos, al trabajo.
    fn starts(&mut self, id: usize, job: F, node: Node, ret: T, s: Span) {
        let (caps, params, func) = (self.c.closures[id].caps.clone(), self.c.closures[id].params.clone(), self.c.closures[id].func);
        let ct = self.c.types.add(Ty::Closure(id));
        let mut w = Lower::new(self.c, self.module, self.env.clone());
        w.at = s;
        w.local(ct, true, None);
        let given: Vec<_> = params.iter().map(|(m, t)| { let r = by_ref(&w.c.types, *m, *t); let l = w.local(*t, r, None); if r { IArg::Ref(Place::local(l)) } else { IArg::Val(Opnd::Local(l)) } }).collect();
        let mut args = vec![];
        for (i, (_, m, t)) in caps.iter().enumerate() {
            let p = Place { base: 0, proj: vec![Proj::Field(i as u32)] };
            args.push(if *m == CapMode::Ref { IArg::Ref(p) } else {
                let l = w.tmp(*t);
                w.emit(if w.c.types.scalar(*t) { Inst::Copy(l, p) } else { Inst::Take(l, p) });
                IArg::Val(Opnd::Local(l))
            });
        }
        args.extend(given);
        let r = w.tmp(ret);
        w.emit(Inst::MakeFuture(r, job, args, None));
        w.emit(Inst::Ret(Opnd::Local(r)));
        let f = Func { name: format!("closure#{id}"), params: params.len() as u32 + 1, ret, locals: w.locals, code: w.code, locs: w.locs, generator: None, task: None };
        if self.env.open { let mut d = Draft::default(); crate::own::own_effects(self.c, &f, &mut d); self.c.drafts.insert(Node::Closure(id), d); }
        self.c.funcs[func as usize] = Some(f);
        let held = caps.iter().map(|c| c.2).chain(params.iter().map(|p| p.1)).collect();
        self.c.closures[id].makes = Some((job, node, held));
    }
}

// ---- Nombres libres ----

/// Lo que nombra un cuerpo y no es suyo, y lo que de eso entrega con `move`.
struct Seen<'a> { free: &'a mut Vec<Ident>, gone: &'a mut Vec<String> }
/// La variable que deja vacía `move e`: también es la de `move x.campo` y la de `move x.Metodo()`.
fn emptied(e: &Expr) -> Option<&String> {
    match &e.kind { ExprKind::Name(n) => Some(n), ExprKind::Field(x, _) | ExprKind::Generic(x, _) | ExprKind::Access(_, x) | ExprKind::Call(x, _) => emptied(x), _ => None }
}

fn names_block(b: &Block, bound: &mut Vec<String>, out: &mut Seen) {
    let m = bound.len();
    for s in &b.stmts {
        match &s.kind {
            StmtKind::Let { name, value, .. } => { names(value, bound, out); bound.push(name.name.clone()); }
            StmtKind::Assign(a, b) | StmtKind::Compound(_, a, b, _) => { names(a, bound, out); names(b, bound, out); }
            StmtKind::Return(Some(e)) | StmtKind::Value(e) | StmtKind::Yield(e) | StmtKind::Expr(e) => names(e, bound, out),
            StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue => {}
            StmtKind::If(c, y, n) => { names(c, bound, out); names_block(y, bound, out); if let Some(n) = n { names_block(n, bound, out); } }
            StmtKind::While(c, b) => { names(c, bound, out); names_block(b, bound, out); }
            StmtKind::For { name, iter, body, .. } => { names(iter, bound, out); bound.push(name.name.clone()); names_block(body, bound, out); bound.pop(); }
            StmtKind::Region { name, capacity: e, body, .. } | StmtKind::Guard { name, value: e, body } => { names(e, bound, out); bound.push(name.name.clone()); names_block(body, bound, out); bound.pop(); }
            StmtKind::Match(e, arms) => names_arms(e, arms, bound, out),
            StmtKind::Block(b) => names_block(b, bound, out),
        }
    }
    bound.truncate(m);
}
fn names_arms(e: &Expr, arms: &[Arm], bound: &mut Vec<String>, out: &mut Seen) {
    names(e, bound, out);
    for a in arms {
        let m = bound.len();
        pat_names(&a.pat, bound);
        if let Some(g) = &a.guard { names(g, bound, out); }
        names_block(&a.body, bound, out);
        bound.truncate(m);
    }
}
fn pat_names(p: &Pattern, bound: &mut Vec<String>) {
    match &p.kind { PatKind::Bind(_, n) => bound.push(n.name.clone()), PatKind::Ctor(_, ps) | PatKind::Or(ps) => for p in ps { pat_names(p, bound) }, _ => {} }
}
fn names(e: &Expr, bound: &mut Vec<String>, out: &mut Seen) {
    match &e.kind {
        ExprKind::Name(n) => if !bound.contains(n) && !out.free.iter().any(|o| o.name == *n) { out.free.push(Ident { name: n.clone(), span: e.span }); },
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Unit => {}
        ExprKind::Str(ps) => for p in ps { if let StrPart::Hole(e) = p { names(e, bound, out); } },
        ExprKind::List(v) => for e in v { names(e, bound, out); },
        ExprKind::Generic(e, _) | ExprKind::Field(e, _) | ExprKind::Try(e) | ExprKind::Await(e) | ExprKind::Neg(e) | ExprKind::Not(e) => names(e, bound, out),
        ExprKind::Access(m, e) => {
            if *m == Mode::Move && let Some(n) = emptied(e) && !bound.contains(n) { out.gone.push(n.clone()); }
            names(e, bound, out);
        }
        ExprKind::Index(a, b) | ExprKind::Bin(_, a, b, _) => { names(a, bound, out); names(b, bound, out); }
        ExprKind::Range { lo, hi, .. } => { names(lo, bound, out); names(hi, bound, out); }
        ExprKind::Call(f, args) => {
            // `Drop(x)` la deja vacía sin decir `move`.
            if let (ExprKind::Name(f), [Arg { value: Expr { kind: ExprKind::Name(n), .. }, .. }]) = (&f.kind, args.as_slice()) && f == "Drop" && !bound.contains(n) { out.gone.push(n.clone()); }
            names(f, bound, out); for a in args { names(&a.value, bound, out); } }
        ExprKind::If(c, y, n) => { names(c, bound, out); names_block(y, bound, out); names_block(n, bound, out); }
        ExprKind::Match(e, arms) => names_arms(e, arms, bound, out),
        ExprKind::Closure(c) => {
            if let Some(l) = &c.captures { for (k, n) in l { if *k == CapKind::Move && !bound.contains(&n.name) { out.gone.push(n.name.clone()); } names(&Expr { kind: ExprKind::Name(n.name.clone()), span: n.span }, bound, out); } }
            let m = bound.len();
            bound.extend(c.params.iter().map(|p| p.name.name.clone()));
            names_block(&c.body, bound, out);
            bound.truncate(m);
        }
    }
}
