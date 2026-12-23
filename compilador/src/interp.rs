//! Intérprete de la IR. Cada marco tiene sus locales en memoria fija, así que una
//! referencia es un puntero; `check` garantiza que lo apuntado sigue vivo y quieto.
use crate::diag::position;
use crate::ir::*;
use crate::rt::{self, Ext, Host};
use std::cmp::Ordering;
use std::fmt::Write;
use std::rc::Rc;

#[derive(Default)]
enum Value {
    /// Unit, o un lugar del que ya se movió el valor.
    #[default]
    Empty,
    /// Bool y enteros; U64 guarda sus bits.
    Int(i64),
    Float(f64),
    Str(Rc<String>),
    Arr(Box<Vec<Value>>),
    /// Struct o entorno de closure.
    Agg(Box<[Value]>),
    Enum(u32, Option<Box<Vec<Value>>>),
    Gen(Box<Frame>),
    Res(u64),
    Ref(*mut Value),
}

struct Frame { func: F, pc: u32, dst: L, /** Reanudado con Next. */ gen_: bool, locals: Vec<Value> }

const MAX_FRAMES: usize = 200_000;

struct Vm<'a> {
    p: &'a Program,
    host: &'a mut Host,
    pool: Vec<Vec<Value>>,
    mocks: Vec<i64>,
    ext: Vec<Vec<Option<rt::ExtFn>>>,
}

/// Mensaje y posición de un fallo.
type Fail = String;

/// Ejecuta `Main` y devuelve el código de salida.
pub fn run(p: &Program, host: &mut Host) -> i32 {
    // Las externas se resuelven una vez.
    let ext = p.funcs.iter().map(|f| f.code.iter().map(|i| if let Inst::CallExt(_, n, _) = i { rt::lookup(n) } else { None }).collect()).collect();
    let mut vm = Vm { p, host, pool: vec![], mocks: vec![], ext };
    let r = vm.main();
    let code = match r {
        Ok(None) => 0,
        Ok(Some(e)) => { let _ = vm.host.print_error(&format!("error: {e}")); 1 }
        Err((msg, loc)) => {
            let (name, src) = &p.files[loc.file as usize];
            let (line, col, _) = position(src, loc.start);
            let _ = vm.host.print_error(&format!("fallo: {msg} en {name}:{line}:{col}"));
            101
        }
    };
    if !vm.host.flush() && code == 0 { return 1; }
    code
}

macro_rules! int { ($v:expr) => { match $v { Value::Int(n) => *n, _ => 0 } } }

