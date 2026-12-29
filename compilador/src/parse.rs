//! Analizador sintáctico de la sintaxis oficial (F0-D15 §3.5).
use crate::ast::*;
use crate::diag::{Diag, R};
use crate::lex::{Part, Tok, Token};

const MAX_DEPTH: u32 = 400;

pub fn parse(file: u32, toks: Vec<Token>) -> R<Vec<Decl>> { Ok(parse_marked(file, toks)?.0) }

/// Lo que el texto no dice por sí solo y el formateador necesita: qué papel tiene un token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// `{` de un bloque: su contenido va en líneas propias. `true` si es el cuerpo de la
    /// sentencia o declaración, `false` si está dentro de una expresión.
    Block(bool),
    /// `(`, `[` o `<` pegados a lo anterior.
    Attach,
    /// `<` o `>` de argumentos de tipo. `>=` puede empezar por un cierre.
    Angle,
    /// `-` de signo.
    Unary,
    /// Empieza una sentencia, un miembro, una variante, un brazo o un atributo.
    Start,
    /// Empieza una declaración de módulo; `true` si no lleva cuerpo.
    Decl(bool),
    /// Aquí acaba (posición final de un token) algo que lleva `;` y no lo tiene escrito.
    End,
    /// Aquí acaba un brazo sin coma y detrás viene otro.
    Comma,
    /// Separador que sobra.
    Drop,
    /// `,` de un campo, que se escribe `;`.
    Semi,
    /// `{` de una rama que solo entrega un valor: dónde está su `}` y dónde acaba el valor.
    /// `group` si sin llaves necesita paréntesis.
    Simple { close: u32, end: u32, group: bool },
}

/// Como `parse`, con las marcas del formateador: posición en el texto y papel.
pub fn parse_marked(file: u32, toks: Vec<Token>) -> R<(Vec<Decl>, Vec<(u32, Mark)>)> {
    let (out, marks, mut bad, _) = parse_file(file, toks);
    if bad.is_empty() { Ok((out, marks)) } else { Err(Box::new(bad.swap_remove(0))) }
}
/// Lo que se entiende, todos los errores y los contratos que faltan, en orden.
pub fn parse_all(file: u32, toks: Vec<Token>) -> (Vec<Decl>, Vec<Diag>, Vec<Gap>) { let (out, _, bad, gaps) = parse_file(file, toks); (out, bad, gaps) }

