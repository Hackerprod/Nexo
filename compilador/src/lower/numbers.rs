//! Métodos de los números: lo que hacen al salirse de su tipo, las conversiones y los bits.
//!
//! No están en la biblioteca porque valen para cada tipo entero sin escribirlos ocho veces.
use super::*;
use crate::ir::IntKind;

/// Lo que no cabe en su tipo, en cualquier `Try…`.
const NO_FIT: i128 = 30;

const KINDS: [IntKind; 8] = [IntKind::I8, IntKind::I16, IntKind::I32, IntKind::I64, IntKind::U8, IntKind::U16, IntKind::U32, IntKind::U64];

fn int(n: i128) -> Opnd { Opnd::Const(Const::Int(n)) }

impl Lower<'_> {
    /// Un método que el lenguaje da a los números. `None`: no hay ninguno con ese nombre.
    pub(super) fn number(&mut self, v: Val, n: &Ident, args: &[Arg], s: Span) -> Out<Option<Val>> {
        let k = match *self.c.types.get(v.ty) { Ty::Int(k) => Some(k), _ => None };
        if let Some((kind, op)) = ["Try", "Wrapping", "Saturating"].into_iter().find_map(|p| n.name.strip_prefix(p).map(|o| (p, o))) {
            if let Some(to) = KINDS.into_iter().find(|k| k.name() == op) {
                if !args.is_empty() { return self.err(s, "NX-E0111", format!("`{}` no lleva argumentos", n.name)); }
                return self.convert_to(v, k, to, kind, n, s).map(Some);
            }
            if let Some(k) = k && matches!(op, "Add" | "Sub" | "Mul") { return self.overflowing(k, v, n, kind, op, args, s); }
        }
        let bits = ["BitAnd", "BitOr", "BitXor", "BitNot", "ShiftLeft", "ShiftRight", "TryShiftLeft", "TryShiftRight", "RotateLeft", "RotateRight"];
        let Some(k) = k.filter(|_| bits.contains(&n.name.as_str())) else { return Ok(None) };
        if k.signed() {
            return self.err(n.span, "NX-E0102", format!("`{}` es de enteros sin signo y hay `{}`", n.name, k.name())).help2(&format!("conviértelo antes: `U{}(x)`, que falla si es negativo, o `x.WrappingU{}()`, que conserva sus bits", k.bits(), k.bits()));
        }
        self.bitwise(k, v, n, args, s).map(Some)
    }
    /// Los nombres de esos métodos que valen para `t`, para proponer uno parecido.
    pub(super) fn number_methods(&self, t: T) -> Vec<String> {
        let mut all: Vec<String> = vec![];
        let int = matches!(self.c.types.get(t), Ty::Int(_));
        for p in if int { &["Try", "Wrapping", "Saturating"][..] } else { &["Try"] } {
            if int { all.extend(["Add", "Sub", "Mul"].map(|o| format!("{p}{o}"))); }
            all.extend(KINDS.map(|k| format!("{p}{}", k.name())));
        }
        if int { all.extend(["BitAnd", "BitOr", "BitXor", "BitNot", "ShiftLeft", "ShiftRight", "TryShiftLeft", "TryShiftRight", "RotateLeft", "RotateRight"].map(String::from)); }
        all
    }

    fn unless(&mut self, op: Bin, a: Opnd, b: Opnd, t: T) -> usize {
        let c = self.tmp(BOOL);
        self.emit(Inst::Bin(c, op, a, b, t));
        self.br_false(Opnd::Local(c))
    }
    /// `Ok(value)`, o `Err(30)` si se llega por alguno de los saltos.
    fn fits(&mut self, t: T, value: Opnd, no: Vec<usize>) -> Val {
        let rt = self.c.types.add(Ty::Adt(self.c.result, vec![t, I64]));
        let out = self.owned_tmp(rt);
        self.emit(Inst::MakeEnum(out, 0, vec![value]));
        let end = self.jump();
        for x in no { self.patch(x); }
        self.emit(Inst::MakeEnum(out, 1, vec![int(NO_FIT)]));
        self.patch(end);
        self.val(rt, out)
    }

    /// `x.TryU8()`, `x.WrappingU8()` y `x.SaturatingU8()`. `U8(x)` es `convert`, y falla.
    fn convert_to(&mut self, v: Val, from: Option<IntKind>, to: IntKind, kind: &str, n: &Ident, s: Span) -> Out<Val> {
        if from.is_none() && kind != "Try" {
            return self.err(n.span, "NX-E0102", format!("`{}` es de enteros y hay `{}`", n.name, self.n(v.ty))).help2(&format!("`x.Try{0}()` da un error si no cabe, y `{0}(x)` para el programa; los dos quitan los decimales", to.name()));
        }
        let mut ft = v.ty;
        let mut x = self.scalar(v);
        let t = self.c.types.add(Ty::Int(to));
        self.at = s;
        let r = self.tmp(t);
        if kind == "Wrapping" { self.emit(Inst::Trunc(r, x, ft)); return Ok(self.val(t, r)); }
        let (lo, hi) = to.range();
        // Cuándo está dentro, por abajo y por arriba. Solo se mira lo que puede pasar.
        let (low, high) = if let Some(k) = from {
            let (a, b) = k.range();
            ((a < lo).then(|| (Bin::Ge, int(lo))), (b > hi).then(|| (Bin::Le, int(hi))))
        } else {
            if ft != F64 { let d = self.tmp(F64); self.emit(Inst::Cast(d, x, ft)); x = Opnd::Local(d); ft = F64; }
            // Se quitan los decimales, así que vale todo lo que está por encima de `lo - 1`. Con 64 bits ese número
            // no existe como decimal, y tampoco hay ninguno en medio. NaN no cumple nada.
            let near = |n: i128| Opnd::Const(Const::Float(n as f64));
            (Some(if lo < 0 && to.bits() == 64 { (Bin::Ge, near(lo)) } else { (Bin::Gt, near(lo - 1)) }), Some((Bin::Lt, near(hi + 1))))
        };
        if kind == "Try" {
            let no: Vec<_> = [low, high].into_iter().flatten().map(|(op, y)| self.unless(op, x.clone(), y, ft)).collect();
            self.emit(Inst::Cast(r, x, ft));
            return Ok(self.fits(t, Opnd::Local(r), no));
        }
        let mut ends = vec![];
        for (side, limit) in [(low, lo), (high, hi)] {
            let Some((op, y)) = side else { continue };
            let no = self.unless(op, x.clone(), y, ft);
            let yes = self.jump();
            self.patch(no);
            self.emit(Inst::Const(r, Const::Int(limit)));
            ends.push(self.jump());
            self.patch(yes);
        }
        self.emit(Inst::Cast(r, x, ft));
        for x in ends { self.patch(x); }
        Ok(self.val(t, r))
    }

    /// Bits de enteros sin signo.
    fn bitwise(&mut self, k: IntKind, v: Val, n: &Ident, args: &[Arg], s: Span) -> Out<Val> {
        let t = v.ty;
        let (w, all) = (i128::from(k.bits()), k.range().1);
        if n.name == "BitNot" {
            if !args.is_empty() { return self.err(s, "NX-E0111", "`BitNot` no lleva argumentos"); }
            let x = self.scalar(v);
            let r = self.tmp(t);
            self.at = s;
            self.emit(Inst::Bin(r, Bin::Xor, x, int(all), t));
            return Ok(self.val(t, r));
        }
        let [Arg { label: None, value }] = args else { return self.err(s, "NX-E0111", format!("`{}` lleva un argumento", n.name)); };
        let v = self.freeze(v, value);
        if let Some(op) = match n.name.as_str() { "BitAnd" => Some(Bin::And), "BitOr" => Some(Bin::Or), "BitXor" => Some(Bin::Xor), _ => None } {
            let y = self.expr(value, Some(t))?;
            self.expect(&y, t, value.span)?;
            if y.ty == NEVER { return Ok(y); }
            let (x, y) = (self.scalar(v), self.scalar(y));
            let r = self.tmp(t);
            self.at = s;
            self.emit(Inst::Bin(r, op, x, y, t));
            return Ok(self.val(t, r));
        }
        // Cuántas posiciones: vale cualquier entero.
        let u32t = self.c.types.add(Ty::Int(IntKind::U32));
        let y = self.expr(value, Some(u32t))?;
        if y.ty == NEVER { return Ok(y); }
        let Ty::Int(count) = *self.c.types.get(y.ty) else { return self.err(value.span, "NX-E0102", format!("las posiciones son un entero y hay `{}`", self.n(y.ty))); };
        let (ct, known) = (y.ty, match y.k { VK::Const(Const::Int(n)) => Some(n), _ => None });
        let (x, y) = (self.scalar(v), self.scalar(y));
        let (r, by) = (self.tmp(t), self.tmp(t));
        self.at = s;
        if let Some(left) = match n.name.as_str() { "RotateLeft" => Some(true), "RotateRight" => Some(false), _ => None } {
            // El número de bits es una potencia de dos: quedarse con los bajos ya es el resto, también si es negativo.
            let back = self.tmp(t);
            self.emit(Inst::Trunc(by, y, ct));
            self.emit(Inst::Bin(by, Bin::And, Opnd::Local(by), int(w - 1), t));
            self.emit(Inst::Bin(back, Bin::WrapSub, int(0), Opnd::Local(by), t));
            self.emit(Inst::Bin(back, Bin::And, Opnd::Local(back), int(w - 1), t));
            let other = self.tmp(t);
            let (a, b) = if left { (Bin::Shl, Bin::Shr) } else { (Bin::Shr, Bin::Shl) };
            self.emit(Inst::Bin(other, b, x.clone(), Opnd::Local(back), t));
            self.emit(Inst::Bin(r, a, x, Opnd::Local(by), t));
            self.emit(Inst::Bin(r, Bin::Or, Opnd::Local(r), Opnd::Local(other), t));
            return Ok(self.val(t, r));
        }
        let mut no = vec![];
        if known.is_none_or(|n| n < 0 || n >= w) {
            if count.signed() { no.push(self.unless(Bin::Ge, y.clone(), int(0), ct)); }
            no.push(self.unless(Bin::Lt, y.clone(), int(w), ct));
        }
        self.emit(Inst::Trunc(by, y.clone(), ct));
        self.emit(Inst::Bin(r, if n.name.ends_with("Left") { Bin::Shl } else { Bin::Shr }, x, Opnd::Local(by), t));
        if n.name.starts_with("Try") { return Ok(self.fits(t, Opnd::Local(r), no)); }
        if no.is_empty() { return Ok(self.val(t, r)); }
        let end = self.jump();
        for x in no { self.patch(x); }
        let shown = self.tmp(ct);
        self.emit(Inst::Store(Place::local(shown), y));
        let parts = [self.tmp(STRING), self.tmp(STRING), self.tmp(STRING)];
        self.emit(Inst::Const(parts[0], Const::Str("no se puede desplazar ".into())));
        self.emit(Inst::Format(parts[1], Place::local(shown)));
        self.emit(Inst::Const(parts[2], Const::Str(format!(" posiciones un {}: de 0 a {}", k.name(), w - 1))));
        let m = self.tmp(STRING);
        self.emit(Inst::Concat(m, parts.into_iter().map(Place::local).collect()));
        self.emit(Inst::Fault(Opnd::Local(m)));
        self.patch(end);
        Ok(self.val(t, r))
    }

    /// `a.TryAdd(b)`, `a.WrappingAdd(b)`, `a.SaturatingAdd(b)`: enteros que no fallan al salirse.
    fn overflowing(&mut self, k: IntKind, v: Val, n: &Ident, kind: &str, op: &str, args: &[Arg], s: Span) -> Out<Option<Val>> {
        let (wrap, over) = match op { "Add" => (Bin::WrapAdd, Bin::OverAdd), "Sub" => (Bin::WrapSub, Bin::OverSub), "Mul" => (Bin::WrapMul, Bin::OverMul), _ => return Ok(None) };
        let [Arg { label: None, value }] = args else { return self.err(s, "NX-E0111", format!("`{}` lleva un argumento", n.name)); };
        let t = v.ty;
        let v = self.freeze(v, value);
        let y = self.expr(value, Some(t))?;
        self.expect(&y, t, value.span)?;
        if y.ty == NEVER { return Ok(Some(y)); }
        let (a, b) = (self.scalar(v), self.scalar(y));
        self.at = s;
        let r = self.tmp(t);
        self.emit(Inst::Bin(r, wrap, a.clone(), b.clone(), t));
        if kind == "Wrapping" { return Ok(Some(self.val(t, r))); }
        let c = self.tmp(BOOL);
        self.emit(Inst::Bin(c, over, a.clone(), b.clone(), t));
        let zero = Opnd::Const(Const::Int(0));
        if kind == "Try" {
            self.emit(Inst::Un(c, Un::Not, Opnd::Local(c), BOOL));
            let no = self.br_false(Opnd::Local(c));
            return Ok(Some(self.fits(t, Opnd::Local(r), vec![no])));
        }
        let fits = self.br_false(Opnd::Local(c));
        // ¿Se sale por abajo?
        let (low, high) = k.range();
        match (op, k.signed()) {
            ("Add", true) => { self.emit(Inst::Bin(c, Bin::Lt, b, zero, t)); }
            ("Sub", true) => { self.emit(Inst::Bin(c, Bin::Gt, b, zero, t)); }
            ("Mul", true) => {
                let (x, y) = (self.tmp(BOOL), self.tmp(BOOL));
                self.emit(Inst::Bin(x, Bin::Lt, a, zero.clone(), t));
                self.emit(Inst::Bin(y, Bin::Lt, b, zero, t));
                self.emit(Inst::Bin(c, Bin::Ne, Opnd::Local(x), Opnd::Local(y), BOOL));
            }
            (op, _) => { self.emit(Inst::Const(c, Const::Bool(op == "Sub"))); }
        }
        let up = self.br_false(Opnd::Local(c));
        self.emit(Inst::Const(r, Const::Int(low)));
        let end = self.jump();
        self.patch(up);
        self.emit(Inst::Const(r, Const::Int(high)));
        self.patch(end);
        self.patch(fits);
        Ok(Some(self.val(t, r)))
    }
}
