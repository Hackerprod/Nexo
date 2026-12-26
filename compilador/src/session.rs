//! Una sesión de consola: lo escrito hasta ahora y los valores que siguen vivos.
//!
//! Cada entrada se comprueba junto con todas las anteriores, como un programa que crece, y se
//! ejecuta una sola vez. Si no pasa la comprobación no se ejecuta nada. Si falla a mitad, lo que
//! ya hizo queda hecho, sus variables desaparecen y se pierden las que dejó a medias.
use crate::check::{Checker, Rejected, Want};
use crate::diag::Diag;
use crate::interp::{self, Outcome, Slots};
use crate::ir::{self, Inst, L, Opnd, T, TyDef};
use crate::lower::{Ask, Body, Said, Subject, lower_session};
use crate::own::{self, Node};
use crate::package::Graph;
use crate::parse::{self, Entry};
use crate::rt::Host;
use crate::types::Ty;
use std::rc::Rc;

struct Cell {
    /// Lo que enseñan los errores: `entrada 3` o el archivo.
    name: String,
    src: String,
    /// Falló al ejecutarse: valen sus declaraciones, y sus sentencias ya no.
    failed: bool,
    lost: Vec<usize>,
    /// Los paquetes que ve.
    graph: Option<Rc<Graph>>,
}

/// La sesión compilada, lista para seguir por donde iba.
struct Ready { program: ir::Program, vars: Vec<L>, names: Vec<(String, String)>, before: usize, from: usize, end: usize, dyns: Vec<(T, String, Vec<String>)> }

#[derive(Default)]
pub struct Session {
    cells: Vec<Cell>,
    slots: Slots,
    /// El último programa ejecutado: sabe cerrar lo que sigue abierto.
    last: Option<Ready>,
    /// La forma de cada variable, para no tocar nunca un valor vivo con otro tipo.
    shapes: Vec<String>,
    /// Qué número tiene cada tipo guardado en un `dyn`.
    order: crate::dynamic::Order,
    /// El proyecto en que se abrió la consola.
    pub graph: Option<Rc<Graph>>,
}

/// Lo que hay que contar de una entrada que se ejecutó.
#[derive(Default)]
pub struct Report {
    /// Variables nuevas, con su tipo.
    pub vars: Vec<(String, String)>,
    /// Declaraciones que tapan a otra anterior.
    pub again: Vec<String>,
    pub failure: Option<Failure>,
}
pub struct Failure { /** Tal como lo escribe `nexo run`. */ pub text: String, pub lost: Vec<String> }

/// ¿Está completa la entrada?
pub enum Reading { Empty, More, Ready }

/// Sin llegar a analizarla: `true` si quedan llaves, paréntesis o corchetes abiertos. Así un
/// error a mitad de una función no deja sus demás líneas sueltas, listas para ejecutarse.
fn unclosed(src: &str) -> bool {
    // Un texto puede llevar huecos con código, y ese código, textos.
    let mut stack: Vec<char> = vec![];
    let mut it = src.chars().peekable();
    while let Some(c) = it.next() {
        if stack.last() == Some(&'"') {
            match c {
                '\\' => { it.next(); }
                '"' => { stack.pop(); }
                '{' if it.peek() == Some(&'{') => { it.next(); }
                '{' => stack.push('h'),
                // Un texto no pasa de línea: lo que sigue ya es código.
                '\n' => while let Some('"' | 'h') = stack.last() { stack.pop(); },
                _ => {}
            }
            continue;
        }
        match c {
            '"' => stack.push('"'),
            '\n' if stack.contains(&'h') => { let at = stack.iter().position(|c| *c == '"').unwrap_or(0); stack.truncate(at); }
            '/' if it.peek() == Some(&'/') => { while it.next_if(|c| *c != '\n').is_some() {} }
            '{' | '(' | '[' => stack.push(c),
            '}' | ')' | ']' => { stack.pop(); }
            _ => {}
        }
    }
    !stack.is_empty()
}

