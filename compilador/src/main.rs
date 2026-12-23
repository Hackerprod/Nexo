mod ast; mod cgen; mod diag; mod interp; mod ir; mod lex; mod parse; mod rt; mod toolchain;
#[cfg(test)] mod cgen_tests;
fn main() {
    for f in std::env::args().skip(1) {
        let s = std::fs::read_to_string(&f).unwrap();
        let r = lex::lex(0, &s).and_then(|t| parse::parse(0, t));
        match r { Ok(d) => println!("ok {f} {}", d.len()), Err(e) => print!("{}", diag::render(&[(f, s)], &e)) }
    }
}