impl Vm<'_> {
    fn frame(&mut self, f: F, dst: L) -> Frame {
        let n = self.p.funcs[f as usize].locals.len();
        let mut locals = self.pool.pop().unwrap_or_default();
        locals.clear();
        locals.resize_with(n, Value::default);
        Frame { func: f, pc: 0, dst, gen_: false, locals }
    }

    fn main(&mut self) -> Result<Option<String>, (Fail, Loc)> {
        let f = self.frame(self.p.main, 0);
        let ret = self.p.funcs[self.p.main as usize].ret;
        let mut out = self.exec(f)?;
        let r = if let (Value::Enum(1, Some(e)), TyDef::Enum { variants, .. }) = (&out, &self.p.types[ret as usize]) {
            let mut s = String::new();
            self.fmt(&e[0], variants[1].1[0], &mut s);
            Some(s)
        } else { None };
        self.drop_value(&mut out, ret);
        Ok(r)
    }

    /// Ejecuta un marco hasta que termina.
    fn exec(&mut self, first: Frame) -> Result<Value, (Fail, Loc)> {
        let p = self.p;
        let mut stack: Vec<Frame> = vec![];
        let mut fr = first;
        loop {
            let func = &p.funcs[fr.func as usize];
            // Bucle del marco actual; sale al llamar o volver.
            let next: Option<Frame> = loop {
                let pc = fr.pc as usize;
                fr.pc += 1;
                match self.step(func, &mut fr, pc) {
                    Ok(Flow::Next) => {}
                    Ok(Flow::Enter(f)) => break Some(f),
                    Ok(Flow::Leave(v, yielded)) => {
                        let Some(mut up) = stack.pop() else { return Ok(v) };
                        let v = if fr.gen_ {
                            let gen_ = std::mem::replace(&mut fr, Frame { func: 0, pc: 0, dst: 0, gen_: false, locals: vec![] });
                            let dst = gen_.dst;
                            // El generador vuelve a su sitio: lo guardó `Next` en `parked`.
                            let slot = up.locals.last_mut().unwrap() as *mut Value;
                            let Value::Ref(home) = std::mem::take(unsafe { &mut *slot }) else { unreachable!() };
                            up.locals.pop();
                            if yielded { unsafe { *home = Value::Gen(Box::new(gen_)); } } else {
                                // Terminado: queda un marco que ya no produce nada.
                                let mut g = gen_;
                                g.pc = u32::MAX;
                                unsafe { *home = Value::Gen(Box::new(g)); }
                            }
                            up.dst = dst;
                            if yielded { Value::Enum(1, Some(Box::new(vec![v]))) } else { Value::Enum(0, None) }
                        } else {
                            up.dst = fr.dst;
                            self.pool.push(std::mem::take(&mut fr.locals));
                            v
                        };
                        let d = up.dst as usize;
                        up.locals[d] = v;
                        fr = up;
                        break None;
                    }
                    Err(m) => return Err((m, func.locs[pc])),
                }
            };
            if let Some(f) = next {
                if stack.len() >= MAX_FRAMES { return Err(("se agotó la pila de llamadas".into(), p.funcs[fr.func as usize].locs[fr.pc as usize - 1])); }
                stack.push(std::mem::replace(&mut fr, f));
            }
        }
    }

    fn place(&self, fr: &mut Frame, p: &Place) -> Result<*mut Value, Fail> {
        let mut v: *mut Value = &mut fr.locals[p.base as usize];
        // Seguro: los locales de un marco no cambian de sitio y lo prestado sigue vivo.
        unsafe {
            if let Value::Ref(r) = &*v { v = *r; }
            for x in &p.proj {
                v = match x {
                    Proj::Field(i) => match &mut *v { Value::Agg(a) => &mut a[*i as usize], _ => return Err("interno: campo de un valor vacío".into()) },
                    Proj::Payload(_, i) => match &mut *v { Value::Enum(_, Some(a)) => &mut a[*i as usize], _ => return Err("interno: variante vacía".into()) },
                    Proj::Index(o) => {
                        let (i, big) = self.index(fr, o);
                        match &mut *v {
                            Value::Arr(a) => {
                                let n = a.len();
                                match usize::try_from(i).ok().filter(|_| !big).and_then(|i| a.get_mut(i)) {
                                    Some(x) => x,
                                    None => return Err(if big { format!("índice {} fuera de rango (longitud {n})", i as u64) } else { format!("índice {i} fuera de rango (longitud {n})") }),
                                }
                            }
                            _ => return Err("interno: índice de un valor vacío".into()),
                        }
                    }
                };
                if let Value::Ref(r) = &*v { v = *r; }
            }
        }
        Ok(v)
    }
    fn index(&self, fr: &Frame, o: &Opnd) -> (i64, bool) {
        match o {
            Opnd::Local(l) => {
                let i = int!(deref(&fr.locals[*l as usize]));
                (i, i < 0 && matches!(self.p.types[self.p.funcs[fr.func as usize].locals[*l as usize].ty as usize], TyDef::Int(IntKind::U64)))
            }
            Opnd::Const(Const::Int(n)) => (*n as i64, false),
            Opnd::Const(_) => (0, false),
        }
    }

    /// Lee un escalar sin moverlo.
    fn num(&self, fr: &Frame, o: &Opnd) -> i64 {
        match o { Opnd::Local(l) => int!(deref(&fr.locals[*l as usize])), Opnd::Const(Const::Int(n)) => *n as i64, Opnd::Const(Const::Bool(b)) => i64::from(*b), Opnd::Const(_) => 0 }
    }
    fn float(&self, fr: &Frame, o: &Opnd, single: bool) -> f64 {
        match o {
            Opnd::Local(l) => match deref(&fr.locals[*l as usize]) { Value::Float(x) => *x, _ => 0.0 },
            Opnd::Const(Const::Float(x)) => if single { f64::from(*x as f32) } else { *x },
            Opnd::Const(_) => 0.0,
        }
    }
    /// Toma el valor: copia escalares y mueve lo demás. `t` es el tipo que recibe.
    fn take(&self, fr: &mut Frame, o: &Opnd, t: T) -> Value {
        match o {
            Opnd::Const(c) => self.constant(c, t),
            Opnd::Local(l) => {
                let v = &mut fr.locals[*l as usize];
                match v {
                    Value::Int(n) => Value::Int(*n),
                    Value::Float(x) => Value::Float(*x),
                    Value::Ref(r) => match unsafe { &**r } { Value::Int(n) => Value::Int(*n), Value::Float(x) => Value::Float(*x), _ => Value::Empty },
                    _ => std::mem::take(v),
                }
            }
        }
    }
    fn constant(&self, c: &Const, t: T) -> Value {
        match c {
            Const::Unit => Value::Empty,
            Const::Bool(b) => Value::Int(i64::from(*b)),
            Const::Int(n) => Value::Int(*n as i64),
            Const::Float(x) => Value::Float(if matches!(self.p.types[t as usize], TyDef::F32) { f64::from(*x as f32) } else { *x }),
            Const::Str(s) => Value::Str(Rc::new(s.clone())),
        }
    }

    fn step(&mut self, func: &Func, fr: &mut Frame, pc: usize) -> Result<Flow, Fail> {
        let p = self.p;
        let ty = |l: L| func.locals[l as usize].ty;
        macro_rules! set { ($l:expr, $v:expr) => {{ let v = $v; fr.locals[*$l as usize] = v; }}; }
        match &func.code[pc] {
            Inst::Const(l, c) => set!(l, self.constant(c, ty(*l))),
            Inst::Copy(l, q) => { let v = self.place(fr, q)?; set!(l, copy(unsafe { &*v })); }
            Inst::Take(l, q) => {
                let v = unsafe { &mut *self.place(fr, q)? };
                let v = match v { Value::Int(n) => Value::Int(*n), Value::Float(x) => Value::Float(*x), v => std::mem::take(v) };
                set!(l, v);
            }
            Inst::Store(q, o) => {
                let t = self.type_of(func, q);
                let v = self.take(fr, o, t);
                let at = self.place_root(fr, q)?;
                unsafe { *at = v; }
            }
            Inst::Ref(l, q) => { let v = self.place(fr, q)?; set!(l, Value::Ref(v)); }
            Inst::Drop(q) => {
                let v = self.place(fr, q)?;
                let t = self.type_of(func, q);
                self.drop_value(unsafe { &mut *v }, t);
            }
            Inst::Bin(l, op, a, b, t) => {
                let v = match p.types[*t as usize] {
                    TyDef::F32 | TyDef::F64 => {
                        let single = matches!(p.types[*t as usize], TyDef::F32);
                        let (x, y) = (self.float(fr, a, single), self.float(fr, b, single));
                        let r = |x: f64| Value::Float(if single { f64::from(x as f32) } else { x });
                        match op {
                            Bin::Add => r(x + y), Bin::Sub => r(x - y), Bin::Mul => r(x * y), Bin::Div => r(x / y), Bin::Rem => r(x % y),
                            Bin::Lt => b2v(x < y), Bin::Le => b2v(x <= y), Bin::Gt => b2v(x > y), Bin::Ge => b2v(x >= y), Bin::Eq => b2v(x == y), Bin::Ne => b2v(x != y),
                        }
                    }
                    TyDef::Int(IntKind::I64) => { let (x, y) = (self.num(fr, a), self.num(fr, b)); int_op(*op, x, y)? }
                    TyDef::Int(k) => { let (x, y) = (self.num(fr, a), self.num(fr, b)); small_op(k, *op, x, y)? }
                    _ => { let (x, y) = (self.num(fr, a), self.num(fr, b)); match op { Bin::Eq => b2v(x == y), Bin::Ne => b2v(x != y), Bin::Lt => b2v(x < y), Bin::Le => b2v(x <= y), Bin::Gt => b2v(x > y), _ => b2v(x >= y) } }
                };
                set!(l, v);
            }
            Inst::Un(l, op, a, t) => {
                let v = match (op, &p.types[*t as usize]) {
                    (Un::Not, _) => b2v(self.num(fr, a) == 0),
                    (Un::Neg, TyDef::Int(k)) => { let n = -wide(*k, self.num(fr, a)); if n < k.range().0 || n > k.range().1 { return Err("desbordamiento al negar".into()); } Value::Int(n as i64) }
                    (Un::Neg, _) => Value::Float(-self.float(fr, a, false)),
                };
                set!(l, v);
            }
            Inst::Cast(l, a, from) => { let v = self.cast(fr, a, *from, ty(*l))?; set!(l, v); }
            Inst::Eq(l, a, b) => {
                let (x, y) = (self.place(fr, a)?, self.place(fr, b)?);
                set!(l, b2v(eq(unsafe { &*x }, unsafe { &*y })));
            }
            Inst::Cmp(l, a, b) => {
                let (x, y) = (self.place(fr, a)?, self.place(fr, b)?);
                let t = self.type_of(func, a);
                set!(l, Value::Int(self.cmp(unsafe { &*x }, unsafe { &*y }, t) as i64));
            }
            Inst::Hash(l, a) => {
                let x = self.place(fr, a)?;
                let mut h = 0xcbf2_9ce4_8422_2325u64;
                hash(unsafe { &*x }, &mut h);
                h ^= h >> 32;
                h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                h ^= h >> 29;
                set!(l, Value::Int(h as i64));
            }
            Inst::Format(l, a) => {
                let x = self.place(fr, a)?;
                let mut s = String::new();
                self.fmt(unsafe { &*x }, self.type_of(func, a), &mut s);
                set!(l, Value::Str(Rc::new(s)));
            }
            Inst::Print(a) => {
                let x = self.place(fr, a)?;
                let mut s = String::new();
                self.fmt(unsafe { &*x }, self.type_of(func, a), &mut s);
                let _ = self.host.print(&s, true);
            }
            Inst::Concat(l, ps) => {
                let mut s = String::new();
                for q in ps { if let Value::Str(x) = unsafe { &*self.place(fr, q)? } { s.push_str(x); } }
                set!(l, Value::Str(Rc::new(s)));
            }
            Inst::MakeStruct(l, v) => {
                let TyDef::Struct { fields, .. } = &p.types[ty(*l) as usize] else { unreachable!() };
                let a: Box<[Value]> = v.iter().zip(fields).map(|(o, f)| self.take(fr, o, f.1)).collect();
                set!(l, Value::Agg(a));
            }
            Inst::MakeEnum(l, tag, v) => {
                let TyDef::Enum { variants, .. } = &p.types[ty(*l) as usize] else { unreachable!() };
                let a: Vec<Value> = v.iter().zip(&variants[*tag as usize].1).map(|(o, t)| self.take(fr, o, *t)).collect();
                set!(l, Value::Enum(*tag, if a.is_empty() { None } else { Some(Box::new(a)) }));
            }
            Inst::MakeArray(l, v) => {
                let TyDef::Array(e) = p.types[ty(*l) as usize] else { unreachable!() };
                let a: Vec<Value> = v.iter().map(|o| self.take(fr, o, e)).collect();
                set!(l, Value::Arr(Box::new(a)));
            }
            Inst::MakeClosure(l, v) => {
                let TyDef::Closure { caps, .. } = &p.types[ty(*l) as usize] else { unreachable!() };
                let mut a = Vec::with_capacity(v.len());
                for (x, c) in v.iter().zip(caps) { a.push(match x { Arg::Val(o) => self.take(fr, o, c.2), Arg::Ref(q) => Value::Ref(self.place(fr, q)?) }); }
                set!(l, Value::Agg(a.into()));
            }
            Inst::MakeGen(l, v) => {
                let TyDef::Gen { func: g, .. } = p.types[ty(*l) as usize] else { unreachable!() };
                let mut n = self.frame(g, 0);
                self.pass(fr, &mut n, v, g)?;
                n.gen_ = true;
                set!(l, Value::Gen(Box::new(n)));
            }
            Inst::Tag(l, a) => {
                let x = self.place(fr, a)?;
                let t = match unsafe { &*x } { Value::Enum(t, _) => i64::from(*t), _ => 0 };
                set!(l, Value::Int(t));
            }
            Inst::Call(l, g, v) => {
                let mut n = self.frame(*g, *l);
                self.pass(fr, &mut n, v, *g)?;
                return Ok(Flow::Enter(n));
            }
            Inst::CallExt(l, name, v) => { let r = self.external(func, fr, pc, name, v, ty(*l))?; set!(l, r); }
            Inst::Next(l, a) => {
                let home = self.place(fr, a)?;
                match unsafe { &mut *home } {
                    Value::Gen(g) if g.pc != u32::MAX => {
                        let Value::Gen(g) = std::mem::take(unsafe { &mut *home }) else { unreachable!() };
                        let mut g = *g;
                        g.dst = *l;
                        // Recuerda dónde vive el generador hasta que devuelva el control. La capacidad
                        // está reservada, así que los demás locales no se mueven.
                        if fr.locals.len() == fr.locals.capacity() { return Err("interno: marco sin hueco".into()); }
                        fr.locals.push(Value::Ref(home));
                        return Ok(Flow::Enter(g));
                    }
                    _ => set!(l, Value::Enum(0, None)),
                }
            }
            Inst::Len(l, a) => {
                let x = self.place(fr, a)?;
                let n = match unsafe { &*x } { Value::Arr(v) => v.len() as i64, _ => 0 };
                set!(l, Value::Int(n));
            }
            Inst::Push(a, o) => {
                let TyDef::Array(e) = p.types[self.type_of(func, a) as usize] else { unreachable!() };
                let v = self.take(fr, o, e);
                match unsafe { &mut *self.place(fr, a)? } { Value::Arr(x) => x.push(v), x => *x = Value::Arr(Box::new(vec![v])) }
            }
            Inst::Pop(l, a) => {
                let x = self.place(fr, a)?;
                let v = match unsafe { &mut *x } { Value::Arr(v) => v.pop(), _ => None };
                set!(l, match v { Some(v) => Value::Enum(1, Some(Box::new(vec![v]))), None => Value::Enum(0, None) });
            }
            Inst::Jump(t) => fr.pc = *t,
            Inst::Br(o, a, b) => fr.pc = if self.num(fr, o) != 0 { *a } else { *b },
            Inst::Ret(o) => { let v = self.take(fr, o, func.ret); return Ok(Flow::Leave(v, false)); }
            Inst::Yield(o) => { let v = self.take(fr, o, func.generator.unwrap()); return Ok(Flow::Leave(v, true)); }
            Inst::Fault(o) => { let t = match o { Opnd::Local(l) => ty(*l), _ => 0 }; return Err(match self.take(fr, o, t) { Value::Str(s) => s.to_string(), _ => String::new() }); }
        }
        Ok(Flow::Next)
    }

    /// Como `place`, pero un local `is_ref` sin proyecciones se escribe a través.
    fn place_root(&self, fr: &mut Frame, q: &Place) -> Result<*mut Value, Fail> { self.place(fr, q) }

    fn pass(&mut self, fr: &mut Frame, to: &mut Frame, args: &[Arg], g: F) -> Result<(), Fail> {
        for (i, a) in args.iter().enumerate() {
            to.locals[i] = match a { Arg::Val(o) => self.take(fr, o, self.p.funcs[g as usize].locals[i].ty), Arg::Ref(q) => Value::Ref(self.place(fr, q)?) };
        }
        Ok(())
    }

    fn type_of(&self, func: &Func, q: &Place) -> T {
        let mut t = func.locals[q.base as usize].ty;
        for x in &q.proj {
            t = match (x, &self.p.types[t as usize]) {
                (Proj::Field(i), TyDef::Struct { fields, .. }) => fields[*i as usize].1,
                (Proj::Field(i), TyDef::Closure { caps, .. }) => caps[*i as usize].2,
                (Proj::Payload(v, i), TyDef::Enum { variants, .. }) => variants[*v as usize].1[*i as usize],
                (Proj::Index(_), TyDef::Array(e)) => *e,
                _ => unreachable!(),
            };
        }
        t
    }

    fn cast(&self, fr: &Frame, a: &Opnd, from: T, to: T) -> Result<Value, Fail> {
        let (f, t) = (&self.p.types[from as usize], &self.p.types[to as usize]);
        Ok(match (f, t) {
            (TyDef::Int(f), TyDef::Int(t)) => {
                let n = wide(*f, self.num(fr, a));
                if n < t.range().0 || n > t.range().1 { return Err(format!("{n} no cabe en {}", t.name())); }
                Value::Int(n as i64)
            }
            (TyDef::Int(IntKind::U64), TyDef::F32) => Value::Float(f64::from(self.num(fr, a) as u64 as f32)),
            (TyDef::Int(_), TyDef::F32) => Value::Float(f64::from(self.num(fr, a) as f32)),
            (TyDef::Int(IntKind::U64), _) => Value::Float(self.num(fr, a) as u64 as f64),
            (TyDef::Int(_), _) => Value::Float(self.num(fr, a) as f64),
            (_, TyDef::Int(t)) => {
                let x = self.float(fr, a, matches!(f, TyDef::F32));
                let (lo, hi) = t.range();
                let y = x.trunc();
                if !(y >= lo as f64 && y < (hi + 1) as f64) {
                    let mut s = String::new();
                    self.fmt(&Value::Float(x), from, &mut s);
                    return Err(format!("{s} no cabe en {}", t.name()));
                }
                Value::Int(y as i128 as i64)
            }
            (_, TyDef::F32) => Value::Float(f64::from(self.float(fr, a, false) as f32)),
            _ => Value::Float(self.float(fr, a, matches!(f, TyDef::F32))),
        })
    }

    fn external(&mut self, func: &Func, fr: &mut Frame, pc: usize, name: &str, args: &[Arg], ret: T) -> Result<Value, Fail> {
        match name {
            "mock_open" | "mock_blocking_open" => {
                let Arg::Val(o) = &args[0] else { unreachable!() };
                let n = self.num(fr, o);
                self.mocks.push(n);
                let _ = self.host.print_error(&format!("mock-resource:open:{}:{n}", self.mocks.len() - 1));
                return Ok(Value::Res(self.mocks.len() as u64));
            }
            "mock_inspect" => {
                let Arg::Ref(q) = &args[0] else { unreachable!() };
                if let Value::Res(id) = unsafe { &*self.place(fr, q)? } { let _ = self.host.print_error(&format!("mock-resource:inspect:{}:{}", id - 1, self.mocks[*id as usize - 1])); }
                return Ok(Value::Empty);
            }
            _ => {}
        }
        let Some(f) = self.ext[fr.func as usize][pc] else { return Err(format!("interno: no existe la función externa `{name}`")) };
        let mut v = Vec::with_capacity(args.len());
        for a in args {
            v.push(match a {
                Arg::Val(o) => { let t = match o { Opnd::Local(l) => func.locals[*l as usize].ty, Opnd::Const(Const::Bool(_)) => u32::MAX, _ => ret }; let bool_ = t == u32::MAX || matches!(self.p.types[t as usize], TyDef::Bool); let x = self.take(fr, o, 0); to_ext(&x, bool_) }
                Arg::Ref(q) => { let t = self.type_of(func, q); self.ext_of(unsafe { &*self.place(fr, q)? }, t) }
            });
        }
        let r = f(&mut v, self.host);
        for (a, x) in args.iter().zip(v) {
            if let Arg::Ref(q) = a { let at = self.place(fr, q)?; unsafe { *at = from_ext(x); } }
        }
        Ok(from_ext(r))
    }
    fn ext_of(&self, v: &Value, t: T) -> Ext {
        match (&self.p.types[t as usize], v) {
            (TyDef::Bool, v) => to_ext(v, true),
            (TyDef::Array(e), v) => {
                let empty = vec![];
                let items = if let Value::Arr(a) = v { a } else { &empty };
                if matches!(self.p.types[*e as usize], TyDef::String) { Ext::Strs(items.iter().map(|x| if let Value::Str(s) = x { s.clone() } else { Rc::default() }).collect()) } else { Ext::Ints(items.iter().map(|x| int!(x)).collect()) }
            }
            (TyDef::String, Value::Str(s)) => Ext::Str(s.clone()),
            (TyDef::String, _) => Ext::Str(Rc::default()),
            (TyDef::Resource(_), v) => Ext::Res(if let Value::Res(n) = v { *n } else { 0 }),
            (_, v) => to_ext(v, false),
        }
    }

    fn drop_value(&mut self, v: &mut Value, t: T) {
        let p = self.p;
        match std::mem::take(v) {
            Value::Res(id) => if let TyDef::Resource(k) = &p.types[t as usize] {
                if k.starts_with("Mock") { let _ = self.host.print_error(&format!("mock-resource:close:{}:{}", id - 1, self.mocks[id as usize - 1])); } else { rt::drop_resource(k, id, self.host); }
            },
            // El resto lo libera Rust; solo hay que recorrer lo que lleva recursos dentro.
            mut v if self.has_resource(t) => match (&mut v, &p.types[t as usize]) {
                (Value::Arr(a), TyDef::Array(e)) => for x in a.iter_mut().rev() { self.drop_value(x, *e); },
                (Value::Agg(a), TyDef::Struct { fields, .. }) => for (x, f) in a.iter_mut().zip(fields).rev() { self.drop_value(x, f.1); },
                (Value::Agg(a), TyDef::Closure { caps, .. }) => for (x, c) in a.iter_mut().zip(caps).rev() { if c.1 == CapMode::Own { self.drop_value(x, c.2); } },
                (Value::Enum(tag, Some(a)), TyDef::Enum { variants, .. }) => for (x, t) in a.iter_mut().zip(&variants[*tag as usize].1).rev() { self.drop_value(x, *t); },
                (Value::Gen(g), _) => {
                    let f = &p.funcs[g.func as usize];
                    for (x, l) in g.locals.iter_mut().zip(&f.locals).rev() { if !l.is_ref { self.drop_value(x, l.ty); } }
                }
                _ => {}
            },
            _ => {}
        }
    }
    fn has_resource(&self, t: T) -> bool {
        match &self.p.types[t as usize] {
            TyDef::Resource(_) | TyDef::Gen { .. } => true,
            // Un Array puede hacer recursivo el tipo: ante la duda, se recorre.
            TyDef::Array(e) => !matches!(self.p.types[*e as usize], TyDef::Int(_) | TyDef::Bool | TyDef::F64 | TyDef::F32 | TyDef::String | TyDef::Unit),
            TyDef::Struct { fields, .. } => fields.iter().any(|f| self.has_resource(f.1)),
            TyDef::Enum { variants, .. } => variants.iter().any(|v| v.1.iter().any(|t| self.has_resource(*t))),
            TyDef::Closure { caps, .. } => caps.iter().any(|c| self.has_resource(c.2)),
            _ => false,
        }
    }

    fn cmp(&self, a: &Value, b: &Value, t: T) -> Ordering {
        let each = |x: &[Value], y: &[Value], ts: &mut dyn Iterator<Item = T>| { for ((x, y), t) in x.iter().zip(y).zip(ts) { let o = self.cmp(x, y, t); if o != Ordering::Equal { return o; } } Ordering::Equal };
        match (a, b, &self.p.types[t as usize]) {
            (Value::Int(x), Value::Int(y), TyDef::Int(IntKind::U64)) => (*x as u64).cmp(&(*y as u64)),
            (Value::Int(x), Value::Int(y), _) => x.cmp(y),
            (Value::Float(x), Value::Float(y), _) => if x < y { Ordering::Less } else if x > y { Ordering::Greater } else { Ordering::Equal },
            (Value::Str(x), Value::Str(y), _) => x.as_bytes().cmp(y.as_bytes()),
            (Value::Arr(x), Value::Arr(y), TyDef::Array(e)) => each(x, y, &mut std::iter::repeat(*e)).then(x.len().cmp(&y.len())),
            (Value::Agg(x), Value::Agg(y), TyDef::Struct { fields, .. }) => each(x, y, &mut fields.iter().map(|f| f.1)),
            (Value::Enum(i, x), Value::Enum(j, y), TyDef::Enum { variants, .. }) => i.cmp(j).then_with(|| match (x, y) { (Some(x), Some(y)) => each(x, y, &mut variants[*i as usize].1.iter().copied()), _ => Ordering::Equal }),
            _ => Ordering::Equal,
        }
    }

    fn fmt(&self, v: &Value, t: T, o: &mut String) {
        let types = &self.p.types;
        match (&types[t as usize], v) {
            (_, Value::Ref(r)) => self.fmt(unsafe { &**r }, t, o),
            (TyDef::Unit, _) => o.push_str("()"),
            (TyDef::Bool, v) => o.push_str(if int!(v) != 0 { "true" } else { "false" }),
            (TyDef::Int(IntKind::U64), v) => { let _ = write!(o, "{}", int!(v) as u64); }
            (TyDef::Int(_), v) => { let _ = write!(o, "{}", int!(v)); }
            (TyDef::F32, Value::Float(x)) => { let _ = write!(o, "{:?}", *x as f32); }
            (_, Value::Float(x)) => { let _ = write!(o, "{x:?}"); }
            (_, Value::Str(s)) => o.push_str(s),
            (TyDef::Array(e), Value::Arr(a)) => {
                o.push('[');
                for (i, x) in a.iter().enumerate() { if i > 0 { o.push_str(", "); } self.fmt(x, *e, o); }
                o.push(']');
            }
            (TyDef::Struct { name, fields }, Value::Agg(a)) => {
                let _ = write!(o, "{name}(");
                for (i, (x, f)) in a.iter().zip(fields).enumerate() { if i > 0 { o.push_str(", "); } let _ = write!(o, "{}: ", f.0); self.fmt(x, f.1, o); }
                o.push(')');
            }
            (TyDef::Enum { name, variants }, Value::Enum(tag, a)) => {
                if name != "Option" && name != "Result" { let _ = write!(o, "{name}."); }
                let (n, ts) = &variants[*tag as usize];
                o.push_str(n);
                if let Some(a) = a {
                    o.push('(');
                    for (i, (x, t)) in a.iter().zip(ts).enumerate() { if i > 0 { o.push_str(", "); } self.fmt(x, *t, o); }
                    o.push(')');
                }
            }
            _ => {}
        }
    }
}

