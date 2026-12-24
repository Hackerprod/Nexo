//! El cuerpo de una sesión de consola: todas sus entradas, una detrás de otra, como si fueran
//! el cuerpo de una sola función. Así lo que se movió, se prestó o se tapó en una entrada
//! cuenta en las siguientes sin reglas nuevas. Cada entrada acaba en una pausa,
//! `Yield(Unit)`: `session.rs` ejecuta solo lo que hay detrás de la última.
use super::*;

/// Las sentencias de una entrada.
pub struct Said {
    pub module: usize,
    pub stmts: Vec<Stmt>,
    /// La última es una expresión cuyo valor se muestra.
    pub shows: bool,
    /// Variables, por su orden en la sesión, que quedaron a medias al fallar la entrada.
    pub lost: Vec<usize>,
}

/// Qué se quiere saber de la última entrada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask { Run, Type, Effects }

/// De qué se habla en `:type`, `:effects` y `:cost`.
#[derive(Clone, Copy, Debug)]
pub enum Subject { Value(T), Fn(usize) }

pub struct Body {
    /// Todas las variables, en orden, también las tapadas por otra.
    pub vars: Vec<(String, L, T)>,
    /// Cuántas había antes de la última entrada.
    pub before: usize,
    pub subject: Option<Subject>,
}

pub fn lower_session(c: &mut Checker, said: Vec<Said>, ask: Ask) -> R<(Func, Body)> {
    let mut l = Lower::new(c, 1, Rc::default());
    l.ret = Some(UNIT);
    let (mut before, mut subject) = (0, None);
    for (i, e) in said.iter().enumerate() {
        let last = i + 1 == said.len();
        l.module = e.module;
        l.file = l.c.modules[e.module].file;
        l.session = Some(l.cleanup.len());
        l.block_vars = l.vars.len();
        // Una entrada que falló y las anteriores no se vuelven a ejecutar, así que nada queda muerto detrás.
        (l.dead, subject) = (false, None);
        if last { before = l.vars.len(); l.names.clear(); }
        let (body, tail) = if e.shows { let (t, b) = e.stmts.split_last().unwrap(); (b, Some(t)) } else { (&e.stmts[..], None) };
        for s in body { l.stmt(s)?; }
        if let Some(Stmt { kind: StmtKind::Expr(x), span }) = tail { l.at = *span; subject = l.show(x, if last { ask } else { Ask::Run })?; }
        l.lose(&e.lost);
        l.at = Span { start: l.c.files[l.file as usize].1.len() as u32, end: l.c.files[l.file as usize].1.len() as u32 };
        l.emit(Inst::Yield(Opnd::Const(Const::Unit)));
    }
    l.drops_to(0);
    l.emit(Inst::Ret(Opnd::Const(Const::Unit)));
    let vars = l.vars.iter().map(|v| (v.name.clone(), v.local, v.ty)).collect();
    let f = Func { name: "la sesión".into(), params: 0, ret: UNIT, locals: l.locals, code: l.code, locs: l.locs, generator: None, task: None };
    if let Some(s) = l.huge { return Err(l.c.diag(l.module, s, "NX-E0003", "el tipo de este valor es demasiado grande")); }
    crate::own::check(&f, &l.names)?;
    l.facts.names = l.names;
    crate::loans::check(l.c, &f, &l.facts)?;
    Ok((f, Body { vars, before, subject }))
}

