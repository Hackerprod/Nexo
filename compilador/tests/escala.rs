#[path = "escala/corpus.rs"]
mod corpus;
#[test]
fn w() { let n: usize = std::env::var("L").unwrap().parse().unwrap(); let c = corpus::Corpus::new(n); c.write(std::path::Path::new(&format!("/home/claude/w/c{n}"))); println!("{} modulos {} lineas", c.modules(), c.lines()); }
