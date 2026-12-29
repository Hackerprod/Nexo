//! De quién es cada préstamo: qué valores guardan un puntero a algo que no es suyo, dentro de lo que sea, y que
//! ninguno dure más que lo que mira (F0-D13 §6, F0-D11 §7). Trabaja sobre la IR ya escrita, como `own.rs`: cada
//! local lleva la lista de lo que tiene prestado, y cada instrucción la pasa al valor que hace. Así vale igual un
//! struct, una lista, una rama o un bucle. `lower.rs` mira además lo que dura una sentencia.
use crate::ast::{Mode, Span};
use crate::check::{Checker, RBound};
use crate::diag::{Diag, R};
use crate::ir::*;
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Uno de los que recibe una función: su número. En una closure, el 0 es ella misma. `deep`: se presta también el
/// valor, y no solo lo que él tenía prestado.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Origin { pub who: u32, pub deep: bool }
impl Origin { fn covers(&self, o: &Origin) -> bool { self.who == o.who && (self.deep || !o.deep) } }

/// De quién son los préstamos que salen de una llamada. `None`: su firma no lo dice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Flow {
    /// Los que lleva el resultado.
    pub from: Option<Vec<Origin>>,
    /// Los que lleva lo que da un trabajo `async` al acabar.
    pub later: Option<Vec<Origin>>,
    /// Quién se queda con los de quién.
    pub retains: Vec<(Origin, u32)>,
}
/// Lo que una función hace y su firma no dice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Excess { From(u32), Later(u32), Retains(u32, u32) }
impl Flow {
    /// Lo primero que esta hace de más para quien solo espera `want`.
    pub fn excess(&self, want: &Flow) -> Option<Excess> {
        let over = |a: &Option<Vec<Origin>>, b: &Option<Vec<Origin>>| a.iter().flatten().find(|o| !b.iter().flatten().any(|p| p.covers(o))).map(|o| o.who);
        over(&self.from, &want.from).map(Excess::From).or_else(|| over(&self.later, &want.later).map(Excess::Later))
            .or_else(|| self.retains.iter().find(|(o, d)| !want.retains.iter().any(|(p, e)| p.covers(o) && e == d)).map(|(o, d)| Excess::Retains(o.who, *d)))
    }
    /// Los números de los parámetros, corridos.
    pub fn moved(&self, f: impl Fn(u32) -> u32) -> Flow {
        let one = |o: &Origin| Origin { who: f(o.who), ..*o };
        let all = |v: &Option<Vec<Origin>>| v.as_ref().map(|v| { let mut v: Vec<_> = v.iter().map(one).collect(); v.sort_unstable(); v.dedup(); v });
        Flow { from: all(&self.from), later: all(&self.later), retains: self.retains.iter().map(|(o, d)| (one(o), f(*d))).collect() }
    }
}

/// Cómo recibe cada argumento quien se llama, y qué hace con lo que tienen prestado.
#[derive(Clone, Debug, Default)]
pub struct Sent {
    pub modes: Vec<Mode>,
    pub flow: Flow,
    /// Un trabajo `async`: las regiones de lo que se lleva. `None`: una que no se abrió aquí.
    pub regions: Vec<Option<L>>,
}

/// Lo que dice la firma del cuerpo que se mira.
#[derive(Clone, Debug, Default)]
pub struct Said {
    /// Lo que cree quien la llama: una pública que no dice nada, no da nada prestado.
    pub flow: Flow,
    /// Lo que tiene escrito.
    pub written: Flow,
    pub names: Vec<String>,
    /// La que copia un `@storage`.
    pub copies: bool,
    /// Dónde está escrita.
    pub at: Span,
}

