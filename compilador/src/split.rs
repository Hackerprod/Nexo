//! Tablas por columnas. Todo el lenguaje trata una `Table<T, layout: Soa>` como si guardara una
//! lista de filas, igual que `Aos`: por eso los permisos, los contratos y los errores son los
//! mismos en las dos. Este paso, el último antes de ejecutar, cambia cada `filas[i].campo` por
//! `columna[i]`.
//!
//! Una fila entera no existe en memoria. Donde hace falta un puntero a ella se monta con
//! `Gather`, que no copia lo que cuelga de sus campos ni reserva nada.
use crate::ast::AdtBody;
use crate::check::Checker;
use crate::ir::*;
use crate::types::*;
use std::collections::HashMap;

/// Las columnas de una tabla y el tipo de su fila.
#[derive(Clone)]
struct Rows { cols: Vec<Place>, tys: Vec<T>, row: T, table: T }
enum Spot { Plain(Place), Rows(Rows), Row(Rows, Proj) }

impl Checker {
    /// Los tipos de las columnas, si esta tabla se guarda por columnas: los campos de `T`. Lo que
    /// no es un struct con campos tiene una sola columna y no necesita nada de esto.
    pub fn columns(&mut self, t: T) -> Option<Vec<T>> {
        let s = self.special;
        let Ty::Adt(a, args) = self.types.get(t).clone() else { return None };
        if !(Some(a) == s.table || Some(a) == s.view) || !matches!(self.types.get(args[1]), Ty::Adt(l, _) if Some(*l) == s.soa) { return None; }
        let Ty::Adt(r, ra) = self.types.get(args[0]).clone() else { return None };
        if self.types.has_param(args[0]) || !matches!(self.adts[r].decl.body, AdtBody::Struct(_)) || s.has(r) { return None; }
        let parts = self.parts(r, &ra, 0);
        (!parts.is_empty()).then_some(parts)
    }
    /// Pasa a columnas la función `f`.
    pub fn split_tables(&mut self, f: usize) {
        if self.special.table.is_none() { return; }
        let Some(func) = self.funcs[f].take() else { return };
        let (code, locs) = (func.code, func.locs);
        let mut s = Split { c: self, locals: func.locals, code: vec![], locs: vec![], at: Loc::default(), rows: HashMap::new(), row: HashMap::new(), old: vec![] };
        let mut to = Vec::with_capacity(code.len() + 1);
        for (i, at) in code.into_iter().zip(locs) { to.push(s.code.len() as u32); s.at = at; s.inst(i); }
        to.push(s.code.len() as u32);
        for k in std::mem::take(&mut s.old) {
            match &mut s.code[k] { Inst::Jump(t) => *t = to[*t as usize], Inst::Br(_, a, b) => { *a = to[*a as usize]; *b = to[*b as usize]; } _ => unreachable!() }
        }
        let (locals, code, locs) = (s.locals, s.code, s.locs);
        self.funcs[f] = Some(Func { locals, code, locs, ..func });
    }
}

struct Split<'c> {
    c: &'c mut Checker,
    locals: Vec<Local>,
    code: Vec<Inst>,
    locs: Vec<Loc>,
    at: Loc,
    /// Locales que nombran las filas de una tabla (`Peek`) o una de ellas (`Ref`).
    rows: HashMap<L, Rows>,
    row: HashMap<L, (Rows, Proj)>,
    /// Saltos escritos con la numeración de antes.
    old: Vec<usize>,
}

fn part(p: &Place, x: Proj) -> Place { let mut p = p.clone(); p.proj.push(x); p }