enum Flow { Next, Enter(Frame), Leave(Value, bool) }

fn deref(v: &Value) -> &Value { if let Value::Ref(r) = v { unsafe { &**r } } else { v } }
fn b2v(b: bool) -> Value { Value::Int(i64::from(b)) }
fn wide(k: IntKind, n: i64) -> i128 { if k == IntKind::U64 { i128::from(n as u64) } else { i128::from(n) } }

fn copy(v: &Value) -> Value {
    match v {
        Value::Empty => Value::Empty,
        Value::Int(n) => Value::Int(*n),
        Value::Float(x) => Value::Float(*x),
        Value::Str(s) => Value::Str(s.clone()),
        Value::Arr(a) => Value::Arr(Box::new(a.iter().map(copy).collect())),
        Value::Agg(a) => Value::Agg(a.iter().map(copy).collect()),
        Value::Enum(t, a) => Value::Enum(*t, a.as_ref().map(|a| Box::new(a.iter().map(copy).collect()))),
        Value::Ref(r) => Value::Ref(*r),
        Value::Gen(_) | Value::Res(_) => unreachable!("no se copia"),
    }
}
fn eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Arr(x), Value::Arr(y)) => x.len() == y.len() && x.iter().zip(y.iter()).all(|(a, b)| eq(a, b)),
        (Value::Agg(x), Value::Agg(y)) => x.iter().zip(y.iter()).all(|(a, b)| eq(a, b)),
        (Value::Enum(i, x), Value::Enum(j, y)) => i == j && match (x, y) { (Some(x), Some(y)) => x.iter().zip(y.iter()).all(|(a, b)| eq(a, b)), _ => true },
        _ => true,
    }
}
fn hash(v: &Value, h: &mut u64) {
    let mut bytes = |b: &[u8]| for x in b { *h = (*h ^ u64::from(*x)).wrapping_mul(0x100_0000_01b3); };
    match v {
        Value::Int(n) => bytes(&n.to_le_bytes()),
        Value::Float(x) => bytes(&(if *x == 0.0 { 0.0 } else { *x }).to_le_bytes()),
        Value::Str(s) => { bytes(s.as_bytes()); bytes(&[0xFF]); }
        Value::Arr(a) => { bytes(&(a.len() as u64).to_le_bytes()); for x in a.iter() { hash(x, h); } }
        Value::Agg(a) => for x in a.iter() { hash(x, h); },
        Value::Enum(t, a) => { bytes(&u64::from(*t).to_le_bytes()); if let Some(a) = a { for x in a.iter() { hash(x, h); } } }
        _ => {}
    }
}

