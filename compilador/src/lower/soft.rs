//! Seguir mirando una función después de un error, para que el editor sepa de qué tipo es lo
//! demás. Lo que se baja así no se usa.
use super::*;

struct Mark { scope: Scope, loops: usize, targets: usize, depth: u32, block: usize, dead: bool }

impl Lower<'_> {
    fn save(&mut self) -> Mark { Mark { scope: self.push_scope(), loops: self.loops.len(), targets: self.targets.len(), depth: self.depth, block: self.block_vars, dead: self.dead } }
    fn restore(&mut self, m: &Mark) {
        self.cleanup.truncate(m.scope.cleanup);
        self.vars.truncate(m.scope.vars);
        self.borrows.truncate(m.scope.borrows);
        self.released.truncate(m.scope.released);
        self.loops.truncate(m.loops);
        self.targets.truncate(m.targets);
        (self.depth, self.block_vars, self.dead) = (m.depth, m.block, m.dead);
    }
    /// Declara una variable de la que no se sabe el valor.
    fn vague(&mut self, name: &Ident, ty: T, kind: VarKind) {
        let l = self.local(ty, false, Some(name.name.clone()));
        self.c.note_ty(self.file, name.span, ty);
        self.vars.push(Var { name: name.name.clone(), local: l, ty, kind });
    }

    pub(super) fn stmt_soft(&mut self, s: &Stmt) -> Out<()> {
        let m = self.save();
        let Err(e) = self.stmt(s) else { return Ok(()) };
        self.failed = true;
        self.c.go_on(e)?;
        self.restore(&m);
        // Lo que el error dejó sin mirar.
        match &s.kind {
            StmtKind::Let { mutable, name, ty, value } => {
                self.poke(value);
                let t = match ty { Some(t) => self.ty(t).unwrap_or(NEVER), None => self.c.noted(self.file, value.span).or_else(|| self.promised(value)).unwrap_or(NEVER) };
                self.vague(name, t, if *mutable { VarKind::Var } else { VarKind::Let });
            }
            StmtKind::Assign(a, b) | StmtKind::Compound(_, a, b, _) => { self.poke(a); self.poke(b); }
            StmtKind::Return(Some(e)) | StmtKind::Value(e) | StmtKind::Yield(e) | StmtKind::Expr(e) => self.poke(e),
            StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue | StmtKind::Block(_) => {}
            StmtKind::If(c, y, n) => { self.poke(c); self.look(y, &[]); if let Some(n) = n { self.look(n, &[]); } }
            StmtKind::While(c, b) => { self.poke(c); self.look(b, &[]); }
            StmtKind::For { name, iter, body, .. } => { self.poke(iter); self.look(body, &[name]); }
            StmtKind::Match(e, arms) => self.look_arms(e, arms),
        }
        Ok(())
    }
    /// Lo que da una llamada cuyos argumentos no están bien, si no depende de ellos.
    fn promised(&mut self, e: &Expr) -> Option<T> {
        match &e.kind {
            ExprKind::Access(_, x) => self.promised(x),
            ExprKind::Try(x) => { let t = self.promised(x)?; match self.c.types.get(t) { Ty::Adt(a, args) if *a == self.c.result || *a == self.c.option => Some(args[0]), _ => None } }
            ExprKind::Call(f, _) => {
                let at = match &f.kind { ExprKind::Name(_) => f.span, ExprKind::Field(_, n) => n.span, _ => return None };
                let t = match self.c.named(self.file, at)? {
                    Named::Item(Item::Fn(k)) if !self.c.fns[k].decl.is_gen => self.c.fns[k].sig.ret,
                    Named::Item(Item::Adt(a) | Item::Variant(a, _)) if self.c.adts[a].decl.generics.is_empty() => self.c.types.add(Ty::Adt(a, vec![])),
                    _ => return None,
                };
                (!self.c.types.has_param(t)).then_some(t)
            }
            _ => None,
        }
    }
    /// Mira un bloque al que no se llegó.
    fn look(&mut self, b: &Block, names: &[&Ident]) {
        if self.seen.contains(&b.span.start) || self.spare == 0 { return; }
        self.spare -= 1;
        let m = self.save();
        for n in names { self.vague(n, NEVER, VarKind::Var); }
        // Un `break` o un `value:` de dentro tiene a dónde ir.
        self.loops.push(Loop { cleanup: self.cleanup.len(), breaks: vec![], conts: vec![] });
        let _ = self.stmts(b);
        self.restore(&m);
    }
    fn look_arms(&mut self, e: &Expr, arms: &[Arm]) {
        fn names<'a>(p: &'a Pattern, out: &mut Vec<&'a Ident>) { match &p.kind { PatKind::Bind(_, n) => out.push(n), PatKind::Ctor(_, ps) => for p in ps { names(p, out); }, _ => {} } }
        self.poke(e);
        for a in arms {
            let mut ns = vec![];
            names(&a.pat, &mut ns);
            if let PatKind::Ctor(p, _) = &a.pat.kind { let _ = self.c.resolve_path(self.module, p); }
            self.look(&a.body, &ns);
        }
    }
    /// Mira una expresión, o sus partes si ella no se entiende.
    fn poke(&mut self, e: &Expr) {
        if self.spare == 0 || self.c.noted(self.file, e.span).is_some() { return; }
        self.spare -= 1;
        let m = self.save();
        let r = self.expr(e, None);
        self.restore(&m);
        if r.is_ok() { return; }
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Unit | ExprKind::Name(_) | ExprKind::Closure(_) => {}
            ExprKind::Str(ps) => for p in ps { if let StrPart::Hole(e) = p { self.poke(e); } },
            ExprKind::Array(v) => for x in v { self.poke(x); },
            ExprKind::Generic(e, _) | ExprKind::Field(e, _) | ExprKind::Access(_, e) | ExprKind::Try(e) | ExprKind::Neg(e) | ExprKind::Not(e) => self.poke(e),
            ExprKind::Index(a, b) | ExprKind::Bin(_, a, b, _) => { self.poke(a); self.poke(b); }
            ExprKind::Range { lo, hi, .. } => { self.poke(lo); self.poke(hi); }
            ExprKind::Call(f, args) => { if !matches!(f.kind, ExprKind::Name(_)) { self.poke(f); } for a in args { self.poke(&a.value); } }
            ExprKind::If(c, y, n) => { self.poke(c); self.look(y, &[]); self.look(n, &[]); }
            ExprKind::Match(e, arms) => self.look_arms(e, arms),
        }
    }
}
