#[path="../shared.rs"] mod shared;
use shared::*;
fn main(){
    let args:Vec<_>=std::env::args().collect();let a=read_words(&args[1]);
    assert!(!a.is_empty()&&a.len()%8==0);
    let n=a.len()/8;
    assert!(a.iter().all(|&w|(w as usize)<n));
    let mut q=vec![0u32;n]; let mut d=vec![-1i64;n];
    let mut stats=Stats::new(args.get(2).is_some_and(|s|s=="--verify"));
    for r in 0..8{
        d.fill(-1);
        let (mut h,mut t)=(0usize,1usize);let root=(r*7919)%n;
        q[0]=root as u32;d[root]=0;
        while h<t{
            let v=q[h] as usize;h+=1;let nd=d[v]+1;
            for &w in &a[v*8..v*8+8]{
                let wi=w as usize;if d[wi]==-1{d[wi]=nd;q[t]=w;t+=1;}
            }
        }
        for &x in &d{stats.add((x+1)as u64);}
    }
    stats.print(5);
}