fn int_op(op: Bin, x: i64, y: i64) -> Result<Value, Fail> {
    Ok(Value::Int(match op {
        Bin::Add => x.checked_add(y).ok_or("desbordamiento al sumar")?,
        Bin::Sub => x.checked_sub(y).ok_or("desbordamiento al restar")?,
        Bin::Mul => x.checked_mul(y).ok_or("desbordamiento al multiplicar")?,
        Bin::Div | Bin::Rem if y == 0 => return Err("división por cero".into()),
        Bin::Div => x.checked_div(y).ok_or("desbordamiento al dividir")?,
        Bin::Rem => x.wrapping_rem(y),
        Bin::Lt => i64::from(x < y), Bin::Le => i64::from(x <= y), Bin::Gt => i64::from(x > y),
        Bin::Ge => i64::from(x >= y), Bin::Eq => i64::from(x == y), Bin::Ne => i64::from(x != y),
    }))
}
fn small_op(k: IntKind, op: Bin, x: i64, y: i64) -> Result<Value, Fail> {
    let (a, b) = (wide(k, x), wide(k, y));
    let (r, what) = match op {
        Bin::Add => (a + b, "sumar"), Bin::Sub => (a - b, "restar"), Bin::Mul => (a * b, "multiplicar"),
        Bin::Div | Bin::Rem if b == 0 => return Err("división por cero".into()),
        Bin::Div => (a / b, "dividir"), Bin::Rem => (a % b, "dividir"),
        Bin::Lt => return Ok(b2v(a < b)), Bin::Le => return Ok(b2v(a <= b)), Bin::Gt => return Ok(b2v(a > b)),
        Bin::Ge => return Ok(b2v(a >= b)), Bin::Eq => return Ok(b2v(a == b)), Bin::Ne => return Ok(b2v(a != b)),
    };
    if r < k.range().0 || r > k.range().1 { return Err(format!("desbordamiento al {what}")); }
    Ok(Value::Int(r as i64))
}

fn to_ext(v: &Value, bool_: bool) -> Ext {
    match v {
        Value::Int(n) if bool_ => Ext::Bool(*n != 0),
        Value::Int(n) => Ext::Int(*n),
        Value::Float(x) => Ext::Float(*x),
        Value::Str(s) => Ext::Str(s.clone()),
        Value::Res(n) => Ext::Res(*n),
        _ => Ext::Unit,
    }
}
fn from_ext(x: Ext) -> Value {
    match x {
        Ext::Unit => Value::Empty,
        Ext::Bool(b) => b2v(b),
        Ext::Int(n) => Value::Int(n),
        Ext::Float(x) => Value::Float(x),
        Ext::Str(s) => Value::Str(s),
        Ext::Strs(v) => Value::Arr(Box::new(v.into_iter().map(Value::Str).collect())),
        Ext::Ints(v) => Value::Arr(Box::new(v.into_iter().map(Value::Int).collect())),
        Ext::Res(0) => Value::Empty,
        Ext::Res(n) => Value::Res(n),
    }
}
