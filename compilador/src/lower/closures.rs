//! Closures: capturas y cuerpo.
use super::*;

pub(super) const LENT: &str = "una closure lo tiene prestado";

pub(super) struct ExpectedSig { pub params: Vec<(Mode, Option<T>)>, pub ret: Option<T> }

impl Lower<'_> {
    pub(super) fn closure(&mut self, c: &Closure, sig: Option<ExpectedSig>, s: Span) -> Out<Val> {
        let mut free = vec![];
        let mut bound: Vec<String> = c.params.iter().map(|p| p.name.name.clone()).collect();
        names_block(&c.body, &mut bound, &mut free);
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
        let mut mutates = false;
        let mut back = vec![];
        let mut looks = vec![];
        for (k, n) in &list {
            let Some(v) = self.var(&n.name).cloned() else { return self.err(n.span, "NX-E0101", format!("no existe la variable `{}`", n.name)); };
            let p = Place::local(v.local);
            let scalar = self.c.types.scalar(v.ty);
            self.at = n.span;
            let mode = match k {
                // Un escalar que no cambia se puede copiar sin que se note.
                CapKind::View if scalar && matches!(v.kind, VarKind::Let) => CapMode::Own,
                CapKind::View => { self.can_read(&p, n.span)?; CapMode::Ref }
                CapKind::Edit => { self.can_edit(&p, n.span)?; mutates = true; CapMode::Ref }
                CapKind::Copy | CapKind::Move => CapMode::Own,
            };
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
                let e = Expr { kind: ExprKind::Name(n.name.clone()), span: n.span };
                let e = if *k == CapKind::Move && !scalar { Expr { kind: ExprKind::Access(Mode::Move, Box::new(e)), span: n.span } } else { e };
                let x = self.expr(&e, None)?;
                if self.c.has_refs(x.ty) { return self.err(n.span, "NX-E1104", "no se puede capturar una closure que presta variables"); }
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
        let ret = match &c.ret { Some(t) => Some(self.ty(t)?), None => sig.and_then(|s| s.ret) };
        let id = self.c.closures.len();
        let func = self.c.funcs.len() as F;
        self.c.funcs.push(None);
        self.c.closures.push(ClosureInfo { params: params.iter().map(|p| (p.1, p.2)).collect(), ret: ret.unwrap_or(UNIT), caps: caps.clone(), mutates, func });
        let ct = self.c.types.add(Ty::Closure(id));
        self.loans.extend(looks.into_iter().map(|(p, s)| (id, p, s)));
        for (l, p) in back { self.held.push((id, l, p)); }
        let mut w = Lower::new(self.c, self.module, self.env.clone());
        w.at = s;
        w.ret = ret;
        w.tainted = self.tainted;
        w.local(ct, true, None);
        w.params(&params, false);
        // Los nombres capturados quedan por debajo de los parámetros: estos ganan.
        let own: Vec<_> = w.vars.drain(..).collect();
        for (i, ((n, _, t), kind)) in caps.iter().zip(&kinds).enumerate() {
            let p = Place { base: 0, proj: vec![Proj::Field(i as u32)] };
            let by_value = *kind == VarKind::View && w.c.types.scalar(*t);
            let l = w.local(*t, !by_value, Some(n.clone()));
            w.emit(if by_value { Inst::Copy(l, p) } else { Inst::Ref(l, p) });
            w.vars.push(Var { name: n.clone(), local: l, ty: *t, kind: if by_value { VarKind::Let } else { *kind } });
        }
        w.captured = w.vars.len();
        w.vars.extend(own);
        let changes = w.changes_own.clone();
        let open = w.env.open;
        let (mut f, draft) = w.body(&c.body, params.len() as u32 + 1)?;
        f.name = format!("closure#{id}");
        if open { self.c.drafts.insert(Node::Closure(id), draft); }
        if let Some(x) = &c.with { self.c.promises.push(Promise { who: Node::Closure(id), mask: crate::own::mask(Some(x)), at: At::With(self.module, x.clone()) }); }
        self.c.closures[id].mutates |= changes.get();
        self.c.closures[id].ret = f.ret;
        self.c.funcs[func as usize] = Some(f);
        for a in &args { if let IArg::Val(o) = a { self.release(o); } }
        self.at = s;
        let l = self.owned_tmp(ct);
        self.emit(Inst::MakeClosure(l, args));
        Ok(self.val(ct, l))
    }
}

// ---- Nombres libres ----

fn names_block(b: &Block, bound: &mut Vec<String>, out: &mut Vec<Ident>) {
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
fn names_arms(e: &Expr, arms: &[Arm], bound: &mut Vec<String>, out: &mut Vec<Ident>) {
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
    match &p.kind { PatKind::Bind(_, n) => bound.push(n.name.clone()), PatKind::Ctor(_, ps) => for p in ps { pat_names(p, bound) }, _ => {} }
}
fn names(e: &Expr, bound: &mut Vec<String>, out: &mut Vec<Ident>) {
    match &e.kind {
        ExprKind::Name(n) => if !bound.contains(n) && !out.iter().any(|o| o.name == *n) { out.push(Ident { name: n.clone(), span: e.span }); },
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Unit => {}
        ExprKind::Str(ps) => for p in ps { if let StrPart::Hole(e) = p { names(e, bound, out); } },
        ExprKind::Array(v) => for e in v { names(e, bound, out); },
        ExprKind::Generic(e, _) | ExprKind::Field(e, _) | ExprKind::Access(_, e) | ExprKind::Try(e) | ExprKind::Await(e) | ExprKind::Neg(e) | ExprKind::Not(e) => names(e, bound, out),
        ExprKind::Index(a, b) | ExprKind::Bin(_, a, b, _) => { names(a, bound, out); names(b, bound, out); }
        ExprKind::Range { lo, hi, .. } => { names(lo, bound, out); names(hi, bound, out); }
        ExprKind::Call(f, args) => { names(f, bound, out); for a in args { names(&a.value, bound, out); } }
        ExprKind::If(c, y, n) => { names(c, bound, out); names_block(y, bound, out); names_block(n, bound, out); }
        ExprKind::Match(e, arms) => names_arms(e, arms, bound, out),
        ExprKind::Closure(c) => {
            if let Some(l) = &c.captures { for (_, n) in l { names(&Expr { kind: ExprKind::Name(n.name.clone()), span: n.span }, bound, out); } }
            let m = bound.len();
            bound.extend(c.params.iter().map(|p| p.name.name.clone()));
            names_block(&c.body, bound, out);
            bound.truncate(m);
        }
    }
}
