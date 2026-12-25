use std::{env,fs};
fn report<T:Copy+Into<u64>>(name:&str,out:&[T],verify:bool){
 let(mut s,mut h)=(0u64,14695981039346656037u64);
 for &v in out {let x=v.into();s+=x;h=(h^x).wrapping_mul(1099511628211);}
 println!("case={} n={} sum={} digest={}",name,out.len(),s,h);
 if verify {for &v in out {println!("{}",v.into());}}
}
fn pass(src:&[u32],dst:&mut[u32],tmp:&mut[u32],w:usize,h:usize){
 for (s,t) in src.chunks_exact(w).zip(tmp.chunks_exact_mut(w)){
  for (window,out) in s.windows(3).zip(t[1..w.saturating_sub(1).max(1)].iter_mut()){
   *out=window[0]+2*window[1]+window[2];
  }
 }
 for (y,(s,d)) in src.chunks_exact(w).zip(dst.chunks_exact_mut(w)).enumerate(){
  if y==0||y+1==h||w<3 {d.copy_from_slice(s);} else{
   d[0]=s[0];d[w-1]=s[w-1];
   let a=&tmp[(y-1)*w..y*w];let b=&tmp[y*w..(y+1)*w];let c=&tmp[(y+1)*w..(y+2)*w];
   for (((&av,&bv),&cv),out) in a[1..w-1].iter().zip(&b[1..w-1]).zip(&c[1..w-1]).zip(&mut d[1..w-1]) {*out=(av+2*bv+cv)/16;}
  }
 }
}
fn main(){
 let args:Vec<_>=env::args().collect();let w:usize=args[2].parse().unwrap();let h:usize=args[3].parse().unwrap();let n=w*h;
 let raw=fs::read(&args[1]).unwrap();assert!(w>0&&h>0);assert_eq!(raw.len(),n);
 let mut a:Vec<u32>=raw.iter().map(|&x|x as u32).collect();let mut b=vec![0u32;n];let mut tmp=vec![0u32;n];
 for _ in 0..12 {pass(&a,&mut b,&mut tmp,w,h);std::mem::swap(&mut a,&mut b);}
 report("STENCIL",&a,args.get(4).is_some_and(|x|x=="--verify"));
}