/// Lo que sabe quien escribió la IR y ella no dice.
#[derive(Default)]
pub struct Facts {
    /// Por instrucción: a quién llama.
    pub sent: HashMap<usize, Sent>,
    /// Desde dónde y hasta dónde existe cada local.
    pub lives: Vec<(u32, u32)>,
    /// Lo que se escribió detrás de cada `return` y de cada valor que se guarda.
    pub said_at: HashMap<usize, Span>,
    /// Dónde se nombra cada variable.
    pub names: Vec<(L, Span)>,
    /// En una closure: qué capturas son solo para mirar lo de fuera.
    pub looks: Vec<bool>,
    /// Y cuáles, para cambiarlo.
    pub edits: Vec<bool>,
    /// Los que tienen una constante, que dura siempre.
    pub fixed: HashSet<L>,
    /// Las vistas que son para cambiar lo que miran.
    pub cuts: HashSet<L>,
    /// Las que solo sirven para copiar lo que miran a otra lista en la instrucción siguiente: no prestan nada.
    pub passing: HashSet<L>,
    /// Los parámetros que son una vista para cambiar lo que mira.
    pub cutters: HashSet<L>,
    /// Es un generador.
    pub gen_fn: bool,
    /// Sus tipos no se saben todavía.
    pub open: bool,
    pub said: Option<Said>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum What {
    /// Un sitio de esta función, o de quien la llama si cuelga de un parámetro.
    Place(L, Vec<Option<u32>>),
    /// Lo que ya tenía prestado un parámetro al entrar.
    Of(L),
    /// Los elementos que se cambian por una vista recibida con `edit`. De quién son lo dice `Of`.
    Through(L),
    /// Una región que no se abrió en esta función.
    Region,
}
/// `later`: lo que tendrá prestado el resultado de un trabajo, cuando acabe.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Loan { what: What, excl: bool, later: bool }

type Set = BTreeSet<u32>;
type Spot = (L, Vec<Option<u32>>);
fn touches(a: &[Option<u32>], b: &[Option<u32>]) -> bool { !a.iter().zip(b).any(|(x, y)| matches!((x, y), (Some(x), Some(y)) if x != y)) }

impl Checker {
    /// ¿Puede llevar un valor de este tipo algo prestado? `open`: también un `T` que no dice que no.
    pub fn lends(&mut self, t: T, open: bool) -> bool {
        let r = self.lends_in(t, open, &mut HashSet::new(), &mut false);
        self.lends.insert((t, open), r);
        r
    }
    /// `cut`: la respuesta depende de un tipo que se está mirando más arriba, y todavía no se puede apuntar.
    fn lends_in(&mut self, t: T, open: bool, seen: &mut HashSet<T>, cut: &mut bool) -> bool {
        if let Some(x) = self.lends.get(&(t, open)) { return *x; }
        if !seen.insert(t) { *cut = true; return false; }
        let mut mine = false;
        let r = self.lends_part(t, open, seen, &mut mine);
        if r || !mine { self.lends.insert((t, open), r); }
        *cut |= mine;
        r
    }
    fn lends_part(&mut self, t: T, open: bool, seen: &mut HashSet<T>, cut: &mut bool) -> bool {
        match self.types.get(t).clone() {
            Ty::Closure(i) => self.closures[i].caps.clone().iter().any(|(_, m, t)| *m == CapMode::Ref || self.lends_in(*t, open, seen, cut)),
            Ty::Future(_, true, _) => true,
            Ty::Adt(..) if self.is_slice(t) => true,
            Ty::List(e) | Ty::Future(e, ..) | Ty::Held(e) => self.lends_in(e, open, seen, cut),
            Ty::Adt(a, args) if self.types.too_deep(t) || self.special.has(a) || [self.special.shared, self.special.common, self.special.loose].contains(&Some(a)) => args.iter().any(|x| self.lends_in(*x, open, seen, cut)),
            Ty::Adt(a, args) => (0..self.adts[a].parts.len()).any(|v| self.parts(a, &args, v).into_iter().any(|p| self.lends_in(p, open, seen, cut))),
            // Una vista se copia, se muestra y se compara: esas cotas no dicen nada.
            Ty::Param(o, i) => open && self.owners[o as usize].kinds[i as usize].is_none() && !self.owners[o as usize].bounds[i as usize].iter().any(|b| match b {
                RBound::Trait(t, ..) => *t == self.lang.suspend || [self.special.region, self.special.layout].contains(&Some(*t)),
                RBound::Call { .. } | RBound::Cap(_) => false,
            }),
            // El que elija cada tipo puede ser una vista.
            Ty::Assoc { .. } => open,
            _ => false,
        }
    }
    /// ¿Hay algo prestado dentro de un `Mutex`? Cualquiera puede tener otra puerta a él.
    pub fn locks_loan(&mut self, t: T, seen: &mut HashSet<T>) -> bool {
        if self.special.common.is_none() || !seen.insert(t) { return false; }
        match self.types.get(t).clone() {
            Ty::Adt(a, x) if Some(a) == self.special.common => self.lends(x[0], false),
            Ty::List(e) => self.locks_loan(e, seen),
            Ty::Adt(a, args) => !self.types.too_deep(t) && (0..self.adts[a].parts.len()).any(|v| self.parts(a, &args, v).into_iter().any(|p| self.locks_loan(p, seen))),
            _ => false,
        }
    }
    /// ¿Lleva una closure a la vista, sin contar lo que guarde un trabajo?
    fn closure_in(&self, t: T) -> bool {
        match self.types.get(t) { Ty::Closure(_) => true, Ty::List(e) => self.closure_in(*e), Ty::Adt(_, a) => a.iter().any(|x| self.closure_in(*x)), _ => false }
    }
    fn future_in(&self, t: T) -> bool {
        match self.types.get(t) { Ty::Future(..) => true, Ty::List(e) => self.future_in(*e), Ty::Adt(_, a) => a.iter().any(|x| self.future_in(*x)), _ => false }
    }
    /// Soltarlo ejecuta código que puede mirar lo prestado.
    fn runs_at_end(&mut self, t: T, seen: &mut HashSet<T>) -> bool {
        if !seen.insert(t) { return false; }
        match self.types.get(t).clone() {
            Ty::Future(..) | Ty::Gen(..) | Ty::Dyn(_) => true,
            Ty::List(e) | Ty::Held(e) => self.runs_at_end(e, seen),
            Ty::Closure(i) => self.closures[i].caps.clone().into_iter().any(|(_, m, t)| m == CapMode::Own && self.runs_at_end(t, seen)),
            Ty::Adt(..) if self.closes(t) => true,
            Ty::Adt(a, args) => !self.types.too_deep(t) && (0..self.adts[a].parts.len()).any(|v| self.parts(a, &args, v).into_iter().any(|p| self.runs_at_end(p, seen))),
            _ => false,
        }
    }
    /// Lo que se queda un trabajo `async` de lo que recibe: lo prestado, y lo que ya tenía algo prestado.
    pub fn kept(&mut self, ps: &[(Mode, T)], open: bool) -> Vec<Origin> {
        (0..ps.len()).filter(|i| crate::lower::by_ref(&self.types, ps[*i].0, ps[*i].1) || self.lends(ps[*i].1, open)).map(|i| Origin { who: i as u32, deep: true }).collect()
    }
    /// Lo que hace con los préstamos una función con nombre, para quien la llama.
    pub fn fn_flow(&mut self, f: usize) -> Flow {
        let (sig, d, o) = (self.fns[f].sig.clone(), self.fns[f].decl.clone(), self.fns[f].owner);
        // Una copia se hace sin escribirla: solo puede llevar lo que ya tenía prestado el original.
        if self.copies(f) { return Flow { from: Some(vec![Origin { who: 0, deep: false }]), ..Flow::default() }; }
        let mut flow = sig.flow.clone();
        let all: Vec<_> = (0..sig.params.len() as u32).map(|who| Origin { who, deep: true }).collect();
        let strict = self.strict(f);
        // Lo que da un método de un trait puede llevar lo que ya tenían prestado los que recibe, si su tipo no es fijo: lo que
        // produce un iterador, por ejemplo. Para prestar lo de dentro de uno de ellos hace falta decirlo. Un bloque se da vacío: si
        // el asignador guarda los que le devuelven con lo que miraban, también lo dice.
        if strict && self.of_trait(f).is_some_and(|t| { let r = self.fns[t].sig.ret; self.lends(r, true) && !self.lends(r, false) && !self.block_in(r) }) {
            let held: Vec<_> = all.iter().map(|o| Origin { deep: false, ..*o }).collect();
            if flow.from.is_none() && !d.is_async { flow.from = Some(held.clone()); }
            if flow.later.is_none() { flow.later = Some(held); }
        }
        if d.is_async {
            // Su marco guarda siempre todo lo que recibe.
            let ps: Vec<_> = sig.params.iter().map(|p| (p.mode, p.ty)).collect();
            flow.from = Some(self.kept(&ps, true));
            if flow.later.is_none() && !strict { flow.later = Some(all); }
        } else if flow.from.is_none() && !strict { (flow.from, flow.later) = (Some(all.clone()), Some(all)); }
        if !self.lends(sig.ret, true) { flow.later = None; if !d.is_async { flow.from = None; } }
        // De un `T` sale lo que otro ya tenía prestado: nadie puede hacer uno nuevo con un puntero dentro.
        let bounds = self.owners[o as usize].bounds.clone();
        if bounds.iter().flatten().any(|b| match b {
            RBound::Call { flow, .. } => *flow != Flow::default(),
            RBound::Trait(t, ..) => self.traits[*t].methods.values().any(|m| self.fns[*m].sig.flow != Flow::default()),
            RBound::Cap(_) => false,
        }) { return flow; }
        if !self.lends(sig.ret, false) {
            if !d.is_async { for o in flow.from.iter_mut().flatten() { o.deep = false; } }
            for o in flow.later.iter_mut().flatten() { o.deep = false; }
        }
        for (o, to) in &mut flow.retains { if !self.lends(sig.params[*to as usize].ty, false) { o.deep = false; } }
        flow
    }
    /// ¿Es la que copia un `@storage`?
    pub fn copies(&self, f: usize) -> bool { self.adts.iter().any(|a| a.storage.is_some_and(|x| x.copy == f)) }
    fn block_in(&self, t: T) -> bool { self.raw_of(t).is_some() || matches!(self.types.get(t), Ty::Adt(_, x) if x.iter().any(|t| self.block_in(*t))) }
    /// El método del trait que es, o al que da cuerpo.
    fn of_trait(&self, f: usize) -> Option<usize> {
        if self.trait_of(f).is_some() { return Some(f); }
        let tr = self.methods[self.block_of(f)?].tr.as_ref()?;
        self.traits[tr.0].methods.get(&self.fns[f].decl.name.name).copied()
    }
    /// ¿Se fía alguien de su firma sin ver el cuerpo? Es pública, o un trait dice cómo es.
    pub fn strict(&self, f: usize) -> bool {
        let d = &self.fns[f].decl;
        d.public.shared() || d.external.is_some() || self.trait_of(f).is_some() || self.block_of(f).is_some_and(|b| self.methods[b].tr.is_some())
    }
}

struct Pass<'a> {
    c: &'a mut Checker,
    f: &'a Func,
    x: &'a Facts,
    /// A dónde apunta cada puntero de dentro de la función.
    alias: HashMap<L, Spot>,
    /// Los que apuntan a algo montado aparte: un `dyn` prestado, una fila repartida en columnas.
    built: HashSet<L>,
    /// Los que apuntan a algo de dentro de un `Mutex`.
    apart: HashSet<L>,
    /// Los que miran una lista constante, que no acaba.
    lasting: HashSet<L>,
    loans: Vec<Loan>,
    known: HashMap<Loan, u32>,
    /// ¿Puede tener algo prestado?
    holds: Vec<bool>,
    /// Desde qué instrucción y hasta cuál existe cada local.
    lives: Vec<(u32, u32)>,
    /// Por instrucción, los locales que aún se usarán al llegar a ella.
    live: Vec<HashSet<L>>,
    /// Dónde se quedó cada parámetro con algo.
    gained: HashMap<(L, u32), usize>,
    /// Un parámetro que guarda algo suyo en lo que él mismo tiene prestado para cambiarlo.
    selfish: HashSet<(L, u32)>,
    bad: Option<(usize, Box<Diag>)>,
    telling: bool,
    out: Flow,
}
type State = BTreeMap<L, Set>;

