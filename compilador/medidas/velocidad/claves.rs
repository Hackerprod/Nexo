use std::collections::HashMap;
fn main() {
    let mut mapa: HashMap<i64, i64> = HashMap::new();
    for i in 0..2000000 { mapa.insert(i * 7919 % 100000007, i); }
    let mut suma = 0;
    for i in 0..8000000i64 { suma += mapa.get(&(i * 104729 % 100000007)).copied().unwrap_or(1) % 1000; }
    for i in 0..1000000 { mapa.remove(&(i * 2 * 7919 % 100000007)); }
    for i in 0..2000000 { if mapa.contains_key(&(i * 7919 % 100000007)) { suma += 1; } }
    println!("{suma} {}", mapa.len());
}
