fn main() {
    let mut semilla: i64 = 12345;
    let mut xs: Vec<i64> = vec![];
    for _ in 0..3000000 { semilla = (semilla * 1103515245 + 12345) % 2147483648; xs.push(semilla); }
    xs.sort();
    let mut suma = 0;
    for vuelta in 0..20 { for i in 1..xs.len() { suma += (xs[i] - xs[i - 1]) % (vuelta + 2); } }
    let mut criba: Vec<bool> = vec![];
    for _ in 0..20000000 { criba.push(true); }
    let mut primos = 0;
    for i in 2..criba.len() {
        if criba[i] { primos += 1; let mut j = i * i; while j < criba.len() { criba[j] = false; j += i; } }
    }
    println!("{suma} {} {} {primos}", xs[0], xs[xs.len() / 2]);
}