/// `enough`: quien escribe da por acabado lo que solo está a medias, como `let x =`.
pub fn read(src: &str, enough: bool) -> Reading {
    let Ok(toks) = crate::lex::lex(0, src) else { return if unclosed(src) { Reading::More } else { Reading::Ready } };
    if toks.len() == 1 { return Reading::Empty; }
    if unclosed(src) { return Reading::More; }
    let end = toks.last().unwrap().start;
    if enough { return Reading::Ready; }
    match parse::parse_entry(0, toks) {
        Ok(e) => if e.open { Reading::More } else { Reading::Ready },
        Err(e) => if e.start >= end { Reading::More } else { Reading::Ready },
    }
}

impl Session {
    /// Carga y comprueba todo lo escrito, y además `new`.
    fn check(&self, new: Option<&Cell>, ask: Ask) -> Result<(Checker, Body, Vec<String>), Rejected> {
        let mut c = Checker::new();
        c.dyns.order = self.order.clone();
        let r = self.load(&mut c, new, ask);
        match r {
            Ok((body, again)) if c.errors.is_empty() => Ok((c, body, again)),
            Ok(_) => Err(c.program(Ok(())).unwrap_err()),
            Err(e) => Err(c.program(Err(e)).unwrap_err()),
        }
    }
    fn load(&self, c: &mut Checker, new: Option<&Cell>, ask: Ask) -> crate::diag::R<(Body, Vec<String>)> {
        let (mut decls, mut said, mut again) = (vec![], vec![], vec![]);
        c.load_std("prelude", &mut decls)?;
        for cell in self.cells.iter().chain(new) {
            let parent = said.last().map(|s: &Said| s.module);
            let (m, Entry { decls: mut own, stmts, shows, .. }) = c.new_cell(cell.name.clone(), parent, &cell.name, &cell.src)?;
            if new.is_some_and(|n| std::ptr::eq(n, cell)) { again = own.iter().filter_map(|d| d.name()).filter(|n| parent.is_some_and(|p| c.wrote(p, n))).map(str::to_owned).collect(); }
            decls.extend(own.drain(..).map(|d| (m, d)));
            if let Some(g) = &cell.graph { c.load_packages(m, &cell.name, g, &mut decls)?; }
            c.load_children(m, &cell.name, &mut decls)?;
            let (stmts, shows) = if cell.failed { (vec![], false) } else { (stmts, shows) };
            said.push(Said { module: m, stmts, shows, lost: cell.lost.clone() });
        }
        if said.is_empty() { let (m, _) = c.new_cell("package".into(), None, "", "")?; said.push(Said { module: m, stmts: vec![], shows: false, lost: vec![] }); }
        c.define(decls)?;
        let id = c.funcs.len();
        c.funcs.push(None);
        let (f, body) = lower_session(c, said, ask)?;
        c.funcs[id] = Some(f);
        c.entry = Some(id as ir::F);
        c.finish(Want::Check)?;
        Ok((body, again))
    }

    fn compile(&self, new: Option<&Cell>) -> Result<(Ready, Vec<String>), Rejected> {
        let (c, body, again) = self.check(new, Ask::Run)?;
        let names = body.vars.iter().map(|v| (v.0.clone(), c.tname(v.2))).collect();
        let dyns = c.dyn_order();
        let program = c.program(Ok(()))?;
        let pauses: Vec<usize> = program.funcs[program.main as usize].code.iter().enumerate().filter(|(_, i)| matches!(i, Inst::Yield(Opnd::Const(ir::Const::Unit)))).map(|(n, _)| n).collect();
        let k = pauses.len();
        let from = if k < 2 { 0 } else { pauses[k - 2] + 1 };
        Ok((Ready { vars: body.vars.iter().map(|v| v.1).collect(), names, before: body.before, from, end: pauses[k - 1] + 1, program, dyns }, again))
    }

