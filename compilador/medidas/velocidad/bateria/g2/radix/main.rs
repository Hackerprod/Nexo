#[path="../shared.rs"] mod shared;
use shared::*;
fn pass(src:&[u32],dst:&mut [u32],b:&mut [usize;256],shift:u32){
    b.fill(0);
    for &v in src {b[((v>>shift)&255) as usize]+=1;}
    let mut offset=0;
    for count in b.iter_mut(){let c=*count;*count=offset;offset+=c;}
    for &v in src{let k=((v>>shift)&255) as usize;dst[b[k]]=v;b[k]+=1;}
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    let mut a=read_words(&args[1]);let mut b=vec![0u32;a.len()];
    let mut buckets=[0usize;256];
    for shift in (0..32).step_by(8){pass(&a,&mut b,&mut buckets,shift);std::mem::swap(&mut a,&mut b);}
    let mut stats=Stats::new(args.get(2).is_some_and(|s|s=="--verify"));
    for v in a {stats.add(v as u64);}stats.print(4);
}