/// Comprueba el cuerpo y dice qué hace con los préstamos que recibe.
pub fn check(c: &mut Checker, f: &Func, x: &Facts) -> R<Flow> {
    let mut p = Pass { c, f, x, alias: HashMap::new(), built: HashSet::new(), apart: HashSet::new(), lasting: HashSet::new(), loans: vec![], known: HashMap::new(), holds: vec![], lives: vec![], live: vec![], gained: HashMap::new(), selfish: HashSet::new(), bad: None, telling: false, out: Flow { from: Some(vec![]), later: Some(vec![]), retains: vec![] } };
    for l in &f.locals { let h = p.c.lends(l.ty, x.open); p.holds.push(h); }
    p.signature()?;
    if !p.holds.contains(&true) { return Ok(p.out); }
    // Un temporal puede seguir en uso después de la sentencia que lo hizo: el que cuenta una vuelta, el valor de una rama.
    p.lives = x.lives.clone();
    for (pc, i) in f.code.iter().enumerate() {
        let mut long = |l: L| if let Some(v) = p.lives.get_mut(l as usize) { v.1 = v.1.max(pc as u32 + 1); };
        i.places(&mut |q, _| long(q.base));
        if let Some(l) = i.dst() { long(l); }
    }
    p.run()
}

impl Pass<'_> {
    fn run(mut self) -> R<Flow> {
        let code = &self.f.code;
        // Quien se queda con algo por una llamada también cuenta, sea del tipo que sea.
        for i in code { if let Inst::Ref(l, p) | Inst::Peek(l, p) | Inst::Wrap(l, _, p) = i { let s = self.spot(p); self.alias.entry(*l).or_insert(s); if self.shared_way(p) { self.apart.insert(*l); } } else if let Inst::Gather(l, v) = i && let Some(p) = v.first() { let s = self.spot(p); self.alias.entry(*l).or_insert(s); } }
        self.built = code.iter().filter_map(|i| if let Inst::Wrap(l, ..) | Inst::Gather(l, _) = i { Some(*l) } else { None }).collect();
        self.lasting = code.iter().filter_map(|i| if let Inst::Static(l, _) = i { Some(*l) } else { None }).collect();
        for (at, s) in &self.x.sent {
            for (_, to) in &s.flow.retains { if let Some(Arg::Ref(p)) = args_of(&code[*at]).get(*to as usize) && self.keeps(p) { let b = self.spot(p).0; self.holds[b as usize] = true; } }
        }
        let starts = leaders(code);
        self.alive(&starts);
        let mut first = State::new();
        for l in 0..self.f.params {
            if !self.holds[l as usize] || self.alias.contains_key(&l) { continue; }
            let mut s = Set::from([self.loan(What::Of(l), false, false)]);
            if self.c.future_in(self.f.locals[l as usize].ty) { s.insert(self.loan(What::Of(l), false, true)); }
            first.insert(l, s);
        }
        let mut at: HashMap<u32, State> = HashMap::from([(0, first)]);
        let mut work = BTreeSet::from([0u32]);
        while let Some(b) = work.pop_first() {
            let s = at[&b].clone();
            for (to, s) in self.block(b, s, &starts) {
                let e = at.entry(to);
                let fresh = matches!(e, std::collections::hash_map::Entry::Vacant(_));
                let old = e.or_default();
                let mut more = fresh;
                for (l, set) in s { let o = old.entry(l).or_default(); let n = o.len(); o.extend(set); more |= o.len() != n; }
                if more { work.insert(to); }
            }
        }
        self.telling = true;
        let mut list: Vec<_> = at.into_iter().collect();
        list.sort_by_key(|x| x.0);
        for (b, s) in list { self.block(b, s, &starts); }
        if let Some((_, d)) = self.bad.take() { return Err(self.clause(d)); }
        Ok(self.out)
    }
    /// La cláusula que falta, entera: de todo lo que sale por cualquier `return`.
    fn clause(&self, d: Box<Diag>) -> Box<Diag> {
        let (true, Some(said)) = (d.help.is_none() && ["NX-E1310", "NX-E1320"].contains(&d.code), &self.x.said) else { return d };
        let mut all = vec![];
        for (word, out, has) in [("from", &self.out.from, &said.flow.from), ("result_from", &self.out.later, &said.flow.later)] {
            let mut l: Vec<u32> = out.iter().chain(has).flatten().map(|o| o.who).collect();
            l.sort_unstable();
            l.dedup();
            if word == "from" && self.f.task.is_some() || !out.iter().flatten().any(|o| !has.iter().flatten().any(|h| h.covers(o))) { continue; }
            all.push(format!("`{word}({})`", l.iter().map(|i| said.names[*i as usize].as_str()).collect::<Vec<_>>().join(", ")));
        }
        let or = if self.x.open && d.code == "NX-E1310" { "; o, si lo que devuelve nunca tiene nada prestado, pídelo en su tipo: `T: SuspendSafe`" } else { "" };
        d.help(format!("escribe {} detrás de lo que devuelve{or}", all.join(" y ")))
    }
    /// `from` de una función `async`: lo que recibe se queda en su marco, lo diga o no.
    fn signature(&mut self) -> R<()> {
        let Some(said) = &self.x.said else { return Ok(()) };
        let (Some(from), Some(_)) = (&said.written.from, self.f.task) else { return Ok(()) };
        for l in 0..self.f.params {
            if (self.f.locals[l as usize].is_ref || self.holds[l as usize]) && !from.iter().any(|o| o.who == l) {
                let n = &said.names[l as usize];
                return Err(self.diag(said.at, "NX-E1320", format!("`from` no nombra `{n}`, y un trabajo `async` guarda todo lo que recibe")).help(format!("añádelo, o quita `from`: en una función `async` se sabe sin escribirlo")));
            }
        }
        Ok(())
    }

    fn loan(&mut self, what: What, excl: bool, later: bool) -> u32 {
        let l = Loan { what, excl, later };
        if let Some(i) = self.known.get(&l) { return *i; }
        let i = self.loans.len() as u32;
        self.loans.push(l.clone());
        self.known.insert(l, i);
        i
    }
    /// El sitio de verdad, sin punteros por medio.
    fn spot(&self, p: &Place) -> Spot {
        let (b, mut path) = self.alias.get(&p.base).cloned().unwrap_or((p.base, vec![]));
        path.extend(p.proj.iter().map(|x| match x { Proj::Field(i) => Some(*i), _ => None }));
        (b, path)
    }
    fn ty(&self, l: L) -> T { self.f.locals[l as usize].ty }
    fn named(&self, l: L) -> bool { l < self.f.params || self.f.locals[l as usize].name.is_some() }
    /// ¿Es de quien llama?
    fn outside(&self, l: L) -> bool { l < self.f.params && self.f.locals[l as usize].is_ref }
    /// ¿Existe el local al llegar a esa instrucción?
    fn exists(&self, l: L, at: u32) -> bool { if l < self.f.params { return true; } let (a, b) = self.lives.get(l as usize).copied().unwrap_or((0, u32::MAX)); a < at && at < b }

    /// Qué locales se vuelven a usar desde cada instrucción.
    fn alive(&mut self, starts: &BTreeSet<u32>) {
        let n = self.f.code.len();
        self.live = vec![HashSet::new(); n + 1];
        let task = self.f.task.map(|t| t.result);
        let uses: Vec<(Vec<L>, Option<L>)> = self.f.code.iter().map(|i| {
            let mut u = vec![];
            let whole = |p: &Place| p.proj.is_empty() && !self.alias.contains_key(&p.base);
            i.places(&mut |p, write| if !(write && whole(p)) { u.push(self.alias.get(&p.base).map_or(p.base, |a| a.0)); });
            if let (Inst::Ret(_), Some(t)) = (i, task) { u.push(t); }
            let gone = match i { Inst::Drop(p) | Inst::Take(_, p) | Inst::Raw(_, RawOp::Release, Some(p), _) if whole(p) => Some(p.base), _ => None };
            (u, i.dst().filter(|l| !self.alias.contains_key(l)).or(gone))
        }).collect();
        let mut at_end: Vec<bool> = vec![];
        for i in &self.f.code { let t = if let Inst::Drop(p) = i { Some(self.c.place_ty(&self.f.locals, p)) } else { None }; at_end.push(t.is_some_and(|t| self.c.runs_at_end(t, &mut HashSet::new()))); }
        let list: Vec<u32> = starts.iter().copied().collect();
        loop {
            let mut changed = false;
            for (k, &b) in list.iter().enumerate().rev() {
                let end = list.get(k + 1).copied().unwrap_or(n as u32);
                let mut s: HashSet<L> = HashSet::new();
                for to in next(&self.f.code, end - 1) { s.extend(&self.live[to as usize]); }
                for pc in (b..end).rev() {
                    let (u, gone) = &uses[pc as usize];
                    if let Some(g) = gone { s.remove(g); }
                    s.extend(u.iter().filter(|l| self.holds[**l as usize]));
                    if at_end[pc as usize] && let Inst::Drop(p) = &self.f.code[pc as usize] { let l = self.spot(p).0; if self.holds[l as usize] { s.insert(l); } }
                    if s.len() != self.live[pc as usize].len() { changed = true; self.live[pc as usize] = s.clone(); }
                }
            }
            if !changed { return; }
        }
    }

    // ---- Recorrido ----

    /// Pasa por las instrucciones de un bloque, y da con qué se llega a los siguientes.
    fn block(&mut self, start: u32, mut s: State, starts: &BTreeSet<u32>) -> Vec<(u32, State)> {
        let mut pc = start;
        loop {
            self.step(pc as usize, &mut s);
            let to = next(&self.f.code, pc);
            match self.f.code[pc as usize] {
                Inst::Jump(_) | Inst::Br(..) | Inst::Ret(_) | Inst::Fault(_) => return to.into_iter().map(|t| { let mut s = s.clone(); self.leave(pc, t, &mut s); (t, s) }).collect(),
                _ => {}
            }
            if to.is_empty() { return vec![]; }
            self.leave(pc, pc + 1, &mut s);
            pc += 1;
            if starts.contains(&pc) { return vec![(pc, s)]; }
        }
    }
    /// De una instrucción a otra: lo que deja de existir no puede seguir prestado.
    fn leave(&mut self, from: u32, to: u32, s: &mut State) {
        // El sitio existe para la instrucción de la que se viene, aunque lo estrene ella.
        let ends = |p: &Self, l: L| (!p.alias.contains_key(&l) || p.built.contains(&l)) && !p.exists(l, to) && (p.exists(l, from) || p.lives.get(l as usize).is_some_and(|x| x.0 == from));
        // Lo que no tiene nombre puede pasar de una sentencia a otra: es el valor de una rama.
        let gone: Vec<L> = s.keys().copied().filter(|l| self.named(*l) && ends(self, *l)).collect();
        for l in gone { s.remove(&l); }
        let holders: Vec<L> = s.keys().copied().collect();
        for h in holders {
            let over: Vec<u32> = s[&h].iter().copied().filter(|k| matches!(self.loans[*k as usize].what, What::Place(b, _) if ends(self, b))).collect();
            if over.is_empty() { continue; }
            if self.named(h) || self.live[to as usize].contains(&h) { let k = over[0]; self.escape(from as usize, h, k); }
            let set = s.get_mut(&h).unwrap();
            for k in over { set.remove(&k); }
        }
    }
    fn of(&self, s: &State, l: L) -> Set { s.get(&l).cloned().unwrap_or_default() }
    /// Lo que tiene prestado lo que hay en un sitio.
    fn inside(&mut self, s: &State, p: &Place) -> Set {
        let b = self.spot(p).0;
        if !s.contains_key(&b) { return Set::new(); }
        // Lo que hay en un `Mutex` no es de nadie de aquí.
        if self.shared_way(p) { return Set::new(); }
        let t = self.c.place_ty(&self.f.locals, p);
        // Un trabajo de la biblioteca de tareas no dice en su tipo que tenga algo.
        if self.c.lends(t, self.x.open) || self.c.future_in(t) || self.c.is_dyn(t) { self.of(s, b) } else { Set::new() }
    }
    /// Lo que tiene prestado `l`, hecho con lo que hay en un sitio. Si es una vista por la que se puede cambiar algo, mientras
    /// exista `l` nadie lo cambia por la otra.
    fn seen(&mut self, s: &State, l: L, p: &Place) -> Set {
        let mut v = self.inside(s, p);
        if !self.c.is_slice(self.ty(l)) { return v; }
        let (b, mut path) = self.spot(p);
        let excl = self.x.cuts.contains(&l);
        // La que solo lee no da para cambiar nada, venga de donde venga: de lo que mira, eso es lo que tiene prestado.
        if !excl && let Some(e) = self.c.items(self.ty(l)) && !self.c.lends(e, self.x.open) {
            v = v.into_iter().map(|k| { let k = self.loans[k as usize].clone(); self.loan(k.what, false, k.later) }).collect();
        }
        if path.is_empty() && self.x.cutters.contains(&b) { v.insert(self.loan(What::Through(b), excl, false)); }
        else if b == 0 && matches!(path[..], [Some(k)] if self.x.edits.get(k as usize) == Some(&true)) { path.push(None); v.insert(self.loan(What::Place(b, path), excl, false)); }
        v
    }
    fn shared_way(&mut self, p: &Place) -> bool {
        if self.apart.contains(&p.base) { return true; }
        let mut t = self.f.locals[p.base as usize].ty;
        if matches!(self.c.types.get(t), Ty::Held(_)) { return true; }
        for x in &p.proj { if matches!(self.c.types.get(t), Ty::Adt(a, _) if Some(*a) == self.c.special.common) { return true; } t = self.c.inside_ty(t, x); }
        false
    }
    /// Lo de un operando. Lo que no tiene nombre se entrega.
    fn given(&mut self, s: &mut State, o: &Opnd) -> Set {
        let Opnd::Local(l) = o else { return Set::new() };
        if let Some((b, _)) = self.alias.get(l) { return self.of(s, *b); }
        if self.named(*l) { self.of(s, *l) } else { s.remove(l).unwrap_or_default() }
    }
    fn set(&mut self, s: &mut State, l: L, new: Set) {
        if new.is_empty() || !self.holds[l as usize] { s.remove(&l); } else { s.insert(l, new); }
    }
    /// ¿Puede quedarse con algo prestado lo que hay ahí? Un grupo de tareas se queda con las suyas.
    fn keeps(&mut self, p: &Place) -> bool {
        let t = self.c.place_ty(&self.f.locals, p);
        self.c.lends(t, self.x.open) || self.is_group(t)
    }
    fn is_group(&self, t: T) -> bool { matches!(self.c.types.get(t), Ty::Adt(a, _) if Some(*a) == self.c.special.group) }
    /// `l` se queda además con esto. `through`: también lo que `l` puede cambiar.
    fn gain(&mut self, s: &mut State, l: L, more: &Set, pc: usize, through: bool) {
        if more.is_empty() { return; }
        let (root, mut todo, mut seen) = (l, vec![l], HashSet::new());
        while let Some(l) = todo.pop() {
            // En una lista de números no cabe nada prestado, la cambie quien la cambie.
            if !seen.insert(l) || l != root && !self.holds[l as usize] { continue; }
            if through { todo.extend(self.of(s, l).iter().filter_map(|k| match &self.loans[*k as usize] { Loan { what: What::Place(b, _), excl: true, .. } => Some(*b), _ => None })); }
            for k in more {
                // A sí mismo no se tiene prestado.
                if matches!(&self.loans[*k as usize].what, What::Place(b, _) if *b == l && !self.outside(l)) { continue; }
                // Lo suyo ya lo tenía; pero lo que presta para cambiarlo no.
                if through && matches!(self.loans[*k as usize].what, What::Of(b) | What::Place(b, _) if b == l) { self.selfish.insert((l, *k)); }
                self.gained.entry((l, *k)).or_insert(pc);
                s.entry(l).or_default().insert(*k);
            }
        }
    }
    /// Lo que se lleva prestado quien recibe el argumento `a`.
    fn taken(&mut self, s: &mut State, a: &Arg, mode: Mode, deep: bool) -> Set {
        match a {
            Arg::Val(o) => { let Opnd::Local(l) = o else { return Set::new() }; self.of(s, *l) }
            Arg::Ref(p) if self.x.fixed.contains(&p.base) || self.lasting.contains(&self.spot(p).0) => Set::new(),
            Arg::Ref(p) => {
                let mut out = self.inside(s, p);
                // Lo que se montó para esta llamada también tiene que seguir ahí.
                if deep && self.built.contains(&p.base) { out.insert(self.loan(What::Place(p.base, vec![]), false, false)); }
                if deep {
                    let (b, path) = self.spot(p);
                    // Lo que una closure captura solo para mirarlo lo puede volver a prestar.
                    if b == 0 && mode != Mode::Edit && let Some(Some(k)) = path.first() && self.x.looks.get(*k as usize) == Some(&true) { out.insert(self.loan(What::Of(0), false, false)); }
                    else { out.insert(self.loan(What::Place(b, path), mode == Mode::Edit, false)); }
                }
                out
            }
        }
    }
    /// Una closure que guarda algo en una variable de fuera: lo suyo pasa a ser de esa variable.
    fn lends_out(&mut self, b: L, path: &[Option<u32>], v: &Set) {
        if b != 0 || !matches!(path.first(), Some(Some(k)) if self.x.edits.get(*k as usize) == Some(&true)) { return; }
        for k in v { if matches!(self.loans[*k as usize].what, What::Of(0) | What::Place(0, _)) { self.selfish.insert((0, *k)); } }
    }
    fn as_later(&mut self, set: &Set, later: bool) -> Set {
        set.iter().map(|k| { let l = self.loans[*k as usize].clone(); self.loan(l.what, l.excl, later) }).collect()
    }

    fn step(&mut self, pc: usize, s: &mut State) {
        use Inst::*;
        let f = self.f;
        let i = &f.code[pc];
        self.touch(pc, s);
        let sent = self.x.sent.get(&pc).cloned().unwrap_or_default();
        let mode = |k: usize| sent.modes.get(k).copied().unwrap_or(Mode::View);
        match i {
            Ref(l, _) | Peek(l, _) | Wrap(l, ..) | Gather(l, _) if self.alias.contains_key(l) => {}
            Copy(l, p) => { let v = if self.x.passing.contains(l) { self.inside(s, p) } else if self.holds[*l as usize] { self.seen(s, *l, p) } else { Set::new() }; self.set(s, *l, v); }
            Lock(l, _) => { s.remove(l); }
            // Una vista de otra mira lo que miraba esa.
            Slice(l, p, ..) => {
                let mut v = if self.x.passing.contains(l) { self.inside(s, p) } else { self.seen(s, *l, p) };
                let t = self.c.place_ty(&self.f.locals, p);
                if !self.c.is_slice(t) && !self.x.passing.contains(l) && !self.x.fixed.contains(&p.base) && !self.lasting.contains(&self.spot(p).0) { let (b, path) = self.spot(p); v.insert(self.loan(What::Place(b, path), self.x.cuts.contains(l), false)); }
                self.set(s, *l, v);
            }
            Take(l, p) => {
                let v = self.inside(s, p);
                let (b, path) = self.spot(p);
                if path.is_empty() { s.remove(&b); }
                self.set(s, *l, v);
            }
            Drop(p) => { let (b, path) = self.spot(p); if path.is_empty() { s.remove(&b); } }
            Store(p, o) => {
                let v = self.given(s, o);
                let (b, path) = self.spot(p);
                self.lends_out(b, &path, &v);
                if path.is_empty() { for k in &v { self.gained.entry((b, *k)).or_insert(pc); } self.set(s, b, v); } else if self.holds[b as usize] { self.gain(s, b, &v, pc, false); }
            }
            Push(p, o) => { let v = self.given(s, o); let (b, path) = self.spot(p); self.lends_out(b, &path, &v); self.gain(s, b, &v, pc, false); }
            Extend(p, q) => { let (b, path) = self.spot(p); let mut each = q.clone(); each.proj.push(Proj::Index(Opnd::Const(crate::ir::Const::Int(0)))); let v = self.inside(s, &each); self.lends_out(b, &path, &v); self.gain(s, b, &v, pc, false); }
            Raw(_, RawOp::Init, Some(p), v) => { let v: Set = v.iter().flat_map(|o| self.given(s, o)).collect(); let (b, path) = self.spot(p); self.lends_out(b, &path, &v); self.gain(s, b, &v, pc, false); }
            Raw(l, RawOp::Take, Some(p), _) => { let v = self.inside(s, p); self.set(s, *l, v); }
            Raw(_, RawOp::Release, Some(p), _) => { let (b, path) = self.spot(p); if path.is_empty() { s.remove(&b); } }
            Raw(l, ..) => { s.remove(l); }
            MakeStruct(l, v) | MakeEnum(l, _, v) | MakeList(l, v) => { let all: Set = v.iter().flat_map(|o| self.given(s, o)).collect(); self.set(s, *l, all); }
            MakeClosure(l, a) => {
                let mut all = Set::new();
                for (k, a) in a.iter().enumerate() { all.extend(self.taken(s, a, mode(k), true)); }
                for a in a { if let Arg::Val(o) = a { self.given(s, o); } }
                self.set(s, *l, all);
            }
            Finish(l, p) => {
                let v: Set = self.inside(s, p).into_iter().filter(|k| self.loans[*k as usize].later).collect();
                let v = self.as_later(&v, false);
                let (b, path) = self.spot(p);
                if path.is_empty() { s.remove(&b); }
                self.set(s, *l, v);
            }
            Call(l, _, a) | CallExt(l, _, a) | CallC(l, _, a) | MakeFuture(l, _, a, _) | MakeGen(l, a) => {
                let mut all = Set::new();
                for o in sent.flow.from.iter().flatten() { if let Some(a) = a.get(o.who as usize) { all.extend(self.taken(s, a, mode(o.who as usize), o.deep)); } }
                let t = self.ty(*l);
                if matches!(i, MakeFuture(..)) {
                    all = self.as_later(&all, false);
                    for r in &sent.regions { let w = match r { Some(l) => What::Place(*l, vec![]), None => What::Region }; all.insert(self.loan(w, false, false)); }
                }
                if self.c.future_in(t) {
                    let mut later = Set::new();
                    for o in sent.flow.later.iter().flatten() { if let Some(a) = a.get(o.who as usize) { later.extend(self.taken(s, a, mode(o.who as usize), o.deep)); } }
                    all.extend(self.as_later(&later, true));
                }
                // La biblioteca de tareas recibe trabajos que no dicen en su tipo que tengan algo.
                let keeps: Vec<(u32, Set)> = sent.flow.retains.iter().filter_map(|(o, to)| Some((*to, a.get(o.who as usize).map(|a| self.taken(s, a, mode(o.who as usize), o.deep))?))).collect();
                for a in a { if let Arg::Val(o) = a { self.given(s, o); } }
                for (to, set) in keeps { if let Some(Arg::Ref(p)) = a.get(to as usize) && self.keeps(p) { let b = self.spot(p).0; self.gain(s, b, &set, pc, true); } }
                self.set(s, *l, all);
            }
            Ret(o) => self.end(pc, o, s),
            Yield(_) if f.task.is_some() || self.x.gen_fn => self.pause(pc, s),
            _ => {
                let mut all = Set::new();
                if let Some(l) = i.dst() {
                    if self.holds[l as usize] { let mut ps = vec![]; i.places(&mut |p, _| ps.push(p.clone())); for p in ps { all.extend(self.inside(s, &p)); } }
                    if !self.alias.contains_key(&l) { self.set(s, l, all); }
                }
                i.moves(&mut |l| if !self.named(l) && !self.alias.contains_key(&l) { s.remove(&l); });
            }
        }
    }

    // ---- Reglas ----

    /// Cada sitio que la instrucción lee o cambia: ¿lo tiene alguien?
    fn touch(&mut self, pc: usize, s: &State) {
        use Inst::*;
        if !self.telling || s.values().all(Set::is_empty) { return; }
        let i = &self.f.code[pc];
        let sent = self.x.sent.get(&pc);
        let mut list: Vec<(Place, bool)> = vec![];
        match i {
            // `Scatter` devuelve a su sitio lo que cambió quien lo tenía prestado.
            Wrap(l, ..) | Gather(l, _) => {
                // Se monta otra vez: quien tuviera la de antes se queda sin nada.
                let hit = s.iter().find_map(|(h, set)| (self.named(*h) || self.live[pc + 1].contains(h)).then(|| set.iter().find(|k| matches!(&self.loans[**k as usize].what, What::Place(b, _) if b == l))).flatten().map(|k| (*h, *k)));
                if let Some((h, k)) = hit { self.escape(pc, h, k); }
                return;
            }
            Ref(..) | Peek(..) | Scatter(..) => return,
            Raw(_, op, ..) if op.of_type() || matches!(op, RawOp::Empty | RawOp::Fence) => return,
            Slice(l, p, ..) | Copy(l, p) => list.push((p.clone(), self.x.cuts.contains(l))),
            Raw(_, op, Some(p), v) => {
                list.push((p.clone(), !matches!(op, RawOp::Capacity | RawOp::IsLive | RawOp::Filled | RawOp::Source | RawOp::Span | RawOp::AtomLoad | RawOp::AtomStore | RawOp::AtomCas | RawOp::AtomAdd | RawOp::AtomSub)));
                for o in v { if let Opnd::Local(l) = o { list.push((Place::local(*l), false)); } }
            }
            // Se suelta para poner otro valor en su sitio.
            Drop(p) if matches!(self.f.code.get(pc + 1), Some(Store(q, _)) if p == q) => list.push((p.clone(), true)),
            Drop(p) => {
                // Se suelta al acabar su bloque: importa solo si alguien lo va a mirar después.
                let (b, path) = self.spot(p);
                for (h, set) in s {
                    if *h == b || !self.live[pc + 1].contains(h) { continue; }
                    if let Some(k) = set.iter().find(|k| matches!(&self.loans[**k as usize].what, What::Place(l, q) if *l == b && touches(q, &path))) { self.escape(pc, *h, *k); return; }
                }
                return;
            }
            Call(_, _, a) | CallExt(_, _, a) | CallC(_, _, a) | MakeFuture(_, _, a, _) | MakeClosure(_, a) | MakeGen(_, a) => for (k, a) in a.iter().enumerate() {
                match a { Arg::Ref(p) => list.push((p.clone(), sent.and_then(|s| s.modes.get(k)) == Some(&Mode::Edit))), Arg::Val(Opnd::Local(l)) => list.push((Place::local(*l), false)), Arg::Val(_) => {} }
            },
            _ => {
                let mut n = 0;
                let first = matches!(i, Take(..) | Push(..) | Extend(..) | Pop(..) | Next(..) | Unique(..) | Poll(..) | Finish(..) | Room(..));
                i.places(&mut |p, w| { list.push((p.clone(), w || first && n == 0)); n += 1; });
            }
        }
        if let Some(l) = i.dst() && !self.alias.contains_key(&l) { list.push((Place::local(l), true)); }
        for (p, write) in list {
            let (b, path) = self.spot(&p);
            let mut holders: Vec<L> = s.keys().copied().collect();
            holders.sort_unstable();
            for h in holders {
                if h == b || !(self.named(h) || self.live[pc].contains(&h)) { continue; }
                let hit = s[&h].iter().any(|k| match &self.loans[*k as usize] { Loan { what: What::Place(l, q), excl, .. } => *l == b && (write || *excl) && touches(q, &path), Loan { what: What::Through(l), excl, .. } => *l == b && (write || *excl), _ => false });
                if !hit { continue; }
                let n = self.name(b);
                let at = self.at(pc, b);
                let who = self.f.locals[h as usize].name.clone();
                let what = if write { "no se puede modificar ni mover aquí" } else { "no se puede usar aquí" };
                let t = self.ty(h);
                let why = if self.c.closure_in(t) { "una closure lo tiene prestado" } else if self.c.future_in(t) { "lo usa un trabajo `async` que todavía no ha acabado" } else { "otro valor lo tiene prestado" };
                let d = self.diag(at, "NX-E1105", format!("`{n}` {what}: {why}"));
                self.tell(pc, match who { Some(w) if h >= self.f.params => d.help(format!("lo tiene mientras exista `{w}`: suéltala antes con `Drop({w});`")), Some(_) => d, None => d.help("hazlo en dos sentencias, o guárdalo antes en una variable") });
                return;
            }
        }
    }
    /// Se para a esperar: lo prestado para cambiarlo no puede quedarse abierto en una closure ni en una vista.
    fn pause(&mut self, pc: usize, s: &State) {
        if !self.telling { return; }
        for (h, set) in s {
            let view = *h >= self.f.params && self.x.cutters.contains(h);
            if !(self.named(*h) || self.live[pc + 1].contains(h)) || !view && !self.c.closure_in(self.ty(*h)) { continue; }
            let Some(b) = set.iter().find_map(|k| match &self.loans[*k as usize] { Loan { what: What::Place(b, _), excl: true, .. } => Some(*b), Loan { what: What::Through(b), excl: true, .. } if view => Some(*b), _ => None }) else { continue };
            let (n, w) = (self.name(b), self.name(*h));
            let at = Span { start: self.f.locs[pc].start, end: self.f.locs[pc].end };
            let d = self.diag(at, "NX-E1204", format!("`{n}` está prestado para cambiarlo y aquí se para {}: {}", if self.f.task.is_some() { "a esperar" } else { "a entregar un valor" }, if view { "lo cambia una vista" } else { "una closure lo tiene prestado" })).help(format!("lo tiene mientras exista `{w}`: suéltala antes con `Drop({w});`"));
            self.tell(pc, d);
            return;
        }
    }
    /// `return`: lo que sale solo puede tener prestado algo de quien llama, y su firma lo dice.
    fn end(&mut self, pc: usize, o: &Opnd, s: &mut State) {
        if !self.telling { return; }
        let from = self.f.task.map(|t| t.result).or(if let Opnd::Local(l) = o { Some(*l) } else { None });
        let out = from.map(|l| self.of(s, self.alias.get(&l).map_or(l, |a| a.0))).unwrap_or_default();
        let at = self.x.said_at.get(&pc).copied().unwrap_or(Span { start: self.f.locs[pc].start, end: self.f.locs[pc].end });
        let t = from.map_or(UNIT, |l| self.ty(l));
        for k in &out {
            let later = self.f.task.is_some() || self.loans[*k as usize].later;
            if let Some(o) = self.origin(*k) { add(if later { &mut self.out.later } else { &mut self.out.from }.as_mut().unwrap(), o); }
        }
        for k in out {
            if matches!(self.loans[k as usize].what, What::Through(_)) { continue; }
            let later = self.f.task.is_some() || self.loans[k as usize].later;
            let Some(o) = self.origin(k) else { let d = self.too_short(t, at, k, "devolver"); self.tell(pc, d); return };
            let Some(said) = &self.x.said else { continue };
            let (list, word) = if later { (&said.flow.later, "result_from") } else { (&said.flow.from, "from") };
            if list.iter().flatten().any(|x| x.covers(&o)) { continue; }
            let n = &said.names[o.who as usize];
            let d = match list {
                _ if said.copies => self.diag(at, "NX-E1318", format!("la copia miraría dentro de `{n}`, y una copia no depende del original")).help("copia también eso, o deja que el tipo no se copie"),
                Some(l) if l.iter().any(|x| x.who == o.who) && self.c.lends(t, false) => self.diag(at, "NX-E1318", format!("esto mira algo que es de `{n}`, y quien llame a este método por su trait no lo sabría")).help(format!("da una copia, o escribe `{word}({n})` aquí y en el trait")),
                Some(l) if l.iter().any(|x| x.who == o.who) => self.diag(at, "NX-E1318", format!("esto mira dentro de `{n}`, y lo que devuelve esta función no dice en su tipo que tenga nada prestado")),
                Some(l) => {
                    let all: Vec<_> = l.iter().map(|x| said.names[x.who as usize].as_str()).collect();
                    self.diag(at, "NX-E1320", format!("esto puede llevar algo prestado de `{n}`, y la firma dice `{word}({})`", all.join(", ")))
                }
                None => self.diag(at, "NX-E1310", format!("esto puede llevar algo prestado de `{n}`, y la firma no lo dice")),
            };
            self.tell(pc, d);
            return;
        }
        // Con qué se han quedado los que son de quien llama.
        for j in 0..self.f.params {
            if !self.outside(j) { continue; }
            for k in self.of(s, j) {
                if matches!(self.loans[k as usize].what, What::Through(_)) { continue; }
                if matches!(&self.loans[k as usize].what, What::Of(l) | What::Place(l, _) if *l == j) && !self.selfish.contains(&(j, k)) { continue; }
                let Some(gain) = self.gained.get(&(j, k)).copied() else { continue };
                let at = self.x.said_at.get(&gain).copied().unwrap_or(Span { start: self.f.locs[gain].start, end: self.f.locs[gain].end });
                let Some(o) = self.origin(k) else { let d = self.too_short(self.ty(j), at, k, "guardar"); self.tell(gain, d); continue };
                if !self.out.retains.iter().any(|(p, to)| *p == o && *to == j) { self.out.retains.push((o, j)); }
                let Some(said) = &self.x.said else { continue };
                if said.flow.retains.iter().any(|(p, to)| p.covers(&o) && *to == j) { continue; }
                let (n, to) = (&said.names[o.who as usize], &said.names[j as usize]);
                // Hay una cláusula, pero de otro sitio: lo que dice no es lo que hace.
                let wrong = said.flow.retains.iter().any(|(p, to)| p.who == o.who || *to == j);
                let help = format!("escribe `retains({n}, in: {to})` antes del cuerpo; o, si `T` siempre es independiente, pídelo: `T: SuspendSafe`");
                let d = if wrong { self.diag(at, "NX-E1320", format!("`{to}` se queda aquí con `{n}`, que puede tener algo prestado, y lo que dice la firma es otra cosa")) } else { self.diag(at, "NX-E1319", format!("`{to}` se queda aquí con `{n}`, que puede tener algo prestado, y la firma no lo dice")) };
                self.tell(gain, d.help(help));
            }
        }
    }
    /// De qué parámetro es un préstamo. `None`: de algo que acaba con esta función.
    fn origin(&self, k: u32) -> Option<Origin> {
        match &self.loans[k as usize].what { What::Of(l) => Some(Origin { who: *l, deep: false }), What::Place(l, _) if self.outside(*l) => Some(Origin { who: *l, deep: true }), _ => None }
    }

    // ---- Errores ----

    fn name(&self, l: L) -> String { self.f.locals[l as usize].name.clone().unwrap_or_else(|| "este valor".into()) }
    fn diag(&self, s: Span, code: &'static str, m: String) -> Box<Diag> { Diag::new(self.f.locs.first().map_or(0, |l| l.file), s.start, s.end, code, m) }
    fn tell(&mut self, pc: usize, mut d: Box<Diag>) {
        // En la consola cada entrada es otro texto.
        d.file = self.f.locs[pc].file;
        if self.telling && self.bad.as_ref().is_none_or(|b| pc < b.0) { self.bad = Some((pc, d)); }
    }
    /// La instrucción abarca toda la llamada: dentro de ella, la variable.
    fn at(&self, pc: usize, l: L) -> Span {
        let loc = self.f.locs[pc];
        self.x.names.iter().find(|(n, s)| *n == l && s.start >= loc.start && s.end <= loc.end).map_or(Span { start: loc.start, end: loc.end }, |x| x.1)
    }
    /// `h` tiene prestado algo que acaba aquí, y `h` sigue.
    fn escape(&mut self, pc: usize, h: L, k: u32) {
        if !self.telling { return; }
        // Señala dónde se quedó con ello.
        let from = self.gained.get(&(h, k)).copied().or_else(|| self.f.code.iter().position(|i| i.dst() == Some(h))).unwrap_or(pc);
        let at = self.x.said_at.get(&from).copied().unwrap_or(Span { start: self.f.locs[from].start, end: self.f.locs[from].end });
        let mut end = pc;
        while !matches!(self.f.code[end], Inst::Ret(_) | Inst::Jump(_) | Inst::Br(..) | Inst::Fault(_)) { end += 1; }
        let out = !self.named(h) && matches!(self.f.code[end], Inst::Ret(_));
        let d = self.too_short(self.ty(h), at, k, if out { "devolver" } else if self.named(h) { "guardar" } else { "usar" });
        self.tell(from, d);
    }
    /// Lo que mira dura menos que él.
    fn too_short(&self, t: T, at: Span, k: u32, verb: &str) -> Box<Diag> {
        let b = match &self.loans[k as usize].what {
            What::Of(l) | What::Place(l, _) | What::Through(l) => *l,
            What::Region => return self.diag(at, "NX-E1205", format!("no se puede {verb} aquí un trabajo `async` que usa algo de una región: acaba antes que él")).help("espéralo aquí con `await`, o dale una copia: `xs.ToList()`"),
        };
        if self.built.contains(&b) { return self.diag(at, "NX-E1318", format!("no se puede {verb} aquí algo que tiene prestado un `dyn` o una fila que solo existen en esta sentencia")).help("guarda antes el valor: `let x: dyn Trait = …`, o una copia de la fila"); }
        let named = self.f.locals[b as usize].name.is_some();
        let n = self.name(b);
        let whose = if named { format!("`{n}`") } else { "un valor que acaba con esta sentencia".into() };
        let fix = |own: &str| if named { own.to_owned() } else { "guarda antes ese valor en una variable: `let x = …`".into() };
        if self.is_group(t) { return self.diag(at, "NX-E1205", format!("la tarea usa {whose}, que acaba antes que su región")).help(fix("declárala antes de la región, o directamente en su bloque; o entrégala con `move`")); }
        let end = if named { ": acaba antes que ella" } else { "" };
        if self.c.closure_in(t) { return self.diag(at, "NX-E1104", format!("no se puede {verb} aquí una closure que tiene prestado {whose}{end}")).help(fix(&format!("captura con `copy` o `move`: `fn [copy {n}]() {{ … }}`; o declara antes `{n}`"))); }
        if self.c.future_in(t) { return self.diag(at, "NX-E1205", format!("no se puede {verb} aquí un trabajo `async` que usa {whose}: acaba antes que él")).help(fix("espéralo aquí con `await`; o haz que su función reciba esos valores con `move`, y así son suyos")); }
        self.diag(at, "NX-E1318", format!("no se puede {verb} aquí algo que tiene prestado {whose}: acaba antes")).help(fix(&format!("declara antes `{n}`, para que dure por lo menos lo mismo; o usa una copia")))
    }
}

