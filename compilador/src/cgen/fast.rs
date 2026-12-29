//! Un bucle que cuenta, `for i in a..<b`, se escribe dos veces. La segunda copia es la de siempre, con cada comprobación en su sitio.
//! La primera hace las mismas vueltas sin las que ya se sabe que se cumplen, y solo se entra en ella después de comprobarlo:
//!
//! * **Índices.** `xs[i*w + c]` se mueve en línea recta con `i`: si la primera vuelta y la última caen dentro de `xs`, y sus cuentas no se
//!   desbordan, las de en medio tampoco. Se mira una vez, antes de empezar.
//! * **Desbordes.** Si lo que se lee es bastante pequeño, ninguna suma se sale: `s[x-1] + 2*s[x] + s[x+1]` cabe si los tres caben en 30 bits. Se
//!   hacen `NX_TURNS` vueltas sin parar, juntando los bits de lo leído, y se mira al final. Si algo pudo salirse, se deja todo como estaba al
//!   empezar esas vueltas y se repiten en la copia de siempre, que es quien falla, en su vuelta, con su mensaje y con lo anterior ya escrito.
//!
//! * **Números prestados.** Un parámetro `edit` con un número, que dentro solo se lee, no puede cambiar mientras dura el bucle: nadie más lo
//!   tiene. La copia lo lee una vez al empezar, y desde ahí es como un local.
//!
//! * **Cuatro bytes seguidos.** Escritos uno a uno, el compilador de C no siempre los junta. Aquí se escriben de una vez, si entre el primero y
//!   el último no se lee esa lista, y si alguno sale de lo mismo que los otros: cuatro que van cada uno por su cuenta ya los junta él, y mejor.
//!
//! * **Sitio para añadir.** Un bucle que añade siempre lo mismo a una lista en cada vuelta pide todo el sitio al empezar, y añadir es escribir.
//!
//! Aquí no falla nada: ante cualquier duda se pasa a la otra copia. Por eso un programa hace lo mismo con esto que sin esto.
use super::*;
use std::rc::Rc;

/// Más grande, la copia no compensa lo que se tarda en compilarla.
const BIGGEST: usize = 160;
/// Hasta cuántas instrucciones, contando todas las vueltas, tiene un bucle que se escribe vuelta a vuelta.
const WHOLE: usize = 640;

/// Una cuenta con enteros de 64 bits donde `i` no se multiplica por sí misma: entre dos vueltas va siempre hacia el mismo lado.
#[derive(Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Line { I, Fixed(L), Num(i128), Len(Place2), Add(Rc<Line>, Rc<Line>), Sub(Rc<Line>, Rc<Line>), Mul(Rc<Line>, Rc<Line>) }
/// Un lugar que no cambia durante el bucle, como clave.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place2 { base: L, steps: Vec<Step> }
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Step { Field(u32), Payload(u32, u32), At(Rc<Line>) }

impl Line {
    fn moves(&self) -> bool { match self { Line::I => true, Line::Add(a, b) | Line::Sub(a, b) | Line::Mul(a, b) => a.moves() || b.moves(), _ => false } }
    /// Cuánto avanza con cada vuelta, si es siempre lo mismo.
    fn slope(&self) -> Option<i128> {
        match self {
            Line::I => Some(1),
            Line::Fixed(_) | Line::Num(_) | Line::Len(_) => Some(0),
            Line::Add(a, b) => Some(a.slope()? + b.slope()?),
            Line::Sub(a, b) => Some(a.slope()? - b.slope()?),
            Line::Mul(a, b) => match (a.slope()?, b.slope()?) { (0, 0) => Some(0), (s, 0) => if let Line::Num(n) = **b { s.checked_mul(n) } else { None }, (0, s) => if let Line::Num(n) = **a { s.checked_mul(n) } else { None }, _ => None },
        }
    }
}

/// De dónde sale un número del que no se sabe nada más que lo que se compruebe.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Leaf { /** Lo que deja esa instrucción. */ Made(usize), /** Lo que vale un local al empezar cada vuelta. */ Top(L), /** Lo mismo, al empezar cada tanda. */ Start(L), /** Una línea: se mira en los extremos. */ Line(Rc<Line>, IntKind) }

/// Lo que se sabe de un entero: entre qué valores está, de qué hojas depende eso, y si es una línea. Con `from`, `lo` y `hi` son lo que se
/// le ha sumado a ese local desde que empezó la vuelta.
#[derive(Clone, Debug)]
struct Known { line: Option<Rc<Line>>, lo: i128, hi: i128, leaves: BTreeSet<usize>, from: Option<L> }

/// Lo que hay que comprobar antes de entrar.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Need { /** Cae dentro de esa lista. */ Inside(Rc<Line>, Place2), /** Está entre esos dos. */ Between(Rc<Line>, i128, i128), /** Sus cuentas no se desbordan. */ Fits(Rc<Line>) }

/// La misma función, con `edit xs.Push(v)` escrito como lo que hace: el método de la biblioteca solo reenvía, y visto como una llamada no se
/// sabría que añade a una lista.
pub fn direct(p: &Program, f: &Func) -> Option<Func> {
    let pushes = |g: F| {
        let g = &p.funcs[g as usize];
        let mut given = 1;
        let mut real = g.code.iter().filter(|i| !matches!(i, Inst::Const(..))).peekable();
        if let Some(Inst::Copy(l, q) | Inst::Take(l, q)) = real.peek() && *q == Place::local(1) { given = *l; real.next(); }
        g.params == 2 && g.generator.is_none() && g.locals[0].is_ref && matches!(real.next(), Some(Inst::Push(q, Opnd::Local(v))) if q.base == 0 && q.proj.is_empty() && *v == given) && real.all(|i| matches!(i, Inst::Ret(_)))
    };
    let mut out: Option<Func> = None;
    for (k, ins) in f.code.iter().enumerate() {
        if let Inst::Call(_, g, a) = ins && let [Arg::Ref(q), Arg::Val(v)] = a.as_slice() && pushes(*g) { out.get_or_insert_with(|| f.clone()).code[k] = Inst::Push(q.clone(), v.clone()); }
    }
    out
}

pub struct Counted { head: usize, latch: usize, i: L, end: Opnd }

/// El bucle que empieza en `head`: `c = i < end; Br c …`, y al final `i += 1; Jump head`, sin otro bucle dentro.
pub fn counted(p: &Program, f: &Func, live: &[bool], head: usize) -> Option<Counted> {
    let (Inst::Bin(c, Bin::Lt, Opnd::Local(i), end, t), Some(Inst::Br(Opnd::Local(b), yes, no))) = (&f.code[head], f.code.get(head + 1)) else { return None };
    if b != c || *yes as usize != head + 2 || !matches!(p.types[*t as usize], TyDef::Int(IntKind::I64)) || f.locals[*i as usize].is_ref { return None; }
    let latch = (head + 2..(*no as usize).min(f.code.len())).rev().find(|k| live[*k] && matches!(f.code[*k], Inst::Jump(to) if to as usize == head))?;
    if latch - head > BIGGEST { return None; }
    if !matches!(&f.code[latch - 1], Inst::Bin(d, Bin::Add | Bin::WrapAdd, Opnd::Local(a), Opnd::Const(Const::Int(1)), _) if d == i && a == i) { return None; }
    for (k, ins) in f.code.iter().enumerate().filter(|(k, _)| live[*k]) {
        let inside = (head + 2..latch).contains(&k);
        let mut good = true;
        let mut to = |t: u32| { let t = t as usize; good &= if inside { t > k || t < head || t > latch } else { !(head + 2..=latch).contains(&t) || k == head + 1 }; };
        match ins { Inst::Jump(t) => to(*t), Inst::Br(_, a, b) => { to(*a); to(*b); } _ => {} }
        if !good || (inside && matches!(ins, Inst::Jump(t) | Inst::Br(_, t, _) | Inst::Br(_, _, t) if *t as usize == head)) { return None; }
        if inside && matches!(ins, Inst::Yield(_) | Inst::Poll(..)) { return None; }
        // Quien puede cambiar `i` o `end` por su cuenta.
        if inside && k != latch - 1 && ins.dst().is_some_and(|d| d == *i || *end == Opnd::Local(d)) { return None; }
    }
    if let Opnd::Local(e) = end && (f.locals[*e as usize].is_ref || !clean(f, *e)) { return None; }
    clean(f, *i).then(|| Counted { head, latch, i: *i, end: end.clone() })
}

/// Los bucles de pocas vueltas, sabidas, que solo hacen cuentas: de cada uno, dónde empieza y dónde vuelve. Clang los escribe
/// vuelta a vuelta, aunque lleven otros dentro, y entonces sobran las cuentas de los índices y puede hacer varias operaciones a la vez.
pub fn few(f: &Func, live: &[bool]) -> BTreeMap<usize, usize> {
    let mut found: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    let back: Vec<_> = f.code.iter().enumerate().filter_map(|(k, ins)| match ins { Inst::Jump(to) if live[k] && *to as usize <= k => Some((*to as usize, k)), _ => None }).collect();
    // Los de dentro vuelven antes que los que los llevan.
    'next: for &(head, latch) in &back {
        let (Inst::Bin(c, Bin::Lt, Opnd::Local(i), Opnd::Const(Const::Int(end @ 1..=8)), _), Some(Inst::Br(Opnd::Local(b), yes, _))) = (&f.code[head], f.code.get(head + 1)) else { continue };
        if b != c || *yes as usize != head + 2 || back.iter().filter(|x| x.0 == head).count() > 1 { continue; }
        if !matches!(&f.code[latch - 1], Inst::Bin(d, Bin::Add | Bin::WrapAdd, Opnd::Local(a), Opnd::Const(Const::Int(1)), _) if d == i && a == i) { continue; }
        // Si empieza donde dice el de fuera, da la mitad de vueltas.
        let fixed = matches!(&f.code[..head].iter().rev().find(|x| x.dst() == Some(*i)), Some(Inst::Const(..)));
        let turns = if fixed { *end as usize } else { (*end as usize).div_ceil(2) };
        let (mut size, mut k) = (0, head);
        while k < latch {
            if k > head && let Some((to, all)) = found.get(&k) { size += all; k = to + 1; continue; }
            match &f.code[k] {
                _ if !live[k] => {}
                Inst::Const(..) | Inst::Copy(..) | Inst::Store(..) | Inst::Bin(..) | Inst::Un(..) | Inst::Cast(..) | Inst::Trunc(..) | Inst::Len(..) | Inst::Br(..) => size += 1,
                Inst::Jump(to) if *to as usize > k => {}
                Inst::CallExt(_, name, _) if name.starts_with("math_") => size += 4,
                _ => continue 'next,
            }
            k += 1;
        }
        if size * turns <= WHOLE { found.insert(head, (latch, size * turns)); }
    }
    found.into_iter().map(|(head, (latch, _))| (head, latch)).collect()
}

