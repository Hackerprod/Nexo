use std::{env,fs};
fn report<T:Copy+Into<u64>>(name:&str,out:&[T],verify:bool){
 let(mut s,mut h)=(0u64,14695981039346656037u64);
 for &v in out {let x=v.into();s+=x;h=(h^x).wrapping_mul(1099511628211);}
 println!("case={} n={} sum={} digest={}",name,out.len(),s,h);
 if verify {for &v in out {println!("{}",v.into());}}
}
fn main(){
 let args:Vec<_>=env::args().collect();let n:usize=args[2].parse().unwrap();let m:usize=args[3].parse().unwrap();
 let raw=fs::read(&args[1]).unwrap();assert_eq!(raw.len(),n+m);
 let(mut prev,mut cur)=((0..=m as u32).collect::<Vec<_>>(),vec![0u32;m+1]);
 for (i,&a) in raw[..n].iter().enumerate(){
  cur[0]=i as u32+1;let mut left=cur[0];
  for ((p,&b),out) in prev.windows(2).zip(&raw[n..]).zip(&mut cur[1..]){
   let v=(p[1]+1).min(left+1).min(p[0]+(a!=b) as u32);*out=v;left=v;
  }
  std::mem::swap(&mut prev,&mut cur);
 }
 report("LEV",&prev,args.get(4).is_some_and(|x|x=="--verify"));
}
