//! Comprobación de tipos y bajada de un cuerpo a IR, en una sola pasada. El tipo de cada
//! expresión se deduce en el momento, con ayuda del tipo esperado; si no basta, se pide.
use crate::ast::*;
use crate::check::*;
use crate::diag::{Diag, R};
use crate::ir::{Arg as IArg, Bin, CapMode, Const, F, Func, Inst, L, Loc, Local, Opnd, Place, Proj, T, Un};
use crate::own::{At, Draft, Node, Promise};
use crate::loans::{self, Facts, Flow, Origin, Sent};
use crate::types::*;
use crate::notes::Named;
use std::rc::Rc;

mod calls;
mod closures;
mod dynamic;
mod matching;
mod numbers;
mod raw;
mod session;
mod slices;
mod tasks;
pub use session::{Ask, Body, Said, Subject, lower_session};
use closures::ExpectedSig;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VarKind {
    Let, Var, View, Edit,
    /// Lo que una closure capturó con `copy` o `move`: es suyo y puede cambiarlo.
    Own,
    /// Una `region`: solo se presta.
    Region,
}

#[derive(Clone, Debug)]
struct Var { name: String, local: L, ty: T, kind: VarKind }

struct Scope { marks: usize, vars: usize, cleanup: usize, borrows: usize, released: usize }

#[derive(Clone, Debug)]
struct Borrow { place: Place, excl: bool, why: &'static str, owner: Option<L> }

struct Loop { cleanup: usize, breaks: Vec<usize>, conts: Vec<usize> }

/// Valor de un parámetro que no se da.
enum Absent { None, Literal(Expr), Const(usize) }

/// Destino de `value:`.
struct Target { ty: Option<T>, want: Option<T>, dst: Option<L>, cleanup: usize, exits: Vec<usize>, loops: usize, regions: usize }

#[derive(Clone, Debug)]
enum VK {
    Const(Const),
    /// Lugar que sigue siendo de otro.
    Place(Place),
    /// Temporal propio, registrado en `cleanup`.
    Tmp(L),
    Never,
}
#[derive(Clone, Debug)]
struct Val { ty: T, k: VK, /** El lugar cuelga de un temporal: se puede vaciar. */ temp: bool }

/// Parámetros de tipo a la vista: sus nombres, escritos sobre `owner`, y lo que valen aquí.
#[derive(Default)]
struct Env {
    names: Vec<(String, T)>,
    owner: u32,
    args: Vec<Option<T>>,
    /// Se está comprobando la definición, con los parámetros sin resolver.
    open: bool,
}

pub struct Lower<'c> {
    c: &'c mut Checker,
    module: usize,
    file: u32,
    env: Rc<Env>,
    locals: Vec<Local>,
    code: Vec<Inst>,
    locs: Vec<Loc>,
    at: Span,
    vars: Vec<Var>,
    /// Los nombres por debajo de este índice no se ven (constantes y valores por defecto).
    barrier: usize,
    cleanup: Vec<L>,
    borrows: Vec<Borrow>,
    /// Closures ya soltadas en este ámbito: sus préstamos terminaron, pero solo por este camino.
    released: Vec<L>,
    loops: Vec<Loop>,
    targets: Vec<Target>,
    ret: Option<T>,
    gen_item: Option<T>,
    dead: bool,
    /// El primer error de este cuerpo.
    first: Option<Box<Diag>>,
    /// Hay variables a la vista que no se pudieron declarar bien.
    tainted: bool,
    /// Cuántas de las primeras variables son capturas de una closure.
    captured: usize,
    /// Los argumentos que se miran son los de un struct o una variante.
    building: bool,
    depth: u32,
    /// Primera variable del bloque actual.
    block_vars: usize,
    /// Cambia algo de lo que la closure capturó para ella.
    changes_own: Rc<std::cell::Cell<bool>>,
    /// Dónde se nombra cada variable, para señalarla en un error.
    names: Vec<(L, Span)>,
    /// Funciones pasadas como argumento, y dónde.
    given: Vec<(T, Span)>,
    /// Lo que llama, dicho por su definición: sirve al comprobar código genérico.
    draft: Draft,
    /// Cuántas de las primeras variables son parámetros.
    given_in: L,
    /// Dónde aparece un valor de un tipo desmesurado.
    huge: Option<Span>,
    /// En la consola: lo que había por soltar al empezar la entrada.
    session: Option<usize>,
    /// Variables de la consola que quedaron a medias.
    lost: Vec<L>,
    /// Regiones abiertas ahora mismo en este cuerpo.
    regions: Vec<u32>,
    /// Filas de una tabla por columnas (`split.rs`): locales que nombran una, o las nombran todas.
    rows: Vec<L>,
    all_rows: Vec<L>,
    /// Filas enteras prestadas con `edit`: dónde se montó cada una y su sitio, al que vuelven
    /// después de la llamada. Con una closure, las que ella capturó.
    lent: Vec<(L, Place)>,
    /// De qué locales sale algo prestado con `edit`.
    edited: Vec<L>,
    held: Vec<(usize, L, Place)>,
    /// Lo prestado como `dyn`, y de qué tipo es.
    wrapped: Vec<(L, T)>,
    /// Lo que se montó para una sentencia, y acaba con ella.
    brief: Vec<(L, u32)>,
    /// Cuántos bloques hay abiertos.
    nest: u32,
    /// En una función `async`: dónde deja su resultado.
    task: Option<L>,
    /// Se llama a `std.task`.
    lax: bool,
    /// Se está bajando `Slice.EditTwo`, que presta dos sitios de la misma lista después de mirar que son distintos.
    apart: bool,
    /// Los grupos de tareas de las regiones abiertas, y lo que esas tareas tienen prestado.
    crews: Vec<tasks::Crew>,
    spawned: Vec<(u32, Borrow)>,
    /// A dónde apunta cada puntero sin sitio propio.
    origins: std::collections::HashMap<L, L>,
    /// Qué función ejecuta cada futuro, si se sabe.
    futures: std::collections::HashMap<L, tasks::Known>,
    /// Los tipos de lo que se lleva cada uno.
    carries: std::collections::HashMap<L, Vec<T>>,
    /// Cuántas variables había al abrir cada ámbito.
    marks: Vec<usize>,
    /// Lo que mira cada closure: su número, qué y dónde se nombra.
    loans: Vec<(usize, Place, Span)>,
    /// Lo que hace falta para saber de quién es cada préstamo (`loans.rs`).
    facts: Facts,
    /// Las vistas recibidas con `edit`: por ellas sí se cambian los elementos.
    cutters: std::collections::HashSet<L>,
    /// De dónde sale cada vista (`slices.rs`), y si es para cambiarlo.
    sliced: Vec<(L, Place, bool)>,
    /// La vista sobre la que se llama ahora mismo a un método.
    /// El campo por el que pregunta `mem.OffsetOf`, y dónde está escrito.
    wanted_field: Option<(String, Span)>,
    part: Option<slices::View>,
}

type Out<X> = R<X>;

pub fn lower_fn(c: &mut Checker, f: usize, args: &[T], id: F) -> R<Func> {
    if let Some(x) = &mut c.trust { x.here = Some(f); }
    let (d, module, sig) = (c.fns[f].decl.clone(), c.fns[f].module, c.fns[f].sig.clone());
    let owner = c.fns[f].owner;
    let full: Vec<_> = args.iter().map(|a| Some(*a)).collect();
    let env = Env { names: c.env_of(owner), owner, args: full.clone(), open: args.iter().any(|a| c.types.has_param(*a)) };
    let ret = c.subst(sig.ret, owner, &full).unwrap();
    let mut name = format!("{}{}", c.fns[f].prefix, d.name.name);
    // `List<I64>.Push` y no `List<T>.Push<I64>`: los primeros argumentos son los del tipo.
    let mut args = args;
    if !args.is_empty() && let Some(i) = c.block_of(f) {
        let (o, t) = (c.methods[i].owner, c.methods[i].ty);
        let k = c.owners[o as usize].names.len();
        if let Some(t) = c.subst(t, o, &full[..k]) { name = format!("{}.{}", c.tname(t), d.name.name); args = &args[k..]; }
    }
    if !args.is_empty() { name = format!("{name}<{}>", args.iter().map(|a| c.tname(*a)).collect::<Vec<_>>().join(", ")); }
    let open = env.open;
    let mut l = Lower::new(c, module, Rc::new(env));
    l.at = d.name.span;
    l.apart = module == crate::check::PRELUDE && d.name.name == "EditTwo";
    let mut params = vec![];
    for p in &sig.params { params.push((p.name.clone(), p.mode, l.c.subst(p.ty, owner, &full).unwrap())); }
    if d.is_gen { l.gen_item = Some(ret); l.ret = Some(UNIT); } else { l.ret = Some(ret); }
    let n = l.params(&params, d.is_gen);
    if d.is_async { l.task = Some(l.local(ret, false, None)); }
    if !d.is_gen { l.facts.said = Some(loans::Said { flow: l.c.fn_flow(f), written: sig.flow.clone(), copies: l.c.copies(f), names: sig.params.iter().map(|p| p.name.clone()).collect(), at: d.name.span }); }
    let (mut func, draft, _) = l.body(d.body.as_ref().unwrap(), n)?;
    func.name = name;
    if d.is_gen { func.generator = Some(ret); func.ret = UNIT; }
    if let Some(w) = &d.with { promise(c, w, if open { Node::Fn(f) } else { Node::Made(id) }, (!open).then_some(id), module); }
    if open { c.drafts.insert(Node::Fn(f), draft); }
    Ok(func)
}

/// Lo que promete un `with`. `late`: la función `async` ya concreta cuyo marco habrá que soltar.
fn promise(c: &mut Checker, w: &With, who: Node, late: Option<F>, module: usize) {
    for (op, items) in &w.ops {
        let w = With { items: items.clone(), ops: vec![], span: w.span };
        match op.name.as_str() {
            // Preparar una función `async` no hace nada, ni reserva: `frames.rs`.
            "cancel" | "drop" => if let Some(id) = late { c.late.entry(id).or_default().push((crate::own::mask(Some(&w)), At::With(module, w))); },
            _ => {}
        }
    }
    c.promises.push(Promise { who, mask: crate::own::mask(Some(w)), at: At::With(module, w.clone()) });
}

/// Se escribe tal cual donde haga falta: no hay nada que calcular.
pub fn is_literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Unit => true,
        ExprKind::Str(p) => p.iter().all(|p| matches!(p, StrPart::Text(_))),
        ExprKind::Neg(x) => matches!(x.kind, ExprKind::Int(_) | ExprKind::Float(_)),
        ExprKind::List(v) => v.is_empty(),
        ExprKind::Name(n) => n == "None",
        _ => false,
    }
}
/// Baja la función que calcula una constante, o comprueba su literal.
pub fn lower_const(c: &mut Checker, k: usize) -> R<()> {
    if let Some(x) = &mut c.trust { x.here = None; }
    let (value, m, t, name) = { let k = &c.consts[k]; (k.value.clone(), k.module, k.decl_ty, k.name.clone()) };
    let func = c.consts[k].func;
    let mut l = Lower::new(c, m, Rc::default());
    l.ret = Some(t);
    let v = l.expr(&value, Some(t))?;
    let v = l.fit(v, t, value.span)?;
    let Some(id) = func else { return Ok(()) };
    if l.c.is_loose(t) { let n = l.n(t); return l.err(value.span, "NX-E1316", format!("`{n}` no puede ser constante: lleva a algo que solo existe mientras se calcula")).help2("créalo al empezar el programa y pásalo a quien lo use"); }
    if !l.c.copyable(t) || matches!(l.c.types.get(t), Ty::Closure(_)) { let n = l.n(t); return l.err(value.span, "NX-E1316", format!("`{n}` no puede ser constante: es un valor único que alguien tiene que cerrar")); }
    let o = if v.ty == NEVER { Opnd::Const(Const::Unit) } else { l.own(v, value.span)? };
    l.at = value.span;
    if !l.dead { l.drops_to(0); l.emit(Inst::Ret(o)); }
    let f = Func { name, params: 0, ret: t, locals: l.locals, code: l.code, locs: l.locs, generator: None, task: None };
    if let Some(s) = l.huge { return Err(c.diag(m, s, "NX-E0003", "el tipo de este valor es demasiado grande")); }
    crate::own::check(&f, &l.names)?;
    (l.facts.names, l.facts.said) = (l.names, Some(loans::Said::default()));
    loans::check(l.c, &f, &l.facts)?;
    let file = c.modules[m].file;
    c.funcs[id as usize] = Some(f);
    c.promises.push(Promise { who: Node::Made(id), mask: crate::own::IO | crate::own::BLOCK, at: At::Const(file, value.span) });
    Ok(())
}

fn has_effects(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Unit | ExprKind::Name(_) | ExprKind::Generic(..) | ExprKind::Closure(_) => false,
        ExprKind::Str(p) => p.iter().any(|p| matches!(p, StrPart::Hole(e) if has_effects(e))),
        ExprKind::List(v) => v.iter().any(has_effects),
        ExprKind::Field(e, _) | ExprKind::Try(e) | ExprKind::Neg(e) | ExprKind::Not(e) => has_effects(e),
        ExprKind::Await(_) => true,
        ExprKind::Index(a, b) | ExprKind::Bin(_, a, b, _) => has_effects(a) || has_effects(b),
        ExprKind::Range { lo, hi, .. } => has_effects(lo) || has_effects(hi),
        ExprKind::Call(f, args) => has_effects(f) || args.iter().any(|a| has_effects(&a.value)),
        ExprKind::Access(m, e) => *m != Mode::View || has_effects(e),
        ExprKind::If(..) | ExprKind::Match(..) => true,
    }
}
/// ¿Llama a algo? Lo que haga puede verse desde fuera.
fn acts(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Call(..) | ExprKind::If(..) | ExprKind::Match(..) | ExprKind::Try(_) | ExprKind::Await(_) => true,
        ExprKind::Str(p) => p.iter().any(|p| matches!(p, StrPart::Hole(e) if acts(e))),
        ExprKind::List(v) => v.iter().any(acts),
        ExprKind::Field(e, _) | ExprKind::Neg(e) | ExprKind::Not(e) | ExprKind::Access(_, e) => acts(e),
        ExprKind::Index(a, b) | ExprKind::Bin(_, a, b, _) => acts(a) || acts(b),
        ExprKind::Range { lo, hi, .. } => acts(lo) || acts(hi),
        _ => false,
    }
}
fn has_closure(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Closure(_) => true,
        ExprKind::List(v) => v.iter().any(has_closure),
        ExprKind::Call(_, args) => args.iter().any(|a| has_closure(&a.value)),
        _ => false,
    }
}
/// ¿Su tipo depende de lo que se espere fuera?
fn flexible(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Closure(_) => true,
        ExprKind::Neg(e) => flexible(e),
        ExprKind::List(v) => v.is_empty() || v.iter().all(flexible),
        ExprKind::Name(n) => n == "None",
        ExprKind::Bin(op, a, b, _) => matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem) && flexible(a) && flexible(b),
        ExprKind::Call(f, args) => matches!(&f.kind, ExprKind::Name(n) if n == "Ok" || n == "Err" || n == "Some" && args.iter().all(|a| flexible(&a.value))),
        _ => false,
    }
}

impl<'c> Lower<'c> {
    fn new(c: &'c mut Checker, module: usize, env: Rc<Env>) -> Self {
        let file = c.modules[module].file;
        Lower {
            c, module, file, env, locals: vec![], code: vec![], locs: vec![], at: Span::default(), vars: vec![], barrier: 0, cleanup: vec![],
            borrows: vec![], released: vec![], loops: vec![], targets: vec![], ret: None, gen_item: None, dead: false, first: None, tainted: false, captured: 0, building: false, depth: 0, block_vars: 0, changes_own: Default::default(), names: vec![], given: vec![], draft: Draft::default(), given_in: 0, huge: None, session: None, lost: vec![],
            regions: vec![], rows: vec![], all_rows: vec![], lent: vec![], edited: vec![], held: vec![], wrapped: vec![], brief: vec![], nest: 0, loans: vec![], facts: Facts::default(), cutters: Default::default(), sliced: vec![], part: None, wanted_field: None,
            task: None, lax: false, apart: false, crews: vec![], spawned: vec![], origins: Default::default(), futures: Default::default(), carries: Default::default(), marks: vec![],
        }
    }

    // ---- Utilidades ----