    /// Comprueba `src` y, si está bien, lo ejecuta.
    pub fn run(&mut self, name: &str, src: &str, host: &mut Host) -> Result<Report, Rejected> { self.run_in(self.graph.clone(), name, src, host) }
    /// Lo mismo para un archivo, con los paquetes de su proyecto.
    pub fn run_in(&mut self, graph: Option<Rc<Graph>>, name: &str, src: &str, host: &mut Host) -> Result<Report, Rejected> {
        let mut cell = Cell { name: name.into(), src: src.into(), failed: false, lost: vec![], graph };
        let (ready, again) = self.compile(Some(&cell)).map_err(|e| self.explain(e))?;
        let whole = |msg: &str, help: &str| Err((vec![(name.to_owned(), src.to_owned())], vec![*Diag::new(0, 0, 0, "NX-E0006", msg).help(help)]));
        if !ready.program.foreign.is_empty() { return whole("la consola no llama a librerías de C", "ponlo en un archivo y ejecútalo con `nexo run`"); }
        let main = &ready.program.funcs[ready.program.main as usize];
        let shapes: Vec<String> = ready.vars.iter().map(|l| shape(&ready.program, main.locals[*l as usize].ty)).collect();
        if let Some(i) = self.shapes.iter().zip(&shapes).position(|(a, b)| a != b) {
            return whole(&format!("esto cambiaría `{}`, que ya tiene un valor", ready.names[i].0), "declara otra vez el tipo, con otro nombre o con el mismo, y crea valores nuevos");
        }
        let mut report = Report { again, ..Report::default() };
        // Si la entrada falla, sus sentencias se olvidan, y con ellas los tipos que solo aparecen ahí.
        let grown: Vec<T> = ready.dyns.iter().filter(|(_, k, v)| self.order.get(k).map_or(0, Vec::len) < v.len()).map(|d| d.0).collect();
        // Una vista se pierde si la entrada falla: lo que mira pudo quedar a medias.
        let risky: Vec<T> = grown.iter().copied().chain((0..ready.program.types.len() as T).filter(|t| matches!(ready.program.types[*t as usize], TyDef::Slice(_)))).collect();
        match interp::resume(&ready.program, host, &mut self.slots, &ready.vars, ready.before, ready.from, &|t| holds(&ready.program, t, &risky, &mut vec![])) {
            Outcome::Done => {
                report.vars = ready.names[ready.before..].iter().filter(|v| v.0 != "_").cloned().collect();
                self.shapes = shapes;
                self.order.extend(ready.dyns.iter().map(|(_, k, v)| (k.clone(), v.clone())));
                self.last = Some(ready);
            }
            Outcome::Error { text, lost } => { report.failure = Some(Failure { text, lost: self.fail(&mut cell, lost, &ready) }); }
            Outcome::Fault { text, at, lost } => {
                let (file, code) = &ready.program.files[at.file as usize];
                let (line, column, _) = crate::diag::position(code, at.start);
                report.failure = Some(Failure { text: format!("fallo: {text} en {file}:{line}:{column}"), lost: self.fail(&mut cell, lost, &ready) });
            }
        }
        self.cells.push(cell);
        Ok(report)
    }
    /// Lo primero que se intenta en una consola y Nexo no hace: usar una variable dentro de una función.
    fn explain(&self, (files, mut list): Rejected) -> Rejected {
        for d in list.iter_mut().filter(|d| d.code == "NX-E0101" && d.help.is_none()) {
            let word = files[d.file as usize].1.get(d.start as usize..d.end as usize);
            if self.last.iter().flat_map(|r| &r.names).any(|n| Some(n.0.as_str()) == word) { d.help = Some("una función no ve las variables de la sesión: pásala como parámetro".into()); }
        }
        (files, list)
    }
    /// Los nombres de lo que se perdió, si todavía se podían usar.
    fn fail(&mut self, cell: &mut Cell, lost: Vec<usize>, ready: &Ready) -> Vec<String> {
        let names = &ready.names[..ready.before];
        let seen = lost.iter().filter(|i| !names[**i + 1..].iter().any(|n| n.0 == names[**i].0)).map(|i| names[*i].0.clone()).filter(|n| n != "_").collect();
        (cell.failed, cell.lost) = (true, lost);
        seen
    }

