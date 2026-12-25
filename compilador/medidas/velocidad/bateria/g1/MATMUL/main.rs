use std::{env,fs};
fn report<T:Copy+Into<u64>>(name:&str,out:&[T],verify:bool){
 let(mut s,mut h)=(0u64,14695981039346656037u64);
 for &v in out {let x=v.into();s+=x;h=(h^x).wrapping_mul(1099511628211);}
 println!("case={} n={} sum={} digest={}",name,out.len(),s,h);
 if verify {for &v in out {println!("{}",v.into());}}
}
fn main(){
 let args:Vec<_>=env::args().collect();let n:usize=args[2].parse().unwrap();let nn=n*n;
 let raw=fs::read(&args[1]).unwrap();assert_eq!(raw.len(),2*nn);
 let mut a=vec![0f64;nn];let mut bt=vec![0f64;nn];let mut c=vec![0u64;nn];
 for i in 0..n {for j in 0..n{a[i*n+j]=raw[i*n+j] as f64;bt[j*n+i]=raw[nn+i*n+j] as f64;}}
 for (ar,cr) in a.chunks_exact(n).zip(c.chunks_exact_mut(n)){
  for (br,cv) in bt.chunks_exact(n).zip(cr) {
   let mut v=0f64;for (&x,&y) in ar.iter().zip(br){v+=x*y;} *cv=v as u64;
  }
 }
 report("MATMUL",&c,args.get(3).is_some_and(|x|x=="--verify"));
}