/// Las referencias a un número que en esas instrucciones solo se leen.
fn lent<'f>(p: &Program, f: &Func, code: impl Iterator<Item = &'f Inst>) -> Vec<L> {
    let one = |l: L| f.locals[l as usize].is_ref && scalar(p, f.locals[l as usize].ty);
    let (mut read, mut no) = (BTreeSet::new(), HashSet::new());
    for ins in code {
        if let Some(d) = ins.dst() { no.insert(d); }
        let only = match ins {
            Inst::Copy(_, q) => { if q.proj.is_empty() { read.insert(q.base); } true }
            Inst::Bin(..) | Inst::Un(..) | Inst::Cast(..) | Inst::Trunc(..) | Inst::Br(..) => true,
            Inst::Store(q, _) | Inst::Push(q, _) => { no.insert(q.base); true }
            _ => false,
        };
        ins.places(&mut |q, _| if only { read.insert(q.base); } else { no.insert(q.base); });
    }
    read.into_iter().filter(|l| !no.contains(l) && one(*l)).collect()
}

/// ¿Nadie tiene su dirección?
pub fn clean(f: &Func, l: L) -> bool {
    let own = |q: &Place| q.base == l && q.proj.is_empty();
    !f.code.iter().any(|ins| match ins {
        Inst::Ref(_, q) | Inst::Peek(_, q) | Inst::Wrap(_, _, q) | Inst::Raw(_, _, Some(q), _) => own(q),
        Inst::Gather(_, v) | Inst::Scatter(v, _) => v.iter().any(own),
        Inst::Call(_, _, a) | Inst::CallExt(_, _, a) | Inst::CallC(_, _, a) | Inst::MakeClosure(_, a) | Inst::MakeGen(_, a) | Inst::MakeFuture(_, _, a, _) => a.iter().any(|a| matches!(a, Arg::Ref(q) if own(q))),
        _ => false,
    })
}

fn kind(p: &Program, t: T) -> Option<IntKind> { if let TyDef::Int(k) = p.types[t as usize] { Some(k) } else { None } }
fn scalar(p: &Program, t: T) -> bool { matches!(p.types[t as usize], TyDef::Unit | TyDef::Bool | TyDef::Int(_) | TyDef::F32 | TyDef::F64) }
/// Solo números, y lo que se monta con ellos: cambiarlo no mueve ninguna lista.
fn plain(p: &Program, t: T, depth: u32) -> bool {
    depth < 8 && match &p.types[t as usize] {
        TyDef::Struct { fields, close, .. } => !close && fields.iter().all(|f| plain(p, f.1, depth + 1)),
        TyDef::Array(e, _) => plain(p, *e, depth + 1),
        _ => scalar(p, t),
    }
}

/// Una copia ya decidida.
pub struct Plan {
    needs: Vec<Need>,
    /// Las instrucciones de la copia, en su sitio. Lo que no está aquí no se copia.
    code: Vec<(usize, Inst)>,
    /// Las listas cuyos elementos se nombran, para dejar a mano dónde empiezan.
    lists: Vec<Place2>,
    /// Las listas a las que se añade: cuáles, el tipo de sus elementos y cuántos por vuelta.
    grown: Vec<Grown>,
    /// Los números prestados que se leen una vez.
    lent: Vec<L>,
    /// Los bytes que se escriben de cuatro en cuatro.
    fours: Vec<Four>,
    /// Con desbordes: qué juntar después de cada instrucción y al empezar cada vuelta, qué mirar al empezar cada tanda, y qué guardar.
    late: Option<Late>,
}
/// Dónde se escribe cada uno, a qué distancia del primero está, y qué otras listas se leen mientras: tienen que estar aparte.
struct Four { list: Place2, at: [(usize, usize); 4], read: Vec<Place2> }
struct Grown { list: Place2, place: Place, item: T, each: usize }
#[derive(Default)]
struct Late { after: HashMap<usize, Vec<Watch>>, top: Vec<(L, Watch)>, start: Vec<(L, Watch)>, sure: BTreeSet<usize>, locals: Vec<L>, spots: Vec<Place>, stores: Vec<(Place2, Rc<Line>)>, loads: BTreeSet<Place2> }
/// `x` cabe en `bits`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
struct Watch { kind: u32, signed: bool, bits: u32 }

struct Look<'p> {
    p: &'p Program,
    f: &'p Func,
    w: &'p Counted,
    late: bool,
    /// Lo que cambia dentro.
    set: HashSet<L>,
    lent: Vec<L>,
    inside: Vec<bool>,
    leaves: Vec<(Leaf, IntKind, u32)>,
    ids: HashMap<Leaf, usize>,
    /// Los locales que solo suman o restan algo acotado en cada vuelta, y cuánto.
    drift: HashMap<L, (i128, i128)>,
    each: HashSet<L>,
    /// Cuentas que se miran una a una.
    sure: BTreeSet<usize>,
    again: bool,
    needs: Vec<Need>,
    lists: Vec<Place2>,
    grown: Vec<Grown>,
    /// A estas también se añade solo a veces: no se sabe cuánto van a crecer.
    odd: Vec<Place>,
    /// Lo que se mira ahora pasa en todas las vueltas.
    always: bool,
    code: Vec<(usize, Inst)>,
    alias: HashMap<L, Place>,
    spots: Vec<Place>,
    stores: Vec<(Place2, Rc<Line>)>,
    /// Las listas que se leen.
    loads: BTreeSet<Place2>,
    /// Los elementos que se leen, y los bytes que se escriben: de qué lista, y cuál.
    touch: BTreeMap<usize, (Place2, Option<Rc<Line>>)>,
    /// Las del último lugar que se ha mirado.
    seen: Vec<Place2>,
    useful: bool,
    entry: HashSet<L>,
}
/// Por orden: al juntar dos caminos se apuntan hojas, y el C tiene que salir igual cada vez.
type State = BTreeMap<L, Known>;

/// Vueltas de cada tanda, como mucho: `NX_TURNS`.
const CHUNK: i128 = 256;

pub fn plan(p: &Program, f: &Func, w: &Counted) -> Option<Plan> {
    match look(p, f, w, true) {
        // Sin nada que mirar después no hacen falta tandas.
        Some(x) if x.late.as_ref().is_some_and(|l| l.after.is_empty() && l.top.is_empty() && l.start.is_empty() && l.sure.is_empty()) => Some(Plan { late: None, ..x }),
        None => look(p, f, w, false),
        x => x,
    }
}

fn look(p: &Program, f: &Func, w: &Counted, late: bool) -> Option<Plan> {
    let body = w.head + 2..w.latch - 1;
    // Lo que puede llegar al final de la vuelta. Lo demás sale del bucle: se deja en la otra copia.
    let mut inside = vec![false; f.code.len() + 1];
    inside[w.latch - 1] = true;
    for k in body.clone().rev() {
        inside[k] = match &f.code[k] { Inst::Jump(t) => inside[*t as usize], Inst::Br(_, a, b) => inside[*a as usize] || inside[*b as usize], Inst::Ret(_) | Inst::Fault(_) => false, _ => inside[k + 1] };
    }
    // Una llamada pesa más que lo que se ahorraría, y escrita en dos sitios el compilador de C deja de meterla dentro del bucle.
    if body.clone().any(|k| inside[k] && matches!(f.code[k], Inst::Call(..) | Inst::CallC(..))) { return None; }
    let mut set = HashSet::new();
    for k in body.clone().filter(|k| inside[*k]) { if let Some(d) = f.code[k].dst() { set.insert(d); } }
    let lent = lent(p, f, body.clone().filter(|k| inside[*k]).map(|k| &f.code[k]));
    if late && !(body.clone().filter(|k| inside[*k]).all(|k| simple(p, f, &inside, k))) { return None; }
    let mut l = Look { p, f, w, late, set, lent, inside, leaves: vec![], ids: HashMap::new(), drift: HashMap::new(), each: HashSet::new(), sure: BTreeSet::new(), again: true, needs: vec![], lists: vec![], grown: vec![], odd: vec![], always: true, code: vec![], alias: HashMap::new(), spots: vec![], stores: vec![], loads: BTreeSet::new(), touch: BTreeMap::new(), seen: vec![], useful: false, entry: HashSet::new() };
    let mut turns = 0;
    while l.again {
        turns += 1;
        if turns > 400 { return None; }
        l.pass(body.clone())?;
    }
    if !l.useful || l.code.is_empty() { return None; }
    let fours = l.fours();
    let late = if !late { None } else {
        let mut out = Late { sure: l.sure.clone(), spots: l.spots, stores: l.stores, loads: l.loads, ..Late::default() };
        let mut used = BTreeSet::new();
        for (id, (leaf, k, bits)) in l.leaves.iter().enumerate() {
            if *bits >= free(*k) { continue; }
            let watch = Watch { kind: k.bits(), signed: k.signed(), bits: *bits };
            used.insert(id);
            match leaf {
                Leaf::Made(at) => out.after.entry(*at).or_default().push(watch),
                Leaf::Top(x) => out.top.push((*x, watch)),
                Leaf::Start(x) => out.start.push((*x, watch)),
                Leaf::Line(line, _) => { let (lo, hi) = range(*k, *bits); let n = Need::Between(line.clone(), lo, hi); if !l.needs.contains(&n) { l.needs.push(n); } }
            }
        }
        // Lo que una vuelta puede dejar sin tocar, o leer antes de escribirlo, vuelve a como estaba.
        out.locals = l.entry.iter().copied().collect();
        out.locals.sort_unstable();
        Some(out)
    };
    Some(Plan { needs: l.needs, code: l.code, lists: l.lists, grown: l.grown, lent: l.lent, fours, late })
}

