//! `Slice<T>`: una vista de una parte de una lista, de un `Array` o de otra vista. Es un puntero al primer elemento y
//! cuántos hay, así que se pasa por valor, y lo que mira queda prestado mientras exista.
use super::*;

pub(super) const LOOKS: &str = "una vista mira sus elementos";

/// Una vista recién hecha: dónde está, de qué lugar sale y si ese lugar acaba con la sentencia.
pub(super) struct View { pub(super) at: L, pub(super) of: Place, pub(super) temp: bool }

/// `xs[a..<b]`: de qué se toma y los límites.
fn part(e: &Expr) -> (&Expr, Option<(&Expr, &Expr, bool)>) {
    match &e.kind {
        ExprKind::Index(b, i) if let ExprKind::Range { lo, hi, inclusive } = &i.kind => (b, Some((lo, hi, *inclusive))),
        _ => (e, None),
    }
}
pub(super) fn is_part(e: &Expr) -> bool { part(e).1.is_some() }

impl Lower<'_> {
    /// La vista que da `e` donde se espera una. `el`: el tipo de sus elementos, si se sabe. `None`: `e` no termina.
    pub(super) fn view_of(&mut self, e: &Expr, edit: bool, el: Option<T>, snapshot: bool) -> Out<Option<View>> {
        let e = match &e.kind { ExprKind::Access(Mode::View, x) => x, _ => e };
        let (b, range) = part(e);
        // Unos elementos escritos ahí mismo, o lo que da una llamada, son una lista mientras no se diga otra cosa.
        let want = el.map(|t| self.c.list(t));
        let snapshot = snapshot || range.is_some_and(|(lo, hi, _)| has_effects(lo) || has_effects(hi));
        let v = match &b.kind {
            ExprKind::Name(_) | ExprKind::Field(..) | ExprKind::Index(..) => self.place_expr(b, snapshot)?,
            ExprKind::Call(f, a) if row_call(f, a).is_some() => self.place_expr(b, snapshot)?,
            _ => self.expr(b, want)?,
        };
        if v.ty == NEVER { return Ok(None); }
        let v = if self.regional(v.ty).is_some() { self.list_in(v) } else { v };
        if self.c.raw_of(v.ty).is_some() {
            self.trusted(b.span, "mirar dentro de un bloque")?;
            if range.is_none() { return self.err(b.span, "NX-E0102", "de un bloque se miran los sitios que se digan, porque puede haberlos vacíos").help2("los llenos seguidos desde el primero: `bloque[0..<mem.Filled(bloque)]`"); }
        }
        let have = self.c.items(v.ty).or_else(|| self.c.raw_of(v.ty));
        if have.is_none() || el.is_some_and(|t| have != Some(t)) {
            let Some(t) = el.or(have) else {
                let d = self.diag(b.span, "NX-E0102", format!("se esperaba una lista, un `Array` o un `Slice`, y hay `{}`", self.n(v.ty)));
                return Err(self.instead(d, v.ty, &[]));
            };
            let d = self.diag(b.span, "NX-E0102", format!("se esperaba `Slice<{}>` y hay `{}`", self.n(t), self.n(v.ty)));
            return Err(self.instead(d, v.ty, &[]));
        }
        self.see(v, range, edit, e.span)
    }
    /// La vista de `v`, que ya se sabe que tiene elementos.
    pub(super) fn see(&mut self, v: Val, range: Option<(&Expr, &Expr, bool)>, edit: bool, s: Span) -> Out<Option<View>> {
        let el = self.c.items(v.ty).or_else(|| self.c.raw_of(v.ty)).expect("elementos");
        let temp = v.temp || !matches!(v.k, VK::Place(_));
        let of = self.place(v);
        if edit {
            if temp { return self.err(s, "NX-E0105", "`edit` va delante de una variable, un campo o un elemento").help2("si es un valor nuevo, guárdalo antes: `var x = …;` y `edit x`"); }
            self.can_edit(&of, s)?;
        }
        let zero = Opnd::Const(Const::Int(0));
        let (from, n) = match range {
            Some((lo, hi, inclusive)) => {
                let Some((a, end)) = self.bounds(&of, temp, lo, hi, inclusive, s)? else { return Ok(None) };
                let n = self.tmp(I64);
                self.emit(Inst::Bin(n, Bin::WrapSub, Opnd::Local(end), a.clone(), I64));
                (a, n)
            }
            None => { let n = self.tmp(I64); self.emit(Inst::Len(n, of.clone())); (zero, n) }
        };
        let t = self.c.slice(el);
        let at = self.tmp(t);
        self.emit(Inst::Slice(at, of.clone(), from, Opnd::Local(n)));
        self.sliced.push((at, of.clone(), edit));
        if edit { self.facts.cuts.insert(at); }
        Ok(Some(View { at, of, temp }))
    }
    /// Otra vista de lo mismo que mira la que hay en `p`.
    pub(super) fn again(&mut self, p: &Place, t: T, edit: bool) -> IArg {
        let l = self.tmp(t);
        self.emit(Inst::Copy(l, p.clone()));
        self.sliced.push((l, p.clone(), edit));
        if edit { self.facts.cuts.insert(l); }
        IArg::Val(Opnd::Local(l))
    }
    /// De dónde sale la vista que se pasa como argumento.
    pub(super) fn seen(&self, a: &IArg) -> Option<&(L, Place, bool)> {
        let IArg::Val(Opnd::Local(l)) = a else { return None };
        self.sliced.iter().rev().find(|x| x.0 == *l)
    }

    /// Comprueba los límites de `p[lo..<hi]` y da dónde empieza y dónde acaba, sin incluirlo.
    pub(super) fn bounds(&mut self, p: &Place, temp: bool, lo: &Expr, hi: &Expr, inclusive: bool, s: Span) -> Out<Option<(Opnd, L)>> {
        let mark = self.borrows.len();
        if !temp { self.borrows.push(Borrow { place: p.clone(), excl: false, why: "se está leyendo una parte", owner: None }); }
        let mut ends = vec![];
        for x in [lo, hi] {
            let v = self.expr(x, Some(I64))?;
            self.expect(&v, I64, x.span)?;
            if v.ty == NEVER { return Ok(None); }
            ends.push(self.held(v, true, x.span)?);
        }
        self.borrows.truncate(mark);
        self.at = s;
        let (a, b) = (ends[0].clone(), ends[1].clone());
        let of = self.c.place_ty(&self.locals, p);
        if self.c.raw_of(of).is_some() {
            // Los sitios de un bloque, además, tienen que tener valor.
            let (end, u) = (self.tmp(I64), self.tmp(UNIT));
            self.emit(if inclusive { Inst::Bin(end, Bin::WrapAdd, b, Opnd::Const(Const::Int(1)), I64) } else { Inst::Store(Place::local(end), b) });
            self.emit(Inst::Raw(u, crate::ir::RawOp::Span, Some(p.clone()), vec![a.clone(), Opnd::Local(end)]));
            return Ok(Some((a, end)));
        }
        let (n, c) = (self.tmp(I64), self.tmp(BOOL));
        self.emit(Inst::Len(n, p.clone()));
        // Dentro: 0 <= a <= fin <= n, donde el fin de `a..=b` es b + 1.
        let mut bad = vec![];
        let zero = Opnd::Const(Const::Int(0));
        let one = Opnd::Const(Const::Int(1));
        let end = self.tmp(I64);
        for (op, x, y) in [(Bin::Ge, a.clone(), zero), (if inclusive { Bin::Lt } else { Bin::Le }, b.clone(), Opnd::Local(n))] {
            self.emit(Inst::Bin(c, op, x, y, I64));
            bad.push(self.br_false(Opnd::Local(c)));
        }
        // `a..=a-1` está vacía. `b` no llega al máximo: ya se vio que es menor que la longitud.
        if inclusive { self.emit(Inst::Bin(end, Bin::WrapAdd, b.clone(), one, I64)); } else { self.emit(Inst::Store(Place::local(end), b.clone())); }
        self.emit(Inst::Bin(c, Bin::Le, a.clone(), Opnd::Local(end), I64));
        bad.push(self.br_false(Opnd::Local(c)));
        let ok = self.jump();
        for x in bad { self.patch(x); }
        let mut text = vec![];
        for (t, x) in [("porción ", None), ("", Some(a.clone())), (if inclusive { "..=" } else { "..<" }, None), ("", Some(b)), (" fuera de rango (longitud ", None), ("", Some(Opnd::Local(n))), (")", None)] {
            let l = self.tmp(STRING);
            match x { None => { self.emit(Inst::Const(l, Const::Str(t.into()))); } Some(x) => { let k = match x { Opnd::Local(k) => k, Opnd::Const(c) => { let k = self.tmp(I64); self.emit(Inst::Const(k, c)); k } }; self.emit(Inst::Format(l, Place::local(k))); } }
            text.push(Place::local(l));
        }
        let m = self.tmp(STRING);
        self.emit(Inst::Concat(m, text));
        self.emit(Inst::Fault(Opnd::Local(m)));
        self.patch(ok);
        Ok(Some((a, end)))
    }

    /// `let s: Slice<T> = xs[a..<b];`: lo que mira queda prestado mientras exista `s`.
    pub(super) fn let_view(&mut self, mutable: bool, name: &Ident, value: &Expr, t: T) -> Out<()> {
        let (cm, bm) = (self.cleanup.len(), self.borrows.len());
        if self.session.is_some() && self.depth == 0 { return self.err(value.span, "NX-E0006", "la consola todavía no guarda vistas").help2("úsala en la misma entrada, dentro de una función o de `{ … }`; o guarda una copia: `let parte = xs[0..<2];`"); }
        let kind = if mutable { VarKind::Var } else { VarKind::Let };
        let l = match self.view_of(value, false, self.c.items(t), false)? {
            None => self.local(t, false, None),
            Some(v) => {
                if v.temp { return self.err(value.span, "NX-E1104", "esta vista miraría un valor que acaba con esta sentencia").help2("guárdalo antes: `let xs = …;` y después `let s: Slice<…> = xs[…];`"); }
                self.borrows.truncate(bm);
                let base = self.root(v.of.base);
                let proj = if base == v.of.base { v.of.proj } else { vec![] };
                self.borrows.push(Borrow { place: Place { base, proj }, excl: false, why: LOOKS, owner: Some(v.at) });
                v.at
            }
        };
        self.locals[l as usize].name = Some(name.name.clone());
        self.end_temps(cm);
        self.vars.push(Var { name: name.name.clone(), local: l, ty: t, kind });
        Ok(())
    }
}
