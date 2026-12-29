//! Argumentos, constructores, conversiones e intrínsecas.
use super::*;

type P = (String, Mode, T);

impl Lower<'_> {
    /// Evalúa los argumentos en el orden escrito y los devuelve en el de la firma,
    /// resolviendo de paso los parámetros de tipo de `o` en `sol`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn args_gen(&mut self, params: &[P], defaults: &[Absent], module: usize, o: u32, sol: &mut Vec<Option<T>>, args: &[Arg], s: Span) -> Out<Vec<IArg>> {
        let mut slot = vec![None; params.len()];
        let mut of = vec![];
        for (i, a) in args.iter().enumerate() {
            let k = match &a.label {
                None => { if i >= params.len() { return self.err(a.value.span, "NX-E0111", format!("sobran argumentos: se esperaban {}", params.len())).help2(&self.shape(params, defaults, o, sol)); } i }
                Some(l) => match params.iter().position(|p| p.0 == l.name) {
                    Some(k) => k,
                    None => return self.err(l.span, "NX-E0111", format!("no hay ningún parámetro `{}`", l.name)).help2(&format!("existen: {}", params.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(", "))),
                },
            };
            if slot[k].replace(i).is_some() { return self.err(a.label.as_ref().map_or(a.value.span, |l| l.span), "NX-E0111", format!("`{}` se da dos veces", params[k].0)); }
            of.push(k);
        }
        for (k, p) in params.iter().enumerate() {
            if slot[k].is_none() && matches!(defaults.get(k), None | Some(Absent::None)) {
                return self.err(s, "NX-E0111", if p.0.is_empty() { format!("faltan argumentos: se esperaban {}", params.len()) } else { format!("falta el argumento `{}`", p.0) }).help2(&self.shape(params, defaults, o, sol));
            }
        }
        // Lo que depende del tipo esperado va después, cuando el resto ya lo ha fijado. No
        // tiene efectos, así que el orden de evaluación no cambia.
        let mut order: Vec<usize> = (0..args.len()).collect();
        if sol.iter().any(Option::is_none) {
            // Una closure mira sus capturas al crearse: si detrás algo las puede cambiar, va en su sitio.
            let fixed = |i: usize| has_closure(&args[i].value) && args[i + 1..].iter().any(|a| has_effects(&a.value));
            order.sort_by_key(|i| if fixed(*i) { (false, false) } else { (flexible(&args[*i].value), matches!(args[*i].value.kind, ExprKind::Closure(_))) });
        }
        let mut out: Vec<Option<IArg>> = vec![None; params.len()];
        // Tipos que dependían de otro argumento: se comprueban cuando se saben todos.
        let mut late = vec![];
        // Lo que cada argumento lee o modifica en su sitio, también si es un número.
        let mut lent: Vec<(Place, bool, Span)> = vec![];
        for (n, &i) in order.iter().enumerate() {
            let k = of[i];
            let (e, (_, mode, pt)) = (&args[i].value, &params[k]);
            let later = order[n + 1..].iter().any(|j| has_effects(&args[*j].value));
            let known = self.c.subst(*pt, o, sol);
            if self.c.is_slice(*pt) && (*mode == Mode::Edit) == matches!(e.kind, ExprKind::Access(Mode::Edit, _)) {
                let edit = *mode == Mode::Edit;
                let x = match &e.kind { ExprKind::Access(Mode::Edit, x) => x, _ => e };
                let Some(x) = self.view_of(x, edit, known.and_then(|t| self.c.items(t)), later)? else { out[k] = Some(IArg::Val(Opnd::Const(Const::Unit))); continue };
                let v = Val { ty: self.locals[x.at as usize].ty, k: VK::Tmp(x.at), temp: false };
                self.matches(&v, *pt, known, o, sol, e.span)?;
                if known.is_none() { late.push((*pt, v, e.span)); }
                if !x.temp {
                    lent.push((x.of.clone(), edit, e.span));
                    self.borrows.push(Borrow { place: x.of, excl: false, why: if edit { "otro argumento lo va a modificar" } else { "otro argumento lo está leyendo" }, owner: None });
                }
                out[k] = Some(IArg::Val(Opnd::Local(x.at)));
                continue;
            }
            if *mode == Mode::Edit {
                let ExprKind::Access(Mode::Edit, x) = &e.kind else {
                    return self.err(e.span, "NX-E0111", "esta función modifica el argumento").help2(match e.kind {
                        ExprKind::Name(_) | ExprKind::Field(..) | ExprKind::Index(..) => "escribe `edit` delante",
                        ExprKind::Closure { .. } => "guarda antes la función: `var f = fn [edit total](…) { … };` y pasa `edit f`",
                        _ => "tiene que ser algo que siga existiendo después: guárdalo en una `var` y pasa `edit x`",
                    });
                };
                let v = self.place_expr(x, later)?;
                if v.ty == NEVER { out[k] = Some(IArg::Val(Opnd::Const(Const::Unit))); continue; }
                self.matches(&v, *pt, known, o, sol, e.span)?;
                if known.is_none() { late.push((*pt, v.clone(), e.span)); }
                let VK::Place(p) = v.k else { return self.err(x.span, "NX-E0105", "`edit` va delante de una variable, un campo o un elemento").help2("si es un valor nuevo, guárdalo antes: `var x = …;` y `edit x`"); };
                if v.temp { return self.err(x.span, "NX-E0105", "`edit` va delante de una variable, un campo o un elemento").help2("si es un valor nuevo, guárdalo antes: `var x = …;` y `edit x`"); }
                self.can_edit(&p, x.span)?;
                self.borrows.push(Borrow { place: p.clone(), excl: false, why: "otro argumento lo va a modificar", owner: None });
                lent.push((p.clone(), true, x.span));
                out[k] = Some(if self.c.is_slice(v.ty) { self.again(&p, v.ty, true) } else { self.lend(p) });
                continue;
            }
            let v = match (&e.kind, self.expected_sig(*pt, o, sol)) {
                (ExprKind::Closure(c), Some(sig)) => self.closure(c, Some(sig), e.span)?,
                // Lo que se presta queda fijado aunque un argumento posterior cambie el índice.
                _ if later && *mode == Mode::View && let x = (if let ExprKind::Access(Mode::View, x) = &e.kind { x } else { e })
                    && (matches!(x.kind, ExprKind::Field(..) | ExprKind::Index(..)) || matches!(&x.kind, ExprKind::Call(f, a) if row_call(f, a).is_some())) && matches!(self.path_item(x), Ok(None)) => self.place_expr(x, true)?,
                _ => self.expr(e, known)?,
            };
            if v.ty == NEVER { out[k] = Some(IArg::Val(Opnd::Const(Const::Unit))); continue; }
            // Leer una lista de una región es como leer cualquier otra.
            let v = if *mode == Mode::View && matches!(self.c.types.get(*pt), Ty::List(_)) && self.regional(v.ty).is_some() { self.list_in(v) } else { v };
            if matches!(self.c.types.get(v.ty), Ty::Closure(_) | Ty::Param(..)) { self.given.push((v.ty, e.span)); }
            let mut v = v;
            if let Some(t) = known && self.c.is_slice(t) && v.ty != t { v = self.fit(v, t, e.span)?; }
            if let Some(t) = known && v.ty != t && self.c.is_dyn(t) {
                if *mode == Mode::View {
                    self.suits(&v, t, e.span)?;
                    let (temp, ty) = (v.temp || !matches!(v.k, VK::Place(_)), v.ty);
                    let p = self.place(v);
                    if !temp {
                        lent.push((p.clone(), false, e.span));
                        self.borrows.push(Borrow { place: p.clone(), excl: false, why: "otro argumento lo está leyendo", owner: None });
                    }
                    out[k] = Some(IArg::Ref(self.lend_dyn(p, ty, t, e.span)));
                    continue;
                }
                v = self.fit(v, t, e.span)?;
            }
            self.matches(&v, *pt, known, o, sol, e.span)?;
            if known.is_none() { late.push((*pt, v.clone(), e.span)); }
            if *mode == Mode::View && !v.temp && let VK::Place(p) = &v.k { lent.push((p.clone(), false, e.span)); }
            out[k] = Some(if *mode == Mode::View && !self.c.types.scalar(v.ty) {
                let (temp, ty) = (v.temp, v.ty);
                let mut p = self.place(v);
                if !temp { self.borrows.push(Borrow { place: p.clone(), excl: false, why: "otro argumento lo está leyendo", owner: None }); }
                if self.c.is_slice(ty) { self.again(&p, ty, false) } else {
                    if order[n + 1..].iter().any(|j| acts(&args[*j].value)) { p = self.pin(p, ty); }
                    IArg::Ref(p)
                }
            } else { IArg::Val(self.held(v, later, e.span)?) });
        }
        for (i, (p, x, _)) in lent.iter().enumerate() {
            for (q, y, s) in &lent[i + 1..] {
                if (*x || *y) && self.clash(p, q) { return self.err(*s, "NX-E1105", format!("`{}` se pasa con `edit` y otra vez en la misma llamada", self.lname(p.base))).help2("guarda antes una copia: `let copia = …;`"); }
            }
        }
        for (pt, v, s) in late { if let Some(t) = self.c.subst(pt, o, sol) { self.expect(&v, t, s)?; } }
        for (k, p) in params.iter().enumerate() {
            if out[k].is_some() { continue; }
            let Some(t) = self.c.subst(p.2, o, sol) else { return self.err(s, "NX-E0113", format!("falta el argumento `{}`", p.0)); };
            let v = match &defaults[k] {
                Absent::Const(c) => self.constant(*c)?,
                Absent::Literal(d) => self.elsewhere(module, |l| { let v = l.expr(d, Some(t))?; l.fit(v, t, d.span) })?,
                Absent::None => unreachable!(),
            };
            out[k] = Some(if by_ref(&self.c.types, p.1, t) { IArg::Ref(self.place(v)) } else { IArg::Val(self.held(v, false, s)?) });
        }
        Ok(out.into_iter().map(Option::unwrap).collect())
    }

    /// Qué se le pasa: `recibe (texto: view String, veces: view I64)`.
    fn shape(&mut self, params: &[P], defaults: &[Absent], o: u32, sol: &[Option<T>]) -> String {
        if params.is_empty() { return "no recibe nada".into(); }
        let all: Vec<_> = params.iter().enumerate().map(|(i, (n, m, t))| {
            let t = self.c.subst(*t, o, sol).unwrap_or(*t);
            let t = format!("{}{}", self.n(t), if matches!(defaults.get(i), None | Some(Absent::None)) { "" } else { " = …" });
            match (n.is_empty(), m) { (true, Mode::Move) => t, (true, _) => format!("{} {t}", mode_name(*m)), (false, Mode::Move) if o != u32::MAX && self.building => format!("{n}: {t}"), _ => format!("{n}: {} {t}", mode_name(*m)) }
        }).collect();
        format!("recibe ({})", all.join(", "))
    }
    fn matches(&mut self, v: &Val, pt: T, known: Option<T>, o: u32, sol: &mut [Option<T>], s: Span) -> Out<()> {
        if let Some(t) = known { return self.expect(v, t, s); }
        if !self.c.types.unify(pt, v.ty, o, sol) {
            return self.err(s, "NX-E0102", format!("se esperaba `{}` y hay `{}`", self.n(pt), self.n(v.ty)));
        }
        // De una función pasada como argumento, o de un tipo asociado, salen otros tipos.
        self.c.solve_from_bounds(o, sol);
        Ok(())
    }
    fn expected_sig(&mut self, pt: T, o: u32, sol: &[Option<T>]) -> Option<ExpectedSig> {
        let Ty::Param(po, i) = *self.c.types.get(pt) else { return None };
        if po != o { return None; }
        self.c.owners[o as usize].bounds[i as usize].clone().into_iter().find_map(|b| match b {
            RBound::Call { params, ret, .. } => Some(ExpectedSig {
                params: params.iter().map(|(m, t)| (*m, self.c.subst(*t, o, sol))).collect(),
                ret: self.c.subst(ret, o, sol),
            }),
            _ => None,
        })
    }

    /// `Punto(1, 2)` o `Evento.Dato(3)`.
    pub(super) fn construct(&mut self, a: usize, v: usize, targs: Vec<T>, args: &[Arg], e: &Expr, want: Option<T>) -> Out<Val> {
        let (d, o, m) = (self.c.adts[a].decl.clone(), self.c.adts[a].owner, self.c.adts[a].module);
        if [self.c.special.array, self.c.special.slice].contains(&Some(a)) {
            let d = self.diag(e.span, "NX-E1308", format!("un `{}` no se construye con su nombre", d.name.name));
            return Err(if Some(a) == self.c.special.array { d.help("escribe sus elementos, `let a: Array<I64, length: 2> = [1, 2]`, o usa `core.FillArray(valor)`") } else { d.help("sale de una lista o de un `Array`: `let s: Slice<I64> = xs[1..<4]`") });
        }
        let n = d.generics.len();
        let mut sol: Vec<Option<T>> = targs.into_iter().map(Some).collect();
        if !sol.is_empty() && sol.len() != n { return self.err(e.span, "NX-E0102", format!("`{}` lleva {n} argumentos de tipo", d.name.name)); }
        sol.resize(n, None);
        if let Some(w) = want && let Ty::Adt(b, wa) = self.c.types.get(w).clone() && a == b {
            for (s, w) in sol.iter_mut().zip(wa) { if s.is_none() { *s = Some(w); } }
        }
        let parts = self.c.adts[a].parts[v].clone();
        let params: Vec<P> = match &d.body {
            AdtBody::Struct(fs) => {
                if let Some(f) = fs.iter().find(|f| !self.c.open_to(f.public, self.module, m)) {
                    let e = self.diag(e.span, "NX-E1308", format!("`{}` no se puede construir desde aquí: su campo `{}` es privado", d.name.name, f.name.name));
                    let mut makers = self.c.makers(self.module, a);
                    makers.truncate(3);
                    return Err(if makers.is_empty() { e } else { e.help(format!("créalo con {}", makers.join(" o "))) });
                }
                fs.iter().zip(parts).map(|(f, t)| (f.name.name.clone(), Mode::Move, t)).collect()
            }
            AdtBody::Handle(_) => return self.err(e.span, "NX-E1601", format!("`{}` es un puntero de C: solo lo crea una función de C", d.name.name)),
            AdtBody::Enum(vs) => {
                if parts.is_empty() { return self.err(e.span, "NX-E0111", format!("`{}` no lleva datos: escríbela sin paréntesis", vs[v].name.name)); }
                let names = &vs[v].labels;
                if names.is_empty() && let Some(l) = args.iter().find_map(|a| a.label.as_ref()) { return self.err(l.span, "NX-E0111", format!("los datos de `{}` no tienen nombre", vs[v].name.name)).help2("dalos en su orden; o ponles nombre donde se declara la variante, a todos"); }
                parts.into_iter().enumerate().map(|(i, t)| (names.get(i).map_or(String::new(), |n| n.name.clone()), Mode::Move, t)).collect()
            }
        };
        for l in args.iter().filter_map(|a| a.label.as_ref()) { if let Some(i) = params.iter().position(|p| p.0 == l.name) { self.c.note(self.file, l.span, if self.c.adts[a].is_enum() { Named::Data(a, v, i) } else { Named::Field(a, i) }); } }
        let mark = self.borrows.len();
        let building = std::mem::replace(&mut self.building, true);
        let out = self.args_gen(&params, &[], self.module, o, &mut sol, args, e.span);
        self.building = building;
        let out = out?;
        self.borrows.truncate(mark);
        if let Some(i) = sol.iter().position(Option::is_none) {
            return self.err(e.span, "NX-E0113", format!("no sé qué tipo es `{}` en `{}`", d.generics[i].name.name, d.name.name)).help2("escribe el tipo completo: `let x: Tipo<…> = …`");
        }
        self.check_bounds(o, &sol, e.span)?;
        let t = self.c.types.add(Ty::Adt(a, sol.into_iter().map(Option::unwrap).collect()));
        self.no_locked(t, e.span)?;
        let ops: Vec<_> = out.into_iter().map(|a| if let IArg::Val(o) = a { o } else { unreachable!() }).collect();
        for x in &ops { self.release(x); }
        self.at = e.span;
        let l = self.owned_tmp(t);
        self.emit(if self.c.adts[a].is_enum() { Inst::MakeEnum(l, v as u32, ops) } else { Inst::MakeStruct(l, ops) });
        Ok(self.val(t, l))
    }

    /// `U8(x)`, `F64(n)`.
    pub(super) fn convert(&mut self, t: T, args: &[Arg], e: &Expr) -> Out<Val> {
        if !self.c.types.is_num(t) {
            let d = self.diag(e.span, "NX-E0111", format!("`{}` no convierte valores", self.n(t)));
            return Err(if t == STRING { d.help("para pasar a texto: `\"{x}\"`") } else { d });
        }
        let [Arg { label: None, value }] = args else { return self.err(e.span, "NX-E0111", "una conversión lleva un único argumento"); };
        let int_lit = matches!(&value.kind, ExprKind::Int(_)) || matches!(&value.kind, ExprKind::Neg(x) if matches!(x.kind, ExprKind::Int(_)));
        let v = self.expr(value, if int_lit && self.c.types.is_float(t) { None } else { Some(t).filter(|_| flexible(value)) })?;
        if v.ty == t || v.ty == NEVER { return Ok(v); }
        if !self.c.types.is_num(v.ty) {
            let d = self.diag(value.span, "NX-E0102", format!("no se puede convertir `{}` en `{}`", self.n(v.ty), self.n(t)));
            return Err(if v.ty == STRING { d.help("para leer un número de un texto: `parse.I64(texto)?`") } else { d });
        }
        let from = v.ty;
        let o = self.scalar(v);
        let l = self.tmp(t);
        self.at = e.span;
        self.emit(Inst::Cast(l, o, from));
        Ok(self.val(t, l))
    }

    fn edit_arg(&mut self, a: &Arg, snapshot: bool, whole: bool, s: Span) -> Out<(Place, T)> {
        let ExprKind::Access(Mode::Edit, x) = &a.value.kind else { return self.err(a.value.span, "NX-E0111", "esta función modifica su primer argumento").help2("escribe `edit` delante"); };
        let v = self.place_expr(x, snapshot)?;
        let VK::Place(p) = v.k else { return self.err(s, "NX-E0105", "`edit` va delante de una variable, un campo o un elemento").help2("si es un valor nuevo, guárdalo antes: `var x = …;` y `edit x`"); };
        if v.temp { return self.err(x.span, "NX-E0105", "`edit` va delante de una variable, un campo o un elemento").help2("si es un valor nuevo, guárdalo antes: `var x = …;` y `edit x`"); }
        self.can_change(&p, whole, x.span)?;
        Ok((p, v.ty))
    }

    pub(super) fn intrinsic(&mut self, n: &str, args: &[Arg], e: &Expr, want: Option<T>) -> Out<Val> {
        if let Some(l) = args.iter().find_map(|a| a.label.as_ref()) { return self.err(l.span, "NX-E0111", format!("los argumentos de `{n}` no llevan nombre")); }
        let count = match n { "Fail" => args.len().min(1), "AssertEq" | "Push" | "Replace" => 2, "Swap" => 3, _ => 1 };
        if args.len() != count { return self.err(e.span, "NX-E0111", format!("`{n}` lleva {count} argumentos y hay {}", args.len())); }
        let unit = self.cval(UNIT, Const::Unit);
        let s = e.span;
        match n {
            "Print" => {
                let v = self.expr(&args[0].value, None)?;
                self.need_cap(v.ty, Cap::Format, args[0].value.span)?;
                let p = self.place(v);
                self.at = s;
                self.emit(Inst::Print(p));
                Ok(unit)
            }
            "AssertEq" => {
                let (x, y) = self.two(&args[0].value, &args[1].value, None)?;
                if x.ty == NEVER || y.ty == NEVER { return Ok(self.never()); }
                let t = x.ty;
                self.need_cap(t, Cap::PartialEq, s)?;
                let (p, q) = (self.place(x), self.place(y));
                let c = self.tmp(BOOL);
                self.at = s;
                self.emit(Inst::Eq(c, p.clone(), q.clone()));
                let h = self.here() + 1;
                let ok = self.emit(Inst::Br(Opnd::Local(c), u32::MAX, h));
                let m = self.tmp(STRING);
                if self.c.has_cap(t, Cap::Format) {
                    let ls: Vec<L> = (0..4).map(|_| self.tmp(STRING)).collect();
                    self.emit(Inst::Const(ls[0], Const::Str("AssertEq: ".into())));
                    self.emit(Inst::Format(ls[1], p));
                    self.emit(Inst::Const(ls[2], Const::Str(" no es igual a ".into())));
                    self.emit(Inst::Format(ls[3], q));
                    self.emit(Inst::Concat(m, ls.into_iter().map(Place::local).collect()));
                } else { self.emit(Inst::Const(m, Const::Str("AssertEq: los valores son distintos".into()))); }
                self.emit(Inst::Fault(Opnd::Local(m)));
                self.patch(ok);
                Ok(unit)
            }
            "Drop" => {
                let a = &args[0].value;
                let is_place = matches!(a.kind, ExprKind::Name(_) | ExprKind::Field(..) | ExprKind::Index(..)) && self.path_item(a)?.is_none();
                let v = if is_place { self.expr(&Expr { kind: ExprKind::Access(Mode::Move, Box::new(a.clone())), span: a.span }, None)? } else { self.expr(a, None)? };
                if let VK::Tmp(l) = v.k { self.emit(Inst::Drop(Place::local(l))); self.cleanup.retain(|x| *x != l); }
                Ok(unit)
            }
            "Fail" => {
                let o = match args.first() {
                    None => Opnd::Const(Const::Str("Fail()".into())),
                    Some(a) => { let v = self.expr(&a.value, Some(STRING))?; self.expect(&v, STRING, a.value.span)?; self.own(v, a.value.span)? }
                };
                self.at = s;
                self.emit(Inst::Fault(o));
                self.dead = true;
                Ok(self.never())
            }
            "Len" => {
                if slices::is_part(&args[0].value) {
                    let Some(x) = self.view_of(&args[0].value, false, None, false)? else { return Ok(self.never()) };
                    let l = self.tmp(I64);
                    self.emit(Inst::Len(l, Place::local(x.at)));
                    return Ok(self.val(I64, l));
                }
                let mut v = self.expr(&args[0].value, None)?;
                if v.ty == NEVER { return Ok(v); }
                if self.regional(v.ty).is_some() { v = self.list_in(v); }
                if self.c.items(v.ty).is_none() {
                    let d = self.diag(args[0].value.span, "NX-E0102", format!("`Len` cuenta los elementos de una lista y hay `{}`", self.n(v.ty)));
                    return Err(if self.is_table(v.ty) || self.is_view(v.ty) { d.help("las filas de una tabla: `tabla.Len()`") } else if v.ty == STRING { d.help("el tamaño de un texto: `t.ByteLen()` en bytes o `t.ScalarLen()` en caracteres") } else { self.instead(d, v.ty, &[("Len", "su tamaño es `x.Len()`")]) });
                }
                let p = self.place(v);
                let l = self.tmp(I64);
                self.at = s;
                self.emit(Inst::Len(l, p));
                Ok(self.val(I64, l))
            }
            "Push" | "Pop" | "Swap" | "Replace" => {
                let snap = args[1..].iter().any(|a| has_effects(&a.value));
                let (p, t) = self.edit_arg(&args[0], snap, n == "Replace", s)?;
                let mark = self.borrows.len();
                self.borrows.push(Borrow { place: p.clone(), excl: false, why: "esta llamada lo va a modificar", owner: None });
                if n == "Replace" {
                    let v = self.expr(&args[1].value, Some(t))?;
                    let v = self.fit(v, t, args[1].value.span)?;
                    let o = self.own(v, args[1].value.span)?;
                    self.borrows.truncate(mark);
                    let l = self.owned_tmp(t);
                    self.at = s;
                    if self.c.types.scalar(t) { self.emit(Inst::Copy(l, p.clone())); } else { self.emit(Inst::Take(l, p.clone())); }
                    self.emit(Inst::Store(p, o));
                    return Ok(self.val(t, l));
                }
                // En una región, `Push` busca sitio en ella; lo demás solo toca lo que ya hay.
                let (p, t) = match self.regional(t) {
                    Some(l) if n == "Push" => (p, l),
                    Some(l) => { let mut p = p; p.proj.push(Proj::Field(0)); (p, l) }
                    None => (p, t),
                };
                if n != "Swap" && !matches!(self.c.types.get(t), Ty::List(_)) && let Some(e) = self.c.items(t) {
                    let (name, e) = (self.n(t), self.n(e));
                    return self.err(args[0].value.span, "NX-E0102", format!("se esperaba `List<{e}>` y hay `{name}`, que tiene un tamaño fijo")).help2(&format!("si tiene que crecer, decláralo `List<{e}>`"));
                }
                let Some(el) = self.c.items(t) else {
                    let d = self.diag(args[0].value.span, "NX-E0102", format!("`{n}` actúa sobre una lista y hay `{}`", self.n(t)));
                    let help = format!("aquí se escribe `edit x.{n}(…)`");
                    return Err(if self.is_shared(t) { d.help("está compartido: cámbialo dentro de `with x.PrepareUnique() as v { … }`") } else { self.instead(d, t, &[(n, &help)]) });
                };
                let r = match n {
                    "Push" => {
                        let v = self.expr(&args[1].value, Some(el))?;
                        let v = self.fit(v, el, args[1].value.span)?;
                        let o = self.own(v, args[1].value.span)?;
                        self.at = s;
                        self.emit(Inst::Push(p, o));
                        unit
                    }
                    "Pop" => {
                        let r = self.c.mk_option(el);
                        let l = self.owned_tmp(r);
                        self.at = s;
                        self.emit(Inst::Pop(l, p));
                        self.val(r, l)
                    }
                    _ => {
                        let mut ix = vec![];
                        for a in &args[1..] {
                            let v = self.expr(&a.value, Some(I64))?;
                            self.expect(&v, I64, a.value.span)?;
                            ix.push(self.held(v, true, a.value.span)?);
                        }
                        self.at = s;
                        let (x, y) = (self.tmp(el), self.tmp(el));
                        let at = |i: usize| { let mut q = p.clone(); q.proj.push(Proj::Index(ix[i].clone())); q };
                        let scalar = self.c.types.scalar(el);
                        let mv = |l, p| if scalar { Inst::Copy(l, p) } else { Inst::Take(l, p) };
                        // Se comprueban los dos índices antes de vaciar ninguno.
                        for i in [0, 1] { let k = self.local(el, true, None); self.emit(Inst::Ref(k, at(i))); }
                        self.emit(mv(x, at(0)));
                        self.emit(mv(y, at(1)));
                        self.emit(Inst::Store(at(0), Opnd::Local(y)));
                        self.emit(Inst::Store(at(1), Opnd::Local(x)));
                        unit
                    }
                };
                self.borrows.truncate(mark);
                Ok(r)
            }
            "Next" => {
                let (p, t) = self.edit_arg(&args[0], false, false, s)?;
                let Ty::Gen(_, item) = *self.c.types.get(t) else {
                    let it = self.c.lang.iterator;
                    if self.c.conforms(t, it, &[]).is_none() { return self.err(args[0].value.span, "NX-E0102", format!("`Next` avanza un generador o un `Iterator` y hay `{}`", self.n(t))); }
                    let (f, sol) = self.c.trait_fn(t, it, &[], "Next").unwrap();
                    let p = self.lend(p);
                    return self.invoke(f, sol.into_iter().map(Option::unwrap).collect(), vec![p], s);
                };
                let r = self.c.mk_option(item);
                let l = self.owned_tmp(r);
                self.at = s;
                self.emit(Inst::Next(l, p));
                Ok(self.val(r, l))
            }
            "HashOf" => {
                let v = self.expr(&args[0].value, None)?;
                self.need_cap(v.ty, Cap::Hash, args[0].value.span)?;
                let p = self.place(v);
                let l = self.tmp(U64);
                self.at = s;
                self.emit(Inst::Hash(l, p));
                Ok(self.val(U64, l))
            }
            "MockOpen" | "MockBlockingOpen" => {
                let v = self.expr(&args[0].value, Some(I64))?;
                self.expect(&v, I64, args[0].value.span)?;
                let o = self.scalar(v);
                let (r, f) = if n == "MockOpen" { ("MockResource", "mock_open") } else { ("MockBlockingResource", "mock_blocking_open") };
                let t = self.c.types.add(Ty::Resource(r));
                let l = self.owned_tmp(t);
                self.at = s;
                self.emit(Inst::CallExt(l, f.into(), vec![IArg::Val(o)]));
                Ok(self.val(t, l))
            }
            "Inspect" => {
                let v = self.expr(&args[0].value, None)?;
                if !matches!(self.c.types.get(v.ty), Ty::Resource(_)) { return self.err(args[0].value.span, "NX-E0102", format!("`Inspect` mira un recurso y hay `{}`", self.n(v.ty))); }
                let p = self.place(v);
                let l = self.tmp(UNIT);
                self.at = s;
                self.emit(Inst::CallExt(l, "mock_inspect".into(), vec![IArg::Ref(p)]));
                Ok(unit)
            }
            _ => { let _ = want; unreachable!() }
        }
    }
}