/// Con cuántos bits ya no hay nada que comprobar.
fn free(k: IntKind) -> u32 { if k.signed() { k.bits() - 1 } else { k.bits() } }
fn range(k: IntKind, bits: u32) -> (i128, i128) { if k.signed() { (-(1i128 << bits), (1i128 << bits) - 1) } else { (0, (1i128 << bits) - 1) } }

/// Lo que se puede deshacer: cuentas, y escribir números.
fn simple(p: &Program, f: &Func, inside: &[bool], k: usize) -> bool {
    let t = |l: L| f.locals[l as usize].ty;
    let number = |o: &Opnd| matches!(o, Opnd::Const(Const::Int(v)) if *v != 0 && *v != -1);
    match &f.code[k] {
        Inst::Const(d, _) | Inst::Copy(d, _) | Inst::Trunc(d, ..) | Inst::Len(d, _) => scalar(p, t(*d)),
        Inst::Un(d, op, _, from) => scalar(p, t(*d)) && (*op == Un::Not || kind(p, *from).is_none()),
        Inst::Cast(d, _, from) => scalar(p, t(*d)) && (kind(p, *from).is_some() || kind(p, t(*d)).is_none()),
        Inst::Bin(d, op, _, b, from) => scalar(p, t(*d)) && (!matches!(op, Bin::Div | Bin::Rem) || kind(p, *from).is_none() || number(b)),
        Inst::Ref(..) => true,
        Inst::Store(..) | Inst::Push(..) => true,
        Inst::Jump(_) => true,
        // Salir por un fallo se puede: se repite la tanda y falla allí. Por un `break` o un `return`, no.
        Inst::Br(_, a, b) => [a, b].iter().all(|x| inside[**x as usize] || faults(f, **x as usize)),
        _ => false,
    }
}
/// ¿Desde ahí se acaba siempre en un fallo, sin escribir nada fuera antes?
fn faults(f: &Func, mut k: usize) -> bool {
    for _ in 0..64 {
        match f.code.get(k) {
            Some(Inst::Fault(_)) => return true,
            Some(Inst::Jump(t)) if *t as usize > k => k = *t as usize,
            Some(Inst::Const(..) | Inst::Copy(..) | Inst::Format(..) | Inst::Concat(..) | Inst::Static(..) | Inst::Bin(..) | Inst::Len(..) | Inst::Cast(..) | Inst::Ref(..) | Inst::Drop(_)) => k += 1,
            _ => return false,
        }
    }
    false
}