impl Split<'_> {
    fn emit(&mut self, i: Inst) -> usize { self.code.push(i); self.locs.push(self.at); self.code.len() - 1 }
    fn local(&mut self, ty: T, is_ref: bool) -> L { self.locals.push(Local { ty, is_ref, name: None }); self.locals.len() as L - 1 }

    fn spot(&mut self, p: &Place) -> Spot {
        let mut at = if let Some(r) = self.rows.get(&p.base) { Spot::Rows(r.clone()) }
            else if let Some((r, i)) = self.row.get(&p.base) { Spot::Row(r.clone(), i.clone()) }
            else { Spot::Plain(Place::local(p.base)) };
        let mut t = self.locals[p.base as usize].ty;
        for x in &p.proj {
            at = match at {
                Spot::Plain(q) => {
                    if let Some(tys) = self.c.columns(t) {
                        let Ty::Adt(_, args) = self.c.types.get(t) else { unreachable!() };
                        Spot::Rows(Rows { cols: (0..tys.len()).map(|k| part(&q, Proj::Field(k as u32))).collect(), row: args[0], tys, table: t })
                    } else { t = self.c.inside_ty(t, x); Spot::Plain(part(&q, x.clone())) }
                }
                Spot::Rows(r) => Spot::Row(r, x.clone()),
                Spot::Row(r, i) => {
                    let Proj::Field(k) = x else { unreachable!("proyección de una fila") };
                    t = r.tys[*k as usize];
                    Spot::Plain(part(&r.cols[*k as usize], i))
                }
            };
        }
        at
    }
    /// El lugar en memoria. Una fila entera se monta aparte, para leerla.
    fn place(&mut self, p: &Place) -> Place {
        match self.spot(p) {
            Spot::Plain(p) => p,
            Spot::Row(r, i) => {
                let l = self.local(r.row, true);
                self.emit(Inst::Gather(l, r.cols.iter().map(|c| part(c, i.clone())).collect()));
                Place::local(l)
            }
            Spot::Rows(_) => unreachable!("las filas de una tabla por columnas no son una lista"),
        }
    }
    fn whole(&mut self, v: Vec<Place>) -> Vec<Place> {
        let [p] = v.as_slice() else { return v.iter().map(|p| self.place(p)).collect() };
        match self.spot(p) {
            Spot::Row(r, i) => r.cols.iter().map(|c| part(c, i.clone())).collect(),
            Spot::Plain(p) => vec![p],
            Spot::Rows(_) => unreachable!("filas"),
        }
    }
    fn args(&mut self, a: Vec<Arg>) -> Vec<Arg> { a.into_iter().map(|a| match a { Arg::Ref(p) => Arg::Ref(self.place(&p)), a => a }).collect() }
    fn index(&mut self, i: &Proj) -> Proj { match i { Proj::Index(o) | Proj::At(o) => Proj::At(o.clone()), Proj::Field(_) | Proj::Payload(..) => unreachable!("fila") } }

    /// Los campos de un struct propio, cada uno en su local. El struct queda vacío.
    fn apart(&mut self, o: &Opnd, tys: &[T]) -> Vec<L> {
        let Opnd::Local(s) = o else { unreachable!("fila") };
        tys.iter().enumerate().map(|(k, t)| { let l = self.local(*t, false); self.emit(Inst::Take(l, part(&Place::local(*s), Proj::Field(k as u32)))); l }).collect()
    }

    fn inst(&mut self, i: Inst) {
        use Inst::*;
        let out = match i {
            Jump(_) | Br(..) => { let k = self.emit(i); self.old.push(k); return; }
            Slice(l, p, a, b) => { let p = self.place(&p); Slice(l, p, a, b) }
            Peek(l, p) => match self.spot(&p) {
                Spot::Rows(mut r) => {
                    for (c, t) in r.cols.iter_mut().zip(&r.tys) {
                        let t = self.c.list(*t);
                        let h = self.local(t, false);
                        self.emit(Peek(h, c.clone()));
                        *c = Place::local(h);
                    }
                    self.rows.insert(l, r);
                    return;
                }
                Spot::Plain(p) => Peek(l, p),
                Spot::Row(..) => unreachable!("fila"),
            },
            Ref(l, p) => match self.spot(&p) {
                Spot::Row(mut r, i) => {
                    // Los índices pueden cambiar luego: la fila es la de ahora.
                    if r.cols[0].proj.iter().any(|x| matches!(x, Proj::Index(_) | Proj::At(_))) {
                        let mut of = r.cols[0].clone();
                        of.proj.pop();
                        let k = self.local(r.table, true);
                        self.emit(Ref(k, of));
                        r.cols = (0..r.tys.len()).map(|c| Place { base: k, proj: vec![Proj::Field(c as u32)] }).collect();
                    }
                    let i = match i {
                        Proj::Index(Opnd::Local(x)) | Proj::At(Opnd::Local(x)) => {
                            let j = self.local(self.locals[x as usize].ty, false);
                            if matches!(i, Proj::Index(_)) { let k = self.local(r.tys[0], true); self.emit(Ref(k, part(&r.cols[0], i))); }
                            self.emit(Copy(j, Place::local(x)));
                            Proj::At(Opnd::Local(j))
                        }
                        i => { let k = self.local(r.tys[0], true); self.emit(Ref(k, part(&r.cols[0], i.clone()))); self.index(&i) }
                    };
                    self.row.insert(l, (r, i));
                    return;
                }
                Spot::Plain(p) => Ref(l, p),
                Spot::Rows(_) => unreachable!("filas"),
            },
            Take(l, p) => match self.spot(&p) {
                Spot::Row(r, i) => {
                    let parts = r.cols.iter().zip(&r.tys).map(|(c, t)| { let k = self.local(*t, false); self.emit(Take(k, part(c, i.clone()))); Opnd::Local(k) }).collect();
                    MakeStruct(l, parts)
                }
                _ => { let p = self.place(&p); Take(l, p) }
            },
            Store(p, o) => match self.spot(&p) {
                Spot::Row(r, i) => {
                    let parts = self.apart(&o, &r.tys);
                    for (c, k) in r.cols.iter().zip(parts) { self.emit(Store(part(c, i.clone()), Opnd::Local(k))); }
                    return;
                }
                _ => { let p = self.place(&p); Store(p, o) }
            },
            Drop(p) => match self.spot(&p) {
                Spot::Row(r, i) => {
                    for (c, t) in r.cols.iter().zip(&r.tys).rev() { if !self.c.types.scalar(*t) { self.emit(Drop(part(c, i.clone()))); } }
                    return;
                }
                _ => { let p = self.place(&p); Drop(p) }
            },
            Len(l, p) => match self.spot(&p) { Spot::Rows(r) => Len(l, r.cols[0].clone()), _ => { let p = self.place(&p); Len(l, p) } },
            Push(p, o) => match self.spot(&p) {
                Spot::Rows(r) => {
                    let parts = self.apart(&o, &r.tys);
                    for (c, k) in r.cols.into_iter().zip(parts) { self.emit(Push(c, Opnd::Local(k))); }
                    return;
                }
                _ => { let p = self.place(&p); Push(p, o) }
            },
            Extend(p, q) => { let (p, q) = (self.place(&p), self.place(&q)); Extend(p, q) }
            Pop(l, p) => match self.spot(&p) { Spot::Rows(r) => { self.pop(l, r); return; } _ => { let p = self.place(&p); Pop(l, p) } },
            MakeStruct(l, o) => match self.c.columns(self.locals[l as usize].ty) { Some(tys) => { self.transpose(l, &o[0], tys); return; } None => MakeStruct(l, o) },
            Gather(l, v) => { let v = self.whole(v); Gather(l, v) }
            Wrap(l, k, p) => { let p = self.place(&p); Wrap(l, k, p) }
            Scatter(v, l) => { let v = self.whole(v); Scatter(v, l) }
            Copy(l, p) => { let p = self.place(&p); Copy(l, p) }
            Eq(l, p, q) => { let (p, q) = (self.place(&p), self.place(&q)); Eq(l, p, q) }
            Cmp(l, p, q) => { let (p, q) = (self.place(&p), self.place(&q)); Cmp(l, p, q) }
            Hash(l, p) => { let p = self.place(&p); Hash(l, p) }
            Format(l, p) => { let p = self.place(&p); Format(l, p) }
            Print(p) => { let p = self.place(&p); Print(p) }
            Concat(l, v) => { let v = v.iter().map(|p| self.place(p)).collect(); Concat(l, v) }
            Live(l, p) => { let p = self.place(&p); Live(l, p) }
            Unique(p) => { let p = self.place(&p); Unique(p) }
            Alone(l, p) => { let p = self.place(&p); Alone(l, p) }
            Poll(l, p) => { let p = self.place(&p); Poll(l, p) }
            Finish(l, p) => { let p = self.place(&p); Finish(l, p) }
            Lock(l, p) => { let p = self.place(&p); Lock(l, p) }
            Last(l, p) => { let p = self.place(&p); Last(l, p) }
            Tag(l, p) => { let p = self.place(&p); Tag(l, p) }
            Next(l, p) => { let p = self.place(&p); Next(l, p) }
            MakeRegional(l, p) => { let p = self.place(&p); MakeRegional(l, p) }
            Room(l, p, o) => { let p = self.place(&p); Room(l, p, o) }
            Raw(l, op, p, v) => { let p = p.map(|p| self.place(&p)); Raw(l, op, p, v) }
            Left(l, p) => { let p = self.place(&p); Left(l, p) }
            MakeClosure(l, a) => { let a = self.args(a); MakeClosure(l, a) }
            MakeGen(l, a) => { let a = self.args(a); MakeGen(l, a) }
            MakeFuture(l, f, a, c) => { let a = self.args(a); MakeFuture(l, f, a, c) }
            Call(l, f, a) => { let a = self.args(a); Call(l, f, a) }
            CallExt(l, n, a) => { let a = self.args(a); CallExt(l, n, a) }
            CallC(l, n, a) => { let a = self.args(a); CallC(l, n, a) }
            i @ (Const(..) | Static(..) | Bin(..) | Un(..) | Cast(..) | Trunc(..) | MakeEnum(..) | MakeList(..) | OpenRegion(..) | Ret(_) | Yield(_) | Fault(_) | Keep(..) | Fetch(..) | Runs(..)) => i,
        };
        self.emit(out);
    }

    /// Todas las columnas miden lo mismo: la primera dice si queda algo.
    fn pop(&mut self, l: L, r: Rows) {
        let mut got = vec![];
        for (c, t) in r.cols.iter().zip(&r.tys) { let o = self.c.mk_option(*t); let k = self.local(o, false); self.emit(Inst::Pop(k, c.clone())); got.push(k); }
        let (tag, yes) = (self.local(I64, false), self.local(BOOL, false));
        self.emit(Inst::Tag(tag, Place::local(got[0])));
        self.emit(Inst::Bin(yes, Bin::Eq, Opnd::Local(tag), Opnd::Const(Const::Int(1)), I64));
        let br = self.emit(Inst::Br(Opnd::Local(yes), 0, 0));
        let some = self.code.len() as u32;
        let parts = got.iter().zip(&r.tys).map(|(k, t)| { let x = self.local(*t, false); self.emit(Inst::Take(x, Place { base: *k, proj: vec![Proj::Payload(1, 0)] })); Opnd::Local(x) }).collect();
        let s = self.local(r.row, false);
        self.emit(Inst::MakeStruct(s, parts));
        self.emit(Inst::MakeEnum(l, 1, vec![Opnd::Local(s)]));
        let end = self.emit(Inst::Jump(0));
        let none = self.emit(Inst::MakeEnum(l, 0, vec![])) as u32;
        self.code[br] = Inst::Br(Opnd::Local(yes), some, none);
        self.code[end] = Inst::Jump(none + 1);
    }
    /// Hace la tabla `l` con las filas de la lista `from`, que se gasta.
    fn transpose(&mut self, l: L, from: &Opnd, tys: Vec<T>) {
        let Opnd::Local(from) = *from else { unreachable!("filas") };
        let cols: Vec<L> = tys.iter().map(|t| { let a = self.c.list(*t); let c = self.local(a, false); self.emit(Inst::MakeList(c, vec![])); c }).collect();
        let (i, n, c) = (self.local(I64, false), self.local(I64, false), self.local(BOOL, false));
        self.emit(Inst::Len(n, Place::local(from)));
        self.emit(Inst::Const(i, Const::Int(0)));
        let top = self.emit(Inst::Bin(c, Bin::Lt, Opnd::Local(i), Opnd::Local(n), I64)) as u32;
        let br = self.emit(Inst::Br(Opnd::Local(c), top + 2, 0));
        for (k, (col, t)) in cols.iter().zip(&tys).enumerate() {
            let x = self.local(*t, false);
            self.emit(Inst::Take(x, Place { base: from, proj: vec![Proj::At(Opnd::Local(i)), Proj::Field(k as u32)] }));
            self.emit(Inst::Push(Place::local(*col), Opnd::Local(x)));
        }
        self.emit(Inst::Bin(i, Bin::WrapAdd, Opnd::Local(i), Opnd::Const(Const::Int(1)), I64));
        self.emit(Inst::Jump(top));
        let out = self.emit(Inst::Drop(Place::local(from))) as u32;
        self.code[br] = Inst::Br(Opnd::Local(c), top + 2, out);
        self.emit(Inst::MakeStruct(l, cols.into_iter().map(Opnd::Local).collect()));
    }
}