fn add(v: &mut Vec<Origin>, o: Origin) {
    match v.iter_mut().find(|x| x.who == o.who) { Some(x) => x.deep |= o.deep, None => v.push(o) }
}
fn args_of(i: &Inst) -> &[Arg] { match i { Inst::Call(_, _, a) | Inst::CallExt(_, _, a) | Inst::CallC(_, _, a) | Inst::MakeFuture(_, _, a, _) | Inst::MakeGen(_, a) | Inst::MakeClosure(_, a) => a, _ => &[] } }
/// Dónde empieza cada trozo de código sin saltos.
fn leaders(code: &[Inst]) -> BTreeSet<u32> {
    let mut out = BTreeSet::from([0]);
    for (k, i) in code.iter().enumerate() {
        match i { Inst::Jump(t) => { out.insert(*t); } Inst::Br(_, a, b) => { out.insert(*a); out.insert(*b); } Inst::Ret(_) | Inst::Fault(_) => {} _ => continue }
        out.insert(k as u32 + 1);
    }
    out.retain(|x| (*x as usize) < code.len());
    out
}
fn next(code: &[Inst], pc: u32) -> Vec<u32> {
    let mut v = match &code[pc as usize] { Inst::Jump(t) => vec![*t], Inst::Br(_, a, b) => vec![*a, *b], Inst::Ret(_) | Inst::Fault(_) => vec![], _ => vec![pc + 1] };
    v.retain(|x| (*x as usize) < code.len());
    v
}