impl Look<'_> {
    fn ty(&self, l: L) -> T { self.f.locals[l as usize].ty }
    fn leaf(&mut self, leaf: Leaf, k: IntKind) -> (usize, i128, i128) {
        let id = *self.ids.entry(leaf.clone()).or_insert_with(|| { self.leaves.push((leaf, k, free(k))); self.leaves.len() - 1 });
        let (lo, hi) = range(k, self.leaves[id].2);
        (id, lo, hi)
    }
    fn made(&mut self, leaf: Leaf, k: IntKind) -> Known { let (id, lo, hi) = self.leaf(leaf, k); Known { line: None, lo, hi, leaves: [id].into(), from: None } }
    fn of_line(&mut self, line: Rc<Line>) -> Known {
        if let Line::Num(n) = *line { return Known { line: Some(line), lo: n, hi: n, leaves: BTreeSet::new(), from: None }; }
        Known { line: Some(line.clone()), ..self.made(Leaf::Line(line, IntKind::I64), IntKind::I64) }
    }
    /// Sus valores de verdad, contando lo que ha podido cambiar en la tanda.
    fn whole(&mut self, x: &Known) -> Known {
        let Some(l) = x.from else { return x.clone() };
        let k = kind(self.p, self.ty(l)).unwrap();
        let (id, lo, hi) = self.leaf(Leaf::Start(l), k);
        let (down, up) = self.drift.get(&l).copied().unwrap_or((0, 0));
        let mut leaves = x.leaves.clone();
        leaves.insert(id);
        Known { line: None, lo: lo + CHUNK * down.min(0) + x.lo, hi: hi + CHUNK * up.max(0) + x.hi, leaves, from: None }
    }
    fn read(&mut self, s: &State, o: &Opnd) -> Option<Known> {
        match o {
            Opnd::Const(Const::Int(v)) => { let line = i64::try_from(*v).is_ok().then(|| Rc::new(Line::Num(*v))); Some(Known { line, lo: *v, hi: *v, leaves: BTreeSet::new(), from: None }) }
            Opnd::Const(_) => None,
            Opnd::Local(l) => {
                let k = kind(self.p, self.ty(*l))?;
                if self.f.locals[*l as usize].is_ref { return (k == IntKind::I64 && self.lent.contains(l)).then(|| self.of_line(Rc::new(Line::Fixed(*l)))); }
                if *l == self.w.i { return Some(self.of_line(Rc::new(Line::I))); }
                if let Some(x) = s.get(l) { return Some(x.clone()); }
                if self.set.contains(l) || !clean(self.f, *l) { return None; }
                Some(if k == IntKind::I64 { self.of_line(Rc::new(Line::Fixed(*l))) } else { self.made(Leaf::Start(*l), k) })
            }
        }
    }
    fn need(&mut self, n: Need) { if !self.needs.contains(&n) { self.needs.push(n); } }

    /// El lugar sin pasar por punteros puestos en esta vuelta.
    fn direct(&self, q: &Place) -> Place {
        match self.alias.get(&q.base) { Some(a) => Place { base: a.base, proj: a.proj.iter().chain(&q.proj).cloned().collect() }, None => q.clone() }
    }
    /// Da el lugar sin las comprobaciones que ya no hacen falta, la lista y la línea de su primer índice que se mueve, y su tipo.
    fn spot(&mut self, s: &State, q: &Place) -> Option<(Place, Option<(Place2, Rc<Line>)>, bool)> {
        let q = self.direct(q);
        let mut t = self.ty(q.base);
        let still = !self.set.contains(&q.base) && self.steady(q.base);
        // `fixed`: por ahora no se mueve. `all`: no queda nada por comprobar.
        let (mut fixed, mut all, mut moving) = (still, true, None);
        let mut key = Place2 { base: q.base, steps: vec![] };
        let mut out = Place::local(q.base);
        self.seen.clear();
        for step in &q.proj {
            let (next, new): (T, Proj) = match (step, &self.p.types[t as usize]) {
                (Proj::Field(i), TyDef::Struct { fields, .. }) => { key.steps.push(Step::Field(*i)); (fields[*i as usize].1, step.clone()) }
                (Proj::Payload(v, i), TyDef::Enum { variants, .. }) => { key.steps.push(Step::Payload(*v, *i)); (variants[*v as usize].1[*i as usize], step.clone()) }
                (Proj::Index(o) | Proj::At(o), d @ (TyDef::List(e) | TyDef::Slice(e) | TyDef::Array(e, _))) => {
                    let line = self.read(s, o).and_then(|x| x.line);
                    let known = matches!(step, Proj::At(_));
                    // Un `Array` mide siempre lo mismo, esté donde esté.
                    let sized = if let TyDef::Array(_, n) = d { Some(*n as i128) } else { None };
                    let good = match (&line, sized) {
                        _ if known => true,
                        (Some(x), Some(n)) => { self.need(Need::Between(x.clone(), 0, n - 1)); true }
                        (Some(x), None) if fixed => { self.need(Need::Inside(x.clone(), key.clone())); true }
                        _ => false,
                    };
                    all &= good;
                    if let Some(x) = &line && fixed {
                        if !self.lists.contains(&key) { self.lists.push(key.clone()); }
                        self.seen.push(key.clone());
                        if x.moves() { moving = Some((key.clone(), x.clone())); self.useful |= good && !known; fixed = false; } else { key.steps.push(Step::At(x.clone())); }
                    } else { fixed = false; }
                    (*e, if good { Proj::At(o.clone()) } else { step.clone() })
                }
                // Lo demás se queda como está, con sus comprobaciones.
                _ => return Some((q, None, false)),
            };
            t = next;
            out.proj.push(new);
        }
        Some((out, moving, all))
    }
    /// ¿Nada del bucle puede cambiar cuántos elementos tiene, ni dónde están?
    fn steady(&self, base: L) -> bool {
        (self.w.head + 2..self.w.latch - 1).filter(|k| self.inside[*k]).all(|k| {
            let ins = &self.f.code[k];
            if ins.dst() == Some(base) { return false; }
            let tame = |q: &Place| plain(self.p, self.place_type(q), 0);
            match ins {
                Inst::Copy(..) | Inst::Len(..) | Inst::Slice(..) | Inst::Eq(..) | Inst::Cmp(..) | Inst::Hash(..) | Inst::Format(..) | Inst::Tag(..) | Inst::Concat(..) | Inst::Print(_) => true,
                Inst::Store(q, _) | Inst::Ref(_, q) => q.base != base || tame(q),
                Inst::Drop(q) => q.base != base,
                Inst::Call(_, _, a) => a.iter().all(|a| match a { Arg::Ref(q) => q.base != base || tame(q), Arg::Val(o) => *o != Opnd::Local(base) || !self.p.needs_drop(self.ty(base)) }),
                _ => { let mut good = true; ins.places(&mut |q, _| good &= q.base != base); good }
            }
        })
    }
    /// ¿Se puede pedir de una vez el sitio de todo lo que se va a añadir ahí? Lo apunta.
    fn grows(&mut self, q: &Place) -> bool {
        let range = self.w.head + 2..self.w.latch;
        let t = self.place_type(q);
        let TyDef::List(item) = self.p.types[t as usize] else { return false };
        if !self.always && !self.odd.contains(q) { self.odd.push(q.clone()); self.again = true; }
        if self.odd.contains(q) || self.p.needs_drop(item) || self.set.contains(&q.base) || q.proj.iter().any(|x| !matches!(x, Proj::Field(_))) || !matches!(self.p.types[self.ty(q.base) as usize], TyDef::List(_) | TyDef::Struct { .. }) { return false; }
        let mut key = Place2 { base: q.base, steps: vec![] };
        for x in &q.proj { if let Proj::Field(i) = x { key.steps.push(Step::Field(*i)); } }
        // Se sale solo fallando, y quien falla no la mira.
        let good = range.clone().filter(|k| self.inside[*k]).all(|k| match &self.f.code[k] {
            Inst::Jump(t) => self.inside[*t as usize],
            Inst::Br(_, a, b) => [a, b].iter().all(|x| self.inside[**x as usize] || (range.contains(&(**x as usize)) && faults(self.f, **x as usize))),
            _ => true,
        });
        // Nadie más la nombra dentro, tampoco por un puntero.
        let mine = self.roots(q.base);
        let apart = |o: &Place| if o.base == q.base { o.proj.iter().zip(&q.proj).any(|(a, b)| matches!((a, b), (Proj::Field(i), Proj::Field(j)) if i != j)) } else { self.roots(o.base).is_disjoint(&mine) };
        let alone = range.clone().all(|k| match &self.f.code[k] {
            Inst::Push(o, _) if o == q => true,
            ins => { let mut good = true; ins.places(&mut |o, _| good &= apart(o)); good }
        });
        if !good || !alone { return false; }
        match self.grown.iter_mut().find(|x| x.list == key) { Some(x) => x.each += 1, None => self.grown.push(Grown { list: key, place: q.clone(), item, each: 1 }) }
        self.useful = true;
        true
    }
    /// De qué locales puede ser lo que hay detrás de un puntero.
    fn roots(&self, l: L) -> HashSet<L> {
        let (mut out, mut todo) = (HashSet::new(), vec![l]);
        while let Some(l) = todo.pop() {
            if !out.insert(l) || !self.f.locals[l as usize].is_ref { continue; }
            for ins in &self.f.code { if let Inst::Ref(d, q) | Inst::Peek(d, q) = ins && *d == l { todo.push(q.base); } }
        }
        out
    }
    fn place_type(&self, q: &Place) -> T {
        let mut t = self.ty(q.base);
        for step in &q.proj {
            t = match (step, &self.p.types[t as usize]) {
                (Proj::Field(i), TyDef::Struct { fields, .. }) => fields[*i as usize].1,
                (Proj::Field(i), TyDef::Closure { caps, .. }) => caps[*i as usize].2,
                (Proj::Field(i), TyDef::Gen { func, .. }) => self.p.funcs[*func as usize].locals[*i as usize].ty,
                (Proj::Payload(v, i), TyDef::Enum { variants, .. }) => variants[*v as usize].1[*i as usize],
                (Proj::Field(_), TyDef::Regional(e) | TyDef::Shared(e) | TyDef::Held(e) | TyDef::Common(e)) => *e,
                (Proj::Index(_) | Proj::At(_), TyDef::List(e) | TyDef::Raw(e) | TyDef::Slice(e) | TyDef::Array(e, _)) => *e,
                _ => return t,
            };
        }
        t
    }

    fn pass(&mut self, body: std::ops::Range<usize>) -> Option<()> {
        self.again = false;
        self.useful = false;
        (self.needs, self.lists, self.code, self.alias) = (vec![], vec![], vec![], HashMap::new());
        self.grown.clear();
        (self.spots, self.stores, self.loads) = (vec![], vec![], BTreeSet::new());
        self.touch.clear();
        let mut waiting: HashMap<usize, State> = HashMap::new();
        let mut first = State::new();
        let mut entry: Vec<L> = self.set.iter().copied().collect();
        entry.sort_unstable();
        for l in entry {
            if self.late && let Some(k) = kind(self.p, self.ty(l)) && !self.f.locals[l as usize].is_ref && clean(self.f, l) {
                let x = if self.each.contains(&l) { self.made(Leaf::Top(l), k) } else { Known { line: None, lo: 0, hi: 0, leaves: BTreeSet::new(), from: Some(l) } };
                first.insert(l, x);
            }
        }
        // Lo que se ha escrito seguro en esta vuelta, por cada camino.
        let mut done: HashMap<usize, HashSet<L>> = HashMap::new();
        let mut now = Some((first, HashSet::<L>::new()));
        self.entry.clear();
        for k in body.start..=body.end {
            if let Some(x) = waiting.remove(&k) {
                let set = done.remove(&k).unwrap();
                now = Some(match now { None => (x, set), Some((y, other)) => (self.join(x, y), set.intersection(&other).copied().collect()) });
            }
            if k == body.end { break; }
            if !self.inside[k] { now = None; continue; }
            let Some((mut s, mut written)) = now.take() else { return None };
            let ins = self.f.code[k].clone();
            {
                let mut used = vec![];
                ins.places(&mut |q, only| if !only || !q.proj.is_empty() { used.push(q.base); });
                for l in used { if self.set.contains(&l) && !written.contains(&l) && !self.f.locals[l as usize].is_ref { self.entry.insert(l); } }
            }
            let mut after = |to: usize, s: &State, me: &mut Self| {
                if !me.inside[to] { return; }
                let s = match waiting.remove(&to) { Some(x) => me.join(x, s.clone()), None => s.clone() };
                waiting.insert(to, s);
                let w = match done.remove(&to) { Some(x) => x.intersection(&written).copied().collect(), None => written.clone() };
                done.insert(to, w);
            };
            match &ins {
                Inst::Jump(t) => { after(*t as usize, &s, self); self.code.push((k, ins)); continue; }
                Inst::Br(_, a, b) => { after(*a as usize, &s, self); after(*b as usize, &s, self); self.code.push((k, ins)); continue; }
                _ => {}
            }
            self.always = waiting.is_empty();
            let new = self.step(k, &ins, &mut s)?;
            if let Some(d) = ins.dst() { written.insert(d); }
            self.code.push((k, new));
            now = Some((s, written));
            if self.again { return Some(()); }
        }
        let (s, written) = now?;
        for l in &self.set { if !written.contains(l) && !self.f.locals[*l as usize].is_ref { self.entry.insert(*l); } }
        if self.late {
            let mut keys: Vec<L> = self.set.iter().copied().filter(|l| self.entry.contains(l) && !self.each.contains(l)).collect();
            keys.sort_unstable();
            for l in keys {
                if kind(self.p, self.ty(l)).is_none() { continue; }
                match s.get(&l) {
                    Some(x) if x.from == Some(l) => {
                        let old = self.drift.get(&l).copied().unwrap_or((0, 0));
                        let new = (old.0.min(x.lo), old.1.max(x.hi));
                        if new != old { self.drift.insert(l, new); self.again = true; }
                    }
                    _ => { self.each.insert(l); self.again = true; }
                }
            }
        }
        Some(())
    }
    fn join(&mut self, a: State, b: State) -> State {
        let mut out = State::new();
        for (l, x) in a {
            let Some(y) = b.get(&l) else { continue };
            let (x, y) = if x.from == y.from { (x, y.clone()) } else { (self.whole(&x), self.whole(y)) };
            let line = if x.line == y.line { x.line.clone() } else { None };
            out.insert(l, Known { line, lo: x.lo.min(y.lo), hi: x.hi.max(y.hi), leaves: x.leaves.union(&y.leaves).copied().collect(), from: x.from });
        }
        out
    }

    /// Analiza una instrucción y la da como va en la copia.
    fn step(&mut self, k: usize, ins: &Inst, s: &mut State) -> Option<Inst> {
        let int = |me: &Self, l: L| kind(me.p, me.ty(l)).filter(|_| !me.f.locals[l as usize].is_ref);
        Some(match ins {
            Inst::Const(d, Const::Int(_)) => { if int(self, *d).is_some() { let Inst::Const(_, c) = ins else { unreachable!() }; let x = self.read(s, &Opnd::Const(c.clone()))?; s.insert(*d, x); } ins.clone() }
            Inst::Copy(d, q) => {
                let whole = q.proj.is_empty() && !self.f.locals[q.base as usize].is_ref && !self.alias.contains_key(&q.base);
                if let Some(kd) = int(self, *d) {
                    let x = if whole || q.proj.is_empty() && self.lent.contains(&q.base) { self.read(s, &Opnd::Local(q.base)) } else { None };
                    let x = x.unwrap_or_else(|| self.made(Leaf::Made(k), kd));
                    s.insert(*d, x);
                }
                if whole || q.proj.is_empty() && self.lent.contains(&q.base) { return Some(ins.clone()); }
                let (q, _, all) = self.spot(s, q)?;
                if self.late && !all { return None; }
                if all && let [list] = &self.seen[..] { self.touch.insert(k, (list.clone(), None)); }
                self.loads.extend(self.seen.drain(..));
                Inst::Copy(*d, q)
            }
            Inst::Store(q, o) => {
                if q.proj.is_empty() && !self.f.locals[q.base as usize].is_ref {
                    match self.read(s, o) { Some(x) if int(self, q.base).is_some() => { s.insert(q.base, x); } _ => { s.remove(&q.base); } }
                    return Some(ins.clone());
                }
                let t = self.place_type(&self.direct(q));
                let (new, moving, all) = self.spot(s, q)?;
                if all && self.seen.len() == 1 && kind(self.p, t) == Some(IntKind::U8) && matches!(new.proj.last(), Some(Proj::At(_))) && let Some((list, line)) = &moving { self.touch.insert(k, (list.clone(), Some(line.clone()))); }
                if self.late {
                    if !all || !scalar(self.p, t) { return None; }
                    self.seen.pop();
                    self.loads.extend(self.seen.drain(..));
                    match moving {
                        Some((list, line)) => { if line.slope() != Some(1) { return None; } let x = (list, line); if !self.stores.contains(&x) { self.stores.push(x); } }
                        None => {
                            // Un sitio que no se mueve: lo que lo nombra no puede cambiar dentro.
                            if self.set.contains(&new.base) || new.proj.iter().any(|x| matches!(x, Proj::Index(Opnd::Local(l)) | Proj::At(Opnd::Local(l)) if self.set.contains(l) || *l == self.w.i)) { return None; }
                            if !self.spots.contains(&new) { self.spots.push(new.clone()); }
                        }
                    }
                }
                Inst::Store(new, o.clone())
            }
            Inst::Ref(d, q) => {
                let to = self.direct(q);
                let (new, _, all) = self.spot(s, q)?;
                if self.late && !all { return None; }
                // Lo que lleva a ese sitio tiene que seguir valiendo lo mismo mientras se use: solo índices que no cambian en la vuelta.
                let once = |l: L| l == self.w.i || !self.set.contains(&l) || (self.w.head + 2..self.w.latch).filter(|k| self.f.code[*k].dst() == Some(l)).count() == 1;
                let safe = to.proj.iter().all(|x| !matches!(x, Proj::Index(Opnd::Local(l)) | Proj::At(Opnd::Local(l)) if !once(*l))) && (self.w.head + 2..self.w.latch).filter(|k| self.f.code[*k].dst() == Some(*d)).count() == 1;
                if all && safe && self.ty(*d) == self.place_type(&to) { self.alias.insert(*d, Place { base: new.base, proj: new.proj.clone() }); } else if self.late { return None; }
                Inst::Ref(*d, new)
            }
            Inst::Push(q, _) => {
                if !self.grows(q) { return if self.late { None } else { Some(ins.clone()) }; }
                ins.clone()
            }
            Inst::Len(d, q) => {
                let line = self.length(q);
                match line { Some(x) => { let x = self.of_line(x); s.insert(*d, x); } None => { let x = self.made(Leaf::Made(k), IntKind::I64); s.insert(*d, x); } }
                ins.clone()
            }
            Inst::Trunc(d, a, _) => {
                if let Some(kd) = int(self, *d) {
                    let (lo, hi) = kd.range();
                    let x = self.read(s, a).map(|x| self.whole(&x)).filter(|x| x.lo >= lo && x.hi <= hi);
                    let x = x.map(|x| Known { line: None, ..x }).unwrap_or_else(|| self.made(Leaf::Made(k), kd));
                    s.insert(*d, x);
                }
                ins.clone()
            }
            Inst::Cast(d, a, from) => {
                let (Some(kf), Some(kd)) = (kind(self.p, *from), int(self, *d)) else {
                    if let Some(kd) = int(self, *d) { let x = self.made(Leaf::Made(k), kd); s.insert(*d, x); }
                    return Some(ins.clone());
                };
                let trunc = Inst::Trunc(*d, a.clone(), *from);
                let ((lo, hi), (flo, fhi)) = (kd.range(), kf.range());
                let x = self.read(s, a);
                if let Some(Known { line: Some(line), .. }) = &x && kf == IntKind::I64 {
                    if flo < lo || fhi > hi { self.need(Need::Between(line.clone(), lo, hi)); }
                    let new = if let Line::Num(n) = **line { Known { line: None, lo: n, hi: n, leaves: BTreeSet::new(), from: None } } else { self.made(Leaf::Line(line.clone(), kd), kd) };
                    s.insert(*d, new);
                    return Some(trunc);
                }
                if flo >= lo && fhi <= hi {
                    let new = match x { Some(x) => { let x = self.whole(&x); Known { line: None, ..x } } None => self.made(Leaf::Made(k), kd) };
                    s.insert(*d, new);
                    return Some(ins.clone());
                }
                if !self.late { s.remove(d); return Some(ins.clone()); }
                self.useful = true;
                let new = match x { Some(x) => { let x = self.whole(&x); self.fit(k, x.lo, x.hi, &x, None, kd) } None => { self.sure.insert(k); self.made(Leaf::Made(k), kd) } };
                s.insert(*d, new);
                if self.sure.contains(&k) { ins.clone() } else { trunc }
            }
            Inst::Bin(d, op, a, b, t) => {
                let Some(kd) = int(self, *d) else { return Some(ins.clone()) };
                if kind(self.p, *t).is_none() { let x = self.made(Leaf::Made(k), kd); s.insert(*d, x); return Some(ins.clone()); }
                let (x, y) = (self.read(s, a), self.read(s, b));
                let wrap = match op { Bin::Add | Bin::WrapAdd => Bin::WrapAdd, Bin::Sub | Bin::WrapSub => Bin::WrapSub, Bin::Mul | Bin::WrapMul => Bin::WrapMul, _ => *op };
                let checked = matches!(op, Bin::Add | Bin::Sub | Bin::Mul);
                // Una línea más otra es otra línea.
                if kd == IntKind::I64 && checked && let (Some(Known { line: Some(p), .. }), Some(Known { line: Some(q), .. })) = (&x, &y) && !(*op == Bin::Mul && p.moves() && q.moves()) {
                    let (p, q) = (p.clone(), q.clone());
                    let line = Rc::new(match op { Bin::Add => Line::Add(p, q), Bin::Sub => Line::Sub(p, q), _ => Line::Mul(p, q) });
                    self.need(Need::Fits(line.clone()));
                    let new = self.of_line(line);
                    s.insert(*d, new);
                    return Some(Inst::Bin(*d, wrap, a.clone(), b.clone(), *t));
                }
                if !self.late {
                    s.remove(d);
                    return Some(ins.clone());
                }
                let (Some(x), Some(y)) = (x, y) else {
                    if checked { self.sure.insert(k); self.useful = true; }
                    let new = self.made(Leaf::Made(k), kd);
                    s.insert(*d, new);
                    return Some(ins.clone());
                };
                // Un total al que se le va sumando.
                if checked && matches!(op, Bin::Add | Bin::Sub) && x.from.is_some() | (y.from.is_some() && *op == Bin::Add) {
                    let (main, other) = if x.from.is_some() { (&x, &y) } else { (&y, &x) };
                    let other = self.whole(other);
                    let (lo, hi) = if *op == Bin::Add { (main.lo + other.lo, main.hi + other.hi) } else { (main.lo - other.hi, main.hi - other.lo) };
                    let sum = Known { line: None, lo, hi, leaves: main.leaves.union(&other.leaves).copied().collect(), from: main.from };
                    let real = self.whole(&sum);
                    self.useful = true;
                    let fitted = self.fit(k, real.lo, real.hi, &real, None, kd);
                    let sure = self.sure.contains(&k);
                    s.insert(*d, if sure { fitted } else { sum });
                    return Some(if sure { ins.clone() } else { Inst::Bin(*d, wrap, a.clone(), b.clone(), *t) });
                }
                let (x, y) = (self.whole(&x), self.whole(&y));
                let (lo, hi) = match op {
                    Bin::Add | Bin::WrapAdd => (x.lo + y.lo, x.hi + y.hi),
                    Bin::Sub | Bin::WrapSub => (x.lo - y.hi, x.hi - y.lo),
                    Bin::Mul | Bin::WrapMul => {
                        let all = [x.lo.checked_mul(y.lo), x.lo.checked_mul(y.hi), x.hi.checked_mul(y.lo), x.hi.checked_mul(y.hi)].map(|v| v.unwrap_or(i128::MAX / 4));
                        if all.contains(&(i128::MAX / 4)) { (-(1i128 << 126), 1i128 << 126) } else { (*all.iter().min().unwrap(), *all.iter().max().unwrap()) }
                    }
                    Bin::Div if y.lo == y.hi && y.lo > 0 => (x.lo / y.lo, x.hi / y.lo),
                    Bin::Rem if y.lo == y.hi && y.lo > 0 => (if x.lo < 0 { -(y.lo - 1) } else { 0 }, y.lo - 1),
                    Bin::And if x.lo >= 0 && y.lo >= 0 => (0, x.hi.min(y.hi)),
                    Bin::Or | Bin::Xor if x.lo >= 0 && y.lo >= 0 => (0, (1i128 << (128 - x.hi.max(y.hi).leading_zeros())) - 1),
                    Bin::Shr if y.lo == y.hi && x.lo >= 0 => (x.lo >> y.lo, x.hi >> y.lo),
                    Bin::Shr if x.lo >= 0 => (0, x.hi),
                    _ => kd.range(),
                };
                let leaves: BTreeSet<usize> = x.leaves.union(&y.leaves).copied().collect();
                if !checked {
                    let (min, max) = kd.range();
                    let new = if lo >= min && hi <= max && (lo, hi) != (min, max) { Known { line: None, lo, hi, leaves, from: None } } else { self.made(Leaf::Made(k), kd) };
                    s.insert(*d, new);
                    return Some(ins.clone());
                }
                self.useful = true;
                let both = Known { line: None, lo, hi, leaves, from: None };
                let new = self.fit(k, lo, hi, &both, Some((&x, &y, *op == Bin::Mul)), kd);
                s.insert(*d, new);
                if self.sure.contains(&k) { ins.clone() } else { Inst::Bin(*d, wrap, a.clone(), b.clone(), *t) }
            }
            _ => {
                if let Some(d) = ins.dst() { s.remove(&d); }
                if self.late { return if matches!(ins, Inst::Un(..) | Inst::Const(..)) { Some(ins.clone()) } else { None }; }
                self.relax(s, ins)?
            }
        })
    }
    /// ¿Una cuenta que no puede fallar?
    fn quiet(&self, ins: &Inst) -> bool {
        match ins {
            Inst::Bin(_, op, _, _, t) => !matches!(op, Bin::Add | Bin::Sub | Bin::Mul | Bin::Div | Bin::Rem) || kind(self.p, *t).is_none(),
            Inst::Un(_, op, _, t) => *op == Un::Not || kind(self.p, *t).is_none(),
            Inst::Cast(d, _, t) => match (kind(self.p, *t), kind(self.p, self.ty(*d))) { (Some(a), Some(b)) => a.range().0 >= b.range().0 && a.range().1 <= b.range().1, (_, b) => b.is_none() },
            _ => false,
        }
    }
    /// Los bytes que se pueden escribir de cuatro en cuatro. Van en un trozo sin saltos donde nada falla, y se escriben todos con el último.
    fn fours(&self) -> Vec<Four> {
        let targets: HashSet<usize> = self.code.iter().flat_map(|(_, x)| match x { Inst::Jump(a) => vec![*a as usize], Inst::Br(_, a, b) => vec![*a as usize, *b as usize], _ => vec![] }).collect();
        // De qué elementos leídos sale cada local.
        let mut from: HashMap<L, BTreeSet<usize>> = HashMap::new();
        let mut out = vec![];
        let mut open: Vec<(usize, Option<Rc<Line>>, i128, BTreeSet<usize>)> = vec![];
        let (mut list, mut read): (Option<&Place2>, Vec<(usize, &Place2)>) = (None, vec![]);
        for (k, ins) in &self.code {
            let touch = self.touch.get(k);
            if targets.contains(k) { open.clear(); }
            let mut uses = BTreeSet::new();
            ins.places(&mut |q, _| if let Some(x) = from.get(&q.base) { uses.extend(x); });
            match ins {
                Inst::Const(..) | Inst::Trunc(..) => {}
                Inst::Bin(..) | Inst::Un(..) | Inst::Cast(..) => if !self.late && !self.quiet(ins) { open.clear(); },
                Inst::Copy(_, q) => match touch {
                    Some((x, _)) => { uses.insert(*k); if list == Some(x) { open.clear(); } else { read.push((*k, x)); } }
                    None => if q.proj.iter().any(|x| matches!(x, Proj::Index(_) | Proj::At(_))) || self.f.locals[q.base as usize].is_ref && !self.lent.contains(&q.base) { open.clear(); },
                },
                Inst::Store(q, _) if q.proj.is_empty() && !self.f.locals[q.base as usize].is_ref => { from.entry(q.base).or_default().extend(&uses); }
                Inst::Store(_, o) if let Some((x, Some(line))) = touch => {
                    let (base, off) = split(line);
                    if list != Some(x) || open.last().is_some_and(|y| y.1 != base) { open.clear(); }
                    list = Some(x);
                    // Lo que se escribe, no con qué se cuenta dónde.
                    let uses = if let Opnd::Local(l) = o { from.get(l).cloned().unwrap_or_default() } else { BTreeSet::new() };
                    open.push((*k, base, off, uses));
                    if let Some(four) = open.last_chunk::<4>() {
                        let least = four.iter().map(|y| y.2).min().unwrap();
                        if (0..4).all(|n| four.iter().any(|y| y.2 == least + n)) {
                            let shares = |n: usize| four[n].3.iter().all(|y| (0..4).any(|m| m != n && four[m].3.contains(y)));
                            if (0..4).any(shares) {
                                let mut apart: Vec<Place2> = vec![];
                                for (at, x) in &read { if *at > four[0].0 && !apart.contains(x) { apart.push((*x).clone()); } }
                                out.push(Four { list: x.clone(), at: [0, 1, 2, 3].map(|n| (four[n].0, (four[n].2 - least) as usize)), read: apart });
                            }
                            open.clear();
                        }
                    }
                }
                _ => open.clear(),
            }
            if let Some(d) = ins.dst() { from.entry(d).or_default().extend(uses); }
        }
        out
    }
    /// La longitud de algo que no cambia durante el bucle.
    fn length(&self, q: &Place) -> Option<Rc<Line>> {
        let q = self.direct(q);
        if self.set.contains(&q.base) || !self.steady(q.base) || !matches!(self.p.types[self.place_type(&q) as usize], TyDef::List(_) | TyDef::Slice(_)) { return None; }
        let mut key = Place2 { base: q.base, steps: vec![] };
        for x in &q.proj {
            key.steps.push(match x { Proj::Field(i) if !matches!(self.p.types[self.ty(q.base) as usize], TyDef::Closure { .. } | TyDef::Regional(_) | TyDef::Shared(_) | TyDef::Held(_) | TyDef::Common(_) | TyDef::Gen { .. }) => Step::Field(*i), _ => return None });
        }
        Some(Rc::new(Line::Len(key)))
    }
    /// Lo que no se analiza se copia igual, quitándole solo las comprobaciones de los lugares que nombra.
    fn relax(&mut self, s: &State, ins: &Inst) -> Option<Inst> {
        let mut out = ins.clone();
        let fix = |q: &mut Place, me: &mut Self| -> Option<()> { *q = me.spot(s, q)?.0; Some(()) };
        match &mut out {
            Inst::Call(_, _, a) => for a in a { if let Arg::Ref(q) = a { fix(q, self)?; } },
            Inst::Eq(_, a, b) | Inst::Cmp(_, a, b) => { fix(a, self)?; fix(b, self)?; }
            Inst::Hash(_, q) | Inst::Format(_, q) | Inst::Tag(_, q) | Inst::Print(q) => fix(q, self)?,
            Inst::Concat(_, v) => for q in v { fix(q, self)?; },
            _ => {}
        }
        Some(out)
    }

    /// Mira si un resultado cabe en su tipo. Si no, pide que alguna de las hojas de las que sale sea más pequeña, y se vuelve a empezar; si ya no
    /// se puede pedir más, esa cuenta se mira una a una.
    fn fit(&mut self, k: usize, lo: i128, hi: i128, x: &Known, parts: Option<(&Known, &Known, bool)>, kd: IntKind) -> Known {
        if self.sure.contains(&k) { return self.made(Leaf::Made(k), kd); }
        let (min, max) = kd.range();
        if lo >= min && hi <= max { return Known { line: None, lo, hi, leaves: x.leaves.clone(), from: None }; }
        self.again = true;
        let size = |x: &Known| x.lo.unsigned_abs().max(x.hi.unsigned_abs());
        let among = match parts { Some((a, b, false)) if !a.leaves.is_empty() && !b.leaves.is_empty() => if size(a) >= size(b) { a } else { b }, _ => x };
        // Restar sin signo o con números cortos: pedir que sean pequeños no lo arregla, o se quedaría en nada.
        let least = if kd.bits() < 32 { u32::MAX } else if kd.bits() == 32 { 12 } else { 24 };
        let hopeless = lo < min && min == 0;
        let best = among.leaves.iter().copied().max_by_key(|id| self.leaves[*id].2).filter(|id| !hopeless && self.leaves[*id].2 > least);
        match best { Some(id) => self.leaves[id].2 -= 1, None => { self.sure.insert(k); } }
        self.made(Leaf::Made(k), kd)
    }
}