    /// Suelta todo, de lo último a lo primero, como al acabar un programa.
    pub fn close(&mut self, host: &mut Host) -> Option<String> {
        let mut text = None;
        if let Some(r) = self.last.take() && let Outcome::Fault { text: t, at, .. } = interp::resume(&r.program, host, &mut self.slots, &r.vars, 0, r.end, &|_| false) {
            let (file, code) = &r.program.files[at.file as usize];
            let (line, column, _) = crate::diag::position(code, at.start);
            text = Some(format!("fallo: {t} en {file}:{line}:{column}"));
        }
        host.close_all();
        *self = Self { graph: self.graph.take(), ..Self::default() };
        text
    }

    fn ask(&self, name: &str, src: &str, ask: Ask) -> Result<(Checker, Subject), Rejected> {
        let cell = Cell { name: name.into(), src: src.into(), failed: false, lost: vec![], graph: self.graph.clone() };
        let (c, body, _) = self.check(Some(&cell), ask)?;
        match body.subject {
            Some(s) => Ok((c, s)),
            None => Err((vec![(name.to_owned(), src.to_owned())], vec![*Diag::new(0, 0, src.len() as u32, "NX-E0002", "aquí va una expresión, sin `;` al final")])),
        }
    }
    /// El tipo de una expresión, o la firma de una función, sin ejecutar nada.
    pub fn type_of(&self, name: &str, src: &str) -> Result<String, Rejected> {
        let (c, s) = self.ask(name, src, Ask::Type)?;
        Ok(match s {
            Subject::Value(t) => c.tname(t),
            Subject::Fn(f) => {
                let i = &c.fns[f];
                let text = &c.files[c.modules[i.module].file as usize].1;
                let head = &text[i.decl.span.start as usize..i.decl.span.end as usize];
                head.split_whitespace().collect::<Vec<_>>().join(" ")
            }
        })
    }
    /// Qué hace, según el código al que llama: cada efecto, con su camino.
    pub fn effects(&self, name: &str, src: &str) -> Result<Vec<(u8, String)>, Rejected> {
        let (mut c, s) = self.ask(name, src, Ask::Effects)?;
        let who = subject(&mut c, s);
        Ok(own::explain(&mut c, who))
    }
    /// Dónde puede reservar memoria. `None`: depende de los tipos con que se llame.
    pub fn cost(&self, name: &str, src: &str) -> Result<Option<Vec<own::Site>>, Rejected> {
        let (mut c, s) = self.ask(name, src, Ask::Effects)?;
        let f = match subject(&mut c, s) {
            Node::Made(f) => f,
            Node::Fn(f) => match c.instances.get(&(f, vec![])) { Some(i) => *i, None => return Ok(None) },
            _ => return Ok(None),
        };
        Ok(Some(own::reserves(&mut c, f)))
    }
}

/// A quién se pregunta: la función, la closure, o lo que ejecuta la última entrada.
fn subject(c: &mut Checker, s: Subject) -> Node {
    match s {
        Subject::Fn(f) => Node::Fn(f),
        Subject::Value(t) if let Ty::Closure(i) = c.types.get(t) => Node::Made(c.closures[*i].func),
        Subject::Value(_) => {
            let id = c.entry.unwrap() as usize;
            let f = c.funcs[id].as_mut().unwrap();
            let pause = |i: &Inst| matches!(i, Inst::Yield(Opnd::Const(ir::Const::Unit)));
            let end = f.code.iter().rposition(pause).unwrap();
            let from = f.code[..end].iter().rposition(pause).map_or(0, |n| n + 1);
            for (n, i) in f.code.iter_mut().enumerate() { if n < from || n >= end || matches!(i, Inst::Yield(_)) { *i = Inst::Jump(u32::try_from(n).unwrap() + 1); } }
            f.name = "la expresión".into();
            Node::Made(id as ir::F)
        }
    }
}