/// Un contrato que falta, o que no dice todo lo que debe (F0-D13 §9, F0-D11 §5.2, F0-D12 §4).
#[derive(Clone, Debug)]
pub struct Gap {
    /// Dónde se señala.
    pub span: Span,
    /// Lo que se escribe para tenerlo sin prometer nada nuevo: principio, final y texto.
    pub edits: Vec<(u32, u32, String)>,
    /// El contrato entero, como queda con eso.
    pub whole: String,
    pub kind: Lack,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lack {
    /// Una función pública, por su nombre, no lleva `with`.
    Fn(String),
    /// Una `async` pública no dice sus cuatro operaciones.
    Async(String),
    /// `Call…` sin `with`.
    Bound,
    /// `Call…` en algo público, con un `with` que no dice estas operaciones.
    Partial(Vec<&'static str>),
    /// Un `Future<T>` del que no se puede saber cuál es, sin contrato o sin alguna de sus cuatro operaciones.
    Work(Vec<&'static str>),
}
impl Gap {
    /// `holds`: lo que la función cumple hoy, si se sabe.
    pub fn diag(&self, file: u32, holds: Option<&str>) -> Diag {
        let d = |code, m: String| Diag::new(file, self.span.start, self.span.end, code, m);
        const ORDER: &str = "`nexo fmt --add-contracts` lo escribe donde falte";
        *match &self.kind {
            Lack::Fn(n) => d("NX-E1310", format!("`{n}` es pública y no dice qué promete")).help(match holds {
                Some(h) if h != "unrestricted" => format!("detrás del resultado, escribe `with {h}`, que es lo que hoy cumple, o solo lo que quieras prometer; con `with unrestricted` no promete nada. {ORDER}"),
                _ => format!("detrás del resultado, escribe `with unrestricted`: no promete nada. {ORDER}"),
            }),
            Lack::Async(n) => d("NX-E1202", format!("`{n}` es `async` y pública: su contrato dice qué promete cada operación, `create`, `resume`, `cancel` y `drop`")).help(format!("escribe `{}`{}. Donde prometa algo, ponlo en vez de `unrestricted`. {ORDER}", self.whole, holds.filter(|h| *h != "unrestricted").map_or(String::new(), |h| format!("; hoy, `resume` cumple `{h}`")))),
            Lack::Work(ops) if ops.is_empty() => d("NX-E1202", "aquí no se sabe qué trabajo `async` llegará, así que su tipo dice qué promete".into()).help(format!("escribe `{}`, o lo que exijas en vez de `unrestricted`. {ORDER}", self.whole)),
            Lack::Work(ops) => d("NX-E1202", format!("el contrato de un trabajo `async` dice las cuatro operaciones, y falta {}", ops.iter().map(|o| format!("`{o}`")).collect::<Vec<_>>().join(", "))).help(format!("escribe `{}`, o lo que exijas en vez de `unrestricted`. {ORDER}", self.whole)),
            Lack::Bound => d("NX-E0417", "esta función recibida no dice qué promete".into()).help(format!("detrás de su resultado, escribe `{}`, o lo que exijas en vez de `unrestricted`. {ORDER}", self.whole)),
            Lack::Partial(ops) => d("NX-E1112", format!("en algo público, el contrato de una función recibida dice las cuatro operaciones, y falta {}", ops.iter().map(|o| format!("`{o}`")).collect::<Vec<_>>().join(", "))).help(format!("escribe `{}`, o lo que exijas en vez de `unrestricted`. {ORDER}", self.whole)),
        }
    }
}
fn names(v: &[Ident]) -> String { v.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(", ") }
/// Lo que dice `w`, con lo que le falta de `ops`.
fn written(w: Option<&With>, ops: &[&str]) -> String {
    let of = |o: &str| w.and_then(|w| w.ops.iter().find(|x| x.0.name == o)).map_or("unrestricted".into(), |x| names(&x.1));
    format!("with {{{}}}", ops.iter().map(|o| format!("{o}({})", of(o))).collect::<Vec<_>>().join(", "))
}
const ASYNC: [&str; 4] = ["create", "resume", "cancel", "drop"];
const BOUND: [&str; 4] = ["create", "copy", "call", "drop"];
/// Un contrato que dice esas operaciones y no promete nada.
fn open_map(ops: &[&str]) -> String { format!(" {}", written(None, ops)) }

fn parse_file(file: u32, toks: Vec<Token>) -> (Vec<Decl>, Vec<(u32, Mark)>, Vec<Diag>, Vec<Gap>) {
    let mut p = P { file, toks, i: 0, depth: 0, marks: vec![], loose: false, bad: vec![], public: false, stored: false, gaps: vec![] };
    let mut out = vec![];
    while !p.at_eof() {
        let (start, from) = (p.start(), p.i);
        match p.decl() {
            Ok(d) => out.push(d),
            Err(e) => { p.bad.push(*e); (p.depth, p.public, p.stored) = (0, false, false); if p.next_decl(from) { continue; } break; }
        }
        let bare = match out.last().unwrap() {
            Decl::Fn(f) => f.body.is_none(),
            Decl::Adt(a) => matches!(a.body, AdtBody::Handle(_)),
            Decl::Trait { .. } | Decl::Impl { .. } | Decl::Extend { .. } => false,
            _ => true,
        };
        p.marks.push((start, Mark::Decl(bare)));
    }
    p.bad.sort_by_key(|e| e.start);
    p.gaps.sort_by_key(|g| g.span.start);
    (out, p.marks, p.bad, p.gaps)
}

/// Lo que se escribe de una vez en la consola: declaraciones y sentencias, en cualquier orden.
pub struct Entry {
    pub decls: Vec<Decl>,
    pub stmts: Vec<Stmt>,
    /// Acaba en una expresión sin `;`: se muestra su valor.
    pub shows: bool,
    /// Puede seguir en la línea siguiente: a la última declaración le falta su `{`.
    pub open: bool,
}

pub fn parse_entry(file: u32, toks: Vec<Token>) -> R<Entry> {
    let mut p = P { file, toks, i: 0, depth: 0, marks: vec![], loose: true, bad: vec![], public: false, stored: false, gaps: vec![] };
    let mut out = Entry { decls: vec![], stmts: vec![], shows: false, open: false };
    loop {
        if !p.bad.is_empty() { return Err(Box::new(p.bad.swap_remove(0))); }
        if let Some(g) = p.gaps.first() { return Err(Box::new(g.diag(file, None))); }
        while p.eat(";") { out.open = false; }
        if p.at_eof() { return Ok(out); }
        (out.shows, out.open) = (false, false);
        let decl = match p.t() {
            Tok::Sym("@") | Tok::Kw("gen" | "async" | "struct" | "enum" | "const" | "type" | "trait" | "impl" | "extend" | "mod" | "use" | "pub" | "unsafe") => true,
            Tok::Kw("fn") => matches!(p.ahead(1).tok, Tok::Name(_)),
            _ => false,
        };
        if decl {
            let d = p.decl()?;
            let bare = match &d { Decl::Fn(f) => f.body.is_none() && f.external.is_none(), Decl::Adt(a) => matches!(a.body, AdtBody::Handle(None)), _ => false };
            out.open = bare && !matches!(p.toks[p.i - 1].tok, Tok::Sym(";"));
            out.decls.push(d);
            continue;
        }
        // `if … then …` es una expresión, y aquí puede ir sola.
        let (from, start) = (p.i, p.start());
        if p.eat_kw("if") {
            let toks = p.toks.clone();
            let value = p.expr().is_ok() && p.kw("then");
            (p.toks, p.i, p.depth) = (toks, from, 0);
            p.bad.clear();
            if value {
                let e = p.expr()?;
                p.terminator()?;
                out.stmts.push(Stmt { kind: StmtKind::Expr(e), span: p.span(start) });
                out.shows = !matches!(p.toks[p.i - 1].tok, Tok::Sym(";"));
                continue;
            }
        }
        let s = p.stmt()?;
        out.shows = matches!(s.kind, StmtKind::Expr(_)) && !matches!(p.toks[p.i - 1].tok, Tok::Sym(";"));
        out.stmts.push(s);
    }
}

/// Dónde está escrito un contrato `with`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Contract { Fn, Async, Closure, Bound, /** El de `(Future<T> with { … })`. */ Work }

/// `loose`: el final del texto también termina una sentencia.
/// `bad`: errores que no impidieron seguir leyendo.
/// `public`: lo que se lee es parte de algo público. `stored`: es el tipo de algo que se guarda, o lo que da una función
/// recibida. `gaps`: contratos que faltan.
struct P { file: u32, toks: Vec<Token>, i: usize, depth: u32, marks: Vec<(u32, Mark)>, loose: bool, bad: Vec<Diag>, public: bool, stored: bool, gaps: Vec<Gap> }

/// Las operaciones de `ops` que `w` no dice, y cómo se añaden, cada una en su sitio.
fn missing(w: &With, ops: &[&'static str]) -> Option<(Vec<&'static str>, Vec<(u32, u32, String)>)> {
    let rank = |n: &str| ops.iter().position(|o| *o == n);
    let lost: Vec<_> = ops.iter().copied().filter(|o| !w.ops.iter().any(|x| x.0.name == *o)).collect();
    if lost.is_empty() { return None; }
    let edits = lost.iter().map(|o| match w.ops.iter().find(|x| rank(&x.0.name) > rank(o)) {
        Some(x) => (x.0.span.start, x.0.span.start, format!("{o}(unrestricted), ")),
        // Detrás de la última restricción: su `)` cierra ahora la operación nueva.
        None => { let last = w.ops.last().unwrap().1.last().unwrap().span.end; (last, last, format!("), {o}(unrestricted")) }
    }).collect();
    Some((lost, edits))
}

fn show(t: &Tok) -> String {
    match t {
        Tok::Name(n) => format!("`{n}`"),
        Tok::Kw(k) => format!("la palabra reservada `{k}`"),
        Tok::Int(n) => format!("`{n}`"),
        // Como se escribe en Nexo: `3.0`, y `1e300` sin trescientos ceros.
        Tok::Float(n) => format!("`{n:?}`"),
        Tok::Str(_) => "un texto".into(),
        Tok::Sym(s) => format!("`{s}`"),
        Tok::Eof => "el final".into(),
    }
}

const NO_ARROW: &str = "una función sin nombre se escribe con llaves: `fn(x: view I64) -> I64 { return x + 1; }`";

impl P {
    /// ¿Empieza aquí una declaración de módulo? Solo si abre línea.
    fn decl_at(&self, i: usize) -> bool {
        let t = &self.toks[i];
        let after = &self.toks[(i + 1).min(self.toks.len() - 1)].tok;
        t.nl && match &t.tok {
            Tok::Kw("struct" | "enum" | "trait" | "impl" | "extend" | "use" | "const" | "pub" | "mod" | "type" | "unsafe") | Tok::Sym("@") => true,
            Tok::Kw("fn") => matches!(after, Tok::Name(_)),
            Tok::Kw("gen") => *after == Tok::Kw("fn"),
            Tok::Kw("async") => matches!(after, Tok::Kw("fn" | "gen")),
            _ => false,
        }
    }
    /// Tras un error en la declaración que empieza en `from`, va a la siguiente. `false` si no está claro dónde
    /// acaba: con las llaves descuadradas, los demás errores serían ruido.
    fn next_decl(&mut self, from: usize) -> bool {
        let (mut open, failed) = (0i32, self.i);
        for i in from..self.toks.len() {
            if i > from && open == 0 && self.decl_at(i) && (i > failed || i == failed && failed > from) { self.i = i; return true; }
            match &self.toks[i].tok { Tok::Sym("{") => open += 1, Tok::Sym("}") => open = (open - 1).max(0), _ => {} }
        }
        false
    }
    /// Tras un error en la sentencia que empieza en `from`, va a la siguiente o al `}` del bloque.
    fn next_stmt(&mut self, from: usize) -> bool {
        let (mut open, failed) = (0i32, self.i);
        for i in from..self.toks.len() {
            let t = &self.toks[i];
            if open > 0 && self.decl_at(i) && !matches!(t.tok, Tok::Sym("@")) { return false; }
            if i > from && i >= failed && open == 0 {
                let goes_on = matches!(t.tok, Tok::Sym("." | "+" | "-" | "*" | "/" | "%" | "=" | "==" | "!=" | "<" | ">" | "<=" | ">=" | "=>" | "->" | "," | ")" | "]" | "{" | "?") | Tok::Kw("and" | "or" | "then" | "else"));
                if matches!(t.tok, Tok::Sym("}")) || t.nl && !goes_on { self.i = i; return true; }
            }
            match &t.tok {
                Tok::Sym("{" | "(" | "[") => open += 1,
                Tok::Sym("}" | ")" | "]") => open = (open - 1).max(0),
                Tok::Sym(";") if open == 0 && i >= failed => { self.i = i + 1; return true; }
                _ => {}
            }
        }
        false
    }
    fn t(&self) -> &Tok { &self.toks[self.i].tok }
    fn ahead(&self, n: usize) -> &Token { &self.toks[(self.i + n).min(self.toks.len() - 1)] }
    fn at_eof(&self) -> bool { *self.t() == Tok::Eof }
    fn start(&self) -> u32 { self.toks[self.i].start }
    fn prev_end(&self) -> u32 { if self.i == 0 { 0 } else { self.toks[self.i - 1].end } }
    fn span(&self, start: u32) -> Span { Span { start, end: self.prev_end().max(start) } }
    fn bump(&mut self) -> Token {
        let t = self.toks[self.i].clone();
        if self.i + 1 < self.toks.len() { self.i += 1; }
        t
    }
    fn is(&self, s: &str) -> bool { matches!(self.t(), Tok::Sym(x) if *x == s) }
    fn kw(&self, s: &str) -> bool { matches!(self.t(), Tok::Kw(x) if *x == s) }
    fn word(&self, s: &str) -> bool { matches!(self.t(), Tok::Name(x) if x == s) }
    fn eat(&mut self, s: &str) -> bool { let y = self.is(s); if y { self.bump(); } y }
    fn eat_kw(&mut self, s: &str) -> bool { let y = self.kw(s); if y { self.bump(); } y }
    fn eat_word(&mut self, s: &str) -> bool { let y = self.word(s); if y { self.bump(); } y }

    fn err_here<X>(&self, m: impl Into<String>) -> R<X> {
        let t = &self.toks[self.i];
        Err(Diag::new(self.file, t.start, t.end.max(t.start), "NX-E0002", m))
    }
    fn expected<X>(&self, what: &str) -> R<X> { self.err_here(format!("se esperaba {what} y hay {}", show(self.t()))) }
    fn unsupported<X>(&self, what: &str) -> R<X> {
        let t = &self.toks[self.i];
        Err(Diag::new(self.file, t.start, t.end, "NX-E0006", format!("{what} todavía no está disponible en esta versión de Nexo")))
    }
    fn async_gen(&self) -> Box<Diag> {
        let t = &self.toks[self.i];
        Diag::new(self.file, t.start, t.end, "NX-E1206", "una función es `async` o es un generador, no las dos cosas").help("quita una: `gen fn` produce valores con `yield`, y `async fn` espera con `await`")
    }
    /// Marca el token en el que estamos.
    fn mark(&mut self, m: Mark) { self.marks.push((self.start(), m)); }
    fn need_as(&mut self, s: &str, m: Mark) -> R<()> {
        self.mark(m);
        self.need(s).map_err(|d| if s == "{" && self.is("=>") { d.help(NO_ARROW) } else { d })
    }
    fn need(&mut self, s: &str) -> R<()> { if self.eat(s) { Ok(()) } else { self.expected(&format!("`{s}`")) } }
    fn need_kw(&mut self, s: &str) -> R<()> { if self.eat_kw(s) { Ok(()) } else { self.expected(&format!("`{s}`")) } }
    fn ident(&mut self, what: &str) -> R<Ident> {
        let t = &self.toks[self.i];
        let span = Span { start: t.start, end: t.end };
        match &t.tok {
            Tok::Name(n) => { let name = n.clone(); self.bump(); Ok(Ident { name, span }) }
            _ => self.expected(what),
        }
    }
    /// Cierra argumentos de tipo; parte `>=` si hace falta.
    fn close_angle(&mut self) -> R<()> {
        self.mark(Mark::Angle);
        if self.is(">=") {
            let i = self.i;
            self.toks[i].tok = Tok::Sym("=");
            self.toks[i].start += 1;
            return Ok(());
        }
        self.need(">")
    }
    fn terminator(&mut self) -> R<()> {
        if self.eat(";") || self.loose && self.at_eof() { return Ok(()); }
        let t = &self.toks[self.i];
        if t.nl && t.tok != Tok::Eof {
            self.marks.push((self.prev_end(), Mark::End));
            return Ok(());
        }
        let d = Diag::new(self.file, t.start, t.end.max(t.start), "NX-E0005", format!("falta `;` o un salto de línea antes de {}", show(&t.tok)));
        let before = &self.toks[self.i.max(1) - 1].tok;
        Err(match (&t.tok, before) {
            (Tok::Sym("=>"), _) => d.help(NO_ARROW),
            (Tok::Sym("{"), Tok::Name(n)) if n == "loop" => d.help("se repite con `while true { … }` y se sale con `break;`"),
            (Tok::Sym("{"), Tok::Name(n)) if n == "do" => d.help("no hay `do … while`: `while true { …; if not (condición) { break; } }`"),
            _ => d,
        })
    }
    fn enter(&mut self) -> R<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            let t = &self.toks[self.i];
            return Err(Diag::new(self.file, t.start, t.end, "NX-E0003", "el código está anidado demasiado profundo"));
        }
        Ok(())
    }

    // ---- Declaraciones ----

    fn decl(&mut self) -> R<Decl> {
        let d = self.decl_open();
        self.public = false;
        d
    }
    /// `pub`, `pub(package)` o nada.
    fn vis(&mut self) -> R<Vis> {
        if !self.eat_kw("pub") { return Ok(Vis::Own); }
        if !self.is("(") { return Ok(Vis::All); }
        self.need_as("(", Mark::Attach)?;
        if !self.eat_kw("package") { return self.err_here::<Vis>("entre los paréntesis de `pub` solo va `package`").map_err(|d| d.help("`pub(package)` se ve en todo este paquete, y `pub`, también desde otros; sin nada, lo ven su módulo y los que cuelgan de él")); }
        self.need(")")?;
        Ok(Vis::Package)
    }
    /// `f` leyendo algo público, o que no lo es.
    fn within<X>(&mut self, public: bool, f: impl FnOnce(&mut Self) -> R<X>) -> R<X> {
        let was = std::mem::replace(&mut self.public, public);
        let x = f(self)?;
        self.public = was;
        Ok(x)
    }
    /// El tipo de algo que se guarda, o de lo que da una función recibida: ahí un `Future` puede ser cualquiera.
    fn kept_ty(&mut self) -> R<Type> {
        let was = std::mem::replace(&mut self.stored, true);
        let t = self.ty()?;
        self.stored = was;
        Ok(t)
    }
    fn decl_open(&mut self) -> R<Decl> {
        let start = self.start();
        let mut derives = vec![];
        let (mut external, mut free, mut close, mut links, mut test, mut storage) = (None, None, None, vec![], None, None);
        while self.eat("@") {
            let a = self.ident("un atributo: `derive`, `extern`, `link`, `close`, `free`, `storage` o `test`")?;
            if a.name == "test" {
                if test.is_some() { return self.dup(&a, "atributo"); }
                test = Some(self.test_spec(&a)?);
                self.mark(Mark::Start);
                continue;
            }
            if a.name == "json" { return Err(Diag::new(self.file, a.span.start, a.span.end, "NX-E1404", "`@json` va encima de un campo").help("delante del `struct` va `@derive(JsonEncode, JsonDecode)`, y dentro, encima del campo, `@json(name: \"…\")` o `@json(skip)`")); }
            self.need_as("(", Mark::Attach)?;
            match a.name.as_str() {
                "derive" => loop {
                    let mut p = self.path()?;
                    derives.push(p.pop().unwrap());
                    if !self.eat(",") { break; }
                },
                "extern" => external = Some(self.plain_string()?),
                "free" => free = Some(self.plain_string()?),
                "close" => close = Some(self.plain_string()?),
                "storage" => {
                    if storage.is_some() { return self.dup(&a, "atributo"); }
                    self.storage_word("element")?;
                    let element = self.ty()?;
                    self.need(",")?;
                    self.storage_word("copy")?;
                    let copy = self.path()?;
                    self.need(",")?;
                    self.storage_word("drop")?;
                    storage = Some(StorageAttr { element, copy, drop: self.path()?, at: a.span });
                }
                "link" => loop {
                    links.push(self.plain_string()?);
                    if !self.eat(",") { break; }
                },
                _ => return Err(Diag::new(self.file, a.span.start, a.span.end, "NX-E0002", format!("no existe el atributo `@{}`", a.name))),
            }
            self.need(")")?;
            self.mark(Mark::Start);
        }
        let public = self.vis()?;
        self.public = public.all();
        let foreign = self.eat_kw("unsafe");
        let k = match self.t() { Tok::Kw(k) => *k, _ => "" };
        if foreign && k != "mod" { return self.expected("`mod` después de `unsafe`"); }
        if !links.is_empty() && !foreign { return self.expected("`unsafe mod` después de `@link`"); }
        if let Some(x) = &storage && (k != "struct" || close.is_some()) { return Err(Diag::new(self.file, x.at.start, x.at.end, "NX-E1404", "`@storage` va delante de un `struct` con campos").help("dice cómo se copia y se suelta un struct que guarda sus valores en memoria pedida a mano")); }
        if close.is_some() && k != "struct" { return self.expected("`struct` después de `@close`"); }
        if (external.is_some() || free.is_some()) && k != "fn" { return self.expected("`fn` después de `@extern`"); }
        if !derives.is_empty() && k != "struct" && k != "enum" { let t = &self.toks[self.i]; return Err(Diag::new(self.file, t.start, t.end, "NX-E1404", "`@derive` va delante de un `struct` o un `enum`")); }
        if test.is_some() && !matches!(k, "fn" | "gen" | "async") { return self.expected("`fn` después de `@test`"); }
        Ok(match k {
            "fn" | "gen" | "async" => Decl::Fn(FnDecl { test, ..self.fn_decl(public, external, free, start)? }),
            "struct" => {
                self.bump();
                let name = self.ident("el nombre del struct")?;
                let generics = self.generics()?;
                if close.is_some() || (generics.is_empty() && !self.is("{")) {
                    if let Some(x) = &storage { return Err(Diag::new(self.file, x.at.start, x.at.end, "NX-E1404", "`@storage` va delante de un `struct` con campos")); }
                    if self.is("{") { return self.err_here("un `struct` con `@close` es un puntero de C: no lleva campos"); }
                    self.terminator_eof()?;
                    return Ok(Decl::Adt(AdtDecl { name, public, generics, derives, decoded: false, storage: None, body: AdtBody::Handle(close) }));
                }
                self.need_as("{", Mark::Block(true))?;
                let mut fields: Vec<Field> = vec![];
                while !self.eat("}") {
                    self.mark(Mark::Start);
                    let json = self.json_field()?;
                    let public = self.vis()?;
                    let name = self.ident(if json.is_some() { "un campo" } else { "un campo o `}`" })?;
                    if fields.iter().any(|f| f.name.name == name.name) { return self.dup(&name, "campo"); }
                    self.need(":")?;
                    if matches!(self.t(), Tok::Name(n) if matches!(n.as_str(), "view" | "edit" | "move")) && matches!(self.ahead(1).tok, Tok::Name(_)) {
                        return self.err_here("un campo guarda su propio valor: no lleva `view`, `edit` ni `move`");
                    }
                    let seen = self.public && public.all();
                    let ty = self.within(seen, Self::kept_ty)?;
                    if self.is("=") {
                        let t = &self.toks[self.i];
                        let d = Diag::new(self.file, t.start, t.end, "NX-E0002", format!("el campo `{}` no puede llevar un valor por defecto", name.name)).help("dáselo al crearlo, o escribe una función que devuelva el struct ya relleno: sus parámetros sí pueden llevarlo");
                        self.bump();
                        self.expr()?;
                        self.bad.push(*d);
                    }
                    fields.push(Field { name, public, ty, json });
                    if self.is(",") || self.is(";") { self.mark(Mark::Semi); } else { self.marks.push((self.prev_end(), Mark::End)); }
                    if !(self.eat(",") || self.eat(";") || self.is("}") || self.toks[self.i].nl) {
                        return self.expected("`;`, `,` o un salto de línea");
                    }
                }
                Decl::Adt(AdtDecl { name, public, generics, derives, decoded: false, storage, body: AdtBody::Struct(fields) })
            }
            "enum" => {
                self.bump();
                let name = self.ident("el nombre del enum")?;
                let generics = self.generics()?;
                self.need_as("{", Mark::Block(true))?;
                let mut vs: Vec<Variant> = vec![];
                while !self.is("}") {
                    self.mark(Mark::Start);
                    if self.is("@") {
                        let t = self.ahead(1);
                        return Err(Diag::new(self.file, t.start, t.end, "NX-E1404", "una variante no lleva atributos").help("`@json` va encima de un campo de un `struct`; en JSON, una variante se llama como en el programa"));
                    }
                    let name = self.ident("una variante o `}`")?;
                    if vs.iter().any(|f| f.name.name == name.name) { return self.dup(&name, "variante"); }
                    let (mut payload, mut labels): (Vec<Type>, Vec<Ident>) = (vec![], vec![]);
                    if self.is("(") {
                        self.need_as("(", Mark::Attach)?;
                        loop {
                            let label = if matches!(self.t(), Tok::Name(_)) && self.ahead(1).tok == Tok::Sym(":") { let n = self.ident("")?; self.bump(); Some(n) } else { None };
                            if let Some(n) = &label && labels.iter().any(|x| x.name == n.name) { return self.dup(n, "dato"); }
                            if matches!(self.t(), Tok::Name(n) if matches!(n.as_str(), "view" | "edit" | "move")) && matches!(self.ahead(1).tok, Tok::Name(_)) {
                                return self.err_here("una variante guarda sus propios datos: no llevan `view`, `edit` ni `move`");
                            }
                            let ty = self.kept_ty()?;
                            // Todos o ninguno: se señala el que no lleva, o el primero que lleva si antes había uno sin nombre.
                            let at = match &label { Some(n) if labels.len() < payload.len() => Some(n.span), None if !labels.is_empty() => Some(ty.span), _ => None };
                            if let Some(s) = at && !self.bad.iter().any(|d| d.code == "NX-E1603" && d.start >= name.span.start) {
                                self.bad.push(*Diag::new(self.file, s.start, s.end, "NX-E1603", format!("los datos de `{}` llevan nombre todos o ninguno", name.name)).help(format!("por ejemplo `{0}(ancho: I64, alto: I64)`, o `{0}(I64, I64)`", name.name)));
                            }
                            labels.extend(label);
                            payload.push(ty);
                            if !self.eat(",") { break; }
                        }
                        self.need(")")?;
                    }
                    vs.push(Variant { name, payload, labels });
                    self.trailing("}");
                    if !self.eat(",") { break; }
                }
                self.need("}")?;
                if vs.is_empty() { return Err(Diag::new(self.file, name.span.start, name.span.end, "NX-E0006", "un enum necesita al menos una variante")); }
                Decl::Adt(AdtDecl { name, public, generics, derives, decoded: false, storage: None, body: AdtBody::Enum(vs) })
            }
            "const" => {
                self.bump();
                let name = self.ident("el nombre de la constante")?;
                self.need(":")?;
                let ty = self.ty()?;
                self.need("=")?;
                if !self.eat_kw("comptime") {
                    let t = &self.toks[self.i];
                    let d = Diag::new(self.file, t.start, t.end, "NX-E0002", format!("se esperaba `comptime` y hay {}", show(&t.tok))).help("una constante se calcula al compilar y se dice: `const nombre: Tipo = comptime valor;`");
                    self.bad.push(*d);
                }
                let value = self.within(false, Self::expr)?;
                self.terminator_eof()?;
                Decl::Const { name, public, ty, value }
            }
            "type" => {
                self.bump();
                let name = self.ident("el nombre del tipo")?;
                self.need("=")?;
                let ty = self.ty()?;
                self.terminator_eof()?;
                Decl::Alias { name, public, ty }
            }
            "trait" => {
                self.bump();
                let name = self.ident("el nombre del trait")?;
                let generics = self.generics()?;
                let (assoc, methods) = self.members(Some(false))?;
                Decl::Trait { name, public, generics, assoc, methods }
            }
            "impl" => {
                self.bump();
                let generics = self.generics()?;
                let tr = self.ty()?;
                self.need_kw("for")?;
                let ty = self.ty()?;
                let mut generics = generics;
                self.where_clause(&mut generics, None)?;
                let (assoc, methods) = self.members(Some(true))?;
                Decl::Impl { generics, tr, ty, assoc, methods }
            }
            "extend" => {
                self.bump();
                if self.is("<") {
                    let start = self.toks[self.i].start;
                    let _ = self.generics()?;
                    let d = Diag::new(self.file, start, self.toks[self.i - 1].end, "NX-E0002", "`extend` no declara parámetros de tipo").help("se nombran en el tipo: `extend Pila<T> { … }`");
                    self.bad.push(*d);
                }
                let ty = self.ty()?;
                Decl::Extend { ty, methods: self.members(None)?.1 }
            }
            "mod" => {
                self.bump();
                let name = self.ident("el nombre del módulo")?;
                self.terminator_eof()?;
                Decl::Mod { name, public, foreign, links }
            }
            "use" => {
                self.bump();
                if self.eat_kw("extension") {
                    let p = self.path()?;
                    self.terminator_eof()?;
                    return Ok(Decl::UseExtension(p));
                }
                let mut path = vec![self.path_head()?];
                let mut items = vec![];
                loop {
                    if !self.eat(".") { break; }
                    if self.eat("{") {
                        loop {
                            let n = self.ident("un nombre")?;
                            let mut p = path.clone();
                            p.push(n.clone());
                            let alias = if self.eat_word("as") { self.ident("un nombre")? } else { n };
                            items.push(UseItem { path: p, alias });
                            if !self.eat(",") { break; }
                        }
                        self.need("}")?;
                        break;
                    }
                    path.push(self.ident("un nombre")?);
                }
                if items.is_empty() {
                    let alias = if self.eat_word("as") { self.ident("un nombre")? } else { path.last().unwrap().clone() };
                    items.push(UseItem { path, alias });
                }
                self.terminator_eof()?;
                Decl::Use { public, items }
            }
            "let" | "var" => return self.err_here("fuera de una función no hay variables; usa `const nombre: Tipo = comptime valor;`"),
            _ => return self.expected("una declaración (fn, struct, enum, const, use…)").map_err(|d| match self.t() {
                Tok::Name(n) => match n.as_str() {
                    "def" | "func" | "function" => d.help("una función empieza por `fn`"),
                    "class" | "record" => d.help("un tipo con campos es un `struct`; sus métodos van en `extend Tipo { … }`"),
                    "interface" | "protocol" => d.help("es un `trait`"),
                    "import" | "using" | "include" => d.help("es `use`, como en `use std.fs;`"),
                    _ => d,
                },
                _ => d,
            }),
        })
    }
    /// Las partes de `@storage` van siempre las tres, con su nombre y en este orden.
    fn storage_word(&mut self, w: &str) -> R<()> {
        if !matches!(self.t(), Tok::Name(n) if n == w) || !matches!(&self.ahead(1).tok, Tok::Sym(":")) {
            let t = &self.toks[self.i];
            return Err(Diag::new(self.file, t.start, t.end.max(t.start), "NX-E1404", format!("aquí va `{w}: …`")).help("se escribe `@storage(element: T, copy: Copiar, drop: Soltar)`: qué guarda, y las funciones que lo copian y lo sueltan"));
        }
        self.bump();
        self.need(":")
    }
    fn dup<X>(&self, n: &Ident, what: &str) -> R<X> {
        Err(Diag::new(self.file, n.span.start, n.span.end, match what { "método" => "NX-E1322", "captura" => "NX-E1102", _ => "NX-E0104" }, format!("{what} `{}` repetido", n.name)))
    }
    /// En una declaración de módulo, el final del archivo también termina.
    fn terminator_eof(&mut self) -> R<()> { if self.at_eof() { self.marks.push((self.prev_end(), Mark::End)); Ok(()) } else { self.terminator() } }

    /// Una coma justo antes del cierre sobra.
    fn trailing(&mut self, close: &'static str) {
        if self.is(",") && self.ahead(1).tok == Tok::Sym(close) { self.mark(Mark::Drop); }
    }

    fn plain_string(&mut self) -> R<String> {
        if let Tok::Str(p) = self.t() && let [Part::Text(s)] = p.as_slice() {
            let s = s.clone();
            self.bump();
            return Ok(s);
        }
        self.expected("un texto")
    }

    /// Lo que hay entre las llaves de un trait (`Some(false)`), un `impl` (`Some(true)`) o un `extend`.
    fn members(&mut self, assoc: Option<bool>) -> R<(Vec<Assoc>, Vec<FnDecl>)> {
        self.need_as("{", Mark::Block(true))?;
        let mut out: Vec<FnDecl> = vec![];
        let mut types: Vec<Assoc> = vec![];
        while !self.eat("}") {
            self.mark(Mark::Start);
            let start = self.start();
            if self.kw("type") && let Some(given) = assoc {
                self.bump();
                let name = self.ident("el nombre del tipo asociado")?;
                if types.iter().any(|t| t.name.name == name.name) { return self.dup(&name, "tipo asociado"); }
                let (mut bounds, mut ty) = (vec![], None);
                if given { self.need("=")?; ty = Some(self.ty()?); } else if self.eat(":") { self.bounds(&mut bounds)?; }
                self.terminator()?;
                types.push(Assoc { name, bounds, ty });
                continue;
            }
            let (mut external, mut free) = (None, None);
            while self.eat("@") {
                let a = self.ident("`extern` o `free`")?;
                if a.name == "test" { return Err(Diag::new(self.file, a.span.start, a.span.end, "NX-E0002", "`@test` va delante de una función del módulo, no de un método")); }
                self.need_as("(", Mark::Attach)?;
                match a.name.as_str() {
                    "extern" => external = Some(self.plain_string()?),
                    "free" => free = Some(self.plain_string()?),
                    _ => return self.dup(&a, "atributo no admitido aquí:"),
                }
                self.need(")")?;
                self.mark(Mark::Start);
            }
            let public = self.vis()?;
            if !self.kw("fn") && !self.kw("gen") && !self.kw("async") { return self.expected("un método `fn` o `}`"); }
            let f = self.fn_decl(public, external, free, start)?;
            if out.iter().any(|g| g.name.name == f.name.name) { return self.dup(&f.name, "método"); }
            out.push(f);
        }
        Ok((types, out))
    }

    fn fn_decl(&mut self, public: Vis, external: Option<String>, free: Option<String>, start: u32) -> R<FnDecl> {
        let is_async = self.eat_kw("async");
        if is_async && self.kw("gen") { return Err(self.async_gen()); }
        let is_gen = self.eat_kw("gen");
        self.need_kw("fn")?;
        let name = self.ident("el nombre de la función")?;
        // Los métodos de un trait público también son parte de él.
        let was = self.public;
        self.public |= public.all();
        let mut generics = self.generics()?;
        let params = self.params(false)?;
        let ret = if self.eat("->") { Some(self.ty()?) } else { None };
        let origins = self.provenance()?;
        let with = self.with_clause(if is_async { Contract::Async } else { Contract::Fn }, public.all() && is_async)?;
        // Lo que solo ve el paquete lo comprueba quien lo llama: el compilador lo tiene todo delante.
        if public.all() { self.owes(&name, is_async, with.as_ref()); }
        let mut wheres = vec![];
        self.where_clause(&mut generics, Some(&mut wheres))?;
        let span = self.span(start);
        self.public = false;
        let body = if self.is("{") { Some(self.block()?) } else { self.terminator_eof()?; None };
        self.public = was;
        Ok(FnDecl { name, public, is_gen, is_async, generics, params, ret, origins, with, body, wheres, external, free, test: None, span })
    }

    /// Lo que sigue a `@test`: opciones con nombre, una vez cada una.
    /// Lo que va encima de un campo.
    fn json_field(&mut self) -> R<Option<JsonField>> {
        const SHOW: &str = "`@json(name: \"otro_nombre\")` cambia su nombre en JSON y `@json(skip)` lo deja fuera";
        let mut out: Option<JsonField> = None;
        while self.eat("@") {
            let a = self.ident("`json`")?;
            let file = self.file;
            let bad = move |span: Span, m: String| Diag::new(file, span.start, span.end, "NX-E1404", m).help(SHOW);
            if a.name != "json" {
                return Err(if a.name == "derive" { Diag::new(self.file, a.span.start, a.span.end, "NX-E1404", "`@derive` va delante de un `struct` o un `enum`").help("ponlo encima del `struct`, no de un campo") } else { bad(a.span, format!("un campo no lleva `@{}`", a.name)) });
            }
            if out.is_some() { return self.dup(&a, "atributo"); }
            if !self.is("(") || self.ahead(1).tok == Tok::Sym(")") { return Err(bad(a.span, "`@json` no dice qué hacer con el campo".into())); }
            self.need_as("(", Mark::Attach)?;
            let (mut name, mut skip): (Option<Ident>, Option<Span>) = (None, None);
            loop {
                let n = self.ident("`name` o `skip`")?;
                if match n.name.as_str() { "name" => name.is_some(), "skip" => skip.is_some(), _ => return Err(bad(n.span, format!("`@json` no tiene la opción `{}`", n.name))) } { return self.dup(&n, "atributo"); }
                if n.name == "skip" {
                    if self.is(":") { return Err(bad(n.span, "`skip` va solo, sin valor".into())); }
                    skip = Some(n.span);
                } else {
                    self.need(":")?;
                    let t = &self.toks[self.i];
                    let span = Span { start: t.start, end: t.end };
                    let text = match &t.tok {
                        Tok::Str(p) => match p.as_slice() { [Part::Text(s)] => s.clone(), _ => return Err(bad(span, "el nombre de un campo es un texto fijo, sin `{…}`".into()).help("una llave se escribe doble: `{{` y `}}`")) },
                        _ => return self.expected("el nombre, entre comillas,"),
                    };
                    if text.is_empty() { return Err(bad(span, "el nombre en JSON no puede estar vacío".into())); }
                    self.bump();
                    name = Some(Ident { name: text, span });
                }
                self.trailing(")");
                if !self.eat(",") || self.is(")") { break; }
            }
            self.need(")")?;
            if let (Some(_), Some(s)) = (&name, skip) { return Err(Diag::new(self.file, s.start, s.end, "NX-E1404", "un campo que se deja fuera no tiene nombre en JSON").help("quita `name` o `skip`")); }
            out = Some(JsonField { name, span: a.span });
            self.mark(Mark::Start);
        }
        Ok(out)
    }
    fn test_spec(&mut self, a: &Ident) -> R<TestSpec> {
        const SHOW: &str = "`@test(fails: \"motivo\")`, `@test(timeout: 5)` o `@test(memory: 200)`";
        let mut t = TestSpec { fails: None, timeout: None, memory: None, span: a.span };
        if !self.is("(") || self.ahead(1).tok == Tok::Sym(")") {
            return Err(Diag::new(self.file, a.span.start, a.span.end, "NX-E0002", "`@test` solo hace falta para pedir algo más: una función `Test…` ya es una prueba").help(format!("escribe {SHOW}, o quítalo")));
        }
        self.need_as("(", Mark::Attach)?;
        loop {
            let n = self.ident("una opción: `fails`, `timeout` o `memory`")?;
            let twice = match n.name.as_str() { "fails" => t.fails.is_some(), "timeout" => t.timeout.is_some(), "memory" => t.memory.is_some(), _ => return Err(Diag::new(self.file, n.span.start, n.span.end, "NX-E0002", format!("`@test` no tiene la opción `{}`", n.name)).help(format!("valen {SHOW}"))) };
            if twice { return self.dup(&n, "atributo"); }
            self.need(":")?;
            match (n.name.as_str(), self.t().clone()) {
                ("fails", Tok::Str(_)) => {
                    // Un texto vacío daría por bueno cualquier fallo.
                    if matches!(self.t(), Tok::Str(p) if p.iter().all(|p| matches!(p, Part::Text(s) if s.trim().is_empty()))) { return self.err_here("escribe una parte del motivo con el que tiene que fallar"); }
                    t.fails = Some(self.plain_string()?);
                }
                ("fails", _) => return self.expected("el motivo del fallo, entre comillas,"),
                ("timeout", Tok::Int(v)) if v > 0 && v <= 1_000_000 => { t.timeout = Some(v as f64); self.bump(); }
                ("timeout", Tok::Float(v)) if v > 0.0 && v <= 1e6 => { t.timeout = Some(v); self.bump(); }
                ("timeout", _) => return self.expected("un número de segundos mayor que cero"),
                (_, Tok::Int(v)) if v > 0 && v <= 1 << 40 => { t.memory = Some(v as u64); self.bump(); }
                _ => return self.expected("un número entero de megabytes mayor que cero"),
            }
            self.trailing(")");
            if !self.eat(",") || self.is(")") { break; }
        }
        self.need(")")?;
        Ok(t)
    }

    fn params(&mut self, closure: bool) -> R<Vec<Param>> {
        self.need_as("(", Mark::Attach)?;
        let mut out: Vec<Param> = vec![];
        if self.eat(")") { return Ok(out); }
        loop {
            let name = if self.kw("self") && !closure {
                let t = self.bump();
                Ident { name: "self".into(), span: Span { start: t.start, end: t.end } }
            } else { self.ident("un parámetro")? };
            if out.iter().any(|p| p.name.name == name.name) { return self.dup(&name, "parámetro"); }
            if closure && !self.is(":") {
                return self.expected::<()>("`:`").map(|_| vec![]).map_err(|d| d.help(format!("un parámetro dice cómo se recibe: `fn({}: view I64) -> I64 {{ return …; }}`", name.name)));
            }
            self.need(":")?;
            let mode = match self.t() {
                Tok::Name(n) if n == "view" => Mode::View,
                Tok::Name(n) if n == "edit" => Mode::Edit,
                Tok::Name(n) if n == "move" => Mode::Move,
                _ => {
                    let t = &self.toks[self.i];
                    let d = Diag::new(self.file, t.start, t.end, "NX-E0002", "falta el modo del parámetro")
                        .help(format!("escribe `{}: view Tipo` para leer, `edit` para modificar o `move` para quedárselo", name.name));
                    // `x: I64` se entiende: se avisa y se sigue.
                    if !matches!(self.t(), Tok::Name(_)) || name.name == "self" { return Err(d); }
                    self.bad.push(*d);
                    self.i -= 1;
                    Mode::View
                }
            };
            self.bump();
            let ty = if name.name == "self" || (closure && (self.is(",") || self.is(")"))) { None } else { Some(self.ty()?) };
            let default = if !closure && self.eat("=") { Some(self.within(false, Self::expr)?) } else { None };
            out.push(Param { name, mode, ty, default });
            if !self.eat(",") { break; }
        }
        self.need(")")?;
        Ok(out)
    }

    /// `from(x)`, `result_from(x)` y `retains(x, in: y)`, en ese orden.
    fn provenance(&mut self) -> R<Provenance> {
        let mut out = Provenance::default();
        let mut last = 0;
        while let Tok::Name(n) = self.t() && let Some(k) = ["from", "result_from", "retains"].iter().position(|x| x == n) {
            let word = self.ident("")?;
            if k < last || k == last && k < 2 && (if k == 0 { &out.from } else { &out.later }).is_some() {
                let d = Diag::new(self.file, word.span.start, word.span.end, "NX-E0002", if k == last { format!("`{}` está dos veces", word.name) } else { format!("`{}` va antes", word.name) });
                return Err(d.help(if k == last { format!("júntalos: `{}(a, b)`", word.name) } else { "el orden es `from`, `result_from`, `retains` y después `with`".into() }));
            }
            last = k;
            self.need_as("(", Mark::Attach)?;
            if k == 2 {
                let what = self.origin()?;
                self.need(",").map_err(|d| d.help("dice qué se guarda y dónde: `retains(valor, in: lista)`"))?;
                if !self.word("in") || self.ahead(1).tok != Tok::Sym(":") { return self.expected::<Provenance>("`in:`").map_err(|d| d.help("dice qué se guarda y dónde: `retains(valor, in: lista)`")); }
                self.bump();
                self.bump();
                out.retains.push((what, self.origin()?));
            } else {
                let mut list = vec![self.origin()?];
                while self.eat(",") { list.push(self.origin()?); }
                if k == 0 { out.from = Some(list); } else { out.later = Some(list); }
            }
            self.need(")")?;
        }
        Ok(out)
    }
    fn origin(&mut self) -> R<Ident> {
        if self.kw("self") { let t = self.bump(); return Ok(Ident { name: "self".into(), span: Span { start: t.start, end: t.end } }); }
        self.ident("un parámetro o `self`")
    }

    /// Una función pública dice su contrato, y si es `async`, el de cada operación.
    fn owes(&mut self, name: &Ident, is_async: bool, with: Option<&With>) {
        let at = self.prev_end();
        let (kind, edits, whole) = match with {
            None if is_async => (Lack::Async(name.name.clone()), vec![(at, at, open_map(&ASYNC))], written(None, &ASYNC)),
            None => (Lack::Fn(name.name.clone()), vec![(at, at, " with unrestricted".into())], "with unrestricted".into()),
            // La forma corta de una `async` habla de `resume`.
            Some(w) if is_async && w.ops.is_empty() => {
                let whole = open_map(&ASYNC).trim().replace("resume(unrestricted)", &format!("resume({})", names(&w.items)));
                (Lack::Async(name.name.clone()), vec![(w.span.start, w.span.end, whole.clone())], whole)
            }
            Some(w) if is_async => match missing(w, &ASYNC) { Some((_, e)) => (Lack::Async(name.name.clone()), e, written(Some(w), &ASYNC)), None => return },
            Some(_) => return,
        };
        self.gaps.push(Gap { span: name.span, edits, whole, kind });
    }
    /// `all`: se piden todas las operaciones, así que las que falten se dicen juntas después.
    fn with_clause(&mut self, place: Contract, all: bool) -> R<Option<With>> {
        let start = self.start();
        if !self.eat_kw("with") { return Ok(None); }
        let (mut items, mut parts) = (vec![], vec![]);
        let at = |g: &Self, s: Span, m: String| Diag::new(g.file, s.start, s.end, "NX-E0417", m);
        if self.is("{") {
            let open = self.start();
            self.bump();
            let mut ops: Vec<Ident> = vec![];
            while !self.is("}") {
                let op = self.ident("una operación: `call`")?;
                if !matches!(op.name.as_str(), "create" | "copy" | "call" | "resume" | "cancel" | "drop") { return Err(Diag::new(self.file, op.span.start, op.span.end, "NX-E0002", format!("no existe la operación `{}`", op.name)).help("se escribe `with { call(no_io) }`")); }
                self.need_as("(", Mark::Attach)?;
                let mut list = vec![];
                self.restrictions(&mut list)?;
                self.need(")")?;
                if ops.iter().any(|x| x.name == op.name) { return Err(at(self, op.span, format!("`{}` está dos veces", op.name))); }
                if op.name == if matches!(place, Contract::Async | Contract::Work) { "resume" } else { "call" } { items = list.clone(); }
                parts.push((op.clone(), list));
                ops.push(op);
                self.trailing("}");
                if !self.eat(",") { break; }
            }
            self.need("}")?;
            let whole = self.span(open);
            if ops.is_empty() { return Err(at(self, whole, "este contrato está vacío".into()).help("di qué promete: `with { call(no_io) }`")); }
            for op in &ops {
                match (op.name.as_str(), place) {
                    ("create" | "resume" | "cancel" | "drop", Contract::Async | Contract::Work) => {}
                    (_, Contract::Async | Contract::Work) => return Err(at(self, op.span, format!("`{}` no es una operación de {}", op.name, if place == Contract::Work { "un trabajo `async`" } else { "una función `async`" })).help("sus operaciones son `create`, `resume`, `cancel` y `drop`")),
                    ("call", _) => {}
                    ("create" | "copy" | "drop", Contract::Closure | Contract::Bound) => {}
                    _ => return Err(at(self, op.span, format!("`{}` no es una operación de {}", op.name, if place == Contract::Fn { "una función" } else { "una closure" })).help(if place == Contract::Fn { "aquí solo cabe `call`" } else { "sus operaciones son `create`, `copy`, `call` y `drop`" })),
                }
            }
            let main = if place == Contract::Async { "resume" } else { "call" };
            if !all && !ops.iter().any(|x| x.name == main) {
                let d = at(self, whole, format!("falta decir qué promete `{main}`")).help(format!("añade `{main}(…)`; con `{main}(unrestricted)` no promete nada"));
                return Err(if place == Contract::Bound { Box::new(Diag { code: "NX-E1114", ..*d }) } else { d });
            }
        } else {
            self.restrictions(&mut items)?;
            if place == Contract::Work { return Err(at(self, self.span(start), "el contrato de un trabajo recibido dice a qué operación se refiere".into()).help("escribe `with {create(…), resume(…), cancel(…), drop(…)}`")); }
            if place == Contract::Bound { return Err(at(self, self.span(start), "el contrato de una función recibida dice a qué operación se refiere".into()).help("escribe `with { call(…) }`")); }
        }
        for (i, x) in items.iter().enumerate() {
            if items[..i].iter().any(|y| y.name == x.name) { return Err(at(self, x.span, format!("`{}` está dos veces", x.name))); }
        }
        if items.len() > 1 && let Some(x) = items.iter().find(|x| x.name == "unrestricted") { return Err(at(self, x.span, "`unrestricted` no promete nada: va solo".into()).help("quítalo, o quita las demás")); }
        Ok(Some(With { items, ops: parts, span: self.span(start) }))
    }
    fn restrictions(&mut self, out: &mut Vec<Ident>) -> R<()> {
        loop {
            let n = self.ident("una restricción")?;
            if !matches!(n.name.as_str(), "unrestricted" | "no_alloc" | "no_heap_alloc" | "no_block" | "no_suspend" | "no_io") {
                return Err(Diag::new(self.file, n.span.start, n.span.end, "NX-E0002", format!("no existe la restricción `{}`", n.name))
                    .help("existen no_alloc, no_heap_alloc, no_io, no_block, no_suspend y unrestricted"));
            }
            out.push(n);
            if !self.eat(",") { return Ok(()); }
        }
    }

    fn generics(&mut self) -> R<Vec<Generic>> {
        let mut out: Vec<Generic> = vec![];
        if !self.is("<") { return Ok(out); }
        self.need_as("<", Mark::Angle)?;
        loop {
            let name = self.ident("un parámetro de tipo")?;
            if out.iter().any(|g| g.name.name == name.name) { return self.dup(&name, "parámetro de tipo"); }
            let mut bounds = vec![];
            if self.eat(":") { self.bounds(&mut bounds)?; }
            out.push(Generic { name, bounds });
            if !self.eat(",") { break; }
        }
        self.close_angle()?;
        Ok(out)
    }
    fn bounds(&mut self, out: &mut Vec<Bound>) -> R<()> {
        loop {
            let start = self.start();
            let callable = matches!(self.t(), Tok::Name(n) if matches!(n.as_str(), "Call" | "CallMut" | "CallOnce"))
                && self.ahead(1).tok == Tok::Sym("(");
            if callable {
                let calls = if self.word("CallMut") { Calls::Edit } else if self.word("CallOnce") { Calls::Once } else { Calls::Many };
                self.bump();
                self.need_as("(", Mark::Attach)?;
                let (mut params, mut names) = (vec![], vec![]);
                if !self.is(")") {
                    loop {
                        let name = if matches!(self.t(), Tok::Name(_)) && self.ahead(1).tok == Tok::Sym(":") { let n = self.ident("")?; self.bump(); Some(n) } else { None };
                        if let Some(n) = &name && names.iter().flatten().any(|x: &Ident| x.name == n.name) { return self.dup(n, "parámetro"); }
                        names.push(name);
                        let mode = if self.eat_word("view") { Mode::View } else if self.eat_word("edit") { Mode::Edit }
                            else if self.eat_word("move") { Mode::Move } else { return self.expected("`view`, `edit` o `move`"); };
                        params.push((mode, self.ty()?));
                        if !self.eat(",") { break; }
                    }
                }
                self.need(")")?;
                let ret = if self.eat("->") { self.kept_ty()? } else { Type { kind: TypeKind::Unit, span: self.span(start) } };
                let origins = self.provenance()?;
                let with = self.with_clause(Contract::Bound, self.public)?;
                let (span, at) = (self.span(start), self.prev_end());
                let ops: &[&str] = if self.public { &BOUND } else { &["call"] };
                match &with {
                    None => self.gaps.push(Gap { span, edits: vec![(at, at, open_map(ops))], whole: written(None, ops), kind: Lack::Bound }),
                    Some(w) => if let Some((m, edits)) = missing(w, ops) { self.gaps.push(Gap { span: w.span, edits, whole: written(Some(w), ops), kind: Lack::Partial(m) }); },
                }
                out.push(Bound::Call { calls, params, names, ret, origins, with, span: self.span(start) });
            } else { out.push(Bound::Trait(self.ty()?)); }
            if !self.eat_kw("and") { return Ok(()); }
        }
    }
    fn where_clause(&mut self, generics: &mut [Generic], mut outer: Option<&mut Vec<Generic>>) -> R<()> {
        if !self.eat_kw("where") { return Ok(()); }
        loop {
            let n = self.ident("un parámetro de tipo")?;
            if self.is(".") { return self.err_here(format!("`where` pone condiciones a un parámetro de tipo, no a algo de `{}`", n.name)).map_err(|d| d.help("las de un tipo asociado van en el trait: `type Item: Order and Copy;`")); }
            self.need(":")?;
            let mut b = vec![];
            self.bounds(&mut b)?;
            match generics.iter_mut().find(|g| g.name.name == n.name) {
                Some(g) => g.bounds.extend(b),
                None => if let Some(o) = &mut outer { o.push(Generic { name: n, bounds: b }); } else { return Err(Diag::new(self.file, n.span.start, n.span.end, "NX-E0101", format!("`{}` no es un parámetro de tipo de esta declaración", n.name))); },
            }
            if !self.eat(",") { return Ok(()); }
        }
    }

    fn path_head(&mut self) -> R<Ident> {
        if let Tok::Kw(k @ ("self" | "super" | "package")) = self.t() {
            let name = k.to_string();
            let t = self.bump();
            return Ok(Ident { name, span: Span { start: t.start, end: t.end } });
        }
        self.ident("un nombre")
    }
    fn path(&mut self) -> R<Vec<Ident>> {
        let mut p = vec![self.path_head()?];
        while self.eat(".") { p.push(self.ident("un nombre")?); }
        Ok(p)
    }

    fn ty(&mut self) -> R<Type> {
        self.enter()?;
        let start = self.start();
        let kind = if self.eat("(") {
            if self.eat(")") { TypeKind::Unit } else if self.word("Future") { self.work()? } else { return self.unsupported("un tipo entre paréntesis, que no sea `(Future<T> with { … })`"); }
        } else if self.kw("fn") {
            return self.err_here("una función no es un tipo que se pueda escribir").map_err(|d| d.help("recíbela con un parámetro de tipo: `fn Usar<F: Call(view I64) -> I64>(f: view F)`, y dentro `f(3)`. Con `CallMut` puede cambiar lo que captura. Para guardar varias distintas juntas, `dyn (Call(view I64) -> I64)`"));
        } else if self.eat_kw("dyn") {
            let mut bounds = vec![];
            if self.eat("(") {
                self.bounds(&mut bounds)?;
                self.need(")")?;
            } else {
                if matches!(self.t(), Tok::Name(n) if matches!(n.as_str(), "Call" | "CallMut")) && self.ahead(1).tok == Tok::Sym("(") {
                    return self.err_here("una función en `dyn` lleva paréntesis alrededor").map_err(|d| d.help("por ejemplo `dyn (Call(view I64) -> I64)`"));
                }
                bounds.push(Bound::Trait(self.ty()?));
            }
            TypeKind::Dyn(bounds)
        } else {
            let p = self.path()?;
            let mut args = vec![];
            if self.is("<") {
                self.need_as("<", Mark::Angle)?;
                loop { args.push(self.type_arg()?); if !self.eat(",") { break; } }
                self.close_angle()?;
            }
            if (self.public || self.stored) && p.len() == 1 && p[0].name == "Future" {
                let at = self.prev_end();
                self.gaps.push(Gap { span: self.span(start), edits: vec![(start, start, "(".into()), (at, at, format!("{})", open_map(&ASYNC)))], whole: format!("(Future<…>{})", open_map(&ASYNC)), kind: Lack::Work(vec![]) });
            }
            TypeKind::Path(p, args)
        };
        self.depth -= 1;
        Ok(Type { kind, span: self.span(start) })
    }

    /// Lo que sigue a `(` en `(Future<T> with { … })`.
    fn work(&mut self) -> R<TypeKind> {
        let from = self.start();
        self.bump();
        if !self.is("<") { return self.expected("`<`, y detrás lo que dará el trabajo: `(Future<I64> with { … })`"); }
        self.need_as("<", Mark::Angle)?;
        let arg = self.type_arg()?;
        self.close_angle()?;
        let name = Ident { name: "Future".into(), span: Span { start: from, end: from + 6 } };
        let of = Type { kind: TypeKind::Path(vec![name], vec![arg]), span: self.span(from) };
        let Some(with) = self.with_clause(Contract::Work, true)? else {
            let d = self.err_here::<TypeKind>("los paréntesis de un `Future` son para su contrato").unwrap_err();
            return Err(d.help(format!("escribe `(Future<…>{})`, o quita los paréntesis", open_map(&ASYNC))));
        };
        if let Some((lost, edits)) = missing(&with, &ASYNC) { self.gaps.push(Gap { span: with.span, edits, whole: written(Some(&with), &ASYNC), kind: Lack::Work(lost) }); }
        if !self.is(")") { return self.expected("`)`"); }
        self.bump();
        Ok(TypeKind::Work(Box::new(of), with))
    }

    /// Un tipo, `Item: I64` o `tamano: 4`.
    fn type_arg(&mut self) -> R<Type> {
        let start = self.start();
        if !(matches!(self.t(), Tok::Name(_)) && self.ahead(1).tok == Tok::Sym(":")) {
            if matches!(self.t(), Tok::Int(_) | Tok::Kw("true" | "false") | Tok::Sym("-")) {
                return self.err_here("el valor de un parámetro constante lleva su nombre").map_err(|d| d.help("por ejemplo `Array<I64, length: 4>`"));
            }
            return self.ty();
        }
        let name = self.ident("")?;
        self.bump();
        let at = self.start();
        let kind = match self.t().clone() {
            Tok::Int(n) => { self.bump(); TypeKind::Int(n) }
            Tok::Kw(b @ ("true" | "false")) => { self.bump(); TypeKind::Bool(b == "true") }
            Tok::Sym("-") if let Tok::Int(n) = self.ahead(1).tok => { self.mark(Mark::Unary); self.bump(); self.bump(); TypeKind::Int(-n) }
            _ => self.ty()?.kind,
        };
        let value = Type { kind, span: self.span(at) };
        Ok(Type { kind: TypeKind::Named(name, Box::new(value)), span: self.span(start) })
    }

    // ---- Sentencias ----

    fn block(&mut self) -> R<Block> { self.block_in(true) }
    fn block_in(&mut self, own: bool) -> R<Block> {
        self.enter()?;
        let start = self.start();
        self.need_as("{", Mark::Block(own))?;
        let mut stmts = vec![];
        loop {
            while self.is(";") { self.mark(Mark::Drop); self.bump(); }
            if self.eat("}") { break; }
            if self.at_eof() { return self.expected("`}`"); }
            self.mark(Mark::Start);
            if !self.loose && self.decl_at(self.i) {
                let t = &self.toks[self.i];
                return Err(Diag::new(self.file, t.start, t.end, "NX-E0002", "aquí empieza otra declaración y sigue abierto el bloque de antes")
                    .help("falta una `}` antes, o sobra una `{`. Dentro de una función no se declaran otras: sácala fuera, o guarda una closure con `let`"));
            }
            let (from, depth) = (self.i, self.depth);
            match self.stmt() {
                Ok(s) => stmts.push(s),
                Err(e) => { if self.loose || self.decl_at(self.i) || !self.next_stmt(from) { return Err(e); } self.bad.push(*e); self.depth = depth; }
            }
        }
        self.depth -= 1;
        Ok(Block { stmts, span: self.span(start) })
    }

    fn stmt(&mut self) -> R<Stmt> {
        let start = self.start();
        let k = match self.t() { Tok::Kw(k) => *k, Tok::Sym("{") => "{", _ => "" };
        let kind = match k {
            "let" | "var" => {
                self.bump();
                let name = self.ident("el nombre de la variable")?;
                let ty = if self.eat(":") { Some(self.ty()?) } else { None };
                self.need("=")?;
                let value = self.expr()?;
                self.terminator()?;
                StmtKind::Let { mutable: k == "var", name, ty, value }
            }
            "return" => {
                self.bump();
                let t = &self.toks[self.i];
                let empty = t.nl || matches!(t.tok, Tok::Sym(";" | "}"));
                let v = if empty { None } else { Some(self.expr()?) };
                self.terminator()?;
                StmtKind::Return(v)
            }
            "yield" => {
                self.bump();
                let v = self.expr()?;
                self.terminator()?;
                StmtKind::Yield(v)
            }
            "break" | "continue" => {
                self.bump();
                self.terminator()?;
                if k == "break" { StmtKind::Break } else { StmtKind::Continue }
            }
            "if" | "while" if self.ahead(1).tok == Tok::Kw("let") => {
                self.bump();
                return self.err_here(format!("`{k} let` no existe")).map_err(|d| d.help(if k == "if" { "usa `match valor { Some(x) => { … }, None => {} }`" } else { "usa `while true { match valor { Some(x) => { … }, None => { break; } } }`" }));
            }
            "if" => {
                self.bump();
                let c = self.expr()?;
                if self.kw("then") {
                    return Err(Diag::new(self.file, self.start(), self.toks[self.i].end, "NX-E0002", "`if … then …` es una expresión, no una sentencia")
                        .help("usa `if condición { … }`, o encierra la expresión entre paréntesis"));
                }
                let yes = self.block()?;
                let no = if self.eat_kw("else") {
                    if self.kw("if") {
                        let s = self.stmt()?;
                        let span = s.span;
                        Some(Block { stmts: vec![s], span })
                    } else { Some(self.block()?) }
                } else { None };
                StmtKind::If(c, yes, no)
            }
            "while" => {
                self.bump();
                let c = self.expr()?;
                StmtKind::While(c, self.block()?)
            }
            "for" => {
                self.bump();
                let edit = self.word("edit") && matches!(self.ahead(1).tok, Tok::Name(_)) && self.ahead(2).tok == Tok::Name("in".into());
                if edit { self.bump(); }
                const ONE: &str = "un `for` da un valor cada vez; con la posición: `for i in 0..<xs.Len() { let x = xs[i]; … }`; de un mapa: `for e in m.Entries()`, con `e.Key` y `e.Value`";
                let name = self.ident("el nombre de la variable").map_err(|d| if self.is("(") { d.help(ONE) } else { d })?;
                if !self.eat_word("in") { return self.expected("`in`").map_err(|d| if self.is(",") { d.help(ONE) } else { d }); }
                let iter = self.expr()?;
                StmtKind::For { edit, name, iter, body: self.block()? }
            }
            "match" => {
                self.bump();
                let e = self.expr()?;
                StmtKind::Match(e, self.arms(true)?)
            }
            "{" => StmtKind::Block(self.block()?),
            "region" => {
                self.bump();
                let name = self.ident("el nombre de la región")?;
                self.need_as("(", Mark::Attach)?;
                if !self.word("capacity") { return self.expected("`capacity: bytes`"); }
                self.bump();
                self.need(":")?;
                let capacity = self.expr()?;
                let mut executor = None;
                if self.is(",") && self.ahead(1).tok == Tok::Name("executor".into()) {
                    self.bump();
                    self.bump();
                    self.need(":")?;
                    let n = self.ident("`local` o `migrable`")?;
                    if !matches!(n.name.as_str(), "local" | "migrable") { return Err(Diag::new(self.file, n.span.start, n.span.end, "NX-E0002", format!("no existe el ejecutor `{}`", n.name)).help("`local` reparte el tiempo de este hilo; `migrable` puede usar otros")); }
                    executor = Some(n);
                }
                self.trailing(")");
                self.eat(",");
                self.need(")")?;
                StmtKind::Region { name, capacity, executor, body: self.block()? }
            }
            "with" => {
                self.bump();
                let value = self.expr()?;
                if !self.eat_word("as") { return self.expected("`as` y un nombre"); }
                let name = self.ident("un nombre")?;
                StmtKind::Guard { value, name, body: self.block()? }
            }
            _ => {
                if self.word("value") && self.ahead(1).tok == Tok::Sym(":") && !self.ahead(1).nl {
                    self.bump();
                    self.bump();
                    if self.toks[self.i].nl || self.is(";") { return self.expected("el valor de la rama"); }
                    let v = self.expr()?;
                    self.terminator()?;
                    return Ok(Stmt { kind: StmtKind::Value(v), span: self.span(start) });
                }
                let e = self.or_expr()?;
                let op = match self.t() {
                    Tok::Sym("=") => Some(None),
                    Tok::Sym("+=") => Some(Some(BinOp::Add)),
                    Tok::Sym("-=") => Some(Some(BinOp::Sub)),
                    Tok::Sym("*=") => Some(Some(BinOp::Mul)),
                    Tok::Sym("/=") => Some(Some(BinOp::Div)),
                    Tok::Sym("%=") => Some(Some(BinOp::Rem)),
                    _ => None,
                };
                if let Some(op) = op {
                    let sign = self.bump();
                    let sign = Span { start: sign.start, end: sign.end };
                    let v = self.expr()?;
                    self.terminator()?;
                    match op { None => StmtKind::Assign(e, v), Some(op) => StmtKind::Compound(op, e, v, sign) }
                } else { self.terminator()?; StmtKind::Expr(e) }
            }
        };
        Ok(Stmt { kind, span: self.span(start) })
    }

    fn arms(&mut self, own: bool) -> R<Vec<Arm>> {
        self.need_as("{", Mark::Block(own))?;
        let mut out = vec![];
        while !self.eat("}") {
            self.mark(Mark::Start);
            let start = self.start();
            let pat = self.pattern()?;
            let guard = if self.eat_kw("if") { Some(self.expr()?) } else { None };
            self.need("=>")?;
            let body = if self.is("{") { self.block()? } else {
                let d = Diag::new(self.file, self.start(), self.toks[self.i].end, "NX-E0002", "el cuerpo de un brazo de `match` va entre llaves")
                    .help("escribe `=> { … }`; para entregar un valor, `=> { value: x; }`");
                // Se entiende igual, así que se sigue y salen los demás.
                let at = self.start();
                let jump = ["return", "break", "continue"].iter().any(|k| self.eat_kw(k));
                if !(jump && (self.is(",") || self.is("}"))) && self.expr().is_err() { return Err(d); }
                self.bad.push(*d);
                Block { stmts: vec![], span: self.span(at) }
            };
            out.push(Arm { pat, guard, body, span: self.span(start) });
            self.trailing("}");
            if !self.is(",") && !self.is("}") { self.marks.push((self.prev_end(), Mark::Comma)); }
            if !self.eat(",") && !self.is("}") && !self.toks[self.i].nl { return self.expected("`,` o `}`"); }
        }
        Ok(out)
    }

    fn pattern(&mut self) -> R<Pattern> {
        let start = self.start();
        let first = self.one_pattern()?;
        if !self.kw("or") { return Ok(first); }
        let mut all = vec![first];
        while self.eat_kw("or") { all.push(self.one_pattern()?); }
        Ok(Pattern { kind: PatKind::Or(all), span: self.span(start) })
    }
    fn one_pattern(&mut self) -> R<Pattern> {
        self.enter()?;
        let start = self.start();
        let kind = match self.t().clone() {
            Tok::Name(n) if n == "_" => { self.bump(); PatKind::Any }
            Tok::Kw(b @ ("true" | "false")) => { self.bump(); PatKind::Bool(b == "true") }
            Tok::Int(n) => { self.bump(); PatKind::Int(n) }
            Tok::Sym("-") => {
                self.mark(Mark::Unary);
                self.bump();
                match self.bump().tok { Tok::Int(n) => PatKind::Int(-n), _ => { self.i -= 1; return self.expected("un número"); } }
            }
            Tok::Sym("(") => {
                self.bump();
                if self.eat(")") { PatKind::Unit } else {
                    let p = self.pattern()?;
                    if self.is(",") { return self.unsupported("un patrón de tupla"); }
                    self.need(")")?;
                    p.kind
                }
            }
            Tok::Name(m) if matches!(m.as_str(), "move" | "edit") && matches!(self.ahead(1).tok, Tok::Name(_)) => {
                self.bump();
                PatKind::Bind(if m == "move" { Mode::Move } else { Mode::Edit }, self.ident("un nombre")?)
            }
            Tok::Name(_) | Tok::Kw("self" | "super" | "package") => {
                let mut p = self.path()?;
                if self.is("(") {
                    self.need_as("(", Mark::Attach)?;
                    let mut args = vec![];
                    loop {
                        if let (Tok::Name(n), Tok::Sym(":")) = (self.t(), &self.ahead(1).tok) {
                            let m = format!("en un patrón los datos van por su sitio: sobra `{n}:`");
                            return self.err_here(m).map_err(|d| d.help("ponlos en el orden en que los declara la variante; `_` para el que no haga falta"));
                        }
                        args.push(self.pattern()?);
                        if !self.eat(",") { break; }
                    }
                    self.need(")")?;
                    PatKind::Ctor(p, args)
                } else if p.len() == 1 { PatKind::Bind(Mode::View, p.pop().unwrap()) } else { PatKind::Ctor(p, vec![]) }
            }
            Tok::Str(p) => match p.as_slice() {
                [] => { self.bump(); PatKind::Str(String::new()) }
                [Part::Text(s)] => { self.bump(); PatKind::Str(s.clone()) }
                _ => return self.unsupported("un patrón de texto con `{…}`"),
            },
            _ => return self.expected("un patrón"),
        };
        self.depth -= 1;
        Ok(Pattern { kind, span: self.span(start) })
    }

    // ---- Expresiones ----

    fn mk(&self, start: u32, kind: ExprKind) -> Expr { Expr { kind, span: self.span(start) } }

    pub fn expr(&mut self) -> R<Expr> {
        self.enter()?;
        let start = self.start();
        let e = if self.eat_kw("if") {
            let c = self.expr()?;
            self.need_kw("then").map_err(|d| if self.is("{") { d.help("un `if` que da un valor no lleva llaves: `if a > b then a else b`") } else { d })?;
            let yes = self.branch(false)?;
            self.need_kw("else")?;
            // `… else if …`: otra elección, sin paréntesis.
            let no = if self.kw("if") { let e = self.expr()?; let span = e.span; Block { stmts: vec![Stmt { kind: StmtKind::Value(e), span }], span } } else { self.branch(true)? };
            self.mk(start, ExprKind::If(Box::new(c), yes, no))
        } else if self.eat_kw("match") {
            let c = self.expr()?;
            let arms = self.arms(false)?;
            self.mk(start, ExprKind::Match(Box::new(c), arms))
        } else { self.or_expr()? };
        self.depth -= 1;
        Ok(e)
    }
    fn branch(&mut self, last: bool) -> R<Block> {
        if self.is("{") {
            let (i, open) = (self.i, self.start());
            let b = self.block_in(false)?;
            let named = matches!(&self.toks[i + 1].tok, Tok::Name(n) if n == "value");
            if named && let [Stmt { kind: StmtKind::Value(e), .. }] = b.stmts.as_slice() && !(last && matches!(e.kind, ExprKind::If(..))) {
                let group = matches!(self.toks[i + 3].tok, Tok::Kw("if" | "match"));
                self.marks.push((open, Mark::Simple { close: self.toks[self.i - 1].start, end: e.span.end, group }));
            }
            return Ok(b);
        }
        let e = self.or_expr()?;
        let span = e.span;
        Ok(Block { stmts: vec![Stmt { kind: StmtKind::Value(e), span }], span })
    }
    fn or_expr(&mut self) -> R<Expr> {
        let start = self.start();
        let mut a = self.and_expr()?;
        while self.kw("or") {
            let s = self.sign();
            let b = self.and_expr()?;
            a = self.mk(start, ExprKind::Bin(BinOp::Or, Box::new(a), Box::new(b), s));
        }
        Ok(a)
    }
    fn and_expr(&mut self) -> R<Expr> {
        let start = self.start();
        let mut a = self.cmp_expr()?;
        while self.kw("and") {
            let s = self.sign();
            let b = self.cmp_expr()?;
            a = self.mk(start, ExprKind::Bin(BinOp::And, Box::new(a), Box::new(b), s));
        }
        Ok(a)
    }
    /// Pasa el signo de una operación y dice dónde está.
    fn sign(&mut self) -> Span { let t = self.bump(); Span { start: t.start, end: t.end } }
    fn cmp_op(&self) -> Option<BinOp> {
        Some(match self.t() {
            Tok::Sym("<") => BinOp::Lt, Tok::Sym("<=") => BinOp::Le, Tok::Sym(">") => BinOp::Gt,
            Tok::Sym(">=") => BinOp::Ge, Tok::Sym("==") => BinOp::Eq, Tok::Sym("!=") => BinOp::Ne,
            _ => return None,
        })
    }
    fn cmp_expr(&mut self) -> R<Expr> {
        let start = self.start();
        let a = self.range_expr()?;
        let Some(op) = self.cmp_op() else { return Ok(a) };
        let s = self.sign();
        let b = self.range_expr()?;
        if self.cmp_op().is_some() { return self.err_here("las comparaciones no se encadenan; une dos con `and`"); }
        Ok(self.mk(start, ExprKind::Bin(op, Box::new(a), Box::new(b), s)))
    }
    fn range_expr(&mut self) -> R<Expr> {
        let start = self.start();
        let a = self.add_expr()?;
        if self.is("..") { return self.err_here("un rango se escribe `a..<b` (sin incluir b) o `a..=b` (incluyéndolo)"); }
        let inclusive = self.is("..=");
        if !inclusive && !self.is("..<") { return Ok(a); }
        self.bump();
        let b = self.add_expr()?;
        Ok(self.mk(start, ExprKind::Range { lo: Box::new(a), hi: Box::new(b), inclusive }))
    }
    fn add_expr(&mut self) -> R<Expr> {
        let start = self.start();
        let mut a = self.mul_expr()?;
        loop {
            let op = if self.is("+") { BinOp::Add } else if self.is("-") { BinOp::Sub } else { return Ok(a) };
            let s = self.sign();
            let b = self.mul_expr()?;
            a = self.mk(start, ExprKind::Bin(op, Box::new(a), Box::new(b), s));
        }
    }
    fn mul_expr(&mut self) -> R<Expr> {
        let start = self.start();
        let mut a = self.neg_expr()?;
        loop {
            let op = if self.is("*") { BinOp::Mul } else if self.is("/") { BinOp::Div } else if self.is("%") { BinOp::Rem } else { return Ok(a) };
            let s = self.sign();
            let b = self.neg_expr()?;
            a = self.mk(start, ExprKind::Bin(op, Box::new(a), Box::new(b), s));
        }
    }
    fn neg_expr(&mut self) -> R<Expr> {
        let start = self.start();
        if self.is("-") || self.kw("not") {
            self.enter()?;
            let neg = self.is("-");
            if neg { self.mark(Mark::Unary); }
            self.bump();
            let e = Box::new(self.neg_expr()?);
            self.depth -= 1;
            return Ok(self.mk(start, if neg { ExprKind::Neg(e) } else { ExprKind::Not(e) }));
        }
        if self.kw("await") {
            self.bump();
            self.enter()?;
            let e = self.neg_expr()?;
            self.depth -= 1;
            // `await F()?` espera primero y propaga después: es `(await F())?`.
            return Ok(match e.kind {
                ExprKind::Try(x) if self.toks[self.i - 1].tok == Tok::Sym("?") => { let x = self.mk(start, ExprKind::Await(x)); self.mk(start, ExprKind::Try(Box::new(x))) }
                kind => { let e = Expr { kind, span: e.span }; self.mk(start, ExprKind::Await(Box::new(e))) }
            });
        }
        let mode = match (self.t(), &self.ahead(1).tok) {
            (Tok::Name(m), Tok::Name(_) | Tok::Kw("self" | "package" | "super") | Tok::Sym("(")) if m == "edit" => Some(Mode::Edit),
            (Tok::Name(m), Tok::Name(_) | Tok::Kw("self" | "package" | "super") | Tok::Sym("(")) if m == "move" => Some(Mode::Move),
            _ => None,
        };
        // `edit fn(…) {…}` y `move edit x.F()`: escritos de más.
        if matches!(self.t(), Tok::Name(m) if m == "edit" || m == "move") {
            let (a, b) = (self.ahead(1), self.ahead(2));
            if matches!(a.tok, Tok::Kw("fn" | "async")) && !a.nl {
                return self.err_here(format!("{} no va delante de una función recién escrita", show(self.t()))).map_err(|d| d.help("si quien la recibe pide `edit`, guárdala antes: `var f = fn …;` y pasa `edit f`; si no, escribe solo la función"));
            }
            if matches!(&a.tok, Tok::Name(m) if m == "edit" || m == "move") && matches!(b.tok, Tok::Name(_) | Tok::Kw("self")) && !a.nl && !b.nl {
                return self.err_here(format!("aquí sobra {}: lo que devuelve una llamada ya se entrega solo", show(self.t())));
            }
        }
        let e = if let Some(m) = mode {
            self.bump();
            let e = self.postfix()?;
            // `move F()?` es `(move F())?`.
            match e.kind {
                ExprKind::Try(x) => { let x = self.mk(start, ExprKind::Access(m, x)); self.mk(start, ExprKind::Try(Box::new(x))) }
                _ => self.mk(start, ExprKind::Access(m, Box::new(e))),
            }
        } else { self.postfix()? };
        Ok(e)
    }
    fn postfix(&mut self) -> R<Expr> {
        let start = self.start();
        let mut e = self.primary()?;
        loop {
            if self.eat(".") {
                let n = self.ident("un campo o un método")?;
                e = self.mk(start, ExprKind::Field(Box::new(e), n));
            } else if self.is("[") {
                self.need_as("[", Mark::Attach)?;
                let i = self.expr()?;
                self.need("]")?;
                e = self.mk(start, ExprKind::Index(Box::new(e), Box::new(i)));
            } else if self.is("(") {
                let args = self.args()?;
                e = self.mk(start, ExprKind::Call(Box::new(e), args));
            } else if self.is("<") && self.start() == self.prev_end() && matches!(e.kind, ExprKind::Name(_) | ExprKind::Field(..)) {
                let Some(targs) = self.try_type_args() else { return Ok(e) };
                e = self.mk(start, ExprKind::Generic(Box::new(e), targs));
            } else if self.eat("?") {
                e = self.mk(start, ExprKind::Try(Box::new(e)));
            } else { return Ok(e); }
        }
    }
    fn try_type_args(&mut self) -> Option<Vec<Type>> {
        let (i, depth, marks) = (self.i, self.depth, self.marks.len());
        self.mark(Mark::Angle);
        let saved = self.toks.get(i..(i + 64).min(self.toks.len())).map(<[Token]>::to_vec);
        self.bump();
        let mut out = vec![];
        let ok = loop {
            let Ok(t) = self.type_arg() else { break false };
            out.push(t);
            if self.eat(",") { continue; }
            self.mark(Mark::Angle);
            break self.eat(">") && ["(", ".", ";", ",", ")", "]", "}"].iter().any(|s| self.is(s));
        };
        if ok { return Some(out); }
        if let Some(s) = saved { let n = s.len(); self.toks[i..i + n].clone_from_slice(&s); }
        self.i = i;
        self.depth = depth;
        self.marks.truncate(marks);
        None
    }
    fn args(&mut self) -> R<Vec<Arg>> {
        self.need_as("(", Mark::Attach)?;
        let mut out: Vec<Arg> = vec![];
        if self.eat(")") { return Ok(out); }
        loop {
            let label = if matches!(self.t(), Tok::Name(_)) && self.ahead(1).tok == Tok::Sym(":") {
                let l = self.ident("")?;
                self.bump();
                Some(l)
            } else { None };
            if label.is_none() && out.last().is_some_and(|a| a.label.is_some()) {
                let e = self.expr()?;
                return Err(Diag::new(self.file, e.span.start, e.span.end, "NX-E0111", "después de un argumento con nombre, los demás también lo llevan"));
            }
            out.push(Arg { label, value: self.expr()? });
            if !self.eat(",") { break; }
        }
        self.need(")")?;
        Ok(out)
    }

    fn primary(&mut self) -> R<Expr> {
        let start = self.start();
        let kind = match self.t().clone() {
            Tok::Int(n) => { self.bump(); ExprKind::Int(n) }
            Tok::Float(n) => { self.bump(); ExprKind::Float(n) }
            Tok::Kw(b @ ("true" | "false")) => { self.bump(); ExprKind::Bool(b == "true") }
            Tok::Name(n) => { self.bump(); ExprKind::Name(n) }
            Tok::Kw(k @ ("self" | "super" | "package")) => { self.bump(); ExprKind::Name(k.into()) }
            Tok::Str(parts) => {
                self.bump();
                let mut out = vec![];
                for p in parts {
                    out.push(match p {
                        Part::Text(s) => StrPart::Text(s),
                        Part::Hole(toks) => {
                            let mut sub = P { file: self.file, toks, i: 0, depth: self.depth, marks: vec![], loose: false, bad: vec![], public: false, stored: false, gaps: vec![] };
                            let e = sub.expr()?;
                            self.bad.append(&mut sub.bad);
                            self.gaps.append(&mut sub.gaps);
                            if !sub.at_eof() { return sub.expected("`}`").map_err(|d| d.help("si la `{` era una llave normal del texto, se escribe `{{`, y la de cierre, `}}`")); }
                            StrPart::Hole(e)
                        }
                    });
                }
                ExprKind::Str(out)
            }
            Tok::Sym("(") => {
                self.bump();
                if self.eat(")") { ExprKind::Unit } else {
                    let e = self.expr()?;
                    if self.is(",") { return self.unsupported("una tupla"); }
                    self.need(")")?;
                    // Conserva el agrupado: `(x.campo)()` llama al campo.
                    if matches!(e.kind, ExprKind::Field(..)) { return Ok(Expr { kind: ExprKind::Access(Mode::View, Box::new(e)), span: self.span(start) }); }
                    e.kind
                }
            }
            Tok::Sym("[") => {
                self.bump();
                let mut v = vec![];
                if !self.eat("]") {
                    loop { v.push(self.expr()?); if !self.eat(",") { break; } }
                    self.need("]")?;
                }
                ExprKind::List(v)
            }
            Tok::Kw("fn" | "async") => {
                let is_async = self.eat_kw("async");
                self.need_kw("fn")?;
                let captures = if self.eat("[") {
                    let mut v: Vec<(CapKind, Ident)> = vec![];
                    while !self.is("]") {
                        let k = match self.t() {
                            Tok::Name(n) if n == "view" => CapKind::View,
                            Tok::Name(n) if n == "copy" => CapKind::Copy,
                            Tok::Name(n) if n == "edit" => CapKind::Edit,
                            Tok::Name(n) if n == "move" => CapKind::Move,
                            _ => return self.expected("`view`, `copy`, `edit` o `move`"),
                        };
                        self.bump();
                        let n = self.path_head()?;
                        if v.iter().any(|c| c.1.name == n.name) { return self.dup(&n, "captura"); }
                        v.push((k, n));
                        self.trailing("]");
                        if !self.eat(",") { break; }
                    }
                    self.need("]")?;
                    Some(v)
                } else { None };
                let params = self.params(true)?;
                let ret = if self.eat("->") { Some(self.ty()?) } else { None };
                let origins = self.provenance()?;
                let with = self.with_clause(if is_async { Contract::Async } else { Contract::Closure }, false)?;
                ExprKind::Closure(Box::new(Closure { captures, params, ret, origins, with, is_async, body: self.block_in(false)? }))
            }
            Tok::Kw("if" | "match") => return self.err_here("encierra esta expresión entre paréntesis"),
            Tok::Kw("extension") => return self.unsupported("la llamada cualificada a una extensión"),
            // `a << 2`: el analizador ve dos veces el mismo signo.
            Tok::Sym(s @ ("<" | ">")) if self.i > 0 && matches!(&self.toks[self.i - 1].tok, Tok::Sym(p) if *p == s) => return self.expected("una expresión").map_err(|d: Box<Diag>| d.help(crate::lex::BITS)),
            _ => return self.expected("una expresión"),
        };
        Ok(self.mk(start, kind))
    }
}
