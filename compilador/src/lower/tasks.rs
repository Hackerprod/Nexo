//! Funciones `async`: qué guarda un `Future`, `await`, y las tareas de una región.
use super::*;

/// Las tareas de una región abierta en una función `async`.
pub(super) struct Crew {
    region: u32,
    /// El local que las tiene (`task.Group`), y dónde se crea.
    pub(super) local: L,
    init: [usize; 2],
    /// Sus tareas las hacen otros hilos.
    far: bool,
    /// Alguien lanza algo en ella.
    used: bool,
    /// Cuántos ámbitos había al abrirla.
    depth: usize,
}

/// La función que ejecuta un trabajo `async`, cuando se sabe. `at`: dónde se preparó, si fue en esta función.
#[derive(Clone, Copy, Debug)]
pub(super) struct Known { pub f: F, pub node: Node, pub at: Option<Span> }

const PENDING: &str = "lo usa un trabajo `async` que todavía no ha acabado";

impl Crew { pub(super) fn open(&self, regions: &[u32]) -> bool { regions.contains(&self.region) } }

impl Lower<'_> {
    pub(super) fn is_handle(&self, t: T) -> bool { matches!(self.c.types.get(t), Ty::Adt(a, _) if Some(*a) == self.c.special.handle) }
    /// Una función de `std.task`.
    fn task_fn(&self, n: &str) -> usize {
        let m = self.c.modules.iter().position(|m| m.name == "std.task").expect("std.task");
        match self.c.modules[m].items[n].0 { Item::Fn(f) => f, _ => unreachable!("std.task.{n}") }
    }

    /// La variable a la que acaba llevando un puntero, si se sabe.
    pub(super) fn root(&self, mut l: L) -> L { while let Some(o) = self.origins.get(&l) { l = *o; } l }
    fn unnamed(&self, l: L) -> bool { self.locals[l as usize].name.is_none() }

    /// Lo que un futuro se queda prestado: sus argumentos por referencia, y las regiones de lo que se lleva.
    /// `mark`: lo prestado antes de evaluarlos.
    pub(super) fn keep_borrows(&mut self, mark: usize, args: &[IArg], modes: &[Mode], s: Span) -> Out<()> {
        // Lo que ya prestaban las closures y los futuros que se le dan sigue prestado.
        let mut kept: Vec<Borrow> = self.borrows.split_off(mark).into_iter().filter(|b| b.why == PENDING || b.why == closures::LENT).collect();
        for (a, m) in args.iter().zip(modes) {
            match a {
                IArg::Ref(p) if self.facts.fixed.contains(&p.base) => {}
                IArg::Ref(p) => {
                    if self.lent.iter().any(|x| p.proj.is_empty() && x.0 == p.base) || self.row_at(p) { return self.err(s, "NX-E1205", "una fila de esta tabla no existe entera en memoria, y el trabajo la usaría después").help2("dale una copia: `var fila = tabla.Row(i)`"); }
                    let base = self.root(p.base);
                    let proj = if base == p.base { p.proj.clone() } else { vec![] };
                    kept.push(Borrow { place: Place { base, proj }, excl: *m == Mode::Edit, why: PENDING, owner: None });
                }
                _ if let Some((_, p, _)) = self.seen(a).cloned() => {
                    let base = self.root(p.base);
                    let proj = if base == p.base { p.proj } else { vec![] };
                    kept.push(Borrow { place: Place { base, proj }, excl: *m == Mode::Edit, why: PENDING, owner: None });
                }
                IArg::Val(Opnd::Local(l)) => {
                    let t = self.locals[*l as usize].ty;
                    if let Some(k) = self.c.region_in(t, &|k| k > 0) && let Some(r) = self.vars.iter().rev().find(|v| matches!(self.c.types.get(v.ty), Ty::Region(x) if *x == k)) {
                        kept.push(Borrow { place: Place::local(r.local), excl: false, why: PENDING, owner: None });
                    }
                }
                IArg::Val(_) => {}
            }
        }
        self.borrows.extend(kept);
        Ok(())
    }
    /// ¿Se queda algo que no es suyo?
    pub(super) fn holds(&mut self, args: &[IArg], ts: &[T]) -> bool {
        args.iter().any(|a| match a {
            IArg::Ref(_) => true,
            IArg::Val(Opnd::Local(l)) => { let t = self.locals[*l as usize].ty; self.c.has_refs(t) || self.c.region_in(t, &|_| true).is_some() }
            IArg::Val(_) => false,
        }) || ts.iter().any(|t| self.c.has_refs(*t) || self.c.region_in(*t, &|_| true).is_some())
    }
    /// Un futuro que pasa a una variable no puede usar un valor sin nombre: acaba con la sentencia.
    pub(super) fn no_loose(&self, mark: usize, s: Span) -> Out<()> {
        match self.borrows[mark..].iter().find(|b| b.why == PENDING && self.unnamed(b.place.base)) {
            Some(b) if self.wrapped.iter().any(|w| w.0 == b.place.base) => self.err(s, "NX-E1205", "este trabajo usa un valor prestado como `dyn` solo en esta sentencia, que acaba antes que él").help2("guárdalo antes como `dyn`: `let x: dyn Trait = …`; o espéralo aquí mismo con `await`"),
            Some(_) => self.err(s, "NX-E1205", "este trabajo usa un valor que acaba con esta sentencia, antes que él").help2("guárdalo antes en una variable: `let x = …`; o espéralo aquí mismo con `await`"),
            None => Ok(()),
        }
    }
    /// Lo que presta no puede ir a donde dure más que lo prestado. `other`: qué se dice de una closure.
    pub(super) fn no_refs<X>(&self, t: T, s: Span, other: &str) -> Out<X> {
        fn future(c: &Checker, t: T) -> bool { match c.types.get(t) { Ty::Future(_, h, _) => *h, Ty::List(e) => future(c, *e), Ty::Adt(_, a) => a.iter().any(|x| future(c, *x)), _ => false } }
        if future(self.c, t) { return self.err(s, "NX-E1205", "este trabajo `async` usa variables de esta función, y podría durar más que ellas").help2("espéralo aquí con `await`; o haz que su función reciba esos valores con `move`, y así son suyos; o, si son lo que recibe esta función y es lo que devuelve, dilo en su firma: `-> Future<T> from(x)`"); }
        self.err(s, "NX-E1104", other)
    }

    /// Lo que se presta para cambiarlo no se queda abierto mientras otros avanzan.
    pub(super) fn no_guards(&mut self, mark: usize, s: Span, what: &str) -> Out<()> {
        let bad = self.borrows[..mark].iter().filter(|b| self.live(b)).find(|b| b.excl && b.why != PENDING).cloned();
        let Some(b) = bad else { return Ok(()) };
        // Un generador que se está recorriendo es solo de esta función.
        let t = self.c.place_ty(&self.locals, &b.place);
        if b.why.ends_with("un `for`") && self.c.items(t).is_none() { return Ok(()); }
        let d = self.diag(s, "NX-E1204", format!("`{}` está prestado para cambiarlo y aquí se para {what}: {}", self.lname(b.place.base), b.why));
        Err(match b.owner { Some(_) => self.how_to_free(&b, d), None => d.help("acaba ese bloque antes de esperar") })
    }

    /// `await f`: hace el trabajo aquí, dejando pasar a otros cada vez que se para.
    pub(super) fn await_(&mut self, x: &Expr, e: &Expr, want: Option<T>) -> Out<Val> {
        if self.task.is_none() {
            return self.err(e.span, "NX-E1201", "`await` solo se usa dentro de una función `async`").help2("declárala `async fn`; desde una función normal, con `use std.task`: `task.Run(Trabajo())`");
        }
        let mark = self.borrows.len();
        let w = want.map(|t| self.c.types.add(Ty::Future(t, false, None)));
        let mut v = self.expr(x, w)?;
        if v.ty == NEVER { return Ok(v); }
        if self.is_handle(v.ty) {
            let Ty::Adt(_, args) = self.c.types.get(v.ty).clone() else { unreachable!() };
            let o = self.held(v, false, x.span)?;
            let f = self.task_fn("Join");
            v = self.invoke(f, args, vec![IArg::Val(o)], e.span)?;
        }
        let Ty::Future(t, ..) = *self.c.types.get(v.ty) else {
            let d = self.diag(x.span, "NX-E0102", format!("`await` espera un trabajo `async`, y esto es `{}`", self.n(v.ty)));
            return Err(if matches!(self.c.types.get(v.ty), Ty::Adt(..)) { d } else { d.help("quita `await`: el valor ya está") });
        };
        self.no_guards(mark, e.span, "a esperar")?;
        let Opnd::Local(f) = self.own(v, x.span)? else { unreachable!("futuro") };
        let (known, may) = self.whose(f, e.span);
        self.at = e.span;
        // Si han pedido que esta tarea acabe, no sigue: quien la lleva suelta su marco.
        let c = self.tmp(BOOL);
        self.emit(Inst::CallExt(c, "task_stopping".into(), vec![]));
        let go = self.br_false(Opnd::Local(c));
        self.emit(Inst::Yield(Opnd::Const(Const::Unit)));
        self.patch(go);
        let top = self.here();
        self.emit(Inst::Runs(known, false, may));
        self.emit(Inst::Poll(c, Place::local(f)));
        let done = self.br_false(Opnd::Local(c));
        self.emit(Inst::Yield(Opnd::Const(Const::Unit)));
        self.emit(Inst::Jump(top));
        self.patch(done);
        let r = self.owned_tmp(t);
        self.emit(Inst::Finish(r, Place::local(f)));
        // Lo que tenía prestado ya está libre.
        self.borrows.truncate(mark);
        Ok(self.val(t, r))
    }
    /// La función cuyo cuerpo ejecuta el futuro de este local, si se sabe, y lo que puede hacer si no. Lo apunta como una llamada.
    fn whose(&mut self, l: L, s: Span) -> (Option<F>, u8) {
        if let Some(k) = self.futures.get(&l).copied() {
            self.draft.calls.push((k.node, s));
            return (Some(k.f), 0);
        }
        let may = crate::own::ANY & if let Ty::Future(_, _, Some(p)) = self.c.types.get(self.locals[l as usize].ty) { !p.resume } else { u8::MAX };
        self.draft.unknown(may, s, crate::own::HIRED.into());
        (None, may)
    }
    /// Un trabajo de tipo `have` se da donde se espera uno que cumpla `want`: se mira al final, cuando se sepa qué hace cada función.
    pub(super) fn pledged(&mut self, have: T, known: Option<Known>, want: Pledge, s: Span) {
        let Ty::Future(_, _, old) = *self.c.types.get(have) else { return };
        if old == Some(want) { return; }
        let (open, inner) = (self.env.open, !self.env.open && !self.env.args.is_empty());
        for (op, mask) in want.each() {
            if mask == 0 { continue; }
            let at = |why: Option<String>| At::Work { file: self.file, at: s, op, why, inner };
            let (who, at) = match (old, known) {
                (Some(p), _) => {
                    let less = mask & !p.each().iter().find(|x| x.0 == op).unwrap().1;
                    (Node::Bits(less), at(Some(format!("el suyo no promete `{}`", crate::own::words(!less)))))
                }
                // Sale de otra función, así que su marco ya se reservó.
                (None, Some(Known { at: None, .. })) if op == "create" => (Node::Bits(crate::own::ALLOC), at(Some("lo da una función, y su marco sale de ella".into()))),
                (None, Some(Known { at: Some(x), .. })) if op == "create" => (Node::Frame(self.file, x.start, x.end), at(None)),
                (None, Some(k)) if op == "resume" => (k.node, at(None)),
                (None, Some(Known { node: Node::Asked(f), .. })) => {
                    let d = &self.c.fns[f].decl;
                    let said = d.with.as_ref().and_then(|w| w.ops.iter().find(|x| x.0.name == op)).map_or(0, |x| crate::own::bits(&x.1));
                    (Node::Bits(mask & !said), at(Some(format!("viene de `{}`, y ese trait no lo promete de `{op}`: escríbelo en su firma con `with`", d.name.name))))
                }
                // Lo que suelta su marco se sabe cuando está hecha.
                (None, Some(k)) => {
                    if open { continue; }
                    let at = at(None);
                    match self.c.funcs.get(k.f as usize).and_then(|f| f.as_ref()?.task?.closer) {
                        Some(c) => (Node::Made(c), at),
                        None => { self.c.late.entry(k.f).or_default().push((mask, at)); continue; }
                    }
                }
                (None, None) => (Node::Bits(if op == "create" { crate::own::ALLOC } else { crate::own::ANY | crate::own::SUSPEND }), at(Some("de este no se sabe cuál es, porque su tipo no lleva contrato".into()))),
            };
            self.c.promises.push(Promise { who, mask, at });
        }
    }

    /// `with m.Lock() as v { … }`: nadie más lo abre hasta el final del bloque.
    pub(super) fn lock(&mut self, v: Val, s: Span, args: &[Arg], name: &Ident, body: &Block) -> Out<()> {
        if v.ty == NEVER { return Ok(()); }
        let t = match self.c.types.get(v.ty) { Ty::Adt(a, x) if Some(*a) == self.c.special.common => x[0], _ => return self.no_guard(s) };
        if !args.is_empty() { return self.err(s, "NX-E0111", "`Lock` no lleva argumentos"); }
        let p = self.place(v);
        let sc = self.push_scope();
        self.borrows.push(Borrow { place: p.clone(), excl: true, why: "está abierto hasta el final de su `with`", owner: None });
        self.at = s;
        let ht = self.c.types.add(Ty::Held(t));
        let h = self.owned_tmp(ht);
        self.emit(Inst::Lock(h, p));
        let l = self.local(t, true, Some(name.name.clone()));
        self.emit(Inst::Ref(l, Place { base: h, proj: vec![Proj::Field(0)] }));
        self.vars.push(Var { name: name.name.clone(), local: l, ty: t, kind: VarKind::Edit });
        self.block(body)?;
        self.pop_scope(sc);
        Ok(())
    }

    // ---- Regiones ----

    pub(super) fn open_crew(&mut self, region: u32, far: bool) {
        let (g, ids) = (self.c.special.group.expect("std.task"), self.c.list(I64));
        let t = self.c.types.add(Ty::Adt(g, vec![]));
        let (a, l) = (self.tmp(ids), self.tmp(t));
        let init = [self.emit(Inst::MakeList(a, vec![])), self.emit(Inst::MakeStruct(l, vec![Opnd::Local(a)]))];
        self.cleanup.push(l);
        self.crews.push(Crew { region, far, local: l, init, used: false, depth: self.marks.len() });
    }
    pub(super) fn close_crew(&mut self) {
        let c = self.crews.pop().unwrap();
        self.spawned.retain(|x| x.0 != c.region);
        // Sin tareas no hay grupo: ni se crea ni se suelta.
        if !c.used { for i in c.init { let u = self.tmp(BOOL); self.code[i] = Inst::Const(u, Const::Bool(false)); } }
    }
    /// Suelta lo que haya por encima de `mark`. En cada región, primero sus tareas: usan lo demás.
    pub(super) fn drops_to(&mut self, mark: usize) {
        let list = self.cleanup[mark..].to_vec();
        let mut end = list.len();
        for k in (0..self.crews.len()).rev() {
            let g = self.crews[k].local;
            let Some(at) = list.iter().position(|l| *l == g) else { continue };
            self.emit(Inst::Drop(Place::local(g)));
            for l in list[at + 1..end].iter().rev() { self.emit(Inst::Drop(Place::local(*l))); }
            end = at;
        }
        for l in list[..end].iter().rev() { self.emit(Inst::Drop(Place::local(*l))); }
    }
    /// Sale de la función con `o`.
    pub(super) fn leave(&mut self, o: Opnd) -> usize {
        let Some(l) = self.task else { self.drops_to(0); return self.emit(Inst::Ret(o)); };
        if self.locals[l as usize].ty != UNIT { self.emit(Inst::Store(Place::local(l), o)); }
        self.drops_to(0);
        self.emit(Inst::Ret(Opnd::Const(Const::Unit)))
    }

    /// Lo que se lleva una tarea a otro hilo tiene que poder ir. `t`: lo que devuelve.
    fn can_leave(&mut self, f: L, t: T, s: Span) -> Out<()> {
        let Some(mut all) = self.carries.get(&f).cloned() else {
            return self.err(s, "NX-E1109", "no se sabe qué lleva este `Future`, y a otro hilo no puede ir cualquier cosa").help2("llama a la función aquí mismo: `r.Spawn(Trabajo())`");
        };
        all.push(t);
        for t in all {
            if let Some((what, why)) = self.stays_home(t, &mut vec![]) {
                let n = self.n(t);
                return self.err(s, "NX-E1109", if what == t { format!("un `{n}` no puede ir a otro hilo: {why}") } else { format!("un `{n}` no puede ir a otro hilo: lleva dentro `{}`, y {why}", self.n(what)) })
                    .help2("quita `executor: migrable`, o dale a la tarea otra cosa, como una copia de los datos");
            }
        }
        Ok(())
    }
    /// Lo que hay en un `t` que no puede salir de su hilo, y por qué.
    fn stays_home(&mut self, t: T, seen: &mut Vec<T>) -> Option<(T, &'static str)> {
        if seen.contains(&t) { return None; }
        seen.push(t);
        let inside = match self.c.types.get(t).clone() {
            Ty::Adt(a, _) if matches!(self.c.adts[a].decl.body, crate::ast::AdtBody::Handle(_)) => return Some((t, "es de una librería de C, que no dice si se puede")),
            Ty::Adt(a, _) if Some(a) == self.c.special.handle => return Some((t, "es una tarea de este")),
            // Se mira otra vez en cada versión, con el tipo de verdad.
            Ty::Dyn(_) => return Some((t, "no se sabe qué lleva")),
            Ty::Future(..) => return Some((t, "no se sabe qué lleva")),
            Ty::List(e) | Ty::Held(e) => vec![e],
            Ty::Closure(i) => self.c.closures[i].caps.iter().map(|x| x.2).collect(),
            // Un `RawHandle` lleva a valores de su tipo.
            Ty::Adt(a, args) if Some(a) == self.c.special.loose => args,
            Ty::Adt(a, args) => (0..self.c.adts[a].parts.len()).flat_map(|v| self.c.parts(a, &args, v)).collect(),
            _ => vec![],
        };
        inside.into_iter().find_map(|t| self.stays_home(t, seen))
    }

    /// `r.Spawn(F())` y `r.RequestCancel(h)`.
    pub(super) fn region_call(&mut self, v: Val, n: &Ident, args: &[Arg], e: &Expr) -> Out<Option<Val>> {
        let Ty::Region(id) = *self.c.types.get(v.ty) else { return Ok(None) };
        if !matches!(n.name.as_str(), "Spawn" | "RequestCancel") { return Ok(None); }
        if self.task.is_none() { return self.err(e.span, "NX-E1201", format!("`{}` solo se usa dentro de una función `async`", n.name)).help2("declárala `async fn`: al salir de la región hay que esperar a sus tareas"); }
        let [Arg { label: None, value }] = args else { return self.err(e.span, "NX-E0111", format!("`{}` lleva un argumento", n.name)); };
        let place = self.place(v.clone());
        let name = self.lname(place.base);
        let mark = self.borrows.len();
        if n.name == "RequestCancel" {
            let x = if let ExprKind::Access(Mode::View, x) = &value.kind { x } else { value };
            let h = self.place_expr(x, false)?;
            if h.ty == NEVER { return Ok(Some(h)); }
            if !self.is_handle(h.ty) { return self.err(value.span, "NX-E0102", format!("`RequestCancel` recibe un `TaskHandle` y hay `{}`", self.n(h.ty))); }
            let Ty::Adt(_, ts) = self.c.types.get(h.ty).clone() else { unreachable!() };
            if ts[1] != v.ty { return self.err(value.span, "NX-E1212", format!("esta tarea es de la región `{}`, no de `{name}`", self.n(ts[1]))).help2(&format!("pídeselo a la suya: `{}.RequestCancel(…)`", self.n(ts[1]))); }
            let a = self.ref_arg(h.clone(), h.ty);
            let f = self.task_fn("Cancel");
            return self.invoke(f, ts, vec![a], e.span).map(Some);
        }
        let w = self.expr(value, None)?;
        if w.ty == NEVER { return Ok(Some(w)); }
        let Ty::Future(t, ..) = *self.c.types.get(w.ty) else { return self.err(value.span, "NX-E0102", format!("`Spawn` recibe un trabajo `async` y hay `{}`", self.n(w.ty))).help2(&format!("llama a una función `async` sin esperarla: `{name}.Spawn(Trabajo())`")); };
        if self.c.has_refs(t) { return self.no_refs(t, value.span, "una tarea no puede dar una closure que presta variables"); }
        let Some(k) = self.crews.iter().position(|c| c.region == id) else { return self.err(e.span, "NX-E1201", format!("`{name}` no se abrió en esta función `async`: sus tareas acabarían después")).help2("lanza la tarea donde se abre la región"); };
        let Opnd::Local(f) = self.held(w, false, value.span)? else { unreachable!("futuro") };
        if self.crews[k].far { self.c.threads = true; self.can_leave(f, t, value.span)?; }
        // Lo que usa tiene que durar más que la región, que espera a sus tareas al salir.
        let used: Vec<Borrow> = self.borrows[mark..].iter().filter(|b| b.why == PENDING || b.why == closures::LENT).cloned().collect();
        let inner = self.marks.get(self.crews[k].depth + 1).copied().unwrap_or(usize::MAX);
        for b in &used {
            let l = self.root(b.place.base);
            match self.vars.iter().rposition(|v| v.local == l) {
                Some(i) if i < inner => {}
                Some(_) => return self.err(value.span, "NX-E1205", format!("la tarea usa `{}`, que acaba antes que la región `{name}`", self.lname(l))).help2("declárala antes de la región, o directamente en su bloque; o entrégala con `move`"),
                None => return self.err(value.span, "NX-E1205", format!("la tarea usa un valor que acaba con esta sentencia, antes que la región `{name}`")).help2("guárdalo antes en una variable: `let x = …`; o haz que la función lo reciba con `move`"),
            }
        }
        self.borrows.truncate(mark);
        self.spawned.extend(used.into_iter().map(|b| (id, Borrow { owner: None, why: "lo usa una tarea hasta el final de su región", ..b })));
        self.crews[k].used = true;
        let (known, may) = self.whose(f, e.span);
        self.at = e.span;
        self.emit(Inst::Runs(known, true, may));
        let g = self.crews[k].local;
        let launch = self.task_fn(if self.crews[k].far { "LaunchFar" } else { "Launch" });
        self.invoke(launch, vec![t, v.ty], vec![IArg::Ref(Place::local(g)), IArg::Ref(place), IArg::Val(Opnd::Local(f))], e.span).map(Some)
    }
}
