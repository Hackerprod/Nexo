struct Cuerpo { x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, masa: f64 }
fn paso(cs: &mut Vec<Cuerpo>, dt: f64) {
    for i in 0..cs.len() {
        for j in i + 1..cs.len() {
            let dx = cs[i].x - cs[j].x; let dy = cs[i].y - cs[j].y; let dz = cs[i].z - cs[j].z;
            let d2 = dx * dx + dy * dy + dz * dz + 0.01;
            let f = dt / (d2 * d2.sqrt());
            let mj = cs[j].masa * f; let mi = cs[i].masa * f;
            cs[i].vx -= dx * mj; cs[i].vy -= dy * mj; cs[i].vz -= dz * mj;
            cs[j].vx += dx * mi; cs[j].vy += dy * mi; cs[j].vz += dz * mi;
        }
    }
    for i in 0..cs.len() { cs[i].x += cs[i].vx * dt; cs[i].y += cs[i].vy * dt; cs[i].z += cs[i].vz * dt; }
}
fn main() {
    let mut cs = vec![];
    for i in 0..5 { let k = i as f64; cs.push(Cuerpo { x: k, y: k * k * 0.5, z: 1.0 - k, vx: 0.1 * k, vy: 0.0, vz: 0.05, masa: 1.0 + k }); }
    for _ in 0..3000000 { paso(&mut cs, 0.001); }
    let mut suma = 0.0;
    for c in &cs { suma += c.x + c.y + c.z; }
    let n = 400;
    let (mut a, mut b, mut c) = (vec![], vec![], vec![]);
    for i in 0..n * n { a.push((i % 97) as f64); b.push((i % 89) as f64); c.push(0.0); }
    for i in 0..n { for k in 0..n { let x = a[i * n + k]; for j in 0..n { c[i * n + j] += x * b[k * n + j]; } } }
    println!("{suma:?} {:?} {:?}", c[0], c[n * n - 1]);
}
