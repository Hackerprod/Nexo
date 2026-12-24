use std::collections::HashMap;
use std::fmt::Write;
fn main() {
    let mut semilla: i64 = 12345;
    let mut texto = String::new();
    for i in 0..2000000 {
        semilla = (semilla * 1103515245 + 12345) % 2147483648;
        let n = semilla / 65536 % 50000;
        if i % 3 == 0 { write!(texto, "Palabra{n} ").unwrap(); } else { write!(texto, "p{n}, ").unwrap(); }
    }
    let mut veces: HashMap<String, i64> = HashMap::new();
    let mut letras = 0;
    for palabra in texto.split_whitespace() {
        let limpia = palabra.strip_suffix(',').unwrap_or(palabra).to_lowercase();
        letras += limpia.len();
        *veces.entry(limpia).or_insert(0) += 1;
    }
    let mut pares: Vec<_> = veces.iter().collect();
    pares.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    println!("{letras} {}", veces.len());
    for (k, v) in &pares[..5] { println!("{k} {v}"); }
}
