use std::{env,fs,io::{self,Write}};
const OFFSET:u64=14695981039346656037;
const PRIME:u64=1099511628211;
struct Summary<W:Write>{ n:u64, sum:i64, h:u64, verify:bool, out:W }
impl<W:Write> Summary<W>{
    fn new(verify:bool,out:W)->Self{ Self{n:0,sum:0,h:OFFSET,verify,out} }
    fn add(&mut self,v:u64){self.n+=1;self.sum+=v as i64;self.h=(self.h^v).wrapping_mul(PRIME);if self.verify{writeln!(self.out,"{}",v).unwrap();}}
    fn print(&mut self,id:&str){if !self.verify{writeln!(self.out,"case={} n={} sum={} digest={}",id,self.n,self.sum,self.h).unwrap();}}
}
fn main(){
    let args:Vec<String>=env::args().collect(); let data=fs::read(&args[1]).unwrap();
    let n=data.len();let mut enc=vec![0u8;2*n];let mut dec=vec![0u8;n];
    let mut e=0;let mut i=0;
    while i<n{
        let v=data[i];let mut k=1;
        while k<255 && i+k<n && data[i+k]==v{k+=1;}
        enc[e]=k as u8;enc[e+1]=v;e+=2;i+=k;
    }
    let mut d=0;
    for pair in enc[..e].chunks_exact(2){
        let k=pair[0] as usize;assert!(k>0 && k<=n-d);
        dec[d..d+k].fill(pair[1]);d+=k;
    }
    assert_eq!(d,n);assert_eq!(dec,data);
    let stdout=io::stdout();let mut s=Summary::new(args.get(2).is_some_and(|v|v=="--verify"),io::BufWriter::new(stdout.lock()));
    for &b in &enc[..e]{s.add(b as u64);}
    for &b in &dec{s.add(b as u64);}s.print("RLE");
}