/// Una línea como otra y un número que se le suma.
fn split(line: &Rc<Line>) -> (Option<Rc<Line>>, i128) {
    match &**line {
        Line::Num(n) => (None, *n),
        Line::Add(a, b) => match (split(a), split(b)) {
            ((x, m), (None, n)) | ((None, m), (x, n)) => (x, m + n),
            ((Some(x), m), (Some(y), n)) => (Some(Rc::new(Line::Add(x, y))), m + n),
        },
        Line::Sub(a, b) => match (split(a), split(b)) { ((x, m), (None, n)) => (x, m - n), _ => (Some(line.clone()), 0) },
        _ => (Some(line.clone()), 0),
    }
}

// ---------- Escribirla ----------

/// Se guarda con todos los bits a cero.
fn zero(c: &Const) -> bool {
    match c { Const::Int(n) => *n == 0, Const::Float(x) => x.to_bits() == 0, Const::Bool(b) => !b, _ => false }
}

impl Gen<'_> {
    /// Escribe la copia rápida del bucle que empieza en `head`, si merece la pena. Quien llama escribe después la de siempre.
    pub fn quick_loop(&mut self, func: &Func, live: &[bool], targets: &[u32], head: usize) {
        if !self.quick || self.framed || !self.marks.is_empty() { return; }
        let Some(w) = counted(self.p, func, live, head) else { return };
        let Some(plan) = plan(self.p, func, &w) else { return };
        let id = head;
        let mut o = String::new();
        let (i, end) = (self.var(w.i), self.val(&w.end, crate::types::I64).text);
        let few = if plan.late.is_some() { 16 } else { 4 };
        let _ = write!(o, " if({i}<{end}&&(nx_u64){end}-(nx_u64){i}>=NX_FEW({few})){{\n const nx_i64 za={i},ze={end}-1;");
        for l in &plan.lent { let (x, c) = (self.var(*l), self.c(func.locals[*l as usize].ty)); let _ = write!(o, "const {c} zv{l}={};const {c}* const {x}=&zv{l};", self.base(*l)); }
        let mut e = Ends { o: &mut o, seen: HashMap::new(), id, n: 0 };
        for n in &plan.needs { self.demand(&mut e, n); }
        // Dónde empieza cada lista.
        let mut names = vec![];
        for (n, list) in plan.lists.iter().enumerate() {
            let (text, t) = self.steady_place(&mut e, list);
            let (TyDef::List(item) | TyDef::Slice(item) | TyDef::Array(item, _)) = self.def(t) else { unreachable!("lista") };
            let from = if matches!(self.def(t), TyDef::Array(..)) { "a" } else { "p" };
            let c = self.c(*item).to_owned();
            // Lo que se escribe y no se lee está en otra parte: es de quien lo cambia. Se comprueba, porque de eso depende no guardarlo.
            let alone = plan.late.as_ref().is_some_and(|l| !l.loads.contains(list) && l.stores.iter().any(|x| x.0 == *list));
            let _ = write!(e.o, "{c}*{} const zp{n}={text}.{from};", if alone { " NX_APART" } else { "" });
            let size = if let TyDef::Array(_, n) = self.def(t) { n.to_string() } else { format!("{text}.n") };
            names.push((list.clone(), format!("zp{n}"), c, size, alone));
        }
        // Las que tienen que estar cada una en su sitio.
        let mut apart: Vec<(usize, usize)> = vec![];
        for a in (0..names.len()).filter(|a| names[*a].4) { apart.extend((0..names.len()).filter(|b| *b != a).map(|b| (a, b))); }
        for four in &plan.fours {
            let find = |q: &Place2| names.iter().position(|x| x.0 == *q).unwrap();
            for q in &four.read { let x = (find(&four.list), find(q)); if !apart.contains(&x) { apart.push(x); } }
        }
        for (a, b) in apart {
            let ((_, a, _, n, _), (_, b, _, m, _)) = (&names[a], &names[b]);
            let _ = write!(e.o, "if((char*){a}<(char*)({b}+{m})&&(char*){b}<(char*)({a}+{n}))goto zS{id};");
        }
        // El sitio para añadir. Cuántos hay se apunta al empezar cada tanda y al terminar.
        let (mut count, mut grown) = (String::new(), vec![]);
        // Añadir ceros y nada más: se piden ya a cero, que de mucha memoria es no tocarla.
        if let [g] = &plan.grown[..] && plan.late.is_none() && plan.code.iter().all(|(_, x)| matches!(x, Inst::Push(q, Opnd::Const(c)) if *q == g.place && zero(c))) {
            let (text, _) = self.steady_place(&mut e, &g.list);
            let _ = write!(e.o, "const nx_u64 zr=(nx_u64)ze-(nx_u64)za+1;if(zr>NX_AHEAD/({k}*sizeof({c}))||!nx_array_zeros((void**)&{text}.p,&{text}.c,&{text}.n,(nx_i64)zr*{k},sizeof({c})))goto zS{id};{i}={end};}}\nzS{id}:;\n", k = g.each, c = self.c(g.item));
            self.o += &o;
            return;
        }
        for (n, g) in plan.grown.iter().enumerate() {
            let (text, _) = self.steady_place(&mut e, &g.list);
            let (c, k) = (self.c(g.item).to_owned(), g.each);
            let _ = write!(e.o, "{{const nx_u64 zr=(nx_u64)ze-(nx_u64)za+1;if(zr>NX_AHEAD/({k}*sizeof({c})))goto zS{id};if((nx_i64)zr*{k}>{text}.c-{text}.n&&!nx_array_ahead((void**)&{text}.p,&{text}.c,{text}.n,(nx_i64)zr*{k},sizeof({c})))goto zS{id};}}");
            grown.push((g.place.clone(), format!("zg{n}[({i}-za)*{k}+"), 0));
            let _ = write!(count, "{text}.n=zn{n}+({i}-za)*{k};");
        }
        for (n, g) in plan.grown.iter().enumerate() {
            let (text, _) = self.steady_place(&mut e, &g.list);
            let c = self.c(g.item).to_owned();
            let _ = write!(e.o, "const nx_i64 zn{n}={text}.n;{c}* NX_APART const zg{n}={text}.p+zn{n};");
        }
        let mut copy = func.clone();
        let mut kept = vec![false; func.code.len()];
        let mut postponed = self.postponed.clone();
        for (k, ins) in &plan.code { if !same(&copy.code[*k], ins) { postponed[*k] = None; } copy.code[*k] = ins.clone(); kept[*k] = true; }
        let before = (std::mem::take(&mut self.o), std::mem::replace(&mut self.postponed, postponed));
        self.near = names.iter().map(|(l, name, ..)| (l.clone(), name.clone())).collect();
        self.copied = Some(Copied { from: head + 2, to: w.latch - 1, id, bail: plan.late.is_some(), kept: kept.clone() });
        let mut stop = end.clone();
        let (mut close, mut end_turn) = (String::new(), String::new());
        if let Some(late) = &plan.late {
            stop = "zu".into();
            let mut watches: BTreeSet<Watch> = late.after.values().flatten().copied().collect();
            watches.extend(late.top.iter().map(|x| x.1));
            for (l, _) in &late.start { let _ = write!(o, "nx_u64 zs{l}=0;"); }
            let _ = write!(o, "\n while({i}<{end}){{{count}const nx_i64 zb={i},zu={end}-{i}>NX_TURNS?{i}+NX_TURNS:{end};nx_bool zx=0;");
            for (l, watch) in &late.start { let x = self.var(*l); let _ = write!(o, "{}if(zs{l}>>{})goto zS{id};", watch.join(&format!("zs{l}"), &x).replace("|=", "="), watch.shift()); }
            for x in &watches { let _ = write!(o, "{} {}=0;", x.c(), x.name()); }
            // Lo que vale al empezar cada vuelta es lo que valía al empezar la tanda y lo que deja cada una: mirarlo ahí, y no arriba, deja que el
            // compilador de C cambie de orden las cuentas que lo usan.
            for (l, watch) in &late.top { let text = watch.join(&watch.name(), &self.var(*l)); o += &text; end_turn += &text; }
            for l in &late.locals { let _ = write!(o, "const {} zl{l}={};", self.c(func.locals[*l as usize].ty), self.var(*l)); }
            let mut undo = String::new();
            for (n, q) in late.spots.iter().enumerate() {
                let (text, t) = self.place(q, "0");
                let _ = write!(o, "const {} zq{n}={text};", self.c(t));
                let _ = write!(undo, "{text}=zq{n};");
            }
            for (n, (list, line)) in late.stores.iter().enumerate() {
                let (_, name, c, _, alone) = names.iter().find(|x| x.0 == *list).unwrap();
                if *alone { continue; }
                let at = self.line_at(line, "zb");
                let _ = write!(o, "{c} zk{n}[NX_TURNS];memcpy(zk{n},{name}+({at}),(size_t)(zu-zb)*sizeof({c}));");
                let _ = write!(undo, "memcpy({name}+({at}),zk{n},(size_t)(zu-zb)*sizeof({c}));");
            }
            let bad = watches.iter().map(|x| format!("({}>>{})!=0", x.name(), x.shift())).chain(["zx".into()]).collect::<Vec<_>>().join("||");
            let _ = write!(close, " if(NX_UNLIKELY({bad})){{\nzU{id}:;{undo}{i}=zb;{}goto zS{id};}}}}\n", late.locals.iter().map(|l| format!("{}=zl{l};", self.var(*l))).collect::<String>());
        }
        let (open, back) = if plan.late.is_none() && self.few.contains_key(&head) { (" NX_WHOLE for(;;){", "}".into()) } else { ("", format!("goto zF{id};")) };
        let _ = write!(o, "\n{open}zF{id}:;\n if(!({i}<{stop}))goto zG{id};\n");
        let empty = HashMap::new();
        let after = plan.late.as_ref().map_or(&empty, |l| &l.after);
        let sure = plan.late.as_ref().map(|l| &l.sure);
        let mut skip = 0;
        for k in head + 2..w.latch - 1 {
            if !kept[k] || k < skip { continue; }
            if targets[k] > 0 { let _ = writeln!(self.o, "B{k}_{id}:;"); }
            self.o.push(' ');
            if let Some((d, c, yes, no, stop)) = choice(self.p, &copy, live, targets, k).filter(|x| kept[k + 1] && kept[k + 3] && x.4 <= w.latch - 1 && !after.contains_key(&(k + 1)) && !after.contains_key(&(k + 3))) {
                let t = func.locals[d as usize].ty;
                let c = self.val(c, crate::types::BOOL).text;
                let (yes, no) = (self.val(&yes, t).text, self.val(&no, t).text);
                let _ = writeln!(self.o, "{}=NX_EITHER({c})?{yes}:{no};", self.base(d));
                skip = stop;
                continue;
            }
            let loc = func.locs.get(k).copied().unwrap_or_default();
            if let Some((g, n)) = plan.fours.iter().enumerate().find_map(|(g, x)| Some((g, x.at.iter().position(|y| y.0 == k)?))) && let Inst::Store(q, v) = &copy.code[k] {
                let at = plan.fours[g].at[n].1;
                let (text, t) = self.place(q, "0");
                if at == 0 { let _ = write!(self.o, "uint8_t* const zj{g}=&{text};"); }
                let v = self.val(v, t).text;
                let _ = write!(self.o, "const uint32_t zj{g}_{at}=(uint8_t)({v});");
                if n == 3 { let _ = write!(self.o, "nx_put4(zj{g},zj{g}_0,zj{g}_1,zj{g}_2,zj{g}_3);"); }
            } else if let Inst::Push(q, v) = &copy.code[k] && let Some(at) = grown.iter_mut().find(|x| x.0 == *q) {
                let v = self.val(v, plan.grown.iter().find(|g| g.place == *q).unwrap().item).text;
                let _ = write!(self.o, "{}{}]={v};", at.1, at.2);
                at.2 += 1;
            } else if sure.is_some_and(|s| s.contains(&k)) { let text = self.one_by_one(&copy.code[k]); self.o += &text; } else { self.inst(k, &copy.code[k], loc); }
            if let (Some(all), Some(d)) = (after.get(&k), func.code[k].dst()) { for x in all { let text = x.join(&x.name(), &self.var(d)); self.o += &text; } }
            self.o.push('\n');
        }
        debug_assert!(self.waiting.is_empty());
        self.copied = None;
        self.near.clear();
        let made = std::mem::replace(&mut self.o, before.0);
        self.postponed = before.1;
        // La última instrucción, sumar uno a `i`, es a donde salta un `continue`.
        let _ = write!(o, "{made}B{}_{id}:;\n {end_turn}{i}={i}+1;\n {back}\nzG{id}:;\n{close}{count} }}\nzS{id}:;\n", w.latch - 1);
        self.o += &o;
    }

    /// Una cuenta que no se puede dar por buena de antemano: si se sale, se apunta.
    fn one_by_one(&mut self, ins: &Inst) -> String {
        match ins {
            Inst::Bin(d, op, a, b, t) => {
                let (x, y) = (self.val(a, *t).text, self.val(b, *t).text);
                let k = kind(self.p, *t).unwrap();
                format!("zx|=nx_{}_{}({x},{y},&{});", match op { Bin::Add => "add", Bin::Sub => "sub", _ => "mul" }, k.name(), self.var(*d))
            }
            Inst::Cast(d, a, from) => {
                let x = self.val(a, *from).text;
                let to = self.local(*d).ty;
                let (kf, kd) = (kind(self.p, *from).unwrap(), kind(self.p, to).unwrap());
                let ((flo, fhi), (lo, hi)) = (kf.range(), kd.range());
                let mut bad = vec![];
                if flo < lo { bad.push(format!("{x}<{}", int_literal(kf, lo))); }
                if fhi > hi { bad.push(format!("{x}>{}", int_literal(kf, hi))); }
                format!("zx|={};{}=({}){x};", bad.join("|"), self.var(*d), self.c(to))
            }
            _ => unreachable!("solo sumas, restas, productos y conversiones"),
        }
    }

    /// Lo que vale una línea con `i` en `at`, ya sabiendo que no se desborda.
    fn line_at(&mut self, line: &Line, at: &str) -> String {
        match line {
            Line::I => at.into(),
            Line::Fixed(l) => self.base(*l),
            Line::Num(n) => int_literal(IntKind::I64, *n),
            Line::Len(q) => { let mut none = String::new(); let mut e = Ends { o: &mut none, seen: HashMap::new(), id: 0, n: 0 }; self.steady_place(&mut e, q).0 + ".n" }
            Line::Add(a, b) => format!("({}+{})", self.line_at(a, at), self.line_at(b, at)),
            Line::Sub(a, b) => format!("({}-{})", self.line_at(a, at), self.line_at(b, at)),
            Line::Mul(a, b) => format!("({}*{})", self.line_at(a, at), self.line_at(b, at)),
        }
    }
    /// Lo mismo en uno de los dos extremos, comprobando cada cuenta.
    fn ends(&mut self, e: &mut Ends, line: &Rc<Line>, last: bool) -> String {
        match &**line {
            Line::I => return if last { "ze".into() } else { "za".into() },
            Line::Fixed(l) => return self.base(*l),
            Line::Num(n) => return int_literal(IntKind::I64, *n),
            Line::Len(q) => return self.steady_place(e, q).0 + ".n",
            _ => {}
        }
        let key = (line.clone(), last && line.moves());
        if let Some(x) = e.seen.get(&key) { return x.clone(); }
        let (name, a, b) = match &**line { Line::Add(a, b) => ("add", a, b), Line::Sub(a, b) => ("sub", a, b), Line::Mul(a, b) => ("mul", a, b), _ => unreachable!() };
        let (a, b) = (self.ends(e, a, last), self.ends(e, b, last));
        let made = format!("zt{}", e.n);
        e.n += 1;
        let _ = write!(e.o, "nx_i64 {made};if(nx_{name}_I64({a},{b},&{made}))goto zS{};", e.id);
        e.seen.insert(key, made.clone());
        made
    }
    fn demand(&mut self, e: &mut Ends, n: &Need) {
        let (line, id) = (match n { Need::Inside(l, _) | Need::Between(l, ..) | Need::Fits(l) => l.clone(), }, e.id);
        for last in [false, true] {
            if last && !line.moves() { break; }
            match n {
                Need::Fits(_) => { self.ends(e, &line, last); }
                Need::Between(_, lo, hi) => {
                    let x = self.ends(e, &line, last);
                    let (min, max) = IntKind::I64.range();
                    if *lo > min { let _ = write!(e.o, "if({x}<{})goto zS{id};", int_literal(IntKind::I64, *lo)); }
                    if *hi < max { let _ = write!(e.o, "if({x}>{})goto zS{id};", int_literal(IntKind::I64, *hi)); }
                }
                Need::Inside(_, list) => {
                    let x = self.ends(e, &line, last);
                    let (text, _) = self.steady_place(e, list);
                    let _ = write!(e.o, "if((nx_u64){x}>=(nx_u64){text}.n)goto zS{id};");
                }
            }
        }
    }
    /// Un lugar que no cambia. Sus índices ya se han pedido antes: van delante en la lista de lo que hace falta.
    fn steady_place(&mut self, e: &mut Ends, q: &Place2) -> (String, T) {
        let (mut text, mut t) = (self.base(q.base), self.local(q.base).ty);
        for step in &q.steps {
            match (step, self.def(t)) {
                (Step::Field(i), TyDef::Struct { fields, .. }) => { let _ = write!(text, ".f{i}"); t = fields[*i as usize].1; }
                (Step::Payload(v, i), TyDef::Enum { variants, .. }) => { let _ = write!(text, ".u.v{v}.f{i}"); t = variants[*v as usize].1[*i as usize]; }
                (Step::At(line), d @ (TyDef::List(x) | TyDef::Slice(x) | TyDef::Array(x, _))) => {
                    let items = if matches!(d, TyDef::Array(..)) { "a" } else { "p" };
                    let (x, line) = (*x, line.clone());
                    let at = self.ends(e, &line, false);
                    let _ = write!(text, ".{items}[{at}]");
                    t = x;
                }
                (step, d) => unreachable!("{step:?} de {d:?}"),
            }
        }
        (text, t)
    }
    /// Si los elementos de este sitio ya están a mano, el nombre que tienen.
    pub fn at_hand(&self, base: L, steps: &[Proj]) -> Option<&str> {
        self.near.iter().find(|(l, _)| l.base == base && l.steps.len() == steps.len() && l.steps.iter().zip(steps).all(|(a, b)| match (a, b) {
            (Step::Field(i), Proj::Field(j)) => i == j,
            (Step::Payload(v, i), Proj::Payload(w, j)) => v == w && i == j,
            (Step::At(x), Proj::At(Opnd::Local(l))) => **x == Line::Fixed(*l),
            (Step::At(x), Proj::At(Opnd::Const(Const::Int(n)))) => **x == Line::Num(*n),
            _ => false,
        })).map(|x| x.1.as_str())
    }
}

