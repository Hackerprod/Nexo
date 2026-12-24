//! `match`: pruebas, enlaces y exhaustividad.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Own { View, Edit, Owned }

/// Patrón normalizado para la exhaustividad.
#[derive(Clone, Debug)]
enum Pt { Any, Ctor(usize, Vec<Pt>), /** Número o texto, tal como se escribe. */ Lit(String) }

struct Bind { name: Ident, mode: Mode, place: Place, ty: T }

impl Lower<'_> {
    pub(super) fn match_(&mut self, e: &Expr, arms: &[Arm], span: Span, is_expr: bool, want: Option<T>) -> Out<Option<Val>> {
        let bm = self.borrows.len();
        let (own, v) = match &e.kind {
            ExprKind::Access(Mode::Edit, x) if !matches!(&x.kind, ExprKind::Call(f, a) if row_call(f, a).is_none()) => {
                let v = self.place_expr(x, true)?;
                let VK::Place(p) = &v.k else { return self.err(x.span, "NX-E0105", "`edit` va delante de una variable, un campo o un elemento").help2("si es un valor nuevo, guárdalo antes: `var x = …;` y `edit x`"); };
                self.can_edit(p, x.span)?;
                (Own::Edit, v)
            }
            ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Name(_) => { let v = self.place_expr(e, true)?; (if v.temp { Own::Owned } else { Own::View }, v) }
            _ => { let v = self.expr(e, None)?; (if matches!(v.k, VK::Place(_)) && !v.temp { Own::View } else { Own::Owned }, v) }
        };
        // De lo compartido no se saca nada, aunque el resto sea de usar y tirar.
        let own = if own == Own::Owned && let VK::Place(p) = &v.k && self.in_shared(p) { Own::View } else { own };
        let ty = v.ty;
        let p = if self.c.types.scalar(ty) && own != Own::Edit {
            let o = self.scalar(v);
            let l = self.tmp(ty);
            self.emit(Inst::Store(Place::local(l), o));
            Place::local(l)
        } else { self.place(v) };
        let lent = (own != Own::Owned).then(|| {
            self.borrows.push(Borrow { place: p.clone(), excl: own == Own::Edit, why: "lo está examinando un `match`", owner: None });
            self.borrows.len() - 1
        });
        if is_expr { self.open_target(want); }
        let entry = self.dead;
        let mut all_dead = true;
        let mut ends = vec![];
        let mut rows: Vec<Vec<Pt>> = vec![];
        let mut open = true;
        for arm in arms {
            self.dead = entry;
            self.at = arm.pat.span;
            let (mut fails, mut binds) = (vec![], vec![]);
            let pt = self.test(&arm.pat, &p, ty, &mut fails, &mut binds)?;
            for (i, b) in binds.iter().enumerate() {
                if binds[..i].iter().any(|c| c.name.name == b.name.name) { return self.err(b.name.span, "NX-E0104", format!("`{}` aparece dos veces en el patrón", b.name.name)); }
            }
            let sc = self.push_scope();
            if let Some(g) = &arm.guard {
                let inner = self.push_scope();
                for b in &binds { self.bind_ref(b, VarKind::View); }
                self.guard_shape(g)?;
                let (from, drafted) = (self.code.len(), self.draft.calls.len());
                if let Some(f) = self.cond(g)? { fails.push(f); }
                self.guard_effects(from, drafted)?;
                self.pop_scope(inner);
            }
            if ty != NEVER && !self.useful(&rows, std::slice::from_ref(&pt), &[ty]) {
                return self.err(arm.pat.span, "NX-E1304", "este caso no se alcanza nunca: los anteriores ya cubren todos sus valores").help2("quítalo, o ponlo antes");
            }
            if arm.guard.is_none() { rows.push(vec![pt]); }
            for b in &binds { self.bind(b, own)?; }
            // Un brazo que no guarda referencias a lo examinado puede cambiarlo.
            let free = binds.iter().all(|b| b.mode != Mode::Edit && self.c.types.scalar(b.ty));
            if let Some(i) = lent && free { self.borrows[i].place.base = L::MAX; }
            if is_expr { self.stmts(&arm.body)?; if !self.dead { return self.err(arm.span, "NX-E1302", "este brazo termina sin entregar un valor").help2("acaba con `value: x;`"); } } else { self.stmts(&arm.body)?; }
            self.at = arm.span;
            self.pop_scope(sc);
            if let Some(i) = lent { self.borrows[i].place.base = p.base; }
            if !self.dead { all_dead = false; ends.push(self.jump()); }
            open = !fails.is_empty();
            for f in fails { self.patch(f); }
        }
        if ty != NEVER && let Some(w) = self.missing(&rows, &[ty]) {
            return self.err(Span { start: span.start, end: span.start + 5 }, "NX-E1304", format!("este `match` no contempla `{}`", w[0])).help2("añade ese caso, o `_ => { … }` para el resto");
        }
        self.at = span;
        if open || arms.is_empty() { self.emit(Inst::Fault(Opnd::Const(Const::Str("match sin caso".into())))); }
        for x in ends { self.patch(x); }
        self.borrows.truncate(bm);
        if is_expr { return Ok(Some(self.close_target())); }
        self.dead = all_dead;
        Ok(None)
    }

    fn test(&mut self, pat: &Pattern, p: &Place, ty: T, fails: &mut Vec<usize>, binds: &mut Vec<Bind>) -> Out<Pt> {
        let s = pat.span;
        let wrong = |l: &Self, what: &str| {
            let d = l.diag(s, "NX-E0102", format!("este patrón es de {what} y el valor es `{}`", l.n(ty)));
            Err(if let Ty::Adt(a, _) = l.c.types.get(ty) && let AdtBody::Enum(vs) = &l.c.adts[*a].decl.body {
                let short = [l.c.option, l.c.result].contains(a);
                let name = |v: &Variant| format!("{}{}{}", if short { String::new() } else { format!("{}.", l.c.adts[*a].decl.name.name) }, v.name.name, if v.payload.is_empty() { "" } else { "(…)" });
                d.help(format!("sus casos son {}", vs.iter().map(name).collect::<Vec<_>>().join(", ")))
            } else { d })
        };
        Ok(match &pat.kind {
            PatKind::Any => Pt::Any,
            PatKind::Unit => { if ty != UNIT && ty != NEVER { return wrong(self, "`()`"); } Pt::Any }
            PatKind::Int(n) => {
                let Ty::Int(k) = *self.c.types.get(ty) else { return wrong(self, "un entero"); };
                if *n < k.range().0 || *n > k.range().1 { return self.err(s, "NX-E0107", format!("{n} no cabe en `{}`", k.name())); }
                let (x, c) = (self.tmp(ty), self.tmp(BOOL));
                self.emit(Inst::Copy(x, p.clone()));
                self.emit(Inst::Bin(c, Bin::Eq, Opnd::Local(x), Opnd::Const(Const::Int(*n)), ty));
                fails.push(self.br_false(Opnd::Local(c)));
                Pt::Lit(n.to_string())
            }
            PatKind::Str(x) => {
                if ty != STRING { return wrong(self, "texto"); }
                let (k, c) = (self.tmp(STRING), self.tmp(BOOL));
                self.emit(Inst::Const(k, Const::Str(x.as_str().into())));
                self.emit(Inst::Eq(c, p.clone(), Place::local(k)));
                self.emit(Inst::Drop(Place::local(k)));
                fails.push(self.br_false(Opnd::Local(c)));
                Pt::Lit(format!("{x:?}"))
            }
            PatKind::Bool(b) => {
                if ty != BOOL { return wrong(self, "Bool"); }
                let x = self.tmp(BOOL);
                self.emit(Inst::Copy(x, p.clone()));
                if !b { self.emit(Inst::Un(x, Un::Not, Opnd::Local(x), BOOL)); }
                fails.push(self.br_false(Opnd::Local(x)));
                Pt::Ctor(usize::from(*b), vec![])
            }
            PatKind::Bind(m, n) => {
                if *m == Mode::View && let Some(it @ Item::Variant(a, v)) = self.c.head(self.module, &n.name) { self.c.note(self.file, n.span, crate::notes::Named::Item(it)); return self.ctor(a, v, &[], s, p, ty, fails, binds); }
                if *m == Mode::View && let Ty::Adt(a, _) = self.c.types.get(ty) && let AdtBody::Enum(vs) = &self.c.adts[*a].decl.body && vs.iter().any(|v| v.name.name == n.name) {
                    return self.err(s, "NX-E0101", format!("`{}` aquí sería una variable nueva", n.name)).help2(&format!("para la variante escribe `{}.{}`", self.c.adts[*a].decl.name.name, n.name));
                }
                binds.push(Bind { name: n.clone(), mode: *m, place: p.clone(), ty });
                Pt::Any
            }
            PatKind::Ctor(path, ps) => match self.c.resolve_path(self.module, path)? {
                Item::Variant(a, v) => return self.ctor(a, v, ps, s, p, ty, fails, binds),
                Item::Adt(_) => return self.err(s, "NX-E0006", "un struct no se descompone en un patrón; ponle un nombre y usa sus campos"),
                _ => return self.err(s, "NX-E0101", "esto no es una variante"),
            },
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn ctor(&mut self, a: usize, v: usize, ps: &[Pattern], s: Span, p: &Place, ty: T, fails: &mut Vec<usize>, binds: &mut Vec<Bind>) -> Out<Pt> {
        let args = match self.c.types.get(ty).clone() {
            Ty::Adt(b, args) if a == b => args,
            _ => return self.err(s, "NX-E0102", format!("este patrón es de `{}` y el valor es `{}`", self.c.adts[a].decl.name.name, self.n(ty))),
        };
        let parts = self.c.parts(a, &args, v);
        if parts.len() != ps.len() { return self.err(s, "NX-E1325", format!("esta variante lleva {} datos y el patrón pone {}", parts.len(), ps.len())); }
        if self.c.adts[a].parts.len() > 1 {
            let (t, c) = (self.tmp(I64), self.tmp(BOOL));
            self.at = s;
            self.emit(Inst::Tag(t, p.clone()));
            self.emit(Inst::Bin(c, Bin::Eq, Opnd::Local(t), Opnd::Const(Const::Int(v as i128)), I64));
            fails.push(self.br_false(Opnd::Local(c)));
        }
        let mut sub = vec![];
        let first = binds.len();
        for (i, (x, t)) in ps.iter().zip(parts).enumerate() {
            let mut q = p.clone();
            q.proj.push(Proj::Payload(v as u32, i as u32));
            sub.push(self.test(x, &q, t, fails, binds)?);
        }
        if self.c.closes(ty) && let Some(b) = binds[first..].iter().find(|b| b.mode == Mode::Move && !self.c.types.scalar(b.ty)) {
            return self.err(b.name.span, "NX-E0202", format!("`{}` tiene limpieza propia: no se le puede quitar una parte", self.n(ty))).help2("cópiala, o cámbiala por otra con `Replace(edit x, nuevo)`");
        }
        Ok(Pt::Ctor(v, sub))
    }

    /// Una guarda no modifica, no se queda con nada y no sale de la función.
    fn guard_shape(&self, e: &Expr) -> Out<()> {
        let bad = |s: Span, m: &str| self.err(s, "NX-E1305", format!("la condición de un caso solo mira: {m}")).help2("hazlo dentro del caso, o antes del `match`");
        match &e.kind {
            ExprKind::Access(Mode::Edit, _) => bad(e.span, "no puede modificar nada con `edit`"),
            ExprKind::Access(Mode::Move, _) => bad(e.span, "no puede llevarse nada con `move`"),
            ExprKind::Try(_) => bad(e.span, "`?` saldría de la función"),
            ExprKind::Await(_) => bad(e.span, "`await` se para a esperar"),
            ExprKind::Call(f, args) => {
                if matches!(&f.kind, ExprKind::Name(n) if n == "Drop" && self.var(n).is_none()) { return bad(e.span, "no puede soltar un valor"); }
                self.guard_shape(f)?;
                args.iter().try_for_each(|a| self.guard_shape(&a.value))
            }
            ExprKind::Str(ps) => ps.iter().try_for_each(|p| if let StrPart::Hole(e) = p { self.guard_shape(e) } else { Ok(()) }),
            ExprKind::Array(v) => v.iter().try_for_each(|e| self.guard_shape(e)),
            ExprKind::Field(a, _) | ExprKind::Generic(a, _) | ExprKind::Neg(a) | ExprKind::Not(a) | ExprKind::Access(Mode::View, a) => self.guard_shape(a),
            ExprKind::Index(a, b) | ExprKind::Bin(_, a, b, _) => { self.guard_shape(a)?; self.guard_shape(b) }
            ExprKind::Range { lo, hi, .. } => { self.guard_shape(lo)?; self.guard_shape(hi) }
            ExprKind::If(c, a, b) => { self.guard_shape(c)?; self.guard_block(a)?; self.guard_block(b) }
            ExprKind::Match(x, arms) => {
                self.guard_shape(x)?;
                arms.iter().try_for_each(|a| { if let Some(g) = &a.guard { self.guard_shape(g)?; } self.guard_block(&a.body) })
            }
            _ => Ok(()),
        }
    }
    /// Dentro de una guarda, una rama solo entrega su valor.
    fn guard_block(&self, b: &Block) -> Out<()> {
        b.stmts.iter().try_for_each(|s| match &s.kind {
            StmtKind::Value(e) => self.guard_shape(e),
            _ => self.err(s.span, "NX-E1305", "la condición de un caso solo mira: sus ramas solo pueden dar un valor").help2("hazlo dentro del caso, o antes del `match`"),
        })
    }
    fn guard_effects(&mut self, from: usize, drafted: usize) -> Out<()> {
        let (own, mut calls) = crate::own::guard(self.c, &self.locals, &self.code, &self.locs, from);
        if let Some((b, at)) = own { return self.err(Span { start: at.start, end: at.end }, "NX-E1305", format!("la condición de un caso solo mira, y {}", crate::own::does(b))).help2("calcula el valor antes del `match`, o hazlo dentro del caso"); }
        if self.env.open {
            // Se pregunta a las definiciones; lo concreto no existe todavía.
            let file = self.file;
            calls = self.draft.calls[drafted..].iter().map(|(n, s)| (*n, Loc { file, start: s.start, end: s.end })).collect();
        }
        for (who, at) in calls { self.c.promises.push(Promise { who, mask: u8::MAX, at: At::Guard(at) }); }
        for k in from..self.code.len() {
            use crate::hooks::Hook;
            let (h, p) = match &self.code[k] {
                Inst::Eq(_, p, _) => (Hook::Eq, p), Inst::Cmp(_, p, _) => (Hook::Cmp, p), Inst::Hash(_, p) => (Hook::Hash, p),
                Inst::Format(_, p) => (Hook::Format, p), Inst::Drop(p) => (Hook::Close, p), _ => continue,
            };
            let t = self.c.place_ty(&self.locals, p);
            if !self.c.types.has_param(t) { self.c.looks.push((h, t, self.locs[k])); }
        }
        Ok(())
    }

    fn bind_ref(&mut self, b: &Bind, kind: VarKind) {
        let by_value = kind == VarKind::View && self.c.types.scalar(b.ty);
        let l = self.local(b.ty, !by_value, Some(b.name.name.clone()));
        self.emit(if by_value { Inst::Copy(l, b.place.clone()) } else { Inst::Ref(l, b.place.clone()) });
        self.vars.push(Var { name: b.name.name.clone(), local: l, ty: b.ty, kind: if by_value { VarKind::Let } else { kind } });
    }
    fn bind(&mut self, b: &Bind, own: Own) -> Out<()> {
        self.at = b.name.span;
        match b.mode {
            Mode::View => self.bind_ref(b, VarKind::View),
            Mode::Edit => {
                if own == Own::View { return self.err(b.name.span, "NX-E0105", "para modificar lo que hay dentro: `match edit x { … }`"); }
                self.bind_ref(b, VarKind::Edit);
            }
            Mode::Move => {
                if self.c.types.scalar(b.ty) { self.bind_ref(b, VarKind::View); return Ok(()); }
                if own != Own::Owned { return self.err(b.name.span, "NX-E1105", "este `match` solo mira el valor, no puede sacarle partes").help2("consúmelo: `match move x { … }`"); }
                let l = self.local(b.ty, false, Some(b.name.name.clone()));
                self.emit(Inst::Take(l, b.place.clone()));
                if self.needs_drop(b.ty) { self.cleanup.push(l); }
                self.vars.push(Var { name: b.name.name.clone(), local: l, ty: b.ty, kind: VarKind::Let });
            }
        }
        Ok(())
    }

    /// ¿Acepta `row` algún valor que ninguna fila de `rows` cubre?
    fn useful(&mut self, rows: &[Vec<Pt>], row: &[Pt], tys: &[T]) -> bool {
        let (Some((head, tail)), Some((&t, rest))) = (row.split_first(), tys.split_first()) else { return rows.is_empty() };
        match head {
            Pt::Any => {
                // Basta con que falte un valor de los que quedan: se prueba cada constructor.
                let all: Option<Vec<Vec<T>>> = match self.c.types.get(t).clone() {
                    // Si ninguna fila mira esta columna, no hace falta partirla.
                    Ty::Bool if rows.iter().any(|r| !matches!(r[0], Pt::Any)) => Some(vec![vec![], vec![]]),
                    Ty::Adt(a, args) if self.c.adts[a].is_enum() && rows.iter().any(|r| !matches!(r[0], Pt::Any)) => Some((0..self.c.adts[a].parts.len()).map(|v| self.c.parts(a, &args, v)).collect()),
                    _ => None,
                };
                if let Some(all) = all { return all.into_iter().enumerate().any(|(i, ps)| { let n = ps.len(); self.useful_in(rows, i, vec![Pt::Any; n], ps, tail, rest) }); }
                let sub: Vec<_> = rows.iter().filter(|r| matches!(r[0], Pt::Any)).map(|r| r[1..].to_vec()).collect();
                self.useful(&sub, tail, rest)
            }
            Pt::Ctor(i, ps) => {
                let ts = match self.c.types.get(t).clone() { Ty::Adt(a, args) => self.c.parts(a, &args, *i), _ => vec![] };
                self.useful_in(rows, *i, ps.clone(), ts, tail, rest)
            }
            Pt::Lit(n) => {
                let sub: Vec<_> = rows.iter().filter(|r| match &r[0] { Pt::Any => true, Pt::Lit(m) => m == n, _ => false }).map(|r| r[1..].to_vec()).collect();
                self.useful(&sub, tail, rest)
            }
        }
    }
    fn useful_in(&mut self, rows: &[Vec<Pt>], i: usize, ps: Vec<Pt>, ts: Vec<T>, tail: &[Pt], rest: &[T]) -> bool {
        let sub: Vec<Vec<Pt>> = rows.iter().filter_map(|r| match &r[0] {
            Pt::Any => Some(vec![Pt::Any; ps.len()].into_iter().chain(r[1..].iter().cloned()).collect()),
            Pt::Ctor(j, qs) if i == *j => Some(qs.iter().chain(&r[1..]).cloned().collect()),
            _ => None,
        }).collect();
        let row: Vec<_> = ps.iter().chain(tail).cloned().collect();
        let tys: Vec<_> = ts.iter().chain(rest).copied().collect();
        self.useful(&sub, &row, &tys)
    }

    /// Un valor que ninguna fila cubre, si lo hay.
    fn missing(&mut self, rows: &[Vec<Pt>], tys: &[T]) -> Option<Vec<String>> {
        let Some((&t, rest)) = tys.split_first() else { return if rows.is_empty() { Some(vec![]) } else { None } };
        let ctors: Option<Vec<(String, Vec<T>)>> = match self.c.types.get(t).clone() {
            Ty::Bool => Some(vec![("false".into(), vec![]), ("true".into(), vec![])]),
            Ty::Adt(a, args) if self.c.adts[a].is_enum() => {
                let AdtBody::Enum(vs) = &self.c.adts[a].decl.clone().body else { unreachable!() };
                let q = if a == self.c.option || a == self.c.result { String::new() } else { format!("{}.", self.c.adts[a].decl.name.name) };
                Some(vs.iter().enumerate().map(|(i, v)| (format!("{q}{}", v.name.name), self.c.parts(a, &args, i))).collect())
            }
            _ => None,
        };
        // Sin ningún constructor en la columna basta con las filas comodín.
        let plain = rows.iter().all(|r| matches!(r[0], Pt::Any));
        if let Some(cs) = ctors && !plain {
            for (i, (name, parts)) in cs.iter().enumerate() {
                let sub: Vec<Vec<Pt>> = rows.iter().filter_map(|r| match &r[0] {
                    Pt::Any => Some(vec![Pt::Any; parts.len()].into_iter().chain(r[1..].iter().cloned()).collect()),
                    Pt::Ctor(j, ps) if i == *j => Some(ps.iter().chain(&r[1..]).cloned().collect()),
                    _ => None,
                }).collect();
                let ts: Vec<T> = parts.iter().chain(rest).copied().collect();
                if let Some(w) = self.missing(&sub, &ts) {
                    let (p, r) = w.split_at(parts.len());
                    let head = if p.is_empty() { name.clone() } else { format!("{name}({})", p.join(", ")) };
                    return Some([vec![head], r.to_vec()].concat());
                }
            }
            return None;
        }
        let mut seen = vec![];
        for r in rows {
            if let Pt::Lit(n) = &r[0] && !seen.contains(&n) {
                seen.push(n);
                let sub: Vec<Vec<Pt>> = rows.iter().filter(|r| match &r[0] { Pt::Lit(m) => m == n, _ => true }).map(|r| r[1..].to_vec()).collect();
                if let Some(w) = self.missing(&sub, rest) { return Some([vec![n.to_string()], w].concat()); }
            }
        }
        let sub: Vec<Vec<Pt>> = rows.iter().filter(|r| matches!(r[0], Pt::Any)).map(|r| r[1..].to_vec()).collect();
        self.missing(&sub, rest).map(|w| [vec!["_".to_owned()], w].concat())
    }
}