    fn err<X>(&self, s: Span, code: &'static str, m: impl Into<String>) -> Out<X> { Err(self.diag(s, code, m)) }
    fn diag(&self, s: Span, code: &'static str, m: impl Into<String>) -> Box<Diag> { Diag::new(self.file, s.start, s.end, code, m) }
    fn n(&self, t: T) -> String { self.c.tname(t) }

    fn put(&mut self, i: Inst) -> usize {
        if let Inst::Ref(l, p) | Inst::Peek(l, p) = &i {
            let (l, o) = (*l, self.root(p.base));
            // Lo que cuelga del entorno de una closure no es de ninguna variable de aquí.
            let env = &self.locals[o as usize];
            if l != o && !(env.is_ref && env.name.is_none()) { self.origins.insert(l, o); }
        }
        self.code.push(i);
        self.locs.push(Loc { file: self.file, start: self.at.start, end: self.at.end });
        self.code.len() - 1
    }
    fn emit(&mut self, i: Inst) -> usize {
        if self.c.special.table.is_none() { return self.put(i); }
        match &i {
            Inst::Ref(l, p) if self.row_at(p) => { let l = *l; self.rows.push(l); }
            Inst::Peek(l, p) if self.rows_at(p) => { let l = *l; self.all_rows.push(l); }
            _ => {}
        }
        let mut back = vec![];
        if let Inst::Call(_, _, a) | Inst::CallExt(_, _, a) | Inst::CallC(_, _, a) = &i {
            for a in a {
                if let IArg::Ref(p) = a && p.proj.is_empty() && let Some(k) = self.lent.iter().position(|x| x.0 == p.base) { back.push(self.lent[k].clone()); }
            }
            if !self.held.is_empty() {
                let tys = self.arg_types(a);
                for (c, l, p) in &self.held { if tys.iter().any(|t| self.c.carries(*t, *c)) { back.push((*l, p.clone())); } }
            }
        }
        let at = self.put(i);
        for (l, p) in back { self.put(Inst::Scatter(vec![p], l)); }
        at
    }
    /// De qué tipo es cada argumento, también el que se prestó como `dyn`.
    fn arg_types(&mut self, a: &[IArg]) -> Vec<T> {
        a.iter().map(|a| match a {
            IArg::Ref(p) => match self.wrapped.iter().find(|w| w.0 == p.base) { Some(w) => w.1, None => self.c.place_ty(&self.locals, p) },
            IArg::Val(Opnd::Local(l)) => self.locals[*l as usize].ty,
            IArg::Val(_) => UNIT,
        }).collect()
    }
    /// ¿Nombra este lugar todas las filas de una tabla por columnas, o una entera?
    fn spot(&mut self, p: &Place) -> (bool, bool) {
        if self.c.special.table.is_none() { return (false, false); }
        let (mut all, mut one) = (self.all_rows.contains(&p.base), self.rows.contains(&p.base));
        let mut t = self.locals[p.base as usize].ty;
        for x in &p.proj {
            (all, one) = (!all && !one && self.c.columns(t).is_some(), all);
            t = self.c.inside_ty(t, x);
        }
        (all, one)
    }
    fn rows_at(&mut self, p: &Place) -> bool { self.spot(p).0 }
    fn row_at(&mut self, p: &Place) -> bool { self.spot(p).1 }
    /// Presta un lugar para que lo cambien. Una fila repartida en columnas se monta, y vuelve a su
    /// sitio después de la llamada.
    fn lend(&mut self, p: Place) -> IArg {
        self.edited.push(p.base);
        if !self.row_at(&p) { return IArg::Ref(p); }
        let t = self.c.place_ty(&self.locals, &p);
        let l = self.local(t, true, None);
        self.emit(Inst::Gather(l, vec![p.clone()]));
        self.lent.push((l, p));
        IArg::Ref(Place::local(l))
    }
    /// ¿Es una lista de una región? El tipo de la lista que lleva dentro.
    fn regional(&mut self, t: T) -> Option<T> {
        match *self.c.types.get(t) { Ty::Adt(a, ref x) if Some(a) == self.c.special.regional => { let e = x[0]; Some(self.c.list(e)) } _ => None }
    }
    fn is_table(&self, t: T) -> bool { matches!(self.c.types.get(t), Ty::Adt(a, _) if Some(*a) == self.c.special.table) }
    fn is_shared(&self, t: T) -> bool { matches!(self.c.types.get(t), Ty::Adt(a, _) if Some(*a) == self.c.special.shared) }
    /// ¿Está este lugar dentro de algo compartido?
    fn in_shared(&mut self, p: &Place) -> bool {
        if self.c.special.shared.is_none() { return false; }
        let mut t = self.locals[p.base as usize].ty;
        for x in &p.proj {
            if self.is_shared(t) { return true; }
            t = self.c.inside_ty(t, x);
        }
        false
    }
    /// Lo que hace las veces de una operación de las listas en un tipo que no lo es: su método, o lo que comparte.
    fn instead(&mut self, d: Box<Diag>, t: T, options: &[(&str, &str)]) -> Box<Diag> {
        if self.is_shared(t) { return d.help("está compartido: su valor es `x.Value`"); }
        let has = self.c.methods_of(self.module, t);
        match options.iter().find(|o| has.iter().any(|h| h == o.0)) { Some(o) => d.help(o.1), None => d }
    }
    fn is_view(&self, t: T) -> bool { matches!(self.c.types.get(t), Ty::Adt(a, _) if Some(*a) == self.c.special.view) }
    /// La lista que lleva dentro una tabla o una lista de región.
    fn list_in(&mut self, v: Val) -> Val {
        let e = match self.c.types.get(v.ty) { Ty::Adt(a, x) if self.c.special.has(*a) => x[0], _ => return v };
        let (ty, temp) = (self.c.list(e), v.temp);
        let mut p = self.place(v);
        p.proj.push(Proj::Field(0));
        Val { ty, k: VK::Place(p), temp }
    }
    /// Un valor que cuelga de una región abierta aquí (desde la número `from`) no sale de ella.
    fn stays(&mut self, t: T, from: usize, s: Span) -> Out<()> {
        let open = &self.regions[from.min(self.regions.len())..];
        let Some(k) = self.c.region_in(t, &|k| open.contains(&k)) else { return Ok(()) };
        let r = self.c.regions[k as usize - 1].clone();
        self.err(s, "NX-E1104", format!("esto vive en la región `{r}`, que acaba antes")).help2("saca una copia con `ToList()`, o usa una región que dure más")
    }
    fn here(&self) -> u32 { self.code.len() as u32 }
    fn patch(&mut self, at: usize) {
        let h = self.here();
        match &mut self.code[at] {
            Inst::Jump(t) => *t = h,
            Inst::Br(_, y, n) => { if *y == u32::MAX { *y = h; } if *n == u32::MAX { *n = h; } }
            _ => unreachable!(),
        }
    }
    /// Emite una llamada, y apunta qué hace con lo que tienen prestado sus argumentos.
    fn emit_call(&mut self, i: Inst, modes: Vec<Mode>, flow: Flow) -> usize {
        let regions = if let Inst::MakeFuture(_, _, a, _) = &i { self.regions_of(a) } else { vec![] };
        let at = self.emit(i);
        self.facts.sent.insert(at, Sent { modes, flow, regions });
        at
    }
    fn no_locked(&mut self, t: T, s: Span) -> Out<()> {
        if !self.c.locks_loan(t, &mut Default::default()) { return Ok(()); }
        self.err(s, "NX-E1104", "lo que hay en un `Mutex` o en un canal puede durar más que esta función, y esto tiene algo prestado de ella").help2("captura con `copy` o `move`")
    }
    /// Una fila de una tabla por columnas se monta para la llamada: nadie se la puede quedar.
    fn no_rows(&mut self, a: &[IArg], flow: &Flow, ret: T, s: Span) -> Out<()> {
        if self.c.special.table.is_none() { return Ok(()); }
        let open = self.env.open;
        let gives = self.c.lends(ret, open);
        let kept = flow.from.iter().chain(&flow.later).flatten().filter(|_| gives).chain(flow.retains.iter().map(|r| &r.0));
        for o in kept.filter(|o| o.deep).copied().collect::<Vec<_>>() {
            if let Some(IArg::Ref(p)) = a.get(o.who as usize) && (self.row_at(p) || self.lent.iter().any(|x| p.proj.is_empty() && x.0 == p.base)) {
                return self.err(s, "NX-E1318", "una fila de esta tabla no existe entera en memoria, y lo que da esta llamada la tendría prestada").help2("dale una copia: `var fila = tabla.Row(i)`");
            }
        }
        Ok(())
    }
    /// Las regiones de las que cuelga lo que se entrega. `None`: una que no se abrió aquí.
    fn regions_of(&mut self, a: &[IArg]) -> Vec<Option<L>> {
        let mut out = vec![];
        for a in a {
            let IArg::Val(Opnd::Local(l)) = a else { continue };
            let t = self.locals[*l as usize].ty;
            if let Some(k) = self.c.region_in(t, &|_| true) { out.push(self.vars.iter().rev().find(|v| k > 0 && matches!(self.c.types.get(v.ty), Ty::Region(x) if *x == k)).map(|v| v.local)); }
        }
        out
    }
    fn jump(&mut self) -> usize { self.emit(Inst::Jump(u32::MAX)) }
    /// Salta si es falso; sigue si es verdadero.
    fn br_false(&mut self, o: Opnd) -> usize { let h = self.here() + 1; self.emit(Inst::Br(o, h, u32::MAX)) }

    fn local(&mut self, ty: T, is_ref: bool, name: Option<String>) -> L {
        if self.huge.is_none() && self.c.oversized(ty) { self.huge = Some(self.at); }
        self.locals.push(Local { ty, is_ref, name });
        self.facts.lives.push((self.code.len() as u32, u32::MAX));
        self.locals.len() as L - 1
    }
    fn tmp(&mut self, ty: T) -> L { let l = self.local(ty, false, None); self.brief.push((l, self.nest)); l }
    fn needs_drop(&mut self, t: T) -> bool {
        if self.c.oversized(t) { return false; }
        match self.c.types.get(t).clone() {
            Ty::String | Ty::List(_) | Ty::Gen(..) | Ty::Future(..) | Ty::Held(_) | Ty::Resource(_) | Ty::Region(_) | Ty::Param(..) | Ty::Assoc { .. } | Ty::Dyn(_) => true,
            Ty::Adt(..) if self.c.is_slice(t) => false,
            Ty::Adt(a, _) if [self.c.special.regional, self.c.special.shared, self.c.special.common].contains(&Some(a)) => true,
            Ty::Adt(a, _) if let AdtBody::Handle(close) = &self.c.adts[a].decl.body => close.is_some(),
            Ty::Adt(..) if self.c.closes(t) => true,
            Ty::Adt(a, args) => (0..self.c.adts[a].parts.len()).any(|v| self.c.parts(a, &args, v).into_iter().any(|p| self.needs_drop(p))),
            Ty::Closure(i) => self.c.closures[i].caps.clone().into_iter().any(|(_, m, t)| m == CapMode::Own && self.needs_drop(t)),
            _ => false,
        }
    }
    /// Temporal que se suelta al final de la sentencia si nadie lo mueve.
    fn owned_tmp(&mut self, ty: T) -> L {
        let l = self.tmp(ty);
        if self.needs_drop(ty) { self.cleanup.push(l); }
        l
    }
    fn val(&self, ty: T, l: L) -> Val { Val { ty, k: VK::Tmp(l), temp: true } }
    fn cval(&self, ty: T, c: Const) -> Val { Val { ty, k: VK::Const(c), temp: false } }
    fn never(&self) -> Val { Val { ty: NEVER, k: VK::Never, temp: false } }

    fn end_temps(&mut self, mark: usize) {
        if !self.dead { self.drops_to(mark); }
        self.cleanup.truncate(mark);
        let end = self.here();
        while let Some((l, _)) = self.brief.pop_if(|b| b.1 >= self.nest) { if self.locals[l as usize].name.is_none() { self.facts.lives[l as usize].1 = end; } }
    }
    fn push_scope(&mut self) -> Scope { self.marks.push(self.vars.len()); Scope { marks: self.marks.len() - 1, vars: self.vars.len(), cleanup: self.cleanup.len(), borrows: self.borrows.len(), released: self.released.len() } }
    fn pop_scope(&mut self, s: Scope) {
        self.end_temps(s.cleanup);
        self.marks.truncate(s.marks);
        let end = self.here();
        for v in &self.vars[s.vars..] { self.facts.lives[v.local as usize].1 = end; }
        self.vars.truncate(s.vars);
        self.borrows.truncate(s.borrows);
        self.released.truncate(s.released);
    }

    /// Declara los parámetros; devuelve cuántos locales ocupan.
    fn params(&mut self, ps: &[(String, Mode, T)], owned: bool) -> u32 {
        let first = self.locals.len();
        for (n, m, t) in ps {
            let by_ref = !owned && by_ref(&self.c.types, *m, *t);
            let l = self.local(*t, by_ref, Some(n.clone()));
            if *m == Mode::Edit && self.c.is_slice(*t) { self.cutters.insert(l); self.facts.cutters.insert(l); }
            let kind = match m { Mode::View => if by_ref { VarKind::View } else { VarKind::Let }, Mode::Edit => VarKind::Edit, Mode::Move => VarKind::Let };
            self.vars.push(Var { name: n.clone(), local: l, ty: *t, kind });
        }
        for l in first..self.locals.len() { if !self.locals[l].is_ref && self.needs_drop(self.locals[l].ty) { self.cleanup.push(l as L); } }
        self.given_in = self.locals.len() as u32;
        self.given_in
    }

    /// Una closure que no dice qué devuelve: lo dice su primer `return`.
    fn gives(&mut self, t: T) { self.ret = Some(t); if let Some(l) = self.task { self.locals[l as usize].ty = t; } }

    fn body(mut self, b: &Block, params: u32) -> R<(Func, Draft, Flow)> {
        self.stmts(b)?;
        if let Some(e) = self.first.take() { return Err(e); }
        self.at = Span { start: b.span.end.saturating_sub(1), end: b.span.end };
        if !self.dead {
            match self.ret {
                None | Some(UNIT) => { self.ret = Some(UNIT); self.leave(Opnd::Const(Const::Unit)); }
                Some(t) => return self.err(self.at, "NX-E1317", format!("falta `return` al final: la función devuelve `{}`", self.n(t))),
            }
        } else if self.code.is_empty() || self.jumps_to_end() {
            self.emit(Inst::Fault(Opnd::Const(Const::Str("código inalcanzable".into()))));
        }
        self.constants_in_place();
        let (ret, task) = (self.ret.unwrap_or(UNIT), self.task.map(|result| crate::ir::Task { result, closer: None }));
        let f = Func { name: String::new(), params, ret: if task.is_some() { UNIT } else { ret }, locals: self.locals, code: self.code, locs: self.locs, generator: task.map(|_| UNIT), task };
        if let Some(s) = self.huge { return Err(self.c.diag(self.module, s, "NX-E0003", "el tipo de este valor es demasiado grande")); }
        crate::own::check(&f, &self.names)?;
        (self.facts.names, self.facts.open, self.facts.gen_fn) = (self.names, self.env.open, self.gen_item.is_some());
        let flow = loans::check(self.c, &f, &self.facts)?;
        let mut draft = self.draft;
        if self.env.open { crate::own::own_effects(self.c, &f, &mut draft); }
        Ok((f, draft, flow))
    }
    /// Una lista constante que aquí solo se lee no se crea: se mira donde está. Si algo la cambia, la entrega o la guarda,
    /// se queda como estaba, que es crear una y soltarla.
    fn constants_in_place(&mut self) {
        let made: Vec<(usize, L, F)> = self.code.iter().enumerate().filter_map(|(i, x)| match x { Inst::Call(l, g, a) if a.is_empty() && self.c.is_table(*g) => Some((i, *l, *g)), _ => None }).collect();
        for (at, l, g) in made {
            // Las vistas de esa lista, y las de esas vistas.
            let mut group = vec![l];
            let mut n = 0;
            while n != group.len() {
                n = group.len();
                for x in &self.code { if let Inst::Ref(d, p) | Inst::Peek(d, p) = x && group.contains(&p.base) && !group.contains(d) { group.push(*d); } }
            }
            let own = |p: &Place| group.contains(&p.base);
            let only_read = group.iter().all(|l| !self.edited.contains(l)) && self.code.iter().enumerate().all(|(i, x)| {
                if i == at { return true; }
                if x.dst().is_some_and(|d| group.contains(&d)) { return matches!(x, Inst::Ref(d, p) | Inst::Peek(d, p) if own(p) && *d != l); }
                let mut used = false;
                x.places(&mut |p, _| used |= own(p));
                match x {
                    Inst::Drop(p) => !own(p) || *p == Place::local(l),
                    Inst::Ref(..) | Inst::Peek(..) => true,
                    // Sacar un elemento de la lista que se iba a soltar: se copia de donde está, y no se construye entera.
                    Inst::Take(_, p) if own(p) => p.proj.len() > usize::from(p.base != l),
                    // Lo que ve una vista de solo lectura no cambia, y la constante no acaba nunca.
                    Inst::Slice(d, p, ..) => !own(p) || !self.sliced.iter().any(|x| x.0 == *d && x.2),
                    Inst::Copy(..) | Inst::Len(..) | Inst::Hash(..) | Inst::Format(..) | Inst::Tag(..) | Inst::Eq(..) | Inst::Cmp(..) | Inst::Concat(..) | Inst::Print(_) => true,
                    Inst::Call(_, _, a) | Inst::CallExt(_, _, a) => a.iter().all(|a| !matches!(a, IArg::Val(Opnd::Local(l)) if group.contains(l))),
                    // Un operando que es un elemento suelto ya se copió antes.
                    _ => !used,
                }
            });
            if !only_read { continue; }
            self.locals[l as usize].is_ref = true;
            for x in &mut self.code { if let Inst::Take(d, p) = x && group.contains(&p.base) { *x = Inst::Copy(*d, p.clone()); } }
            for x in &mut self.code { if matches!(x, Inst::Call(d, ..) if *d == l) || matches!(x, Inst::Drop(p) if *p == Place::local(l)) { *x = Inst::Static(l, g); } }
        }
    }
    fn jumps_to_end(&self) -> bool {
        let h = self.here();
        !matches!(self.code.last(), Some(Inst::Jump(_) | Inst::Br(..) | Inst::Ret(_) | Inst::Fault(_)))
            || self.code.iter().any(|i| matches!(i, Inst::Jump(t) if *t == h) || matches!(i, Inst::Br(_, a, b) if *a == h || *b == h))
    }

    // ---- Sentencias ----

    fn block(&mut self, b: &Block) -> Out<()> {
        let s = self.push_scope();
        self.stmts(b)?;
        self.at = Span { start: b.span.end.saturating_sub(1), end: b.span.end };
        self.pop_scope(s);
        Ok(())
    }
    fn stmts(&mut self, b: &Block) -> Out<()> {
        self.depth += 1;
        self.nest += 1;
        let outer = std::mem::replace(&mut self.block_vars, self.vars.len());
        for s in &b.stmts {
            let before = (self.vars.len(), self.cleanup.len(), self.borrows.len(), self.released.len(), self.loops.len(), self.targets.len(), self.regions.len(), self.block_vars, self.depth);
            let marks = self.marks.len();
            if let Err(e) = self.stmt(s) { self.missed(e)?; self.skip(s, before); self.marks.truncate(marks); let open = &self.regions; self.crews.retain(|c| c.open(open)); self.spawned.retain(|x| open.contains(&x.0)); }
        }
        self.block_vars = outer;
        self.depth -= 1;
        self.nest -= 1;
        Ok(())
    }

    /// Un error no impide mirar las sentencias siguientes: así salen todos de una vez. El primero se guarda
    /// para devolverlo al final; el código de esta función ya no se usa.
    fn missed(&mut self, e: Box<Diag>) -> Out<()> {
        if self.session.is_some() { return Err(e); }
        // Lo que tropieza con algo que ya falló no es otro error.
        let echo = self.tainted && e.code != "NX-E0101" && ["nada`", "nada>", "nada,"].iter().any(|n| e.msg.contains(n));
        self.tainted = true;
        if self.first.is_none() { self.first = Some(e); } else if !echo { self.c.errors.push(*e); }
        Ok(())
    }
    /// Sigue detrás de una sentencia con un error, como si no hubiera hecho nada. Lo que iba a declarar existe, con
    /// el tipo escrito o con `NEVER`, que encaja en todo: no se le echa la culpa del error de otro.
    #[allow(clippy::type_complexity)]
    fn skip(&mut self, s: &Stmt, (vars, cleanup, borrows, released, loops, targets, regions, block_vars, depth): (usize, usize, usize, usize, usize, usize, usize, usize, u32)) {
        self.vars.truncate(vars);
        self.cleanup.resize(cleanup, 0);
        self.borrows.truncate(borrows);
        self.released.truncate(released);
        self.loops.truncate(loops);
        self.targets.truncate(targets);
        self.regions.truncate(regions);
        (self.block_vars, self.depth) = (block_vars, depth);
        match &s.kind {
            StmtKind::Let { mutable, name, ty, .. } => {
                let t = ty.as_ref().and_then(|t| self.ty(t).ok()).unwrap_or(NEVER);
                self.lost_var(name, t, if *mutable { VarKind::Var } else { VarKind::Let });
            }
            StmtKind::Return(_) | StmtKind::Value(_) | StmtKind::Break | StmtKind::Continue => self.dead = true,
            _ => {}
        }
    }
    fn lost_var(&mut self, name: &Ident, t: T, kind: VarKind) {
        let l = self.local(t, false, Some(name.name.clone()));
        self.vars.push(Var { name: name.name.clone(), local: l, ty: t, kind });
    }

    fn stmt(&mut self, s: &Stmt) -> Out<()> {
        self.at = s.span;
        let (cm, bm, vm) = (self.cleanup.len(), self.borrows.len(), self.vars.len());
        match &s.kind {
            StmtKind::Let { mutable, name, ty, value } => {
                if name.name != "_" && self.vars[self.block_vars..].iter().any(|v| v.name == name.name) {
                    return self.err(name.span, "NX-E0104", format!("`{}` ya está declarada en este bloque", name.name)).help2("para darle otro valor: `var` al declararla y luego `x = …`");
                }
                let want = match ty { Some(t) => Some(self.ty(t)?), None => None };
                let cuts = matches!(&value.kind, ExprKind::Access(Mode::Edit, x) if slices::is_part(x) || want.is_some_and(|t| self.c.is_slice(t)));
                let mut v = if cuts { self.edit_view(*mutable, value, want)? } else { self.expr(value, want)? };
                if let Some(w) = want { v = self.fit(v, w, value.span)?; }
                if v.ty == NEVER {
                    // Nunca llega a tener valor, pero lo que sigue se comprueba igual: necesita su propio hueco.
                    let t = want.unwrap_or(NEVER);
                    self.end_temps(cm);
                    let l = self.local(t, false, Some(name.name.clone()));
                    self.vars.push(Var { name: name.name.clone(), local: l, ty: t, kind: if *mutable { VarKind::Var } else { VarKind::Let } });
                    return Ok(());
                }
                let t = v.ty;
                let refs = self.c.has_refs(t);
                if self.session.is_some() && matches!(self.c.types.get(t), Ty::Future(..)) { return self.err(value.span, "NX-E0006", "la consola todavía no guarda trabajos `async`").help2("hazlo en la misma entrada: `task.Run(F())`"); }
                if refs && matches!(self.c.types.get(t), Ty::Future(..)) { self.no_loose(bm, value.span)?; }
                let l = match v.k {
                    // El propio temporal pasa a ser la variable.
                    VK::Tmp(l) if self.locals[l as usize].name.is_none() => { self.cleanup.retain(|x| *x != l); self.locals[l as usize].name = Some(name.name.clone()); l }
                    _ => {
                        let o = self.own(v, value.span)?;
                        let l = self.local(t, false, Some(name.name.clone()));
                        self.emit(Inst::Store(Place::local(l), o));
                        l
                    }
                };
                self.end_temps(cm);
                // Fuera de la consola lo lleva `loans.rs`.
                if refs && self.session.is_some() { for b in &mut self.borrows[bm..] { b.owner = Some(l); } } else { self.borrows.truncate(bm); }
                if self.needs_drop(t) { self.cleanup.push(l); }
                if cuts { self.cutters.insert(l); self.facts.cutters.insert(l); }
                if *mutable { self.futures.remove(&l); }
                self.vars.push(Var { name: name.name.clone(), local: l, ty: t, kind: if *mutable { VarKind::Var } else { VarKind::Let } });
                return Ok(());
            }
            StmtKind::Assign(p, v) => {
                let (pl, t) = self.target_place(p, has_effects(v))?;
                let val = self.expr(v, Some(t))?;
                let val = self.fit(val, t, v.span)?;
                self.can_write(&pl, p.span)?;
                let o = self.own(val, v.span)?;
                self.at = s.span;
                if self.needs_drop(t) { self.emit(Inst::Drop(pl.clone())); }
                let at = self.emit(Inst::Store(pl, o));
                self.facts.said_at.insert(at, v.span);
            }
            StmtKind::Compound(op, p, v, os) => {
                let (pl, t) = self.target_place(p, has_effects(v))?;
                let tr = self.c.lang.ops[op_index(*op)];
                if !self.c.types.is_num(t) && !self.c.trait_args(t, tr).is_empty() {
                    let old = Val { ty: t, k: VK::Place(pl.clone()), temp: false };
                    let r = self.operate(tr, old, Some(v), s.span, *os)?;
                    self.expect(&r, t, s.span)?;
                    self.can_write(&pl, p.span)?;
                    let o = self.own(r, s.span)?;
                    self.at = s.span;
                    if self.needs_drop(t) { self.emit(Inst::Drop(pl.clone())); }
                    self.emit(Inst::Store(pl, o));
                    self.end_temps(cm);
                    self.borrows.truncate(bm);
                    return Ok(());
                }
                if !self.c.types.is_num(t) {
                    let d = self.diag(p.span, "NX-E0102", format!("`{}` no admite operaciones aritméticas", self.n(t)));
                    return Err(if t == STRING { d.help("para unir textos: `x = \"{x}{y}\"` o `x = x.Concat(y)`") } else { d });
                }
                let old = if has_effects(v) { let l = self.tmp(t); self.emit(Inst::Copy(l, pl.clone())); Some(l) } else { None };
                let val = self.expr(v, Some(t))?;
                self.expect(&val, t, v.span)?;
                self.can_write(&pl, p.span)?;
                let o = self.own(val, v.span)?;
                self.at = s.span;
                if pl.proj.is_empty() && !self.locals[pl.base as usize].is_ref && old.is_none() {
                    self.emit(Inst::Bin(pl.base, bin(*op), Opnd::Local(pl.base), o, t));
                } else {
                    let l = old.unwrap_or_else(|| { let l = self.tmp(t); self.emit(Inst::Copy(l, pl.clone())); l });
                    self.emit(Inst::Bin(l, bin(*op), Opnd::Local(l), o, t));
                    self.emit(Inst::Store(pl, Opnd::Local(l)));
                }
            }
            StmtKind::Return(e) => {
                if self.session.is_some() { return self.err(s.span, "NX-E0002", "`return` sale de una función, y aquí no hay ninguna"); }
                if self.gen_item.is_some() && e.is_some() { return self.err(s.span, "NX-E1324", "un generador termina con `return;`, sin valor"); }
                let o = match e {
                    None => {
                        match self.ret { None => self.gives(UNIT), Some(UNIT) => {}, Some(t) => return self.err(s.span, "NX-E1317", format!("falta el valor: la función devuelve `{}`", self.n(t))) }
                        Opnd::Const(Const::Unit)
                    }
                    Some(e) => {
                        let v = self.last_use(e, self.ret)?;
                        if self.ret.is_none() { self.gives(v.ty); }
                        let t = self.ret.unwrap();
                        let v = self.fit(v, t, e.span)?;
                        if v.ty == NEVER { self.end_temps(cm); return Ok(()); }
                        self.stays(v.ty, 0, e.span)?;
                        self.own(v, e.span)?
                    }
                };
                self.at = s.span;
                let at = self.leave(o);
                if let Some(e) = e { self.facts.said_at.insert(at, e.span); }
                self.dead = true;
            }
            StmtKind::Value(e) => {
                let Some(t) = self.targets.last() else { return self.err(s.span, "NX-E1302", "`value:` solo entrega el valor de una rama de `if … then … else` o de un `match` usado como expresión"); };
                if t.loops != self.loops.len() { return self.err(s.span, "NX-E1302", "`value:` no puede salir de un bucle"); }
                let want = t.ty.or(t.want);
                let v = self.expr(e, want)?;
                if v.ty == NEVER { self.end_temps(cm); return Ok(()); }
                let known = want.filter(|t| self.c.is_dyn(*t));
                let v = if let Some(t) = known { self.fit(v, t, e.span)? } else { v };
                let ty = self.targets.last().unwrap().ty.unwrap_or(v.ty);
                if self.targets.last().unwrap().ty.is_some() && v.ty != ty { return self.err(e.span, "NX-E1303", format!("esta rama entrega `{}` y la anterior `{}`", self.n(v.ty), self.n(ty))).help2("las dos ramas entregan el mismo tipo"); }
                self.expect(&v, ty, e.span)?;
                self.stays(ty, self.targets.last().unwrap().regions, e.span)?;
                let dst = match self.targets.last().unwrap().dst { Some(d) => d, None => self.local(ty, false, None) };
                let o = self.own(v, e.span)?;
                let at = self.emit(Inst::Store(Place::local(dst), o));
                self.facts.said_at.insert(at, e.span);
                let t = self.targets.last().unwrap();
                let mark = t.cleanup;
                self.drops_to(mark);
                let j = self.jump();
                let t = self.targets.last_mut().unwrap();
                t.ty = Some(ty);
                t.dst = Some(dst);
                t.exits.push(j);
                self.dead = true;
            }
            StmtKind::Yield(e) => {
                if self.task.is_some() { return self.err(s.span, "NX-E1206", "una función `async` no produce valores con `yield`").help2("para entregar varios, envíalos por un `task.Channel`"); }
                let Some(item) = self.gen_item else { return self.err(s.span, "NX-E1213", "`yield` solo se usa dentro de `gen fn`"); };
                let v = self.expr(e, Some(item))?;
                let v = self.fit(v, item, e.span)?;
                let o = self.own(v, e.span)?;
                self.no_guards(bm, s.span, "a entregar un valor")?;
                self.end_temps(cm);
                self.at = s.span;
                self.emit(Inst::Yield(o));
            }
            StmtKind::If(c, yes, no) => {
                let f = match self.cond(c) { Ok(f) => f, Err(e) => { self.missed(e)?; None } };
                let entry = self.dead;
                self.block(yes)?;
                let d1 = std::mem::replace(&mut self.dead, entry);
                if let Some(no) = no {
                    let end = if d1 { None } else { Some(self.jump()) };
                    if let Some(f) = f { self.patch(f); }
                    self.block(no)?;
                    if let Some(e) = end { self.patch(e); }
                    self.dead = self.dead && d1;
                } else if let Some(f) = f { self.patch(f); }
            }
            StmtKind::While(c, body) => {
                let top = self.here();
                let forever = matches!(c.kind, ExprKind::Bool(true));
                let f = if forever { None } else { match self.cond(c) { Ok(f) => f, Err(e) => { self.missed(e)?; None } } };
                self.loops.push(Loop { cleanup: self.cleanup.len(), breaks: vec![], conts: vec![] });
                self.block(body)?;
                if !self.dead { self.emit(Inst::Jump(top)); }
                let l = self.loops.pop().unwrap();
                for c in l.conts { if let Inst::Jump(t) = &mut self.code[c] { *t = top; } }
                if let Some(f) = f { self.patch(f); }
                self.dead = forever && l.breaks.is_empty();
                for b in l.breaks { self.patch(b); }
            }
            StmtKind::For { edit, name, iter, body } => if let Err(e) = self.for_stmt(*edit, name, iter, body) {
                let at_iter = e.start >= iter.span.start && e.end <= iter.span.end;
                self.missed(e)?;
                if !at_iter { return Ok(()); }
                // El cuerpo se mira igual, sin saber de qué tipo es el elemento.
                self.vars.truncate(vm);
                self.borrows.truncate(bm);
                let sc = self.push_scope();
                self.lost_var(name, NEVER, if *edit { VarKind::Edit } else { VarKind::Let });
                self.loops.push(Loop { cleanup: self.cleanup.len(), breaks: vec![], conts: vec![] });
                self.block(body)?;
                self.loops.pop();
                self.pop_scope(sc);
                self.dead = false;
            },
            StmtKind::Break | StmtKind::Continue => {
                let Some(l) = self.loops.last() else { return self.err(s.span, "NX-E1326", "esto solo se usa dentro de un bucle"); };
                let mark = l.cleanup;
                self.drops_to(mark);
                let j = self.jump();
                let l = self.loops.last_mut().unwrap();
                if matches!(s.kind, StmtKind::Break) { l.breaks.push(j); } else { l.conts.push(j); }
                self.dead = true;
            }
            StmtKind::Match(e, arms) => { self.match_(e, arms, s.span, false, None)?; }
            StmtKind::Region { name, capacity, executor, body } => {
                if self.gen_item.is_some() { return self.err(s.span, "NX-E0006", "un generador todavía no puede abrir una región").help2("ábrela en quien lo recorre"); }
                let v = self.expr(capacity, Some(I64))?;
                self.expect(&v, I64, capacity.span)?;
                let bytes = self.scalar(v);
                self.c.regions.push(name.name.clone());
                let id = self.c.regions.len() as u32;
                let t = self.c.types.add(Ty::Region(id));
                let sc = self.push_scope();
                self.at = capacity.span;
                let l = self.local(t, false, Some(name.name.clone()));
                self.emit(Inst::OpenRegion(l, bytes));
                self.cleanup.push(l);
                self.vars.push(Var { name: name.name.clone(), local: l, ty: t, kind: VarKind::Region });
                self.regions.push(id);
                let far = executor.as_ref().is_some_and(|e| e.name == "migrable");
                if self.task.is_some() { self.open_crew(id, far); }
                let inner = self.push_scope();
                self.stmts(body)?;
                self.at = Span { start: body.span.end.saturating_sub(1), end: body.span.end };
                // Sus tareas pueden estar usando lo que se declaró aquí dentro.
                if self.task.is_some() && !self.dead { let g = self.crews.last().unwrap().local; self.emit(Inst::Drop(Place::local(g))); }
                self.pop_scope(inner);
                self.regions.pop();
                self.pop_scope(sc);
                if self.task.is_some() { self.close_crew(); }
            }
            StmtKind::Guard { value, name, body } => {
                let ExprKind::Call(f, args) = &value.kind else { return self.no_guard(value.span); };
                let ExprKind::Field(b, n) = &f.kind else { return self.no_guard(value.span); };
                if !matches!(n.name.as_str(), "PrepareUnique" | "Lock") { return self.no_guard(value.span); }
                let v = self.place_expr(b, true)?;
                if n.name == "Lock" { return self.lock(v, value.span, args, name, body); }
                let Ty::Adt(a, targs) = self.c.types.get(v.ty).clone() else { return self.no_guard(value.span); };
                let shared = Some(a) == self.c.special.shared;
                if Some(a) != self.c.special.table && !shared { return self.no_guard(value.span); }
                if !args.is_empty() { return self.err(value.span, "NX-E0111", "`PrepareUnique` no lleva argumentos"); }
                let temp = v.temp || !matches!(v.k, VK::Place(_));
                let p = self.place(v);
                if !temp { self.can_edit(&p, b.span)?; }
                let sc = self.push_scope();
                let why = "una vista exclusiva lo tiene entero hasta el final de su `with`";
                self.borrows.push(Borrow { place: p.clone(), excl: true, why, owner: None });
                self.at = value.span;
                let (t, mut p) = if shared { (targs[0], p) } else { (self.c.types.add(Ty::Adt(self.c.special.view.unwrap(), targs)), p) };
                if shared { self.draft.unknown(crate::own::ALLOC, value.span, crate::own::UNSHARES.into()); self.emit(Inst::Unique(p.clone())); p.proj.push(Proj::Field(0)); }
                let l = self.local(t, true, Some(name.name.clone()));
                self.emit(Inst::Ref(l, p));
                self.vars.push(Var { name: name.name.clone(), local: l, ty: t, kind: VarKind::Edit });
                self.block(body)?;
                self.pop_scope(sc);
            }
            StmtKind::Block(b) => self.block(b)?,
            StmtKind::Expr(e) => {
                let v = self.expr(e, None)?;
                self.dropped(e);
                if matches!(self.c.types.get(v.ty), Ty::Future(..)) && !matches!(e.kind, ExprKind::Name(_)) { return self.err(e.span, "NX-E0114", "esto prepara un trabajo `async` y nadie lo hace").help2("espéralo con `await`, o guárdalo con `let` para lanzarlo o esperarlo después"); }
                if self.is_handle(v.ty) && !matches!(e.kind, ExprKind::Name(_)) { return self.err(e.span, "NX-E0114", "nadie se queda con esta tarea, y soltarla pide que acabe").help2("guárdala: `let h = …`, y espérala con `await move h`"); }
                if let Ty::Adt(a, _) = self.c.types.get(v.ty) && *a == self.c.result && !matches!(e.kind, ExprKind::Name(_)) {
                    return self.err(e.span, "NX-E0114", "este `Result` puede ser un error y nadie lo mira").help2("añade `?` para propagarlo, usa `match`, o guárdalo con `let`");
                }
            }
        }
        self.at = s.span;
        self.end_temps(cm);
        self.borrows.truncate(bm);
        Ok(())
    }

    fn no_guard<X>(&self, s: Span) -> Out<X> { self.err(s, "NX-E0102", "`with … as` abre una vista exclusiva, y esto no la da").help2("sobre una tabla o un `Shared`: `with x.PrepareUnique() as v { … }`; sobre un `Mutex`: `with m.Lock() as v { … }`") }

    /// Al soltar una closure con `Drop(f)` terminan sus préstamos, hasta el final de este bloque.
    fn dropped(&mut self, e: &Expr) {
        if let ExprKind::Call(f, args) = &e.kind && matches!(&f.kind, ExprKind::Name(n) if n == "Drop" && self.c.head(self.module, n).is_none())
            && let [Arg { value, .. }] = args.as_slice() {
            let x = if let ExprKind::Access(_, x) = &value.kind { x } else { value };
            if let ExprKind::Name(x) = &x.kind && let Some(l) = self.var(x).map(|v| v.local) { self.released.push(l); }
        }
    }

    /// `return x;` entrega la variable en vez de copiarla: ya no se va a usar.
    fn last_use(&mut self, e: &Expr, want: Option<T>) -> Out<Val> {
        if let ExprKind::Name(n) = &e.kind && let Some(v) = self.var(n).cloned()
            && matches!(v.kind, VarKind::Let | VarKind::Var) && !self.locals[v.local as usize].is_ref && !self.c.types.scalar(v.ty)
            && !self.active().any(|b| b.place.base == v.local) {
            let l = self.owned_tmp(v.ty);
            self.emit(Inst::Take(l, Place::local(v.local)));
            return Ok(self.val(v.ty, l));
        }
        self.expr(e, want)
    }

    /// Evalúa una condición, suelta sus temporales y devuelve el salto del caso falso.
    fn cond(&mut self, c: &Expr) -> Out<Option<usize>> {
        let (cm, bm) = (self.cleanup.len(), self.borrows.len());
        let v = self.expr(c, Some(BOOL))?;
        self.expect(&v, BOOL, c.span)?;
        if v.ty == NEVER { self.end_temps(cm); return Ok(None); }
        let mut o = self.scalar(v);
        if self.cleanup.len() > cm {
            if !matches!(o, Opnd::Const(_)) { let l = self.tmp(BOOL); self.emit(Inst::Store(Place::local(l), o)); o = Opnd::Local(l); }
            self.end_temps(cm);
        }
        self.borrows.truncate(bm);
        self.at = c.span;
        Ok(Some(self.br_false(o)))
    }

    fn for_stmt(&mut self, edit: bool, name: &Ident, iter: &Expr, body: &Block) -> Out<()> {
        let sc = self.push_scope();
        if let ExprKind::Range { lo, hi, inclusive } = &iter.kind {
            if edit { return self.err(name.span, "NX-E0102", "un rango no se puede recorrer con `edit`"); }
            let (a, b, t) = self.pair(lo, hi)?;
            if !self.c.types.is_int(t) { return self.err(iter.span, "NX-E0102", format!("un rango es de enteros, no de `{}`", self.n(t))); }
            let i = self.local(t, false, Some(name.name.clone()));
            self.emit(Inst::Store(Place::local(i), a));
            let h = match b { Opnd::Const(_) => b, _ => { let h = self.tmp(t); self.emit(Inst::Store(Place::local(h), b)); Opnd::Local(h) } };
            let c = self.tmp(BOOL);
            let top = self.here();
            self.emit(Inst::Bin(c, if *inclusive { Bin::Le } else { Bin::Lt }, Opnd::Local(i), h.clone(), t));
            let out = self.br_false(Opnd::Local(c));
            let start = self.here();
            self.vars.push(Var { name: name.name.clone(), local: i, ty: t, kind: VarKind::Let });
            self.loops.push(Loop { cleanup: self.cleanup.len(), breaks: vec![], conts: vec![] });
            self.block(body)?;
            let l = self.loops.pop().unwrap();
            for x in l.conts { self.patch(x); }
            self.at = iter.span;
            let one = Opnd::Const(Const::Int(1));
            if *inclusive {
                self.emit(Inst::Bin(c, Bin::Eq, Opnd::Local(i), h, t));
                let end = self.here() + 1;
                let e = self.emit(Inst::Br(Opnd::Local(c), u32::MAX, end));
                self.emit(Inst::Bin(i, Bin::WrapAdd, Opnd::Local(i), one, t));
                self.emit(Inst::Jump(start));
                self.patch(e);
            } else {
                self.emit(Inst::Bin(i, Bin::WrapAdd, Opnd::Local(i), one, t));
                self.emit(Inst::Jump(top));
            }
            self.patch(out);
            for b in l.breaks { self.patch(b); }
            self.dead = false;
            self.pop_scope(sc);
            return Ok(());
        }
        // `for edit x in xs` admite también `for edit x in edit xs`.
        let src = match &iter.kind { ExprKind::Access(Mode::Edit, e) if edit => e, ExprKind::Access(Mode::View, e) => e, _ => iter };
        let v = if slices::is_part(src) {
            // Una parte se recorre donde está, sin copiarla.
            let Some(x) = self.view_of(src, edit, None, true)? else { self.pop_scope(sc); return Ok(()); };
            let ty = self.locals[x.at as usize].ty;
            if !x.temp { self.borrows.push(Borrow { place: x.of, excl: edit, why: "lo está recorriendo un `for`", owner: None }); }
            Val { ty, k: VK::Place(Place::local(x.at)), temp: false }
        } else { self.place_expr(src, true)? };
        if edit && self.is_table(v.ty) {
            return self.err(iter.span, "NX-E0105", "para cambiar las filas de una tabla hace falta tenerla entera").help2("`with tabla.PrepareUnique() as v { for edit fila in v { … } }`");
        }
        let v = self.list_in(v);
        let ty = v.ty;
        let mut pl = self.place(v);
        if let Some(e) = self.c.items(ty) {
            if edit && !slices::is_part(src) { self.can_edit(&pl, iter.span)?; }
            self.borrows.push(Borrow { place: pl.clone(), excl: edit, why: "lo está recorriendo un `for`", owner: None });
            let i = self.tmp(I64);
            self.emit(Inst::Const(i, Const::Int(0)));
            let (n, c) = (self.tmp(I64), self.tmp(BOOL));
            // Mientras se recorre nadie la alarga ni la acorta: se mira una vez y basta. Un
            // generador se para a mitad, y su marco no puede tener dos listas con lo mismo.
            let once = self.gen_item.is_none() && self.task.is_none() && self.session.is_none();
            if once {
                // De un `Array` se guarda dónde está: copiar su cabecera sería copiarlo entero.
                let whole = self.c.array_of(ty).is_some();
                let h = self.local(ty, whole, None);
                self.emit(if whole { Inst::Ref(h, pl) } else { Inst::Peek(h, pl) });
                self.emit(Inst::Len(n, Place::local(h)));
                pl = Place::local(h);
            }
            let top = self.here();
            if !once { self.emit(Inst::Len(n, pl.clone())); }
            self.emit(Inst::Bin(c, Bin::Lt, Opnd::Local(i), Opnd::Local(n), I64));
            let out = self.br_false(Opnd::Local(c));
            let mut el = pl;
            el.proj.push(if once { Proj::At(Opnd::Local(i)) } else { Proj::Index(Opnd::Local(i)) });
            let scalar = self.c.types.scalar(e) && !edit;
            let x = self.local(e, !scalar, Some(name.name.clone()));
            self.emit(if scalar { Inst::Copy(x, el) } else { Inst::Ref(x, el) });
            self.vars.push(Var { name: name.name.clone(), local: x, ty: e, kind: if edit { VarKind::Edit } else if scalar { VarKind::Let } else { VarKind::View } });
            self.loops.push(Loop { cleanup: self.cleanup.len(), breaks: vec![], conts: vec![] });
            self.block(body)?;
            let l = self.loops.pop().unwrap();
            for x in l.conts { self.patch(x); }
            self.at = iter.span;
            self.emit(Inst::Bin(i, Bin::WrapAdd, Opnd::Local(i), Opnd::Const(Const::Int(1)), I64));
            self.emit(Inst::Jump(top));
            self.patch(out);
            for b in l.breaks { self.patch(b); }
            self.dead = false;
            self.pop_scope(sc);
            return Ok(());
        }
        // Generadores y tipos con `Next(self: edit) -> Option<T>`.
        if edit { return self.err(name.span, "NX-E0102", format!("`{}` no se puede recorrer con `edit`", self.n(ty))); }
        let mut call = None;
        let item = match *self.c.types.get(ty) {
            Ty::Gen(_, i) => i,
            _ => {
                let it = self.c.lang.iterator;
                let m = if self.c.conforms(ty, it, &[]).is_some() { self.c.trait_fn(ty, it, &[], "Next") } else { None };
                let mut ok = None;
                if let Some((f, sol)) = m {
                    let (sig, o) = (self.c.fns[f].sig.clone(), self.c.fns[f].owner);
                    if let Some(r) = self.c.subst(sig.ret, o, &sol) && let Ty::Adt(a, x) = self.c.types.get(r) && *a == self.c.option && sig.params.len() == 1 && sig.params[0].mode == Mode::Edit { ok = Some((f, sol, x[0])); }
                }
                let Some((f, sol, item)) = ok else {
                    let d = self.diag(iter.span, "NX-E1501", format!("`{}` no se puede recorrer con `for`", self.n(ty)));
                    return Err(if ty == STRING { d.help("letra a letra: `for letra in texto.Graphemes()`; línea a línea, `texto.Lines()`") } else if self.c.types.is_int(ty) { d.help("para contar: `for i in 0..<n`") } else if matches!(self.c.types.get(ty), Ty::Param(..) | Ty::Assoc { .. }) { d.help("pide la capacidad en la firma: `Iterator<Item: Tipo>`") } else {
                        let d = self.instead(d, ty, &[("Items", "recorre `x.Items()`"), ("Entries", "recorre `x.Entries()` o `x.Keys()`")]);
                        if d.help.is_some() { d } else { d.help("implementa `Iterator` para él: `type Item = …;` y `fn Next(self: edit) -> Option<…>`") }
                    });
                };
                let ts: Vec<T> = sol.iter().map(|t| t.unwrap()).collect();
                let through = self.dyn_method(f, &ts);
                if self.c.fns[f].decl.body.is_some() && through.is_none() { self.draft.calls.push((Node::Fn(f), iter.span)); } else {
                    self.draft.unknown(!crate::own::mask(self.c.fns[f].decl.with.as_ref()), iter.span, "llama a `Iterator.Next`, y ese trait no lo promete".into());
                }
                let flow = self.c.fn_flow(f);
                call = Some((if let Some(g) = through { g } else if self.c.fns[f].decl.body.is_some() { self.c.instance(f, ts) } else { 0 }, flow));
                item
            }
        };
        self.can_edit_or_temp(&pl, iter.span)?;
        self.borrows.push(Borrow { place: pl.clone(), excl: true, why: "lo está recorriendo un `for`", owner: None });
        let opt = self.c.mk_option(item);
        let (o, tag) = (self.tmp(opt), self.tmp(I64));
        let top = self.here();
        match call { Some((f, flow)) => { let a = vec![self.lend(pl)]; self.emit_call(Inst::Call(o, f, a), vec![Mode::Edit], flow); } None => { self.emit(Inst::Next(o, pl)); } }
        self.emit(Inst::Tag(tag, Place::local(o)));
        let c = self.tmp(BOOL);
        self.emit(Inst::Bin(c, Bin::Eq, Opnd::Local(tag), Opnd::Const(Const::Int(1)), I64));
        let out = self.br_false(Opnd::Local(c));
        self.loops.push(Loop { cleanup: self.cleanup.len(), breaks: vec![], conts: vec![] });
        let inner = self.push_scope();
        let x = self.local(item, false, Some(name.name.clone()));
        self.emit(Inst::Take(x, Place { base: o, proj: vec![Proj::Payload(1, 0)] }));
        if self.needs_drop(item) { self.cleanup.push(x); }
        self.vars.push(Var { name: name.name.clone(), local: x, ty: item, kind: VarKind::Let });
        self.block(body)?;
        self.pop_scope(inner);
        let l = self.loops.pop().unwrap();
        if !self.dead { self.emit(Inst::Jump(top)); }
        for x in l.conts { if let Inst::Jump(t) = &mut self.code[x] { *t = top; } }
        self.patch(out);
        for b in l.breaks { self.patch(b); }
        self.dead = false;
        self.at = iter.span;
        self.pop_scope(sc);
        Ok(())
    }

    // ---- Lugares y permisos ----

    fn var(&self, n: &str) -> Option<&Var> { self.vars[self.barrier..].iter().rev().find(|v| v.name == n) }
    fn root_var(&self, l: L) -> Option<&Var> { self.vars.iter().rev().find(|v| v.local == l) }

    fn how_to_free(&self, b: &Borrow, d: Box<Diag>) -> Box<Diag> {
        if b.why.ends_with("un `for`") { return d.help("recorre una copia, `let copia = xs; for x in copia { … }`, o apunta los cambios en otra lista y hazlos después; para cambiar cada elemento, `for edit x in xs`"); }
        if b.why.ends_with("un `match`") { return d.help("saca del `match` lo que haga falta y cámbialo después: `let nuevo = match … { … };` y `x = nuevo;`"); }
        match b.owner {
            Some(o) if self.locals[o as usize].name.is_some() => { let f = self.lname(o); d.help(format!("lo tiene mientras exista `{f}`: suéltala antes con `Drop({f});`")) }
            _ => d,
        }
    }
    fn can_read(&self, p: &Place, s: Span) -> Out<()> {
        self.intact(p, s)?;
        match self.active().find(|b| b.excl && self.clash(&b.place, p)) {
            Some(b) => Err(self.how_to_free(b, self.diag(s, "NX-E1105", format!("`{}` no se puede usar aquí: {}", self.pname(p), b.why)))),
            None => Ok(()),
        }
    }
    fn active(&self) -> impl Iterator<Item = &Borrow> { self.borrows.iter().chain(self.spawned.iter().map(|x| &x.1)).filter(|b| self.live(b)) }
    fn live(&self, b: &Borrow) -> bool { b.owner.is_none_or(|o| !self.released.contains(&o)) }
    fn intact(&self, p: &Place, s: Span) -> Out<()> {
        if !self.lost.contains(&p.base) { return Ok(()); }
        self.err(s, "NX-E0202", format!("`{}` se perdió al fallar una entrada anterior", self.lname(p.base))).help2("vuelve a declararla con `let` o `var`")
    }
    fn can_write(&self, p: &Place, s: Span) -> Out<()> {
        self.intact(p, s)?;
        match self.active().find(|b| self.clash(&b.place, p)) {
            Some(b) => {
                let e = self.diag(s, "NX-E1105", format!("`{}` no se puede modificar ni mover aquí: {}", self.lname(p.base), b.why));
                Err(self.how_to_free(b, e))
            }
            None => Ok(()),
        }
    }
    /// `self.estado`: el nombre de la variable y su campo, si el sitio está en uno.
    fn pname(&self, p: &Place) -> String {
        let name = self.lname(p.base);
        let (Some(Proj::Field(i)), Ty::Adt(a, _)) = (p.proj.first(), self.c.types.get(self.locals[p.base as usize].ty)) else { return name };
        match &self.c.adts[*a].decl.body { AdtBody::Struct(fs) => format!("{name}.{}", fs[*i as usize].name.name), _ => name }
    }
    fn lname(&self, l: L) -> String { self.locals[l as usize].name.clone().unwrap_or_else(|| "este valor".into()) }
    fn can_edit(&mut self, p: &Place, s: Span) -> Out<()> { self.can_change(p, false, s) }
    /// `whole`: se pone otro valor en su sitio, sin tocar los elementos si es una vista.
    pub(super) fn can_change(&mut self, p: &Place, whole: bool, s: Span) -> Out<()> {
        self.can_write(p, s)?;
        // Por una vista solo cambia los elementos quien la recibe con `edit`: guardada puede haber otra que los mire.
        let mut t = self.locals[p.base as usize].ty;
        for i in 0..=p.proj.len() {
            if self.c.is_slice(t) {
                let edits = i == 0 && self.cutters.contains(&p.base);
                if whole && i == p.proj.len() { if edits { return self.err(s, "NX-E0105", if p.base < self.given_in { "esta vista es de quien llama: se cambian sus elementos, no lo que mira" } else { "por esta vista se cambian los elementos: ella mira siempre lo mismo" }).help2("guarda la otra en otra variable: `let parte: Slice<…> = …;` para leer, `var parte: Slice<…> = edit xs[a..<b];` para cambiar"); } }
                else if !edits {
                    let name = if i == 0 { format!("`{}`", self.lname(p.base)) } else { format!("que hay en `{}`", self.lname(p.base)) };
                    let t = self.n(t);
                    return self.err(s, "NX-E0105", format!("la vista {name} solo lee")).help2(&format!("para cambiar los elementos, hazla con `edit`: `var s: {t} = edit xs[a..<b];`. Y en una función, recíbela así: `{}: edit {t}`", if i == 0 { self.lname(p.base) } else { "x".into() }));
                }
            }
            if let Some(x) = p.proj.get(i) { t = self.c.inside_ty(t, x); }
        }
        if self.in_shared(p) && self.c.special.shared.is_some_and(|a| self.module != self.c.adts[a].module) { return self.err(s, "NX-E0105", "lo compartido no se cambia directamente: otra copia puede estar usándolo").help2("ábrelo primero: `with x.PrepareUnique() as v { … }`, y cambia `v`"); }
        // Las filas de una tabla solo las cambian sus métodos, o quien la tiene entera.
        if let Some(a) = self.c.special.table && self.module != self.c.adts[a].module {
            let mut t = self.locals[p.base as usize].ty;
            for x in &p.proj {
                if self.is_table(t) { return self.err(s, "NX-E0105", "`Row` lee una fila; no la cambia").help2("cambia la fila entera con `edit tabla.Set(i, fila)`, o abre `with tabla.PrepareUnique() as v { … }`"); }
                t = self.c.inside_ty(t, x);
            }
        }
        match self.root_var(p.base) {
            Some(v) if matches!(v.kind, VarKind::Var | VarKind::Edit) => Ok(()),
            Some(v) if v.kind == VarKind::Own => { self.changes_own.set(true); Ok(()) }
            Some(v) if v.kind == VarKind::Region => self.err(s, "NX-E0105", format!("la región `{}` no se cambia: se presta con `view`", v.name)).help2(&format!("quita `edit`: `using: {}`", v.name)),
            Some(v) if matches!(v.kind, VarKind::View | VarKind::Let) && self.vars[..self.captured].iter().any(|x| x.local == v.local) => self.err(s, "NX-E0105", format!("`{}` no se puede modificar", v.name))
                .help2(&format!("esta closure lo captura para leerlo; para cambiarlo dilo al crearla: `fn [edit {}](…) {{ … }}`, con las demás capturas, y llámala con `edit f(…)`", v.name)),
            Some(v) => {
                let h = match v.kind { VarKind::View => "se recibió con `view`; para modificarlo hace falta `edit`", VarKind::Let if v.local < self.given_in => "es un parámetro: pásalo a una variable, como en `var y = move x;`, o recórrelo con `for x in move y`", _ => "se declaró con `let`; usa `var` si va a cambiar" };
                self.err(s, "NX-E0105", format!("`{}` no se puede modificar", v.name)).help2(h)
            }
            None => self.err(s, "NX-E0105", "solo se puede modificar una variable, un campo o un elemento"),
        }
    }
    fn can_edit_or_temp(&mut self, p: &Place, s: Span) -> Out<()> { if self.root_var(p.base).is_none() { Ok(()) } else { self.can_edit(p, s) } }

    /// Lugar que va a la izquierda de una asignación.
    fn target_place(&mut self, e: &Expr, snapshot: bool) -> Out<(Place, T)> {
        let v = self.place_expr(e, snapshot)?;
        match v.k {
            VK::Place(p) if !v.temp => { self.can_change(&p, true, e.span)?; Ok((p, v.ty)) }
            _ => {
                let d = self.diag(e.span, "NX-E0105", "a la izquierda de `=` va una variable, un campo o un elemento");
                let ExprKind::Index(b, _) = &e.kind else { return Err(d) };
                let b = self.place_expr(b, snapshot)?;
                Err(self.instead(d, b.ty, &[("Set", "aquí un elemento se cambia con `edit x.Set(i, valor)`")]))
            }
        }
    }

    /// Nombre, campo o índice. `snapshot`: congela los índices porque luego pueden cambiar.
    fn place_expr(&mut self, e: &Expr, snapshot: bool) -> Out<Val> { self.place_at(e, snapshot, true) }
    /// Con `whole`, tiene que poder leerse entero. Sin eso es el camino hacia un campo, y basta con que se pueda leer ese campo.
    fn place_at(&mut self, e: &Expr, snapshot: bool, whole: bool) -> Out<Val> {
        match &e.kind {
            ExprKind::Name(n) if let Some(v) = self.var(n).cloned() => {
                let p = Place::local(v.local);
                self.names.push((v.local, e.span));
                if whole { self.can_read(&p, e.span)?; } else { self.intact(&p, e.span)?; }
                Ok(Val { ty: v.ty, k: VK::Place(p), temp: false })
            }
            ExprKind::Field(b, n) => {
                if let Some(it) = self.path_item(e)? { return self.item_value(it, &[], e, None); }
                let v = self.place_at(b, snapshot, false)?;
                if v.ty == NEVER { return Ok(v); }
                let Ty::Adt(a, args) = self.c.types.get(v.ty).clone() else {
                    return self.no_field(v.ty, n);
                };
                if self.c.items(v.ty).is_some() { return self.no_field(v.ty, n); }
                let d = self.c.adts[a].decl.clone();
                let AdtBody::Struct(fs) = &d.body else { return self.no_field(v.ty, n); };
                let Some(i) = fs.iter().position(|f| f.name.name == n.name) else { return self.no_field(v.ty, n); };
                if !self.c.open_to(fs[i].public, self.module, self.c.adts[a].module) {
                    return self.err(n.span, "NX-E1308", format!("el campo `{}` es privado", n.name));
                }
                self.c.note(self.file, n.span, Named::Field(a, i));
                let ty = self.c.parts(a, &args, 0)[i];
                let temp = v.temp;
                let mut p = self.place(v);
                p.proj.push(Proj::Field(i as u32));
                if whole { self.can_read(&p, e.span)?; }
                Ok(Val { ty, k: VK::Place(p), temp })
            }
            ExprKind::Index(b, i) => {
                let mut v = self.place_expr(b, snapshot || has_effects(i))?;
                if v.ty == NEVER { return Ok(v); }
                if self.regional(v.ty).is_some() { v = self.list_in(v); }
                let tr = self.c.lang.index;
                if self.c.items(v.ty).is_none() && !self.c.trait_args(v.ty, tr).is_empty() { return self.operate(tr, v, Some(i), e.span, e.span); }
                if let (Some(el), ExprKind::Range { lo, hi, inclusive }) = (self.c.items(v.ty), &i.kind) { return self.slice(v, el, lo, hi, *inclusive, e.span); }
                if let Some(el) = self.c.raw_of(v.ty) {
                    self.trusted(e.span, "mirar dentro de un bloque")?;
                    if let ExprKind::Range { lo, hi, inclusive } = &i.kind { return self.slice(v, el, lo, hi, *inclusive, e.span); }
                    return self.element(v, i, snapshot);
                }
                let Some(_) = self.c.items(v.ty) else {
                    let d = self.diag(b.span, "NX-E0102", format!("`{}` no se puede indexar", self.n(v.ty)));
                    return Err(if self.is_table(v.ty) || self.is_view(v.ty) { d.help("la fila `i` es `tabla.Row(i)`") } else if v.ty == STRING { d.help("`texto.Graphemes()` da la lista de sus letras, y `texto.SliceBytes(a, b)` corta contando bytes") } else { self.instead(d, v.ty, &[("Get", "su elemento es `x.Get(i)`, un `Option`")]) });
                };
                self.element(v, i, snapshot)
            }
            // `tabla.Row(i)` es un sitio, como `lista[i]`.
            ExprKind::Call(f, args) if let Some((b, n)) = row_call(f, args) && self.path_item(b)?.is_none() => {
                let v = self.place_expr(b, snapshot || has_effects(&args[0].value))?;
                if v.ty == NEVER { return Ok(v); }
                self.method_on(v, b, n, vec![], args, e, None, Mode::View, None, snapshot)
            }
            _ => self.expr(e, None),
        }
    }
    /// El elemento `i` de la lista `v`.
    fn element(&mut self, v: Val, i: &Expr, snapshot: bool) -> Out<Val> {
        let Some(el) = self.c.items(v.ty).or_else(|| self.c.raw_of(v.ty)) else { unreachable!("lista") };
        let temp = v.temp;
        let mut p = self.place(v);
        let iv = self.expr(i, Some(I64))?;
        self.expect(&iv, I64, i.span)?;
        if iv.ty == NEVER { return Ok(iv); }
        let mut o = self.scalar(iv);
        if snapshot && let Opnd::Local(l) = o && self.root_var(l).is_some_and(|v| v.kind != VarKind::Let) {
            let t = self.tmp(I64);
            self.emit(Inst::Store(Place::local(t), Opnd::Local(l)));
            o = Opnd::Local(t);
        }
        p.proj.push(Proj::Index(o));
        Ok(Val { ty: el, k: VK::Place(p), temp })
    }
    /// `xs[a..<b]`: una copia de esos elementos, o un fallo si alguno no existe.
    fn slice(&mut self, v: Val, el: T, lo: &Expr, hi: &Expr, inclusive: bool, s: Span) -> Out<Val> {
        if !self.c.copyable(el) { return self.err(s, "NX-E0201", format!("`{}` no se puede copiar, y una porción es una copia", self.n(el))).help2("recorre la lista con `for`, o saca los elementos con `Pop`"); }
        let (t, temp) = (self.c.list(el), v.temp);
        let p = self.place(v);
        let Some((a, end)) = self.bounds(&p, temp, lo, hi, inclusive, s)? else { return Ok(self.never()) };
        let view = self.c.slice(el);
        let (l, n, part) = (self.owned_tmp(t), self.tmp(I64), self.tmp(view));
        self.emit(Inst::MakeList(l, vec![]));
        self.emit(Inst::Bin(n, Bin::WrapSub, Opnd::Local(end), a.clone(), I64));
        self.emit(Inst::Slice(part, p, a, Opnd::Local(n)));
        self.facts.passing.insert(part);
        self.emit(Inst::Extend(Place::local(l), Place::local(part)));
        Ok(self.val(t, l))
    }
    fn no_field<X>(&mut self, t: T, n: &Ident) -> Out<X> {
        let has = self.c.own_method(self.module, t, &n.name).is_some() || !self.c.trait_methods(self.module, t, &n.name).is_empty();
        let d = self.diag(n.span, "NX-E1402", format!("`{}` no tiene un campo `{}`", self.n(t), n.name));
        if has { return Err(d.help(format!("`{}` es un método: llámalo con `{}()`", n.name, n.name))); }
        if self.c.is_dyn(t) { return Err(d.help("de un `dyn` solo se ve lo que promete su trait: añade ahí un método que lo dé")); }
        let fields = match self.c.types.get(t) { Ty::Adt(a, _) => match &self.c.adts[*a].decl.body { AdtBody::Struct(fs) => fs.iter().filter(|f| self.c.open_to(f.public, self.module, self.c.adts[*a].module)).map(|f| f.name.name.clone()).collect(), _ => vec![] }, _ => vec![] };
        Err(crate::diag::offer(d, &n.name, &fields))
    }

    /// Un lugar para el valor; si no lo tenía, lo guarda en un temporal.
    fn place(&mut self, v: Val) -> Place {
        match v.k {
            VK::Place(p) => p,
            VK::Tmp(l) => Place::local(l),
            // Una constante no se suelta, así que vale mientras dure la función.
            VK::Const(c) => { let l = self.tmp(v.ty); self.emit(Inst::Const(l, c)); self.facts.fixed.insert(l); Place::local(l) }
            VK::Never => Place::local(self.tmp(UNIT)),
        }
    }

    fn scalar(&mut self, v: Val) -> Opnd {
        match v.k {
            VK::Const(c) => Opnd::Const(c),
            VK::Tmp(l) => Opnd::Local(l),
            VK::Place(p) if p.proj.is_empty() => Opnd::Local(p.base),
            VK::Place(p) => { let l = self.tmp(v.ty); self.emit(Inst::Copy(l, p)); Opnd::Local(l) }
            VK::Never => Opnd::Const(Const::Unit),
        }
    }

    /// Convierte en valor propio: copia lo ajeno, entrega lo temporal.
    fn own(&mut self, v: Val, s: Span) -> Out<Opnd> {
        if self.c.types.scalar(v.ty) { return Ok(self.scalar(v)); }
        Ok(match v.k {
            VK::Const(c) => Opnd::Const(c),
            VK::Never => Opnd::Const(Const::Unit),
            VK::Tmp(l) => { self.cleanup.retain(|x| *x != l); Opnd::Local(l) }
            VK::Place(p) => {
                let l = self.tmp(v.ty);
                if v.temp && !self.in_shared(&p) { self.emit(Inst::Take(l, p)); } else {
                    if !self.c.copyable(v.ty) {
                        if matches!(self.c.types.get(v.ty), Ty::Region(_)) { return self.err(s, "NX-E1104", format!("la región `{}` no se copia ni se guarda", self.lname(p.base))).help2("pásala con `view` a quien reserve en ella: `using: r`"); }
                        if self.is_view(v.ty) { return self.err(s, "NX-E1104", format!("la vista exclusiva `{}` no sale de su `with`", self.lname(p.base))).help2("pásala con `edit` a quien trabaje con ella"); }
                        let h = if matches!(self.c.types.get(v.ty), Ty::Param(..) | Ty::Assoc { .. }) { if matches!(self.c.types.get(v.ty), Ty::Assoc { .. }) { "entrégalo con `move`; si sale de un `match`, el patrón es `Some(move x)`".into() } else { format!("pide que se pueda copiar, `{}: Copy`, o entrégalo con `move`", self.n(v.ty)) } } else if p.proj.is_empty() { format!("para entregarlo escribe `move {}`", self.lname(p.base)) } else if p.proj.iter().all(|x| matches!(x, Proj::Field(_))) { "para llevárselo escribe `move` delante; si se queda donde está, recíbelo con `view`".into() } else { "sácalo con `Replace` o `Pop`, o recíbelo con `view`".into() };
                        // Quien lo escribió dijo cómo se copia: falta que se copie lo que guarda.
                        let why = if matches!(self.c.types.get(v.ty), Ty::Adt(a, _) if self.c.adts[*a].storage.is_some()) { let e = self.c.lacks(v.ty, Cap::Copy); format!(": guarda valores de `{}`, que no se copian", self.n(e)) } else { String::new() };
                        return self.err(s, "NX-E0201", format!("`{}` no se puede copiar{why}", self.n(v.ty))).help2(&h);
                    }
                    self.emit(Inst::Copy(l, p));
                }
                Opnd::Local(l)
            }
        })
    }

    fn expect(&mut self, v: &Val, t: T, s: Span) -> Out<()> {
        if v.ty == t || v.ty == NEVER || t == NEVER && self.tainted { return Ok(()); }
        if let (Ty::Future(a, lent, _), Ty::Future(b, may, want)) = (self.c.types.get(v.ty), self.c.types.get(t)) && a == b {
            // Uno que no depende de nadie vale donde se espera uno que podría. Al revés no, salvo en la biblioteca de tareas, que
            // espera lo que recibe: no guarda nada más allá de la llamada.
            let (lent, may, want) = (*lent, *may, *want);
            if lent && !may && !self.lax { return self.no_refs(v.ty, s, ""); }
            if let Some(w) = want { let known = if let VK::Tmp(l) = v.k { self.futures.get(&l).copied() } else { None }; self.pledged(v.ty, known, w, s); }
            return Ok(());
        }
        if let Ty::Region(k) = *self.c.types.get(v.ty) && k > 0 {
            let r = self.c.regions[k as usize - 1].clone();
            return self.err(s, "NX-E1104", format!("esto se crea en la región `{r}`, que acaba antes que lo que se espera aquí")).help2(&format!("créalo en `{}`, o saca una copia con `ToList()`", self.n(t)));
        }
        if self.c.erased(v.ty) == self.c.erased(t) {
            let name = |k: Option<u32>| k.filter(|k| *k > 0).map(|k| format!("la región `{}`", self.c.regions[k as usize - 1]));
            let have = name(self.c.region_in(v.ty, &|_| true)).unwrap_or_else(|| "la región que recibe esta función".into());
            let want = name(self.c.region_in(t, &|_| true)).unwrap_or_else(|| "otra región".into());
            return self.err(s, "NX-E1104", format!("esto vive en {have}, y aquí hace falta algo de {want}")).help2("cada lista es de la región en que se creó: créala en la otra, o saca una copia con `ToList()`");
        }
        if let Some(l) = self.regional(v.ty) && (l == t || matches!(self.c.types.get(t), Ty::List(_))) {
            return self.err(s, "NX-E1104", format!("se esperaba `{}` y esta lista vive en una región", self.n(t))).help2("saca una copia con `ToList()`; para leerla basta con recibirla como `view List<…>`");
        }
        let (want, have) = self.c.apart(t, v.ty);
        let d = self.diag(s, "NX-E0102", format!("se esperaba `{want}` y hay `{have}`"));
        let ty = &self.c.types;
        Err(if ty.is_num(t) && ty.is_num(v.ty) { d.help(format!("conviértelo con `{}(…)`", self.n(t))) }
            else if matches!(ty.get(v.ty), Ty::Adt(a, x) if Some(*a) == self.c.special.shared && x[0] == t) { d.help("está compartido: su valor es `x.Value`") }
            else if self.c.is_slice(v.ty) && matches!(ty.get(t), Ty::List(_)) { d.help("`s.ToList()` da una copia de lo que mira") }
            else if let (Some((e, _)), Some(x)) = (self.c.array_of(t), self.c.items(v.ty)) && e == x { d.help("`core.CopyArray(xs)` copia sus elementos en un `Array`, o da `None` si no son los justos") }
            else if t == STRING { d.help("para pasarlo a texto: `\"{x}\"`") }
            else if self.c.is_dyn(t) { d.help(format!("para cambiarlo tiene que ser ya un `{0}`: declara la variable así, `var x: {0} = …`", self.n(t))) }
            else if self.c.is_dyn(v.ty) { d.help("un `dyn` no vuelve a su tipo: pon en el trait el método que necesites, o usa un `enum` si los tipos son siempre los mismos") }
            else if matches!(ty.get(v.ty), Ty::Adt(a, x) if (*a == self.c.result || *a == self.c.option) && x[0] == t) { d.help("extrae el valor con `?` o con `match`") }
            else { d })
    }

    fn here_region(&mut self) { self.c.region_here = self.regions.last().map(|k| self.c.types.add(Ty::Region(*k))); }
    fn ty(&mut self, t: &Type) -> Out<T> {
        let env = self.env.clone();
        self.here_region();
        let t = self.c.ty(t, &TyEnv { module: self.module, names: &env.names })?;
        Ok(self.c.subst(t, env.owner, &env.args).unwrap_or(t))
    }
    /// Argumentos de tipo escritos para una declaración.
    fn targs(&mut self, owner: u32, ts: &[Type], s: Span, what: &str) -> Out<Vec<T>> {
        let env = self.env.clone();
        self.here_region();
        let (v, left) = self.c.generic_args(owner, 0, ts, &TyEnv { module: self.module, names: &env.names }, s, what)?;
        if let Some((n, _)) = left.first() { return self.err(n.span, "NX-E0102", format!("`{what}` no tiene un parámetro `{}`", n.name)); }
        Ok(v.into_iter().map(|t| self.c.subst(t, env.owner, &env.args).unwrap_or(t)).collect())
    }
    fn item_targs(&mut self, it: &Item, ts: &[Type], s: Span) -> Out<Vec<T>> {
        if ts.is_empty() { return Ok(vec![]); }
        match *it {
            Item::Fn(f) => { let n = self.c.fns[f].decl.name.name.clone(); self.targs(self.c.fns[f].owner, ts, s, &n) }
            Item::Adt(a) | Item::Variant(a, _) => { let n = self.c.adts[a].decl.name.name.clone(); self.targs(self.c.adts[a].owner, ts, s, &n) }
            _ => self.err(s, "NX-E0102", "aquí no van argumentos de tipo"),
        }
    }
    /// Un parámetro constante usado como valor.
    fn const_param(&mut self, n: &str) -> Option<Val> {
        let env = self.env.clone();
        let t = env.names.iter().rev().find(|x| x.0 == n)?.1;
        let Ty::Param(o, i) = *self.c.types.get(t) else { return None };
        let k = self.c.owners[o as usize].kinds[i as usize]?;
        let c = |v| if k == BOOL { Const::Bool(v != 0) } else { Const::Int(v) };
        match self.c.subst(t, env.owner, &env.args).map(|t| self.c.types.get(t).clone()) {
            Some(Ty::Val(_, v)) => Some(self.cval(k, c(v))),
            // Al comprobar la definición su valor no se sabe: que nadie cuente con él.
            _ => { let l = self.tmp(k); self.emit(Inst::Const(l, c(0))); Some(self.val(k, l)) }
        }
    }

    // ---- Expresiones ----

    fn expr(&mut self, e: &Expr, want: Option<T>) -> Out<Val> {
        self.depth += 1;
        if self.depth > 2000 { return self.err(e.span, "NX-E0003", "expresión demasiado anidada"); }
        let v = self.expr_(e, want);
        self.depth -= 1;
        v
    }
    fn expr_(&mut self, e: &Expr, want: Option<T>) -> Out<Val> {
        self.at = e.span;
        Ok(match &e.kind {
            _ if let Some(w) = want && self.c.is_slice(w) && (matches!(e.kind, ExprKind::List(_)) || slices::is_part(e)) => match self.view_of(e, false, self.c.items(w), false)? { Some(v) => self.val(w, v.at), None => self.never() },
            ExprKind::Int(n) => self.int(*n, e.span, want)?,
            ExprKind::Float(x) => { let t = want.filter(|t| self.c.types.is_float(*t)).unwrap_or(F64); self.cval(t, Const::Float(*x)) }
            ExprKind::Bool(b) => self.cval(BOOL, Const::Bool(*b)),
            ExprKind::Unit => self.cval(UNIT, Const::Unit),
            ExprKind::Str(parts) => self.string(parts, e.span)?,
            ExprKind::Name(n) => {
                if self.var(n).is_some() { return self.place_expr(e, false); }
                if let Some(v) = self.const_param(n) { return Ok(v); }
                let id = Ident { name: n.clone(), span: e.span };
                match self.c.head(self.module, n) {
                    Some(it) => { self.c.note(self.file, e.span, Named::Item(it)); self.item_value(it, &[], e, want)? }
                    None => {
                        if self.vars.iter().any(|v| v.name == *n) { return self.err(e.span, "NX-E0101", format!("`{n}` no se puede usar en un valor `comptime`")); }
                        if INTRINSICS.contains(&n.as_str()) || builtin(n).is_some() { return self.err(e.span, "NX-E0101", format!("`{n}` se usa llamándolo: `{n}(…)`")); }
                        return Err(self.c.unknown(self.module, &id));
                    }
                }
            }
            ExprKind::Generic(f, targs) => {
                let Some(it) = self.path_item(f)? else { return self.err(f.span, "NX-E0102", "aquí no van argumentos de tipo"); };
                let ts = self.item_targs(&it, targs, e.span)?;
                self.item_value(it, &ts, e, want)?
            }
            ExprKind::List(items) => {
                let fixed = want.and_then(|w| Some((w, self.c.array_of(w)?)));
                if let Some((w, (_, n))) = fixed {
                    // Solo la biblioteca crea uno vacío, y lo llena enseguida.
                    if items.is_empty() && self.c.from_library(self.module) { let l = self.owned_tmp(w); self.emit(Inst::MakeStruct(l, vec![])); return Ok(self.val(w, l)); }
                    let name = self.n(w);
                    let Some(n) = n else { return self.err(e.span, "NX-E0102", format!("aquí no se sabe cuántos elementos lleva `{name}`")).help2("créalo con `core.FillArray(valor)` o con `core.MakeArray(fn(i: view) { … })`"); };
                    if n != items.len() as i128 { return self.err(e.span, "NX-E0102", format!("`{name}` lleva {n} y aquí hay {}", items.len())).help2("si son todos iguales: `core.FillArray(valor)`; si no se sabe cuántos son, es una `List`"); }
                }
                let mut el = match want.map(|w| self.c.types.get(w).clone()) { Some(Ty::List(t)) => Some(t), _ => fixed.map(|x| x.1.0) };
                if el.is_none() {
                    // El primer elemento con tipo propio decide.
                    if items.is_empty() {
                        return self.err(e.span, "NX-E0103", "no sé de qué tipo es este `[]`").help2("escribe el tipo: `var xs: List<I64> = []`");
                    }
                }
                // ¿Hace algo alguno de los que van detrás?
                let last = items.iter().rposition(has_effects).unwrap_or(0);
                let mut ops = vec![];
                for (i, x) in items.iter().enumerate() {
                    let v = self.expr(x, el)?;
                    let v = match el {
                        Some(t) => {
                            let have = v.ty;
                            self.fit(v, t, x.span).map_err(|d| if d.help.is_some() || d.code != "NX-E0102" { d } else { match self.common(have, t) { Some(n) => d.help(format!("para juntar tipos distintos, di que es una lista de `dyn {n}`: `let xs: List<dyn {n}> = […]`")), None => d } })?
                        }
                        None => { if v.ty != NEVER { el = Some(v.ty); } v }
                    };
                    ops.push(self.held(v, i < last, x.span)?);
                }
                let t = match fixed { Some((w, _)) => w, None => self.c.list(el.unwrap_or(UNIT)) };
                for o in &ops { self.release(o); }
                let l = self.owned_tmp(t);
                self.emit(if fixed.is_some() { Inst::MakeStruct(l, ops) } else { Inst::MakeList(l, ops) });
                self.val(t, l)
            }
            ExprKind::Field(..) => {
                if let Some(it) = self.path_item(e)? { return self.item_value(it, &[], e, want); }
                self.place_expr(e, false)?
            }
            ExprKind::Index(..) => self.place_expr(e, false)?,
            ExprKind::Call(f, args) => self.call(f, args, e, want, Mode::View)?,
            ExprKind::Access(m, x) => match m {
                Mode::View => self.expr(x, want)?,
                _ if let ExprKind::Call(f, args) = &x.kind => self.call(f, args, x, want, *m)?,
                Mode::Edit if slices::is_part(x) => return self.err(e.span, "NX-E0002", "una vista para cambiar se guarda en una variable, y no dentro de otro valor").help2("`var s: Slice<…> = edit xs[a..<b];`. Dentro de un struct, un `Option` o una lista, una vista solo lee: escríbela sin `edit`"),
                Mode::Edit => return self.err(e.span, "NX-E0002", "`edit` va delante de un argumento o del objeto de un método"),
                Mode::Move => {
                    let v = self.place_expr(x, false)?;
                    let VK::Place(p) = &v.k else { return self.err(e.span, "NX-E0002", "`move` va delante de una variable; un valor recién creado ya se entrega solo"); };
                    if p.proj.iter().any(|x| !matches!(x, Proj::Field(_))) {
                        if let Some(Proj::Index(_)) = p.proj.last() && { let mut q = p.clone(); q.proj.pop(); let t = self.c.place_ty(&self.locals, &q); self.c.raw_of(t).is_some() } { return self.err(e.span, "NX-E0006", "no se puede sacar así un valor de un bloque").help2("usa `mem.Take(edit bloque, i)`, que deja el sitio vacío, o `Replace(edit bloque[i], nuevo)`"); }
                        return self.err(e.span, "NX-E0006", "no se puede sacar así un elemento de una lista").help2("usa `Pop`, `Replace(edit xs[i], nuevo)` o copia el elemento");
                    }
                    if self.in_shared(p) { return self.err(e.span, "NX-E1105", "lo compartido no se puede sacar: otra copia puede estar usándolo").help2("quita `move` y se copia"); }
                    // Un tipo con limpieza propia la necesita entera.
                    if !p.proj.is_empty() {
                        let mut t = self.locals[p.base as usize].ty;
                        for x in &p.proj {
                            if self.c.closes(t) { return self.err(e.span, "NX-E0202", format!("`{}` tiene limpieza propia: no se le puede quitar una parte", self.n(t))).help2("cópiala, o cámbiala por otra con `Replace(edit x.campo, nuevo)`"); }
                            if let (Ty::Adt(a, args), Proj::Field(i)) = (self.c.types.get(t).clone(), x) { t = self.c.parts(a, &args, 0)[*i as usize]; }
                        }
                    }
                    self.can_write(p, e.span)?;
                    match self.root_var(p.base).map(|v| v.kind) {
                        Some(VarKind::View) => return self.err(e.span, "NX-E1105", format!("`{}` se recibió con `view`: no es tuyo para moverlo", self.lname(p.base))).help2("si salió de un `match`, recíbelo con `move`: `Some(move x) => …`, y si se mira una variable, `match move variable`; si es un parámetro, decláralo con `move`"),
                        Some(VarKind::Region) => return self.err(e.span, "NX-E1104", format!("la región `{}` no se entrega: acaba con su bloque", self.lname(p.base))).help2("pásala con `view`: `using: r`"),
                        Some(VarKind::Edit) if self.is_view(v.ty) => return self.err(e.span, "NX-E1104", format!("la vista exclusiva `{}` no sale de su `with`", self.lname(p.base))).help2("pásala con `edit` a quien trabaje con ella"),
                        Some(VarKind::Own) => return self.err(e.span, "NX-E1105", format!("`{}` es de la closure, que puede llamarse otra vez: no se puede dejar vacío", self.lname(p.base))).help2("usa `Replace(edit x, nuevo)`, o entrega una copia"),
                        Some(VarKind::Edit) => return self.err(e.span, "NX-E1105", format!("`{}` se recibió con `edit`: no se puede dejar vacío", self.lname(p.base))).help2("usa `Replace(edit x, nuevo)`"),
                        _ => {}
                    }
                    let l = self.owned_tmp(v.ty);
                    self.at = e.span;
                    let p = p.clone();
                    // Lo que tenía prestado sigue prestado, ahora por el valor que sale de aquí.
                    if p.proj.is_empty() {
                        let kept: Vec<Borrow> = self.borrows.iter().filter(|b| b.owner == Some(p.base) && self.live(b)).map(|b| Borrow { owner: None, ..b.clone() }).collect();
                        if !kept.is_empty() { self.borrows.extend(kept); self.released.push(p.base); }
                    }
                    if p.proj.is_empty() && let Some(f) = self.futures.get(&p.base).copied() { self.futures.insert(l, f); if let Some(c) = self.carries.get(&p.base).cloned() { self.carries.insert(l, c); } }
                    self.emit(Inst::Take(l, p));
                    self.val(v.ty, l)
                }
            },
            ExprKind::Try(x) => self.try_(x, e, want)?,
            ExprKind::Await(x) => self.await_(x, e, want)?,
            ExprKind::Neg(x) => {
                if let ExprKind::Int(n) = x.kind { return self.int(-n, e.span, want); }
                if let ExprKind::Float(f) = x.kind { let t = want.filter(|t| self.c.types.is_float(*t)).unwrap_or(F64); return Ok(self.cval(t, Const::Float(-f))); }
                let v = self.expr(x, want)?;
                if v.ty == NEVER { return Ok(v); }
                let t = v.ty;
                if !self.c.types.is_num(t) {
                    let tr = self.c.lang.neg;
                    if self.c.trait_args(t, tr).is_empty() { return self.no_operator(t, "-", tr, e.span); }
                    return self.operate(tr, v, None, e.span, e.span);
                }
                let o = self.scalar(v);
                let l = self.tmp(t);
                self.at = e.span;
                self.emit(Inst::Un(l, Un::Neg, o, t));
                self.val(t, l)
            }
            ExprKind::Not(x) => {
                let v = self.expr(x, Some(BOOL))?;
                if v.ty != BOOL && v.ty != NEVER {
                    return self.err(x.span, "NX-E0102", format!("`not` pide un Bool y hay `{}`", self.n(v.ty))).help2("para negar una comparación: `not (a == b)`");
                }
                let o = self.scalar(v);
                let l = self.tmp(BOOL);
                self.emit(Inst::Un(l, Un::Not, o, BOOL));
                self.val(BOOL, l)
            }
            ExprKind::Bin(op, a, b, os) => self.binary(*op, a, b, e, want, *os)?,
            ExprKind::Range { .. } => return self.err(e.span, "NX-E0006", "un rango solo se usa en `for x in a..<b`"),
            ExprKind::If(c, yes, no) => {
                let f = self.cond(c)?;
                self.open_target(want);
                let entry = self.dead;
                self.arm_body(yes)?;
                self.dead = entry;
                if let Some(f) = f { self.patch(f); }
                self.arm_body(no)?;
                self.close_target()
            }
            ExprKind::Match(x, arms) => self.match_(x, arms, e.span, true, want)?.unwrap(),
            ExprKind::Closure(c) => { let sig = want.and_then(|t| self.dyn_sig(t)); self.closure(c, sig, e.span)? }
        })
    }

    fn open_target(&mut self, want: Option<T>) {
        let (cleanup, loops) = (self.cleanup.len(), self.loops.len());
        self.targets.push(Target { ty: None, want, dst: None, cleanup, exits: vec![], loops, regions: self.regions.len() });
    }
    fn arm_body(&mut self, b: &Block) -> Out<()> {
        self.block(b)?;
        if !self.dead {
            return self.err(b.span, "NX-E1302", "esta rama termina sin entregar un valor").help2("acaba con `value: x;`");
        }
        Ok(())
    }
    fn close_target(&mut self) -> Val {
        let t = self.targets.pop().unwrap();
        self.dead = t.exits.is_empty();
        for x in t.exits { self.patch(x); }
        match (t.ty, t.dst) {
            // El hueco es de la sentencia de fuera, no de la rama que lo estrenó.
            (Some(ty), Some(d)) => { self.brief.push((d, self.nest)); if self.needs_drop(ty) { self.cleanup.push(d); } self.val(ty, d) }
            _ => self.never(),
        }
    }

    fn int(&mut self, n: i128, s: Span, want: Option<T>) -> Out<Val> {
        let t = want.filter(|t| self.c.types.is_num(*t)).unwrap_or(I64);
        if let Ty::Int(k) = self.c.types.get(t) {
            let (a, b) = k.range();
            if n < a || n > b { return self.err(s, "NX-E0107", format!("{n} no cabe en `{}`", k.name())); }
            return Ok(self.cval(t, Const::Int(n)));
        }
        self.err(s, "NX-E0102", format!("se esperaba `{}` y hay un entero", self.n(t))).help2(&format!("escribe `{n}.0`"))
    }

    fn string(&mut self, parts: &[StrPart], s: Span) -> Out<Val> {
        if let [StrPart::Text(t)] = parts { return Ok(self.cval(STRING, Const::Str(t.clone()))); }
        let mut places = vec![];
        for (i, p) in parts.iter().enumerate() {
            match p {
                StrPart::Text(t) => { let l = self.owned_tmp(STRING); self.emit(Inst::Const(l, Const::Str(t.clone()))); places.push(Place::local(l)); }
                StrPart::Hole(e) => {
                    let v = self.expr(e, None)?;
                    if v.ty == NEVER { return Ok(v); }
                    self.need_cap(v.ty, Cap::Format, e.span)?;
                    let later = parts[i + 1..].iter().any(|p| matches!(p, StrPart::Hole(e) if has_effects(e)));
                    let ty = v.ty;
                    let mut pl = self.place(v);
                    if parts[i + 1..].iter().any(|p| matches!(p, StrPart::Hole(e) if acts(e))) { pl = self.pin(pl, ty); }
                    if ty == STRING && !later { places.push(pl); continue; }
                    let l = self.owned_tmp(STRING);
                    self.at = e.span;
                    self.emit(Inst::Format(l, pl));
                    places.push(Place::local(l));
                }
            }
        }
        let l = self.owned_tmp(STRING);
        self.at = s;
        self.emit(Inst::Concat(l, places));
        Ok(self.val(STRING, l))
    }

    /// Comprueba ya que el sitio existe, si detrás se ejecuta algo: el fallo sale en su orden.
    fn pin(&mut self, p: Place, t: T) -> Place {
        if !p.proj.iter().any(|x| matches!(x, Proj::Index(_))) { return p; }
        let l = self.local(t, true, None);
        self.emit(Inst::Ref(l, p));
        Place::local(l)
    }

    fn need_cap(&mut self, t: T, c: Cap, s: Span) -> Out<()> {
        if t == NEVER || self.c.has_cap(t, c) { return Ok(()); }
        let what = match c { Cap::Format => "mostrar como texto", Cap::PartialEq => "comparar con `==`", Cap::Eq => "comparar con igualdad total", Cap::Order => "ordenar", Cap::Hash => "usar como clave", Cap::Copy => "copiar" };
        let bad = self.c.lacks(t, c);
        let mut m = format!("`{}` no se puede {what}", self.n(t));
        let code = if c == Cap::Copy { "NX-E0201" } else { "NX-E1403" };
        if bad != t { m += &format!(", porque lleva dentro `{}`", self.n(bad)); }
        let d = self.diag(s, code, m);
        Err(match self.c.types.get(bad) {
            Ty::Adt(a, _) if self.c.modules[self.c.adts[*a].module].name.starts_with("std.") => if self.c.adts[*a].decl.name.name == "Map" { d.help("recorre sus datos con `for e in mapa.Entries()`") } else { d },
            Ty::Adt(..) if c == Cap::Copy => d.help("entrégalo con `move`, o míralo con `view`"),
            Ty::Adt(..) => d.help(format!("añade `@derive({})` delante de su declaración", c.name())),
            Ty::Param(o, i) => d.help(format!("pide la capacidad en la firma: `<{}: {}>`", self.c.owners[*o as usize].names[*i as usize], c.name())),
            Ty::Dyn(_) => match c {
                Cap::Format | Cap::Copy => d.help(format!("añádelo a lo que promete: `dyn (… and {})`", c.name())),
                _ => d.help("dos `dyn` pueden llevar tipos distintos: compara lo que devuelva un método del trait"),
            },
            Ty::Assoc { .. } => d.help(format!("pide la capacidad en el trait: `type {}: {};`", self.n(bad).rsplit('.').next().unwrap(), c.name())),
            _ => d,
        })
    }

    /// Operando que se guarda mientras se evalúan otros. Un escalar mutable se congela.
    fn held(&mut self, v: Val, snapshot: bool, s: Span) -> Out<Opnd> {
        let ty = v.ty;
        let tmp = matches!(v.k, VK::Tmp(_));
        let o = self.own(v, s)?;
        if let Opnd::Local(l) = o {
            if self.c.types.scalar(ty) {
                if snapshot && !tmp && self.root_var(l).is_some_and(|v| v.kind != VarKind::Let) {
                    let t = self.tmp(ty);
                    self.emit(Inst::Store(Place::local(t), Opnd::Local(l)));
                    return Ok(Opnd::Local(t));
                }
            } else if self.needs_drop(ty) { self.cleanup.push(l); }
        }
        Ok(o)
    }
    /// El operando retenido se va a consumir ya.
    fn release(&mut self, o: &Opnd) { if let Opnd::Local(l) = o { self.cleanup.retain(|x| x != l); } }

    /// Dos operandos escalares del mismo tipo.
    fn pair(&mut self, a: &Expr, b: &Expr) -> Out<(Opnd, Opnd, T)> {
        let (x, y) = self.two(a, b, None)?;
        let t = if x.ty == NEVER { y.ty } else { x.ty };
        let snap = has_effects(b);
        let mut p = self.scalar(x);
        if snap && let Opnd::Local(l) = p && self.root_var(l).is_some_and(|v| v.kind != VarKind::Let) {
            // `two` ya congeló el valor si hacía falta.
            p = Opnd::Local(l);
        }
        let q = self.scalar(y);
        Ok((p, q, t))
    }
    /// Evalúa dos expresiones que deben tener el mismo tipo, en orden escrito.
    fn two(&mut self, a: &Expr, b: &Expr, want: Option<T>) -> Out<(Val, Val)> {
        if want.is_none() && flexible(a) && !flexible(b) && !has_effects(a) {
            // El literal toma el tipo del otro lado; no tiene efectos, así que el orden no se nota.
            let y = self.expr(b, None)?;
            let x = self.expr(a, Some(y.ty))?;
            if y.ty != NEVER { let t = y.ty; self.expect(&x, t, a.span)?; }
            return Ok((x, y));
        }
        let x = self.expr(a, want)?;
        self.two_from(x, b, want)
    }
    /// Lo mismo, con el primero ya evaluado.
    fn two_from(&mut self, x: Val, b: &Expr, want: Option<T>) -> Out<(Val, Val)> {
        let x = self.freeze(x, b);
        let y = self.expr(b, if x.ty == NEVER { want } else { Some(x.ty) })?;
        // Una vista se compara con una lista o un `Array` elemento a elemento.
        if x.ty != y.ty && (self.c.is_slice(x.ty) || self.c.is_slice(y.ty)) && self.c.items(x.ty).is_some_and(|e| self.c.items(y.ty) == Some(e)) {
            let mut look = |v: Val| -> Out<Val> { Ok(if self.c.is_slice(v.ty) { v } else { let at = self.see(v, None, false, b.span)?.expect("vista").at; self.val(self.locals[at as usize].ty, at) }) };
            return Ok((look(x)?, look(y)?));
        }
        if x.ty != NEVER { let t = x.ty; self.expect(&y, t, b.span)?; }
        Ok((x, y))
    }

    /// Copia `v` si evaluar `b` puede cambiarlo.
    fn freeze(&mut self, v: Val, b: &Expr) -> Val {
        if has_effects(b) && let VK::Place(p) = &v.k {
            let l = if self.c.types.scalar(v.ty) { self.tmp(v.ty) } else if self.c.copyable(v.ty) { self.owned_tmp(v.ty) } else { return v };
            let i = Inst::Copy(l, p.clone());
            self.emit(i);
            return self.val(v.ty, l);
        }
        v
    }

    fn no_operator<X>(&mut self, t: T, sign: &str, tr: usize, s: Span) -> Out<X> {
        let n = self.c.traits[tr].name.clone();
        let d = self.diag(s, "NX-E1501", format!("`{}` no tiene el operador `{sign}`", self.n(t)));
        Err(if t == STRING && sign == "+" { d.help("para unir textos: `\"{a}{b}\"` o `a.Concat(b)`") } else {
            match self.c.types.get(t) {
                Ty::Param(..) | Ty::Assoc { .. } => d.help(format!("pide la capacidad en la firma: `{n}{}`", if sign == "-" && tr == self.c.lang.neg { "<Output: T>" } else { "<T, Output: T>" })),
                Ty::Adt(a, _) if self.c.package(self.c.adts[*a].module) != PRELUDE => d.help(format!("implementa `{n}` para él")),
                _ => d,
            }
        })
    }
    /// Un operador que da un trait: `x + b`, `-x`, `x[b]`.
    fn operate(&mut self, tr: usize, x: Val, b: Option<&Expr>, s: Span, op: Span) -> Out<Val> {
        let t = x.ty;
        let key = (self.file, op.start, op.end);
        let saved = if self.env.open || self.env.names.is_empty() { None } else { self.c.operands.get(&key).cloned() };
        let cands = match saved { Some(c) => c.iter().map(|a| self.concrete(a)).collect(), None => self.c.trait_args(t, tr) };
        if self.env.open { self.c.operands.insert(key, cands.clone()); }
        let mark = self.borrows.len();
        let x = match b { Some(b) => self.freeze(x, b), None => x };
        if let VK::Place(p) = &x.k && !x.temp { self.borrows.push(Borrow { place: p.clone(), excl: false, why: "este operador lo está leyendo", owner: None }); }
        let mut args = vec![self.ref_arg(x, t)];
        let mut targs = vec![];
        if let Some(b) = b {
            let float = matches!(&b.kind, ExprKind::Float(_)) || matches!(&b.kind, ExprKind::Neg(x) if matches!(x.kind, ExprKind::Float(_)));
            let fits: Vec<T> = cands.iter().map(|c| c[0]).filter(|t| if float { self.c.types.is_float(*t) } else { self.c.types.is_int(*t) }).collect();
            let want = if cands.len() == 1 { Some(cands[0][0]) } else if flexible(b) { fits.iter().copied().find(|t| *t == I64 || *t == F64).or(fits.first().copied()) } else { None };
            let y = self.expr(b, want)?;
            if y.ty == NEVER { return Ok(y); }
            let yt = y.ty;
            if !cands.iter().any(|c| c[0] == yt) {
                if let [c] = cands.as_slice() { self.expect(&y, c[0], b.span)?; }
                let l: Vec<_> = cands.iter().map(|c| format!("`{}`", self.n(c[0]))).collect();
                return self.err(op, "NX-E0102", format!("`{}` no implementa `{}<{}>`", self.n(t), self.c.traits[tr].name, self.n(yt))).help2(&format!("admite {}", l.join(", ")));
            }
            targs.push(yt);
            args.push(self.ref_arg(y, yt));
        }
        self.borrows.truncate(mark);
        let n = self.c.traits[tr].methods.keys().next().unwrap().clone();
        let (f, sol) = self.c.trait_fn(t, tr, &targs, &n).unwrap();
        self.invoke(f, sol.into_iter().map(Option::unwrap).collect(), args, s)
    }

    fn binary(&mut self, op: BinOp, a: &Expr, b: &Expr, e: &Expr, want: Option<T>, os: Span) -> Out<Val> {
        if matches!(op, BinOp::And | BinOp::Or) {
            let d = self.tmp(BOOL);
            let v = self.expr(a, Some(BOOL))?;
            self.expect(&v, BOOL, a.span)?;
            let o = self.scalar(v);
            self.emit(Inst::Store(Place::local(d), o));
            let skip = if op == BinOp::And { self.br_false(Opnd::Local(d)) } else { let h = self.here() + 1; self.emit(Inst::Br(Opnd::Local(d), u32::MAX, h)) };
            let (cm, dead) = (self.cleanup.len(), self.dead);
            let v = self.expr(b, Some(BOOL))?;
            self.expect(&v, BOOL, b.span)?;
            let o = self.scalar(v);
            self.emit(Inst::Store(Place::local(d), o));
            self.end_temps(cm);
            // Lo que acaba ahí es lo del segundo lado: el resultado sigue.
            self.facts.lives[d as usize].1 = u32::MAX;
            self.brief.push((d, self.nest));
            self.dead = dead;
            self.patch(skip);
            return Ok(self.val(BOOL, d));
        }
        let arith = matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem);
        let w = if arith { want.filter(|t| self.c.types.is_num(*t) && flexible(a) && flexible(b)) } else { None };
        let (x, y) = if arith && !(w.is_none() && flexible(a) && !flexible(b) && !has_effects(a)) {
            let x = self.expr(a, w)?;
            if x.ty != NEVER && !self.c.types.is_num(x.ty) {
                let tr = self.c.lang.ops[op_index(op)];
                if self.c.trait_args(x.ty, tr).is_empty() { return self.no_operator(x.ty, sign(op), tr, os); }
                return self.operate(tr, x, Some(b), e.span, os);
            }
            self.two_from(x, b, w)?
        } else { self.two(a, b, w)? };
        let t = if x.ty == NEVER { y.ty } else { x.ty };
        if t == NEVER { return Ok(x); }
        self.at = e.span;
        if arith {
            if !self.c.types.is_num(t) || (op == BinOp::Rem && self.c.types.is_float(t)) {
                let d = self.diag(e.span, "NX-E0102", format!("esta operación no existe para `{}`", self.n(t)));
                return Err(if t == STRING { d.help("para unir textos: `\"{a}{b}\"` o `a.Concat(b)`") } else if op == BinOp::Rem && self.c.types.is_float(t) { d.help("el resto es de enteros; con decimales, `math.Fmod(a, b)`, con el signo de `a`") } else { d });
            }
            if let (VK::Const(Const::Int(p)), VK::Const(Const::Int(q)), Ty::Int(k)) = (&x.k, &y.k, self.c.types.get(t)) {
                let r = match op { BinOp::Add => p.checked_add(*q), BinOp::Sub => p.checked_sub(*q), BinOp::Mul => p.checked_mul(*q), BinOp::Div => p.checked_div(*q), _ => p.checked_rem(*q) };
                if let Some(r) = r && r >= k.range().0 && r <= k.range().1 { return Ok(self.cval(t, Const::Int(r))); }
            }
            let (p, q) = (self.scalar(x), self.scalar(y));
            let l = self.tmp(t);
            self.emit(Inst::Bin(l, bin(op), p, q, t));
            return Ok(self.val(t, l));
        }
        let eq = matches!(op, BinOp::Eq | BinOp::Ne);
        self.need_cap(t, if eq { Cap::PartialEq } else { Cap::Order }, os)?;
        let l = self.tmp(BOOL);
        if self.c.types.scalar(t) && t != UNIT {
            let (p, q) = (self.scalar(x), self.scalar(y));
            self.emit(Inst::Bin(l, bin(op), p, q, t));
        } else {
            let (p, q) = (self.place(x), self.place(y));
            self.at = e.span;
            if eq {
                self.emit(Inst::Eq(l, p, q));
                if op == BinOp::Ne { self.emit(Inst::Un(l, Un::Not, Opnd::Local(l), BOOL)); }
            } else {
                let c = self.tmp(I64);
                self.emit(Inst::Cmp(c, p, q));
                self.emit(Inst::Bin(l, bin(op), Opnd::Local(c), Opnd::Const(Const::Int(0)), I64));
            }
        }
        Ok(self.val(BOOL, l))
    }

    fn try_(&mut self, x: &Expr, e: &Expr, want: Option<T>) -> Out<Val> {
        let Some(ret) = self.ret else { return self.err(e.span, "NX-E1111", "para usar `?` en una closure, escribe lo que devuelve: `fn() -> Result<…> { … }`"); };
        let w = want.and_then(|w| match self.c.types.get(ret).clone() {
            Ty::Adt(a, r) if a == self.c.result => Some(self.c.types.add(Ty::Adt(a, vec![w, r[1]]))),
            _ => None,
        });
        let v = self.expr(x, w)?;
        if v.ty == NEVER { return Ok(v); }
        let (is_res, ok, args) = match self.c.types.get(v.ty).clone() {
            Ty::Adt(a, r) if a == self.c.result => (true, r[0], r),
            Ty::Adt(a, r) if a == self.c.option => (false, r[0], r),
            Ty::Adt(a, _) if Some(a) == self.c.special.outcome => return self.err(e.span, "NX-E1210", "una tarea puede acabar cancelada, y `?` no dice qué hacer entonces").help2("míralo con `match`: `Completed(move r) => { … }, Cancelled => { … }`"),
            Ty::Future(..) => return self.err(x.span, "NX-E0102", "este trabajo `async` todavía no se ha hecho").help2("primero `await`: `await F()?` espera y después propaga el error"),
            _ => return self.err(x.span, "NX-E0102", format!("`?` se usa con `Result` u `Option`, y hay `{}`", self.n(v.ty))),
        };
        let name = if is_res { "Result" } else { "Option" };
        let compatible = match self.c.types.get(ret).clone() {
            Ty::Adt(a, r) if a == self.c.result && is_res => {
                if r[1] != args[1] { return self.err(e.span, "NX-E0102", format!("este error es `{}` y la función devuelve errores `{}`", self.n(args[1]), self.n(r[1]))).help2("conviértelo con `match`"); }
                true
            }
            Ty::Adt(a, _) => a == self.c.option && !is_res,
            _ => false,
        };
        if (!compatible || self.gen_item.is_some()) && self.session.is_none() {
            return self.err(e.span, "NX-E0115", format!("`?` devuelve el fallo, así que la función tiene que devolver `{name}`")).help2(if name == "Result" { "declárala `-> Result<(), app.Error>`, con `use std.app`, y acábala con `return Ok(());`; o usa `match`, u `Or(valor)`" } else { "usa `match`, u `Or(valor)`" });
        }
        let vt = v.ty;
        let l = match v.k { VK::Tmp(l) => l, _ => { let o = self.own(v, x.span)?; let l = self.owned_tmp(vt); self.emit(Inst::Store(Place::local(l), o)); l } };
        self.at = e.span;
        let (tag, c) = (self.tmp(I64), self.tmp(BOOL));
        self.emit(Inst::Tag(tag, Place::local(l)));
        let (good, bad) = if is_res { (0u32, 1u32) } else { (1, 0) };
        self.emit(Inst::Bin(c, Bin::Eq, Opnd::Local(tag), Opnd::Const(Const::Int(good.into())), I64));
        let h = self.here() + 1;
        let go = self.emit(Inst::Br(Opnd::Local(c), u32::MAX, h));
        if let Some(mark) = self.session {
            self.stop_entry(l, bad, is_res.then(|| (args[1], e.span)), mark)?;
            self.patch(go);
            let o = self.owned_tmp(ok);
            self.emit(Inst::Take(o, Place { base: l, proj: vec![Proj::Payload(good, 0)] }));
            return Ok(self.val(ok, o));
        }
        let r = self.tmp(ret);
        let payload = if is_res { let x = self.tmp(args[1]); self.emit(Inst::Take(x, Place { base: l, proj: vec![Proj::Payload(bad, 0)] })); vec![Opnd::Local(x)] } else { vec![] };
        self.emit(Inst::MakeEnum(r, bad, payload));
        self.leave(Opnd::Local(r));
        self.patch(go);
        let o = self.owned_tmp(ok);
        self.emit(Inst::Take(o, Place { base: l, proj: vec![Proj::Payload(good, 0)] }));
        Ok(self.val(ok, o))
    }

    // ---- Nombres de módulo ----

    /// Si la expresión es una ruta (`modulo.X`, `Tipo.Variante`), a qué se refiere.
    fn path_item(&mut self, e: &Expr) -> Out<Option<Item>> {
        match &e.kind {
            ExprKind::Name(n) => {
                let it = if self.var(n).is_some() || self.env.names.iter().any(|x| x.0 == *n) { None } else { self.c.head(self.module, n) };
                if let Some(it) = it { self.c.note(self.file, e.span, Named::Item(it)); }
                Ok(it)
            }
            ExprKind::Field(b, n) => match self.path_item(b)? {
                Some(it @ (Item::Module(_) | Item::Adt(_))) => match self.c.step(self.module, it, n)? {
                    Some(i) => { self.c.note(self.file, n.span, Named::Item(i)); Ok(Some(i)) }
                    None => {
                        let Item::Adt(a) = it else { unreachable!() };
                        if self.c.static_method(self.module, a, &n.name).is_some() { return Ok(None); }
                        let kind = if self.c.adts[a].is_enum() { "una variante" } else { "una función" };
                        let d = self.diag(n.span, "NX-E0101", format!("`{}` no tiene {kind} `{}`", self.c.adts[a].decl.name.name, n.name));
                        let has = match &self.c.adts[a].decl.body { AdtBody::Enum(vs) => vs.iter().map(|v| v.name.name.clone()).collect(), _ => self.c.statics_of(self.module, a) };
                        Err(crate::diag::offer(d, &n.name, &has))
                    }
                },
                _ => Ok(None),
            },
            _ => Ok(None),
        }
    }

    fn item_value(&mut self, it: Item, targs: &[T], e: &Expr, want: Option<T>) -> Out<Val> {
        match it {
            Item::Const(c) => self.constant(c),
            Item::Variant(a, v) => {
                if !self.c.adts[a].parts[v].is_empty() {
                    let AdtBody::Enum(vs) = &self.c.adts[a].decl.clone().body else { unreachable!() };
                    return self.err(e.span, "NX-E0111", format!("`{}` lleva datos: `{}(…)`", vs[v].name.name, vs[v].name.name));
                }
                let n = self.c.adts[a].decl.generics.len();
                let args = if !targs.is_empty() { targs.to_vec() } else if n == 0 { vec![] } else {
                    match want.map(|w| self.c.types.get(w).clone()) {
                        Some(Ty::Adt(b, args)) if a == b => args,
                        _ => {
                            let t = self.c.adts[a].decl.name.name.clone();
                            return self.err(e.span, "NX-E0113", format!("no sé qué `{t}<…>` es")).help2(&format!("escribe el tipo: `let x: {t}<…> = …`"));
                        }
                    }
                };
                if args.len() != n { return self.err(e.span, "NX-E0102", "número de argumentos de tipo incorrecto"); }
                let t = self.c.types.add(Ty::Adt(a, args));
                let l = self.owned_tmp(t);
                self.emit(Inst::MakeEnum(l, v as u32, vec![]));
                Ok(self.val(t, l))
            }
            Item::Fn(f) => self.fn_value(f, targs, e.span),
            Item::Module(m) => self.err(e.span, "NX-E0101", format!("`{}` es un módulo, no un valor", self.c.called(self.module, m))),
            Item::Adt(_) | Item::Alias(_) | Item::Trait(_) => self.err(e.span, "NX-E0101", "esto es un tipo, no un valor"),
        }
    }

    /// Una función usada como valor: closure sin capturas que la llama.
    fn fn_value(&mut self, f: usize, targs: &[T], s: Span) -> Out<Val> {
        let (sig, o) = (self.c.fns[f].sig.clone(), self.c.fns[f].owner);
        if targs.len() != self.c.owners[o as usize].names.len() { return self.err(s, "NX-E0113", "indica los argumentos de tipo: `F<I64>`"); }
        if self.c.is_trusted(f) { return self.err(s, "NX-E1601", format!("`mem.{}` solo se llama directamente", self.c.fns[f].decl.name.name)).help2("pasa una closure que la llame"); }
        if self.c.fns[f].decl.is_gen { return self.err(s, "NX-E0102", "un generador no se puede pasar como función"); }
        let full: Vec<_> = targs.iter().map(|t| Some(*t)).collect();
        let params: Vec<_> = sig.params.iter().map(|p| (p.mode, self.c.subst(p.ty, o, &full).unwrap())).collect();
        let mut ret = self.c.subst(sig.ret, o, &full).unwrap();
        let is_async = self.c.fns[f].decl.is_async;
        if is_async { let held = params.iter().any(|(m, t)| by_ref(&self.c.types, *m, *t) || self.c.is_slice(*t)); ret = self.c.types.add(Ty::Future(ret, held, None)); }
        let id = self.c.closures.len();
        let func = self.c.funcs.len() as F;
        let mut flow = self.c.fn_flow(f);
        let (value, open) = (self.c.subst(sig.ret, o, &full).unwrap(), self.env.open);
        if is_async { flow.from = Some(self.c.kept(&params, open)); }
        if !self.c.lends(value, open) { flow.later = None; if !is_async { flow.from = None; } }
        let flow = flow.moved(|i| i + 1);
        self.c.closures.push(ClosureInfo { params: params.clone(), ret, caps: vec![], calls: Calls::Many, heavy: false, func, makes: None, flow });
        self.c.funcs.push(None);
        let ct = self.c.types.add(Ty::Closure(id));
        let mut w = Lower::new(self.c, self.module, self.env.clone());
        w.at = s;
        w.local(ct, true, None);
        let mut args = vec![];
        for (m, t) in &params {
            let r = by_ref(&w.c.types, *m, *t);
            let l = w.local(*t, r, None);
            args.push(if r { IArg::Ref(Place::local(l)) } else { IArg::Val(Opnd::Local(l)) });
        }
        let r = w.tmp(ret);
        if let Some(x) = &mut w.c.trust { x.note(f); }
        let ext = w.c.external(f, targs);
        let i = match ext { Some(x) => x.call(r, args), None => { let g = w.c.instance(f, targs.to_vec()); if is_async { w.c.closures[id].makes = Some((g, if w.env.open { Node::Fn(f) } else { Node::Made(g) }, params.iter().map(|p| p.1).collect())); Inst::MakeFuture(r, g, args, None) } else { Inst::Call(r, g, args) } } };
        w.emit(i);
        w.emit(Inst::Ret(Opnd::Local(r)));
        let (locals, code, locs) = (w.locals, w.code, w.locs);
        let fun = Func { name: format!("{}.valor", self.c.fns[f].decl.name.name), params: params.len() as u32 + 1, ret, locals, code, locs, generator: None, task: None };
        self.c.funcs[func as usize] = Some(fun);
        let l = self.tmp(ct);
        self.emit(Inst::MakeClosure(l, vec![]));
        Ok(self.val(ct, l))
    }

    /// Un literal va donde se usa; lo demás se calcula al compilar y aquí se pide.
    fn constant(&mut self, c: usize) -> Out<Val> {
        let k = &self.c.consts[c];
        let (value, m, t) = (k.value.clone(), k.module, k.decl_ty);
        let Some(f) = k.func else { return self.elsewhere(m, |l| { let v = l.expr(&value, Some(t))?; l.fit(v, t, value.span) }) };
        let l = self.owned_tmp(t);
        self.emit(Inst::Call(l, f, vec![]));
        Ok(self.val(t, l))
    }
    /// Evalúa algo escrito en otro módulo, sin ver las variables de aquí.
    fn elsewhere<X>(&mut self, m: usize, f: impl FnOnce(&mut Self) -> Out<X>) -> Out<X> {
        let saved = (self.module, self.file, self.barrier, std::mem::take(&mut self.env), self.at);
        self.module = m;
        self.file = self.c.modules[m].file;
        self.barrier = self.vars.len();
        let r = f(self);
        (self.module, self.file, self.barrier, self.env, self.at) = saved;
        r
    }

    // ---- Llamadas ----

    fn call(&mut self, f: &Expr, args: &[Arg], e: &Expr, want: Option<T>, recv: Mode) -> Out<Val> {
        let (f, ts): (&Expr, &[Type]) = match &f.kind { ExprKind::Generic(g, t) => (g, t), _ => (f, &[]) };
        // `move F()` no añade nada: el resultado ya es nuevo.
        let no_recv = |s: &Self| if recv != Mode::Edit { Ok(()) } else { s.err(e.span, "NX-E0006", "`edit` delante de una llamada solo vale para el objeto de un método o una closure").help2("delante de lo que se modifica: `F(edit x)`") };
        if let ExprKind::Name(n) = &f.kind && self.var(n).is_none() && self.c.head(self.module, n).is_none() {
            if self.env.names.iter().any(|x| x.0 == *n) { return self.err(f.span, "NX-E0111", format!("`{n}` es un parámetro de tipo, no una función")); }
            if !ts.is_empty() && (builtin(n).is_some() || INTRINSICS.contains(&n.as_str())) { return self.err(e.span, "NX-E0102", format!("`{n}` no lleva argumentos de tipo")); }
            if let Some(t) = builtin(n) { no_recv(self)?; let t = self.c.types.add(t); return self.convert(t, args, e); }
            if INTRINSICS.contains(&n.as_str()) { no_recv(self)?; return self.intrinsic(n, args, e, want); }
        }
        // `Trait.Metodo(x, …)`: el mismo método, dicho de qué trait es.
        if let ExprKind::Field(b, n) = &f.kind {
            let (h, tt): (&Expr, &[Type]) = match &b.kind { ExprKind::Generic(g, t) => (g, t), _ => (b, &[]) };
            if matches!(h.kind, ExprKind::Name(_) | ExprKind::Field(..)) && let Ok(Some(Item::Trait(tr))) = self.path_item(h) {
                no_recv(self)?;
                let name = self.c.traits[tr].name.clone();
                if !self.c.traits[tr].methods.contains_key(&n.name) { return self.err(n.span, "NX-E1402", format!("`{name}` no tiene un método `{}`", n.name)); }
                let Some((Arg { label: None, value }, rest)) = args.split_first() else { return self.err(e.span, "NX-E0111", format!("falta el valor sobre el que actúa: `{name}.{}(x)`", n.name)); };
                let tt = tt.iter().map(|t| self.ty(t)).collect::<Out<Vec<_>>>()?;
                let ts = ts.iter().map(|t| self.ty(t)).collect::<Out<Vec<_>>>()?;
                let (mode, x) = match &value.kind { ExprKind::Access(m, x) => (*m, &**x), _ => (Mode::View, value) };
                return self.method_call(x, n, ts, rest, e, want, mode, Some((tr, tt)));
            }
        }
        // `T.Funcion()` de un trait que `T` promete, o de un tipo del lenguaje: `I64.FromJson(x)`.
        if let ExprKind::Field(b, n) = &f.kind && let ExprKind::Name(x) = &b.kind && self.var(x).is_none() && (self.env.names.iter().any(|y| y.0 == *x) || builtin(x).is_some() && self.c.head(self.module, x).is_none()) && self.const_param(x).is_none() {
            no_recv(self)?;
            let t = self.ty(&Type { kind: TypeKind::Path(vec![Ident { name: x.clone(), span: b.span }], vec![]), span: b.span })?;
            let Some((id, mut sol)) = self.find_method(t, n, None)? else { return self.err(n.span, "NX-E1402", format!("`{}` no tiene una función `{}`", self.n(t), n.name)); };
            if self.c.fns[id].decl.params.first().is_some_and(|p| p.name.name == "self") { return self.err(n.span, "NX-E0111", format!("`{0}` actúa sobre un valor: llámala como `x.{0}(…)`", n.name)); }
            self.c.note(self.file, n.span, Named::Item(Item::Fn(id)));
            self.visible(id, n)?;
            let key = (self.file, n.span.start, n.span.end);
            if self.env.open { self.c.spoken.insert(key, id); }
            let spoken = self.before(key).and_then(|_| self.c.spoken.get(&key).copied()).unwrap_or(id);
            let known = sol.iter().take_while(|x| x.is_some()).count();
            for (i, t) in ts.iter().enumerate() { let t = self.ty(t)?; if let Some(s) = sol.get_mut(known + i) { *s = Some(t); } else { return self.err(n.span, "NX-E0102", "sobran argumentos de tipo"); } }
            return self.call_fn(id, spoken, sol, None, args, e, want);
        }
        // `Tipo.Funcion()` declarada en un `extend`.
        if let ExprKind::Field(b, n) = &f.kind && let Some(Item::Adt(a)) = self.adt_of(b)? && self.c.step(self.module, Item::Adt(a), n)?.is_none() && let Some((id, _, _)) = self.c.static_method(self.module, a, &n.name) {
            no_recv(self)?;
            self.c.note(self.file, n.span, Named::Item(Item::Fn(id)));
            self.visible(id, n)?;
            let total = self.c.owners[self.c.fns[id].owner as usize].names.len();
            let bt: Vec<T> = match &b.kind { ExprKind::Generic(_, t) => self.item_targs(&Item::Adt(a), t, b.span)?, _ => vec![] };
            let targs = ts.iter().map(|t| self.ty(t)).collect::<Out<Vec<_>>>()?;
            let mut sol: Vec<Option<T>> = bt.into_iter().chain(targs).map(Some).collect();
            sol.resize(total, None);
            return self.call_fn(id, id, sol, None, args, e, want);
        }
        if let Some(it) = self.path_item(f)? {
            no_recv(self)?;
            let targs = self.item_targs(&it, ts, e.span)?;
            return match it {
                Item::Fn(id) => {
                    let total = self.c.owners[self.c.fns[id].owner as usize].names.len();
                    let mut sol: Vec<_> = targs.into_iter().map(Some).collect();
                    sol.resize(total, None);
                    self.call_fn(id, id, sol, None, args, e, want)
                }
                Item::Adt(a) if !self.c.adts[a].is_enum() => self.construct(a, 0, targs, args, e, want),
                Item::Variant(a, v) => self.construct(a, v, targs, args, e, want),
                Item::Alias(i) => {
                    let _ = i;
                    let t = self.ty(&expr_type(f))?;
                    match self.c.types.get(t).clone() {
                        Ty::Adt(a, ta) if !self.c.adts[a].is_enum() => self.construct(a, 0, ta, args, e, want),
                        _ => self.convert(t, args, e),
                    }
                }
                _ => self.err(f.span, "NX-E0111", "esto no se puede llamar"),
            };
        }
        if let ExprKind::Field(b, n) = &f.kind {
            let targs = ts.iter().map(|t| self.ty(t)).collect::<Out<Vec<_>>>()?;
            return self.method_call(b, n, targs, args, e, want, recv, None);
        }
        // Closure.
        let mark = self.borrows.len();
        let v = self.expr(f, None)?;
        if v.ty == NEVER { return Ok(v); }
        let Some((params, ret, calls)) = self.c.callable(v.ty) else { return self.err(f.span, "NX-E0111", format!("`{}` no se puede llamar", self.n(v.ty))); };
        let ct = v.ty;
        // `move f(…)` la consume, aunque se pudiera llamar más veces.
        let v = if recv == Mode::Move && !v.temp { self.expr(&Expr { kind: ExprKind::Access(Mode::Move, Box::new(f.clone())), span: f.span }, None)? } else { v };
        let temp = v.temp;
        let p = self.place(v);
        if !temp && calls != Calls::Many {
            let x = if let ExprKind::Name(x) = &f.kind { x.as_str() } else { "f" };
            if calls == Calls::Once { return self.err(f.span, "NX-E1107", format!("esta closure se entrega al llamarla: `move {x}(…)`")).help2("solo se llama una vez; para llamarla más, copia antes lo que captura, o haz una función con nombre"); }
            if recv == Mode::View { return self.err(f.span, "NX-E1107", format!("esta closure modifica lo que capturó: llámala con `edit {x}(…)`")); }
            self.can_edit_closure(&p, e.span)?;
        }
        let sig: Vec<_> = params.iter().map(|(m, t)| (String::new(), *m, *t)).collect();
        let me = p.base;
        let called = self.borrows.len();
        self.borrows.push(Borrow { place: p.clone(), excl: false, why: "se está llamando", owner: None });
        let mut a = vec![IArg::Ref(p)];
        a.extend(self.args_gen(&sig, &[], self.module, u32::MAX, &mut vec![], args, e.span)?);
        self.borrows.remove(called);
        let modes: Vec<_> = params.iter().map(|p| p.0).collect();
        // Un trabajo se queda con lo que se le presta, y con lo que tenía prestado una closure que se entrega.
        if self.c.has_refs(ret) { self.keep_borrows(mark, &a[1..], &modes, e.span)?; } else { self.borrows.truncate(mark); }
        self.conflicts(&a[1..], &modes, e.span)?;
        if calls == Calls::Once { self.release(&Opnd::Local(me)); }
        for x in &a { if let IArg::Val(v) = x { self.release(v); } }
        let l = self.owned_tmp(ret);
        self.at = e.span;
        let func = match *self.c.types.get(ct) { Ty::Closure(i) => { self.draft.calls.push((Node::Closure(i), e.span)); self.c.closures[i].func } _ => self.dyn_call(ct) };
        if let Some(m) = self.c.call_mask(ct) { self.draft.by(ct, true, !m, e.span, format!("llama a una función recibida que no lo promete: pídelo en su cota con `with {{ call(…) }}`")); }
        let mut flow = self.c.call_flow(ct);
        // La que se entrega al llamarla ya no está: solo queda lo que ella tenía prestado.
        if calls == Calls::Once { for o in flow.from.iter_mut().chain(&mut flow.later).flatten().chain(flow.retains.iter_mut().map(|r| &mut r.0)) { o.deep &= o.who > 0; } }
        self.no_rows(&a, &flow, ret, e.span)?;
        let how = std::iter::once(if calls == Calls::Edit { Mode::Edit } else { Mode::View }).chain(modes).collect();
        self.emit_call(Inst::Call(l, func, a), how, flow);
        if let Ty::Closure(i) = *self.c.types.get(ct) && let Some((f, node, held)) = self.c.closures[i].makes.clone() { self.futures.insert(l, tasks::Known { f, node, at: None }); self.carries.insert(l, held); }
        Ok(self.val(ret, l))
    }
    fn can_edit_closure(&mut self, p: &Place, s: Span) -> Out<()> {
        // Una closure en `let` puede llamarse con `edit`: lo que cambia es lo capturado.
        match self.root_var(p.base) { Some(v) if matches!(v.kind, VarKind::View | VarKind::Own) => self.can_edit(p, s), _ => self.can_write(p, s) }
    }
    fn adt_of(&mut self, e: &Expr) -> Out<Option<Item>> {
        match &e.kind { ExprKind::Generic(g, _) => self.path_item(g), ExprKind::Name(_) | ExprKind::Field(..) => match self.path_item(e) { Ok(x) => Ok(x), Err(_) => Ok(None) }, _ => Ok(None) }
    }
    fn visible(&self, f: usize, n: &Ident) -> Out<()> {
        let i = &self.c.fns[f];
        let in_trait = self.c.trait_of(f).is_some() || self.c.block_of(f).is_some_and(|b| self.c.methods[b].tr.is_some());
        if in_trait || self.c.open_to(i.decl.public, self.module, i.module) { return Ok(()); }
        self.err(n.span, "NX-E1308", format!("`{}` es privado", n.name))
    }

    /// Lo que se decidió al comprobar esta línea con los tipos sin saber.
    fn before(&self, key: (u32, u32, u32)) -> Option<Chosen> { if self.env.open || self.env.names.is_empty() { None } else { self.c.chosen.get(&key).cloned() } }
    fn concrete(&mut self, ts: &[T]) -> Vec<T> { ts.iter().map(|t| self.c.subst(*t, self.env.owner, &self.env.args).unwrap_or(*t)).collect() }

    /// `x.Format()`, `x.Equals(y)`, `x.Compare(y)` y `x.Hash()` valen para todo tipo que se pueda
    /// mostrar, comparar, ordenar o resumir, lo haya escrito alguien o lo dé el lenguaje.
    fn cap_method(&mut self, v: &Val, n: &Ident, args: &[Arg], e: &Expr, only: Option<usize>) -> Out<Option<Val>> {
        let c = match n.name.as_str() { "Format" => Cap::Format, "Equals" => Cap::PartialEq, "Compare" => Cap::Order, "Hash" => Cap::Hash, _ => return Ok(None) };
        let (t, tr, key) = (v.ty, self.c.cap_trait(c), (self.file, n.span.start, n.span.end));
        match self.before(key) {
            Some(Chosen::Trait(k, _)) if k == tr => {}
            Some(_) => return Ok(None),
            None => match only {
                Some(k) if k == tr => {}
                Some(_) => return Ok(None),
                None => if self.c.own_method(self.module, t, &n.name).is_some() || !self.c.extensions(self.module, t, &n.name).0.is_empty() || self.c.trait_methods(self.module, t, &n.name).iter().any(|k| *k != tr) { return Ok(None); },
            },
        }
        if !self.c.has_cap(t, c) { return Ok(None); }
        let two = matches!(c, Cap::PartialEq | Cap::Order);
        if args.len() != usize::from(two) { return self.err(e.span, "NX-E0111", if two { format!("`{}` recibe un argumento", n.name) } else { format!("`{}` no lleva argumentos", n.name) }); }
        if self.env.open { self.c.chosen.insert(key, Chosen::Trait(tr, vec![])); }
        if let Some(f) = self.c.traits[tr].methods.get(&n.name) { self.c.note(self.file, n.span, Named::Item(Item::Fn(*f))); }
        let mark = self.borrows.len();
        let v = match args { [a] => self.freeze(v.clone(), &a.value), _ => v.clone() };
        if let VK::Place(p) = &v.k && !v.temp { self.borrows.push(Borrow { place: p.clone(), excl: false, why: "este método lo está leyendo", owner: None }); }
        let p = self.place(v);
        let out = if let [a] = args {
            let x = if let ExprKind::Access(Mode::View, x) = &a.value.kind { x } else { &a.value };
            let w = self.expr(x, Some(t))?;
            if w.ty == NEVER { return Ok(Some(w)); }
            self.expect(&w, t, a.value.span)?;
            let q = self.place(w);
            let l = self.tmp(if c == Cap::PartialEq { BOOL } else { I64 });
            self.at = e.span;
            self.emit(if c == Cap::PartialEq { Inst::Eq(l, p, q) } else { Inst::Cmp(l, p, q) });
            self.val(if c == Cap::PartialEq { BOOL } else { I64 }, l)
        } else if c == Cap::Format {
            let l = self.owned_tmp(STRING);
            self.at = e.span;
            self.emit(Inst::Format(l, p));
            self.val(STRING, l)
        } else {
            let l = self.tmp(U64);
            self.at = e.span;
            self.emit(Inst::Hash(l, p));
            self.val(U64, l)
        };
        self.borrows.truncate(mark);
        Ok(Some(out))
    }

    /// Qué función es `x.n`: primero las del tipo, luego las de los traits que cumple.
    #[allow(clippy::type_complexity)]
    fn find_method(&mut self, t: T, n: &Ident, only: Option<(usize, Vec<T>)>) -> Out<Option<(usize, Vec<Option<T>>)>> {
        let mut given = vec![];
        let key = (self.file, n.span.start, n.span.end);
        let before = self.before(key);
        let tr = if let Some(Chosen::Trait(tr, a)) = before {
            // Con las cotas ya se supo cuál: el tipo concreto no lo cambia.
            given = self.concrete(&a);
            tr
        } else if let Some((tr, a)) = only {
            given = a;
            tr
        } else {
            if let Some(Chosen::Own(i)) = before && let Some(m) = self.c.method_in(i, t, &n.name) { return Ok(Some(m)); }
            {
                if let Some((i, f, sol)) = self.c.own_method(self.module, t, &n.name) {
                    if self.env.open { self.c.chosen.insert(key, Chosen::Own(i)); }
                    return Ok(Some((f, sol)));
                }
                let trs = self.c.trait_methods(self.module, t, &n.name);
                let (on, off) = self.c.extensions(self.module, t, &n.name);
                if let [a, b, ..] = trs.as_slice() {
                    let (a, b) = (self.c.traits[*a].name.clone(), self.c.traits[*b].name.clone());
                    return self.err(n.span, "NX-E1314", format!("`{}` viene de dos traits: `{a}` y `{b}`", n.name)).help2(&format!("di cuál: `{a}.{}(x)`", n.name));
                }
                if trs.len() + on.len() > 1 {
                    let from: Vec<_> = trs.iter().map(|t| format!("el trait `{}`", self.c.traits[*t].name)).chain(on.iter().map(|x| format!("la extensión de `{}`", self.c.called(self.module, self.c.methods[x.0].module)))).collect();
                    return self.err(n.span, "NX-E1314", format!("`{}` viene de dos sitios: {}", n.name, from.join(" y "))).help2("quita un `use extension`, o cambia el nombre de uno de los métodos");
                }
                if let Some((i, f, sol)) = on.into_iter().next() {
                    if self.env.open { self.c.chosen.insert(key, Chosen::Own(i)); }
                    return Ok(Some((f, sol)));
                }
                let Some(tr) = trs.first().copied() else {
                    let Some(i) = off.first() else {
                        let hidden = (0..self.c.traits.len()).find(|k| self.c.traits[*k].methods.contains_key(&n.name) && !self.c.trait_args(t, *k).is_empty());
                        return if let Some(k) = hidden { self.err(n.span, "NX-E1308", format!("`{}` es de `{}`, un trait privado de otro módulo", n.name, self.c.traits[k].name)) } else { Ok(None) };
                    };
                    let m = &self.c.methods[*i];
                    let (from, t) = (self.c.called(self.module, m.module), self.c.tname(m.ty));
                    return self.err(n.span, "NX-E1315", format!("`{}` es una extensión de `{from}` y este módulo no la ha activado", n.name)).help2(&format!("escribe arriba `use extension {from}.{};`", t.split('<').next().unwrap()));
                };
                tr
            }
        };
        if tr == self.c.lang.resource { return self.err(n.span, "NX-E0110", "`Close` no se llama a mano: se ejecuta sola cuando el valor deja de usarse").help2("para cerrarlo antes: `Drop(x)`"); }
        let mut cands = self.c.trait_args(t, tr);
        cands.dedup();
        if !given.is_empty() {
            cands.retain(|c| *c == given);
            // `impl<T> Tr<T> for X` vale para cualquiera: no está en la lista, pero se sabe cuál se pide.
            if cands.is_empty() && self.c.conforms(t, tr, &given).is_some() { cands.push(given); }
        }
        let name = self.c.traits[tr].name.clone();
        match cands.as_slice() {
            [] => self.err(n.span, "NX-E1501", format!("`{}` no implementa `{name}`", self.n(t))),
            [a] => {
                if self.env.open { self.c.chosen.insert(key, Chosen::Trait(tr, a.clone())); }
                Ok(self.c.trait_fn(t, tr, a, &n.name))
            }
            [a, ..] => {
                let a = a.iter().map(|t| self.n(*t)).collect::<Vec<_>>().join(", ");
                self.err(n.span, "NX-E1314", format!("`{}` implementa `{name}` para varios tipos", self.n(t))).help2(&format!("di cuál: `{name}<{a}>.{}(x, …)`", n.name))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn method_call(&mut self, b: &Expr, n: &Ident, targs: Vec<T>, args: &[Arg], e: &Expr, want: Option<T>, recv: Mode, only: Option<(usize, Vec<T>)>) -> Out<Val> {
        // Un método de `Slice` sobre una parte la mira donde está.
        if slices::is_part(b) && self.c.views(&n.name) {
            let Some(x) = self.view_of(b, recv == Mode::Edit, None, args.iter().any(|a| has_effects(&a.value)))? else { return Ok(self.never()) };
            let ty = self.locals[x.at as usize].ty;
            self.part = Some(x);
            return self.method_on(Val { ty, k: VK::Tmp(self.part.as_ref().unwrap().at), temp: false }, b, n, targs, args, e, want, recv, only, false);
        }
        let v = self.place_expr(b, args.iter().any(|a| has_effects(&a.value)))?;
        if v.ty == NEVER { return Ok(v); }
        self.method_on(v, b, n, targs, args, e, want, recv, only, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn method_on(&mut self, mut v: Val, b: &Expr, n: &Ident, targs: Vec<T>, args: &[Arg], e: &Expr, want: Option<T>, recv: Mode, only: Option<(usize, Vec<T>)>, snapshot: bool) -> Out<Val> {
        if let Some(r) = self.region_call(v.clone(), n, args, e)? { return Ok(r); }
        if self.is_table(v.ty) || self.is_view(v.ty) {
            if n.name == "Row" {
                let [Arg { label: None, value }] = args else { return self.err(e.span, "NX-E0111", "`Row` lleva un argumento: el número de la fila"); };
                let v = self.list_in(v);
                return self.element(v, value, snapshot);
            }
            if n.name == "PrepareUnique" && (self.is_table(v.ty) || self.is_shared(v.ty)) { return self.err(e.span, "NX-E0102", "`PrepareUnique` abre una vista que dura un bloque").help2("`with x.PrepareUnique() as v { … }`"); }
        }
        // Lo que solo lee una lista vale para una lista de una región.
        if let Some(list) = self.regional(v.ty) && !matches!(self.before((self.file, n.span.start, n.span.end)), Some(Chosen::Trait(..))) && self.c.own_method(self.module, v.ty, &n.name).is_none()
            && let Some((_, f, _)) = self.c.own_method(self.module, list, &n.name) && self.c.fns[f].sig.params.first().is_some_and(|p| p.mode == Mode::View) { v = self.list_in(v); }
        if let Some(r) = self.cap_method(&v, n, args, e, only.as_ref().map(|x| x.0))? { return Ok(r); }
        // Lo privado de la biblioteca es como si no estuviera.
        let found = self.find_method(v.ty, n, only)?.filter(|x| self.c.package(self.c.fns[x.0].module) != crate::check::PRELUDE || self.visible(x.0, n).is_ok());
        // Lo que un `Array` o una lista no tienen, lo hace una vista de todos sus elementos.
        let found = if found.is_none() && !self.c.is_slice(v.ty) && let Some(el) = self.c.items(v.ty).or_else(|| match self.c.types.get(v.ty) { Ty::Adt(a, x) if Some(*a) == self.c.special.regional => Some(x[0]), _ => None }) {
            if self.regional(v.ty).is_some() { v = self.list_in(v); }
            let t = self.c.slice(el);
            let found = self.find_method(t, n, None)?;
            if let Some((f, _)) = found {
                let edit = self.c.fns[f].sig.params.first().is_some_and(|p| p.mode == Mode::Edit);
                if edit && recv != Mode::Edit && matches!(v.k, VK::Place(_)) && !v.temp { return self.not_edited(&v, b, n); }
                let x = self.see(v, None, edit, b.span)?.expect("vista");
                v = Val { ty: t, k: VK::Tmp(x.at), temp: false };
                self.part = Some(x);
            }
            found
        } else { found };
        let Some((f, mut sol)) = found else {
            if self.c.types.is_num(v.ty) && let Some(r) = self.number(v.clone(), n, args, e.span)? { return Ok(r); }
            if let Ty::Adt(a, _) = self.c.types.get(v.ty) && let AdtBody::Struct(fs) = &self.c.adts[*a].decl.body && fs.iter().any(|x| x.name.name == n.name) {
                let whole = match &b.kind { ExprKind::Name(x) => x.as_str(), _ => "x" };
                return self.err(n.span, "NX-E0101", format!("`{}` es un campo; para llamarlo: `({whole}.{})(…)`", n.name, n.name));
            }
            let d = self.diag(n.span, "NX-E1402", format!("`{}` no tiene un método `{}`", self.n(v.ty), n.name));
            let list = matches!(self.c.types.get(v.ty), Ty::List(_));
            let fixed = self.c.array_of(v.ty);
            let mut all = self.c.methods_of(self.module, v.ty);
            if !self.c.is_slice(v.ty) && let Some(e) = self.c.items(v.ty) { let t = self.c.slice(e); all.extend(self.c.methods_of(self.module, t)); }
            if self.c.types.is_num(v.ty) { all.extend(self.number_methods(v.ty)); }
            return Err(match n.name.as_str() {
                _ if let Some(h) = crate::migrate::renamed(&n.name, true) && all.iter().any(|x| crate::migrate::METHODS.contains(&(n.name.as_str(), x.as_str()))) => d.help(h),
                _ if crate::diag::near(&n.name, &all).is_some_and(|k| k.eq_ignore_ascii_case(&n.name)) => crate::diag::offer(d, &n.name, &all),
                "Len" | "Length" | "Size" | "Count" if v.ty == STRING => d.help("`ScalarLen()` cuenta letras y `ByteLen()`, bytes"),
                "Chars" | "Letters" | "Characters" | "CharAt" | "Iter" | "Map" | "Filter" | "Reverse" if v.ty == STRING => d.help("`Graphemes()` da la lista de sus letras, cada una como texto; `Scalars()`, el número de cada carácter de Unicode"),
                "Bytes" | "AsBytes" | "GetBytes" | "Encode" if v.ty == STRING => d.help("`ToBytes()` da sus bytes en UTF-8"),
                "ToString" | "Decode" | "Text" if all.iter().any(|x| x == "ToText") => d.help("`ToText()` da el texto, o un error si los bytes no son UTF-8"),
                "Substring" | "Substr" | "Slice" if v.ty == STRING => d.help("`SliceBytes(desde, hasta)` corta contando bytes; `IndexOf` y `ByteLen` dan esas posiciones"),
                "And" | "Or" | "Xor" | "Not" | "Shl" | "Shr" if self.c.types.is_int(v.ty) => d.help("los bits de un entero sin signo: `BitAnd`, `BitOr`, `BitXor`, `BitNot`, `ShiftLeft`, `ShiftRight`, `RotateLeft` y `RotateRight`"),
                "Clone" | "Copy" | "ToOwned" => d.help("los valores se copian solos: `let b = a;`"),
                "ToString" | "Text" | "Str" => d.help("dentro de un texto: `\"{x}\"`"),
                "Find" | "Position" | "Search" if v.ty == STRING => d.help("`IndexOf` da `Some(posición)`, en bytes, o `None`"),
                "Unwrap" | "UnwrapOr" | "OrElse" | "GetOrElse" | "Expect" | "Value" if all.iter().any(|x| x == "Or") => d.help("`x.Or(otro)` da un valor si falta, `x?` sale de la función y `match` mira los dos casos"),
                "Push" | "Pop" | "Insert" | "RemoveAt" | "Clear" | "Add" | "Append" | "Remove" if let Some((e, _)) = fixed => d.help(format!("un `Array` tiene siempre los mismos elementos; lo que crece es una lista, `List<{}>`", self.n(e))),
                "Add" | "Append" if list => d.help("añade uno con `edit xs.Push(x)`"),
                "Extend" | "AddAll" | "Concat" if list => d.help("recorre la otra: `for x in ys { edit xs.Push(x); }`"),
                "Insert" | "Put" | "Add" if all.iter().any(|x| x == "Entries") => d.help("es `edit m.Set(clave, valor)`"),
                "Contains" | "ContainsKey" | "HasKey" if all.iter().any(|x| x == "Entries") => d.help("es `m.Has(clave)`"),
                "Swap" | "Replace" if list => d.help(format!("es una función: `{}`", if n.name == "Swap" { "Swap(edit xs, i, j)" } else { "Replace(edit xs[i], nuevo)" })),
                "Sorted" | "SortByKey" | "OrderBy" | "SortWith" if list => d.help("`edit xs.Sort()` ordena la lista, y `edit xs.SortBy(fn(x: view) { return x.campo; })`, por una clave"),
                "Iter" | "Reduce" | "Fold" | "ForEach" | "Any" | "All" | "Sum" if list => d.help("recórrelo con `for x in xs { … }`"),
                _ => crate::diag::offer(d, &n.name, &all),
            });
        };
        self.c.note(self.file, n.span, Named::Item(Item::Fn(f)));
        self.visible(f, n)?;
        // Los nombres y los valores por defecto son los de la función que se vio al comprobar el genérico: la del
        // trait. El `impl` concreto puede llamar a sus parámetros de otra manera.
        let key = (self.file, n.span.start, n.span.end);
        if self.env.open { self.c.spoken.insert(key, f); }
        let spoken = self.before(key).and_then(|_| self.c.spoken.get(&key).copied()).unwrap_or(f);
        let known = sol.iter().take_while(|x| x.is_some()).count();
        for (i, t) in targs.into_iter().enumerate() { if let Some(s) = sol.get_mut(known + i) { *s = Some(t); } else { return self.err(n.span, "NX-E0102", "sobran argumentos de tipo"); } }
        let sig = self.c.fns[f].sig.clone();
        if self.c.fns[f].decl.params.first().is_none_or(|p| p.name.name != "self") { return self.err(n.span, "NX-E0111", format!("`{}` no actúa sobre un valor: llámala como `Tipo.{}(…)`", n.name, n.name)); }
        let mode = sig.params[0].mode;
        let ty = v.ty;
        let part = self.part.take();
        let recv_arg = match mode {
            _ if self.c.is_slice(ty) => {
                let edit = mode == Mode::Edit;
                let (a, of, temp) = match part {
                    Some(x) => (IArg::Val(Opnd::Local(x.at)), x.of, x.temp),
                    None => {
                        let temp = v.temp || !matches!(v.k, VK::Place(_));
                        let p = self.place(v.clone());
                        (self.again(&p, ty, edit), p, temp)
                    }
                };
                if edit && recv != Mode::Edit { let v = Val { ty, k: VK::Place(of), temp }; return self.not_edited(&v, b, n); }
                if edit { self.can_edit(&of, b.span)?; }
                (a, (!temp).then_some((of, edit)))
            }
            Mode::View => {
                if recv == Mode::Move && !v.temp { let m = self.expr(&Expr { kind: ExprKind::Access(Mode::Move, Box::new(b.clone())), span: b.span }, None)?; (self.ref_arg(m, ty), None) }
                else { let root = if let VK::Place(p) = &v.k { Some((p.clone(), false)) } else { None }; (self.ref_arg(v, ty), root) }
            }
            Mode::Edit => {
                let temp = v.temp || !matches!(v.k, VK::Place(_));
                if temp && matches!(b.kind, ExprKind::Name(_) | ExprKind::Field(..)) && let Ok(Some(Item::Const(_))) = self.path_item(b) {
                    return self.err(e.span, "NX-E0105", format!("`{}` cambiaría una constante", n.name)).help2("cópiala antes: `var x = …`");
                }
                let p = self.place(v);
                if !temp {
                    if recv != Mode::Edit { return self.not_edited(&Val { ty, k: VK::Place(p), temp }, b, n); }
                    self.can_edit(&p, b.span)?;
                }
                let root = p.clone();
                (self.lend(p), Some((root, true)))
            }
            Mode::Move => {
                let m = if recv == Mode::Move && !v.temp { self.expr(&Expr { kind: ExprKind::Access(Mode::Move, Box::new(b.clone())), span: b.span }, None)? } else {
                    if !v.temp && !self.c.copyable(ty) { return self.err(b.span, "NX-E1107", format!("`{}` consume el objeto: llámalo con `move {}…`", n.name, if let VK::Place(p) = &v.k { self.lname(p.base) } else { "x".into() })); }
                    v
                };
                let o = self.held(m, false, b.span)?;
                (IArg::Val(o), None)
            }
        };
        self.call_fn(f, spoken, sol, Some(recv_arg), args, e, want)
    }
    fn not_edited<X>(&self, v: &Val, b: &Expr, n: &Ident) -> Out<X> {
        let x = if let VK::Place(p) = &v.k { self.lname(p.base) } else { "x".into() };
        self.err(b.span, "NX-E1107", format!("`{}` modifica el objeto: llámalo con `edit {x}…`", n.name)).help2(&format!("si detrás viene otra llamada, va entre paréntesis: `(edit {x}.{}(…)).Otra()`", n.name))
    }
    fn ref_arg(&mut self, v: Val, t: T) -> IArg {
        if self.c.types.scalar(t) { let o = self.scalar(v); return IArg::Val(o); }
        let p = self.place(v);
        if self.c.is_slice(t) { self.again(&p, t, false) } else { IArg::Ref(p) }
    }

    /// Llama a una función con nombre. `recv`: el `self` ya evaluado y lo que presta. `spoken`: de qué función son los
    /// nombres de los argumentos; es otra cuando `f` es el método de un `impl` y se ha llamado por su trait.
    #[allow(clippy::too_many_arguments)]
    fn call_fn(&mut self, f: usize, spoken: usize, mut sol: Vec<Option<T>>, recv: Option<(IArg, Option<(Place, bool)>)>, args: &[Arg], e: &Expr, want: Option<T>) -> Out<Val> {
        let (sig, o, d) = (self.c.fns[f].sig.clone(), self.c.fns[f].owner, self.c.fns[f].decl.clone());
        self.confided(f, e.span)?;
        if let Some(x) = &mut self.c.trust { x.note(f); }
        if d.external.as_deref() == Some("mem_offset") {
            self.wanted_field = args.first().and_then(|a| match &a.value.kind { ExprKind::Str(ps) => match ps.as_slice() { [StrPart::Text(t)] => Some((t.clone(), Span { start: a.value.span.start + 1, end: a.value.span.end - 1 })), _ => None }, _ => None });
        }
        let mark = self.borrows.len();
        let skip = usize::from(recv.is_some());
        let want = if d.is_async { want.and_then(|w| match self.c.types.get(w) { Ty::Future(t, ..) => Some(*t), _ => None }) } else { want };
        if let Some(w) = want && !d.is_gen {
            // Una pista: si no encaja, el error saldrá al comparar el resultado.
            let mut s2 = sol.clone();
            if self.c.types.unify(sig.ret, w, o, &mut s2) { sol = s2; }
        }
        self.c.solve_from_bounds(o, &mut sol);
        let said = self.c.fns[spoken].sig.clone();
        let params: Vec<_> = sig.params[skip..].iter().zip(&said.params[skip..]).map(|(p, q)| (q.name.clone(), p.mode, p.ty)).collect();
        let defaults: Vec<_> = said.params.iter().enumerate().skip(skip).map(|(i, p)| match (&p.default, self.c.defaults.get(&(spoken, i))) { (Some(_), Some(k)) => Absent::Const(*k), (Some(e), None) => Absent::Literal(e.clone()), _ => Absent::None }).collect();
        let mut out = vec![];
        if let Some((a, root)) = recv {
            if let Some((r, excl)) = root { self.borrows.push(Borrow { place: r, excl: false, why: if excl { "este método lo está modificando" } else { "este método lo está leyendo" }, owner: None }); }
            out.push(a);
        }
        if let Some(x) = &self.c.notes {
            for l in args.iter().filter_map(|a| a.label.as_ref()) { if let Some(i) = params.iter().position(|p| p.0 == l.name) { x.borrow_mut().labels.entry((self.file, l.span.start)).or_insert((spoken, skip + i)); } }
        }
        let module = self.c.fns[spoken].module;
        let lax = std::mem::replace(&mut self.lax, self.c.modules[self.c.fns[f].module].name == "std.task");
        let given = self.args_gen(&params, &defaults, module, o, &mut sol, args, e.span);
        self.lax = lax;
        out.extend(given?);
        let modes: Vec<_> = sig.params.iter().map(|p| p.mode).collect();
        if d.is_async { self.keep_borrows(mark, &out, &modes, e.span)?; } else { self.borrows.truncate(mark); }
        self.conflicts(&out, &modes, e.span)?;
        let names = self.c.owners[o as usize].names.clone();
        for (i, s) in sol.iter().enumerate() {
            if s.is_none() {
                return self.err(e.span, "NX-E0113", format!("no puedo deducir `{}` de `{}`", names[i], d.name.name)).help2("escribe el tipo del resultado (`let x: Tipo = …`) o los argumentos: `F<I64>(…)`");
            }
        }
        self.check_bounds(o, &sol, e.span)?;
        self.invoke(f, sol.into_iter().map(Option::unwrap).collect(), out, e.span)
    }

    /// Emite la llamada, con todo ya evaluado y comprobado.
    fn invoke(&mut self, f: usize, ts: Vec<T>, out: Vec<IArg>, s: Span) -> Out<Val> {
        let (sig, o, d) = (self.c.fns[f].sig.clone(), self.c.fns[f].owner, self.c.fns[f].decl.clone());
        let sol: Vec<_> = ts.iter().map(|t| Some(*t)).collect();
        let mut ret = self.c.subst(sig.ret, o, &sol).unwrap();
        if d.is_async { let held = self.holds(&out, &ts); ret = self.c.types.add(Ty::Future(ret, held, None)); }
        for a in &out { if let IArg::Val(v) = a { self.release(v); } }
        self.at = s;
        let (modes, flow): (Vec<_>, _) = (sig.params.iter().map(|p| p.mode).collect(), self.c.fn_flow(f));
        self.no_rows(&out, &flow, ret, s)?;
        self.no_locked(ret, s)?;
        if d.external.is_some() {
            if let Some(op) = d.external.as_deref().and_then(crate::raw::op) { return self.raw_op(op, out, &ts, ret, s); }
            // Lo que toca una región lo hace la propia IR.
            let i = match (d.external.as_deref().unwrap(), out.as_slice()) {
                ("region_array", [IArg::Ref(r)]) => Some(Inst::MakeRegional(0, r.clone())),
                ("region_room", [IArg::Ref(xs), IArg::Val(n)]) => Some(Inst::Room(0, xs.clone(), n.clone())),
                ("list_room", [IArg::Ref(xs), IArg::Val(n)]) => Some(Inst::Room(0, xs.clone(), n.clone())),
                ("region_left", [IArg::Ref(r)]) => Some(Inst::Left(0, r.clone())),
                ("list_append", [IArg::Ref(xs), IArg::Val(Opnd::Local(part))]) => { self.facts.passing.insert(*part); self.emit(Inst::Extend(xs.clone(), Place::local(*part))); return Ok(self.cval(UNIT, Const::Unit)); }
                // Solo los decimales tienen un signo que apagar, y se apaga en un F64.
                ("float_unsign", _) if !self.c.types.is_float(ts[0]) => return Ok(self.cval(UNIT, Const::Unit)),
                ("float_unsign", [IArg::Ref(p)]) if ts[0] != F64 => {
                    let (small, wide, back) = (self.tmp(ts[0]), self.tmp(F64), self.tmp(ts[0]));
                    self.emit(Inst::Copy(small, p.clone()));
                    self.emit(Inst::Cast(wide, Opnd::Local(small), ts[0]));
                    let done = self.invoke(f, vec![F64], vec![IArg::Ref(Place::local(wide))], s)?;
                    self.emit(Inst::Cast(back, Opnd::Local(wide), F64));
                    self.emit(Inst::Store(p.clone(), Opnd::Local(back)));
                    return Ok(done);
                }
                ("shared_alone", [IArg::Ref(x)]) => Some(Inst::Alone(0, x.clone())),
                ("task_fetch", [IArg::Val(id)]) => Some(Inst::Fetch(0, id.clone())),
                ("task_finish", [IArg::Ref(f)]) => Some(Inst::Finish(0, f.clone())),
                ("task_advance", [IArg::Ref(f)]) => { self.emit(Inst::Runs(None, false, crate::own::ANY)); Some(Inst::Poll(0, f.clone())) }
                ("task_keep", [IArg::Val(id), IArg::Val(f)]) => { self.emit(Inst::Keep(id.clone(), f.clone())); return Ok(self.cval(UNIT, Const::Unit)); }
                ("task_pause", []) => { self.emit(Inst::Yield(Opnd::Const(Const::Unit))); return Ok(self.cval(UNIT, Const::Unit)); }
                _ => None,
            };
            if let Some(mut i) = i {
                let l = self.owned_tmp(ret);
                if let Inst::MakeRegional(to, _) | Inst::Room(to, ..) | Inst::Left(to, _) | Inst::Alone(to, _) | Inst::Fetch(to, _) | Inst::Finish(to, _) | Inst::Poll(to, _) = &mut i { *to = l; }
                self.emit(i);
                return Ok(self.val(ret, l));
            }
            for p in &sig.params {
                let t = self.c.subst(p.ty, o, &sol).unwrap();
                if p.mode == Mode::Move && self.c.region_in(t, &|_| true).is_some() { return self.err(s, "NX-E1104", "la librería de C se queda con esta closure, y usa una región que acabará antes").help2("saca una copia con `ToList()` y captura esa"); }
                if p.mode == Mode::Move && self.c.has_refs(t) { return self.err(s, "NX-E1104", "la librería de C guarda esta closure, y presta variables que pueden acabar antes").help2("captura con `copy` o `move`"); }
            }
            let l = self.owned_tmp(ret);
            let x = self.c.external(f, &ts).unwrap();
            self.emit_call(x.call(l, out), modes, flow);
            return Ok(self.val(ret, l));
        }
        if d.is_gen && ts.iter().any(|t| self.c.region_in(*t, &|_| true).is_some()) { return self.err(s, "NX-E1110", "un generador no puede guardar algo que vive en una región").help2("dale una copia: `xs.ToList()`"); }
        if d.is_gen && ts.iter().any(|t| self.c.has_refs(*t)) { return self.err(s, "NX-E1110", "un generador no puede guardar una closure que presta variables").help2("captura con `copy` o `move`"); }
        if ts.iter().any(|t| self.c.oversized(*t)) { return self.err(s, "NX-E0003", format!("`{}` se usa aquí con un tipo demasiado grande: ¿se llama a sí misma con tipos cada vez mayores?", d.name.name)); }
        if let Some(g) = self.dyn_method(f, &ts) {
            let tr = self.c.trait_of(f).unwrap();
            let n = format!("llama a `{}.{}`, y ese trait no lo promete: escríbelo en su firma con `with`", self.c.traits[tr].name, d.name.name);
            let bits = !crate::own::mask(d.with.as_ref());
            let l = self.owned_tmp(ret);
            if d.is_async { let g = if self.env.open { 0 } else { self.c.dispatch(ts[0], crate::dynamic::What::Work(tr, d.name.name.clone())) }; self.futures.insert(l, tasks::Known { f: g, node: Node::Asked(f), at: Some(s) }); } else { self.draft.unknown(bits, s, n); }
            self.emit_call(Inst::Call(l, g, out), modes, flow);
            return Ok(self.val(ret, l));
        }
        let mut node = Node::Fn(f);
        if d.body.is_some() {
            let known = self.env.open && !ts.is_empty() && ts.iter().all(|t| !self.c.types.has_param(*t) && self.c.portable(*t));
            node = if known { self.c.needs.push((f, ts.clone())); Node::Needs(self.c.needs.len() - 1) }
                // Con una closure escrita aquí se sabe lo que hará, aunque falte por saber lo demás.
                else if self.env.open && !d.is_async && ts.iter().any(|t| matches!(self.c.types.get(*t), Ty::Closure(_))) { self.c.given.push((f, ts.clone())); Node::Given(self.c.given.len() - 1) }
                else { Node::Fn(f) };
            // Preparar el trabajo no lo hace: cuenta donde se espere o se lance.
            if !d.is_async { self.draft.calls.push((node, s)); }
        }
        // Un tipo puede traer su propio método en lugar del que da el trait: vale lo que promete el trait, no lo que hace el suyo.
        let asked = d.body.is_some() && self.env.open && self.c.trait_of(f).is_some() && matches!(self.c.types.get(ts[0]), Ty::Param(..));
        if asked && !d.is_async {
            let n = format!("llama a `{}.{}`, y ese trait no lo promete: escríbelo en su firma con `with`", self.c.traits[self.c.trait_of(f).unwrap()].name, d.name.name);
            self.draft.unknown(!crate::own::mask(d.with.as_ref()), s, n);
        }
        if d.body.is_none() && !d.is_async && let Some(tr) = self.c.trait_of(f) {
            // Lo que cumple el lenguaje: aritmética de números y generadores.
            let l = self.owned_tmp(ret);
            let num = self.c.types.is_num(ts[0]);
            match (self.c.lang.ops.iter().position(|x| *x == tr), out.as_slice()) {
                (Some(i), [IArg::Val(a), IArg::Val(b)]) if num => { self.emit(Inst::Bin(l, [Bin::Add, Bin::Sub, Bin::Mul, Bin::Div, Bin::Rem][i], a.clone(), b.clone(), ts[0])); }
                (None, [IArg::Val(a)]) if num && tr == self.c.lang.neg => { self.emit(Inst::Un(l, Un::Neg, a.clone(), ts[0])); }
                (None, [IArg::Ref(p)]) if matches!(self.c.types.get(ts[0]), Ty::Gen(..)) => { self.emit(Inst::Next(l, p.clone())); }
                _ => {
                    let n = format!("llama a `{}.{}`, y ese trait no lo promete: escríbelo en su firma con `with`", self.c.traits[tr].name, d.name.name);
                    self.draft.unknown(!crate::own::mask(d.with.as_ref()), s, n);
                    self.emit_call(Inst::Call(l, 0, out), modes, flow);
                }
            }
            return Ok(self.val(ret, l));
        }
        // Método de trait sin cuerpo sobre un parámetro de tipo: solo se comprueba.
        let id = if d.body.is_some() { self.c.instance(f, ts) } else { 0 };
        if d.is_gen {
            let gt = self.c.types.add(Ty::Gen(id, ret));
            let l = self.owned_tmp(gt);
            self.emit(Inst::MakeGen(l, out));
            return Ok(self.val(gt, l));
        }
        let l = self.owned_tmp(ret);
        if d.is_async { if d.body.is_some() { self.futures.insert(l, tasks::Known { f: id, node: if asked { Node::Asked(f) } else { node }, at: Some(s) }); let ts = sig.params.iter().filter_map(|p| self.c.subst(p.ty, o, &sol)).collect(); self.carries.insert(l, ts); } else { self.futures.insert(l, tasks::Known { f: 0, node: Node::Asked(f), at: Some(s) }); } self.emit_call(Inst::MakeFuture(l, id, out, None), modes, flow); return Ok(self.val(ret, l)); }
        self.emit_call(Inst::Call(l, id, out), modes, flow);
        Ok(self.val(ret, l))
    }

    fn check_bounds(&mut self, o: u32, sol: &[Option<T>], s: Span) -> Out<()> {
        let bs = self.c.owners[o as usize].bounds.clone();
        for (i, bs) in bs.iter().enumerate() {
            for b in bs { let b = self.c.subst_bound(b, o, sol); self.meets(sol[i].unwrap(), &b, s)?; }
        }
        Ok(())
    }
    /// ¿Cumple `t` esta cota? Lo que prometa no hacer se comprueba al final.
    /// Lo que una cota exige de crear, copiar y soltar la función que recibe.
    fn meets_rest(&mut self, t: T, want: Rest, s: Span) {
        let at = self.given.iter().rev().find(|x| x.0 == t).map_or(s, |x| x.1);
        let mut to = vec![];
        let drop = crate::own::closing(self.c, t, &mut vec![], &mut to);
        let (create, copy) = match *self.c.types.get(t) {
            Ty::Closure(i) => (self.c.closures[i].heavy, self.c.copyable(t) && crate::own::deep(self.c, t)),
            // De una recibida se sabe lo que dice su cota.
            _ => { let r = self.c.call_rest(t); (r.create & crate::own::ALLOC == 0, r.copy & crate::own::ALLOC == 0) }
        };
        let alloc = |b: bool| if b { crate::own::ALLOC } else { 0 };
        for (op, mask, bits) in [("create", want.create, alloc(create)), ("copy", want.copy, alloc(copy)), ("drop", want.drop, drop)] {
            if mask & bits != 0 { self.c.promises.push(Promise { who: Node::Bits(bits), mask, at: At::Op(self.file, at, op) }); }
        }
        if want.drop == 0 { return; }
        // Las que se piden desde un cuerpo genérico no tienen aún número: se miran al usarlo.
        for who in to.into_iter().filter(|n| !self.env.open || !matches!(n, Node::Made(_))) { self.c.promises.push(Promise { who, mask: want.drop, at: At::Op(self.file, at, "drop") }); }
    }
    fn meets(&mut self, t: T, b: &RBound, s: Span) -> Out<()> {
                if self.c.satisfies(t, b) {
                    if let RBound::Call { ret, .. } = *b && let Ty::Future(_, _, Some(want)) = *self.c.types.get(ret) && let Some((_, have, _)) = self.c.callable(t) {
                        let known = if let Ty::Closure(i) = *self.c.types.get(t) { self.c.closures[i].makes.as_ref().map(|(f, node, _)| tasks::Known { f: *f, node: *node, at: None }) } else { None };
                        let at = self.given.iter().rev().find(|x| x.0 == t).map_or(s, |x| x.1);
                        self.pledged(have, known, want, at);
                    }
                    if let RBound::Call { rest, .. } = *b && rest != Rest::default() { self.meets_rest(t, rest, s); }
                    if let RBound::Call { mask, .. } = *b && mask != 0 {
                        let at = At::Span(self.file, self.given.iter().rev().find(|x| x.0 == t).map_or(s, |x| x.1));
                        match *self.c.types.get(t) {
                            Ty::Closure(i) => self.c.promises.push(Promise { who: Node::Closure(i), mask, at }),
                            _ => if let Some(m) = self.c.call_mask(t) && mask & !m != 0 {
                                let who = Node::Bits(mask & !m);
                                self.c.promises.push(Promise { who, mask, at });
                            },
                        }
                    }
                    return Ok(());
                }
                match b {
                    RBound::Cap(c) => self.need_cap(t, *c, s)?,
                    RBound::Trait(tr, args, eqs) => {
                        let name = self.c.traits[*tr].name.clone();
                        let bad = if self.c.conforms(t, *tr, args).is_some() { eqs.iter().find_map(|(i, w)| { let h = self.c.assoc(t, *tr, args.clone(), *i); (h != *w).then_some((*i, h, *w)) }) } else { None };
                        if let Some((i, h, w)) = bad {
                            let a = self.c.traits[*tr].assoc[i as usize].0.clone();
                            return self.err(s, "NX-E1501", format!("aquí hace falta `{name}<{a}: {}>`, y en `{}` `{a}` es `{}`", self.n(w), self.n(t), self.n(h)));
                        }
                        let a = args.iter().map(|t| self.n(*t)).collect::<Vec<_>>().join(", ");
                        let d = self.diag(s, "NX-E1501", format!("`{}` no implementa `{name}{}`", self.n(t), if a.is_empty() { String::new() } else { format!("<{a}>") }));
                        return Err(match self.c.types.get(t) { Ty::Param(o, i) => d.help(format!("pide la capacidad en la firma: `<{}: {name}>`", self.c.owners[*o as usize].names[*i as usize])), _ => match self.c.derivable(t, *tr) { Some(x) => d.help(format!("pon `@derive({name})` delante de `{x}`")), None => match self.c.skippable(d.file, s, t, *tr) { Some(h) => d.help(h), None => d } } });
                    }
                    RBound::Call { params, ret, calls, flow, .. } => {
                        if let Some((ps, r, c)) = self.c.callable(t) && ps == *params && self.c.gives(r, *ret) && c <= *calls && let Some(x) = self.c.call_flow(t).excess(flow) {
                            let name = |i: u32| if i == 0 { "self".to_owned() } else { format!("su parámetro {i}") };
                            let what = match x {
                                loans::Excess::From(o) | loans::Excess::Later(o) => format!("lo que da puede llevar algo prestado de {}", if o == 0 { "ella misma".into() } else { name(o) }),
                                loans::Excess::Retains(o, d) => format!("{} se queda con algo de {}", if d == 0 { "algo que tiene prestado".into() } else { name(d) }, if o == 0 { "ella misma".into() } else { name(o) }),
                            };
                            let says = match x { loans::Excess::From(_) => "from(…)", loans::Excess::Later(_) => "result_from(…)", loans::Excess::Retains(..) => "retains(…, in: …)" };
                            return self.err(s, "NX-E1320", format!("aquí se pide una función que no se quede con nada, y de esta, {what}")).help2(&format!("si es tuya la función que la recibe, dilo en su cota: `Call(…) -> … {says}`"));
                        }
                        if let Some((ps, r, Calls::Once)) = self.c.callable(t) && *calls != Calls::Once && ps == *params && self.c.gives(r, *ret) {
                            let d = self.diag(s, "NX-E1113", format!("esta closure se entrega al llamarla, y aquí se pide `{}`: una que se pueda llamar más veces", calls.name()));
                            return Err(if matches!(self.c.types.get(r), Ty::Future(..)) { d.help("pasa una función con nombre, `async fn Trabajo(…)`, o una closure normal que la llame: `fn [copy x](y: view T) { return Trabajo(x, y); }`") } else { d.help("captura con `copy` y no entregues lo capturado con `move`; o, si es tuya la función que la recibe, pide `CallOnce`") });
                        }
                        if let Ty::Closure(k) = *self.c.types.get(t) && *calls == Calls::Many && self.c.closures[k].calls == Calls::Edit {
                            return self.err(s, "NX-E0102", "esta closure cambia lo que capturó, y aquí hace falta una que solo lo lea").help2("para ir cambiando algo, recorre la lista con `for x in xs { … }`");
                        }
                        if let Some((_, r, _)) = self.c.callable(t) && let (Ty::Future(x, true, _), Ty::Future(y, false, _)) = (self.c.types.get(r), self.c.types.get(*ret)) && x == y {
                            return self.err(s, "NX-E1205", "el trabajo `async` que da esta función usa lo que se le presta, y aquí se pide uno que no dependa de nadie").help2("haz que reciba con `move` lo que usa el trabajo, y así es suyo");
                        }
                        let p: Vec<_> = params.iter().map(|(m, t)| format!("{} {}", mode_name(*m), self.n(*t))).collect();
                        return self.err(s, "NX-E0102", format!("se esperaba una función `({}) -> {}` y hay `{}`", p.join(", "), self.n(*ret), self.n(t)));
                    }
                }
        Ok(())
    }

    /// `overlap`, sabiendo que en `Slice.EditTwo` dos índices escritos con otro nombre son otro sitio.
    fn clash(&self, p: &Place, q: &Place) -> bool {
        let index = |x: &Place| if let [Proj::Index(Opnd::Local(i))] = x.proj.as_slice() { Some(*i) } else { None };
        overlap(p, q) && !(self.apart && index(p).zip(index(q)).is_some_and(|(i, j)| i != j))
    }
    /// El mismo valor no puede ir a la vez con `edit` y de otra forma.
    fn conflicts(&mut self, args: &[IArg], modes: &[Mode], s: Span) -> Out<()> {
        let refs: Vec<_> = args.iter().zip(modes).filter_map(|(a, m)| if let IArg::Ref(p) = a { Some((self.lent.iter().find(|x| p.proj.is_empty() && x.0 == p.base).map_or(p, |x| &x.1), *m == Mode::Edit)) } else { self.seen(a).map(|x| (&x.1, *m == Mode::Edit)) }).collect();
        for (i, (p, x)) in refs.iter().enumerate() {
            for (q, y) in &refs[i + 1..] {
                if !(*x || *y) || !self.clash(p, q) { continue; }
                return self.err(s, "NX-E1105", format!("`{}` se pasa con `edit` y otra vez en la misma llamada", self.lname(p.base)));
            }
        }
        if self.loans.is_empty() || !refs.iter().any(|r| r.1) { return Ok(()); }
        // Una closure que se da en la misma llamada tampoco puede mirar lo que va con `edit`.
        let edited: Vec<Place> = refs.iter().filter(|r| r.1).map(|r| r.0.clone()).collect();
        let tys = self.arg_types(args);
        for (k, q, at) in &self.loans {
            let Some(p) = edited.iter().find(|p| overlap(p, q)) else { continue };
            if !tys.iter().any(|t| self.c.carries(*t, *k)) { continue; }
            return self.err(*at, "NX-E1105", format!("`{}` no se puede leer aquí: la llamada lo está modificando", self.lname(p.base))).help2(&format!("guarda antes lo que necesites: `let copia = {};`", self.lname(p.base)));
        }
        Ok(())
    }
}

/// ¿Pueden tocarse? Dos campos distintos del mismo valor no.
fn overlap(p: &Place, q: &Place) -> bool {
    p.base == q.base && !p.proj.iter().zip(&q.proj).any(|(a, b)| matches!((a, b), (Proj::Field(x), Proj::Field(y)) if x != y))
}

/// `x.Row(i)`: si resulta ser de una tabla, es un sitio.
fn row_call<'a>(f: &'a Expr, args: &[Arg]) -> Option<(&'a Expr, &'a Ident)> {
    match (&f.kind, args) { (ExprKind::Field(b, n), [Arg { label: None, .. }]) if n.name == "Row" => Some((b, n)), _ => None }
}

fn expr_type(e: &Expr) -> Type {
    fn go(e: &Expr, out: &mut Vec<Ident>) {
        match &e.kind { ExprKind::Name(n) => out.push(Ident { name: n.clone(), span: e.span }), ExprKind::Field(b, n) => { go(b, out); out.push(n.clone()); } _ => {} }
    }
    let mut p = vec![];
    go(e, &mut p);
    Type { kind: TypeKind::Path(p, vec![]), span: e.span }
}

/// Lugar del operador en `Lang::ops`.
fn op_index(op: BinOp) -> usize { match op { BinOp::Add => 0, BinOp::Sub => 1, BinOp::Mul => 2, BinOp::Div => 3, _ => 4 } }
fn sign(op: BinOp) -> &'static str { ["+", "-", "*", "/", "%"][op_index(op)] }

fn bin(op: BinOp) -> Bin {
    match op {
        BinOp::Add => Bin::Add, BinOp::Sub => Bin::Sub, BinOp::Mul => Bin::Mul, BinOp::Div => Bin::Div, BinOp::Rem => Bin::Rem,
        BinOp::Lt => Bin::Lt, BinOp::Le => Bin::Le, BinOp::Gt => Bin::Gt, BinOp::Ge => Bin::Ge, BinOp::Eq => Bin::Eq, BinOp::Ne => Bin::Ne,
        BinOp::And | BinOp::Or => unreachable!(),
    }
}
pub fn by_ref(t: &Types, m: Mode, ty: T) -> bool { !t.is_slice(ty) && (m == Mode::Edit || (m == Mode::View && !t.scalar(ty))) }

trait Help2<X> { fn help2(self, h: &str) -> Out<X>; }
impl<X> Help2<X> for Out<X> { fn help2(self, h: &str) -> Out<X> { self.map_err(|d| d.help(h)) } }

pub const INTRINSICS: &[&str] = &[
    "Print", "AssertEq", "Drop", "Fail", "Len", "Push", "Pop", "Next", "HashOf", "Replace", "Swap",
    "MockOpen", "MockBlockingOpen", "Inspect",
];