fn same(a: &Inst, b: &Inst) -> bool { match (a, b) { (Inst::Bin(_, x, ..), Inst::Bin(_, y, ..)) => x == y, _ => true } }

struct Ends<'o> { o: &'o mut String, seen: HashMap<(Rc<Line>, bool), String>, id: usize, n: usize }

/// Dónde está la copia que se escribe: sus saltos van a sus propias etiquetas.
pub struct Copied { from: usize, to: usize, id: usize, bail: bool, kept: Vec<bool> }
impl Copied {
    pub fn label(&self, to: u32) -> String {
        let k = to as usize;
        if (self.from..self.to).contains(&k) && self.kept[k] || k == self.to { format!("B{k}_{}", self.id) } else if self.bail { format!("zU{}", self.id) } else { format!("B{k}") }
    }
    /// ¿La instrucción siguiente de verdad es esa?
    pub fn next(&self, index: usize, to: u32) -> bool { to as usize == index + 1 && (to as usize == self.to || self.kept[to as usize]) }
}

impl Watch {
    fn name(&self) -> String { format!("zw{}{}{}", if self.signed { "i" } else { "u" }, self.kind, format_args!("_{}", self.bits)) }
    fn c(&self) -> &'static str { if self.kind == 64 { "nx_u64" } else { "uint32_t" } }
    fn shift(&self) -> u32 { if self.signed { self.bits + 1 } else { self.bits } }
    fn join(&self, to: &str, x: &str) -> String {
        if self.signed { format!("{to}|=({c})({x})+(({c})1<<{});", self.bits, c = self.c()) } else { format!("{to}|=({})({x});", self.c()) }
    }
}