/// ¿Puede llevar dentro un valor de alguno de esos tipos?
fn holds(p: &ir::Program, t: T, which: &[T], seen: &mut Vec<T>) -> bool {
    if which.is_empty() || seen.contains(&t) { return false; }
    if which.contains(&t) { return true; }
    seen.push(t);
    let mut any = |ts: Vec<T>| ts.into_iter().any(|t| holds(p, t, which, seen));
    match &p.types[t as usize] {
        TyDef::List(e) | TyDef::Slice(e) | TyDef::Array(e, _) | TyDef::Raw(e) => any(vec![*e]),
        TyDef::Struct { fields, .. } => any(fields.iter().map(|f| f.1).collect()),
        TyDef::Enum { variants, .. } => any(variants.iter().flat_map(|v| v.1.clone()).collect()),
        TyDef::Closure { caps, .. } => any(caps.iter().map(|c| c.2).collect()),
        TyDef::Gen { func, .. } => any(p.funcs[*func as usize].locals.iter().map(|l| l.ty).collect()),
        _ => false,
    }
}

/// La forma de un valor por dentro. Dos programas que dan la misma la guardan igual; un
/// generador, además, tiene que seguir en la misma instrucción.
fn shape(p: &ir::Program, t: T) -> String {
    fn go(p: &ir::Program, t: T, seen: &mut Vec<T>, o: &mut String) {
        use std::fmt::Write;
        if let Some(i) = seen.iter().position(|x| *x == t) { let _ = write!(o, "^{i}"); return; }
        match &p.types[t as usize] {
            TyDef::Array(e, n) => { seen.push(t); let _ = write!(o, "[{n}:"); go(p, *e, seen, o); o.push(']'); }
            TyDef::List(e) => { seen.push(t); o.push('['); go(p, *e, seen, o); o.push(']'); }
            TyDef::Raw(e) => { seen.push(t); o.push_str("raw["); go(p, *e, seen, o); o.push(']'); }
            TyDef::Struct { name, fields, close } => { seen.push(t); let _ = write!(o, "{name}{close}("); for f in fields { let _ = write!(o, "{}:", f.0); go(p, f.1, seen, o); } o.push(')'); }
            // Sus tipos solo crecen, y cada uno conserva su número.
            TyDef::Enum { name, .. } if name.starts_with("dyn ") => { let _ = write!(o, "{name}"); }
            TyDef::Enum { name, variants, close, .. } => { seen.push(t); let _ = write!(o, "{name}{close}<"); for v in variants { let _ = write!(o, "{}:", v.0); for t in &v.1 { go(p, *t, seen, o); } } o.push('>'); }
            TyDef::Closure { caps, .. } => { seen.push(t); o.push_str("fn("); for c in caps { let _ = write!(o, "{:?}", c.1); go(p, c.2, seen, o); } o.push(')'); }
            TyDef::Gen { func, .. } => {
                seen.push(t);
                let f = &p.funcs[*func as usize];
                let _ = write!(o, "gen {}(", f.name);
                for l in &f.locals { if l.is_ref { o.push('&'); } go(p, l.ty, seen, o); }
                for i in &f.code { let d = format!("{i:?}"); o.push_str(d.split('(').next().unwrap()); o.push(' '); }
                o.push(')');
            }
            d => { let _ = write!(o, "{d:?}"); }
        }
        // Un tipo que se repite al lado, y no dentro, se vuelve a escribir entero.
        if seen.last() == Some(&t) { seen.pop(); }
    }
    let mut o = String::new();
    go(p, t, &mut vec![], &mut o);
    o
}