impl Lower<'_> {
    /// Muestra el valor y su tipo. Los que no dicen nada, `()` y `Ok(())`, no se muestran, y el
    /// error de algo que no da nada más se cuenta como si llevara `?`: así, `Main()` acaba igual
    /// que con `nexo run`.
    fn show(&mut self, e: &Expr, ask: Ask) -> Out<Option<Subject>> {
        if ask != Ask::Run {
            // De una función se dice lo suyo, sin elegir sus tipos.
            let f = if let ExprKind::Generic(f, _) = &e.kind { f } else { e };
            if let Some(Item::Fn(f)) = self.path_item(f)? && (ask == Ask::Type || self.c.fns[f].decl.body.is_some()) { return Ok(Some(Subject::Fn(f))); }
        }
        let (cm, bm) = (self.cleanup.len(), self.borrows.len());
        let v = self.expr(e, None)?;
        self.dropped(e);
        let t = v.ty;
        if ask == Ask::Run && matches!(self.c.types.get(t), Ty::Future(..)) { return self.err(e.span, "NX-E0114", "esto prepara un trabajo `async` y nadie lo hace").help2("con `use std.task`: `task.Run(F())`"); }
        if ask == Ask::Run && t != NEVER && t != UNIT {
            let error = match self.c.types.get(t) { Ty::Adt(a, x) if *a == self.c.result && x[0] == UNIT => Some(x[1]), _ => None };
            let quiet = error.is_some();
            let fails = match (error, &v.k) { (Some(x), VK::Tmp(l)) if self.c.has_cap(x, Cap::Format) => Some((x, *l)), _ => None };
            let p = self.place(v);
            self.at = e.span;
            let skip = if quiet {
                let (tag, c) = (self.tmp(I64), self.tmp(BOOL));
                self.emit(Inst::Tag(tag, p.clone()));
                self.emit(Inst::Bin(c, Bin::Eq, Opnd::Local(tag), Opnd::Const(Const::Int(1)), I64));
                Some(self.br_false(Opnd::Local(c)))
            } else { None };
            if let Some((x, l)) = fails {
                self.stop_entry(l, 1, Some((x, e.span)), self.session.unwrap())?;
                self.patch(skip.unwrap());
                self.end_temps(cm);
                self.borrows.truncate(bm);
                return Ok(Some(Subject::Value(t)));
            }
            let name = self.n(t);
            let (kind, line) = (self.owned_tmp(STRING), self.owned_tmp(STRING));
            if matches!(self.c.types.get(t), Ty::Closure(_)) { self.emit(Inst::Const(line, Const::Str(name))); } else {
                let text = self.owned_tmp(STRING);
                self.emit(Inst::Format(text, p));
                self.emit(Inst::Const(kind, Const::Str(format!(" : {name}"))));
                self.emit(Inst::Concat(line, vec![Place::local(text), Place::local(kind)]));
            }
            self.emit(Inst::Print(Place::local(line)));
            if let Some(s) = skip { self.patch(s); }
        }
        self.end_temps(cm);
        self.borrows.truncate(bm);
        Ok(Some(Subject::Value(t)))
    }

    /// Lo que quedó a medias no se puede volver a nombrar, ni la closure que lo tenía prestado.
    fn lose(&mut self, which: &[usize]) {
        self.lost.extend(which.iter().map(|k| self.vars[*k].local));
        loop {
            let more: Vec<L> = self.borrows.iter().filter(|b| self.lost.contains(&b.place.base)).filter_map(|b| b.owner).filter(|o| !self.lost.contains(o)).collect();
            if more.is_empty() { break; }
            self.lost.extend(more);
        }
        self.released.extend(&self.lost);
    }

    /// `?` fuera de una función: el fallo se muestra y la entrada acaba ahí, como acabaría `Main`.
    pub(super) fn stop_entry(&mut self, l: L, bad: u32, error: Option<(T, Span)>, mark: usize) -> Out<()> {
        let mut out = Opnd::Const(Const::Str("no hay ningún valor: es `None`".into()));
        if let Some((t, s)) = error {
            self.need_cap(t, Cap::Format, s)?;
            let x = self.tmp(t);
            self.emit(Inst::Take(x, Place { base: l, proj: vec![Proj::Payload(bad, 0)] }));
            // Un código de la biblioteca se explica al mostrarlo.
            out = Opnd::Local(x);
            if t != I64 && t != STRING {
                let text = self.tmp(STRING);
                self.emit(Inst::Format(text, Place::local(x)));
                if self.needs_drop(t) { self.emit(Inst::Drop(Place::local(x))); }
                out = Opnd::Local(text);
            }
        }
        self.drops_to(mark);
        self.emit(Inst::Yield(out));
        self.emit(Inst::Ret(Opnd::Const(Const::Unit)));
        Ok(())
    }
}
