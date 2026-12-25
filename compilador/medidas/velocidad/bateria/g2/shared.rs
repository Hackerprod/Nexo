use std::fs;
pub fn read_words(path:&str)->Vec<u32>{
    let b=fs::read(path).unwrap();assert_eq!(b.len()%4,0);
    b.chunks_exact(4).map(|c|u32::from_le_bytes(c.try_into().unwrap())).collect()
}
pub struct Stats{ h:u64,n:u64,s:u64,verify:bool }
impl Stats{
    pub fn new(v:bool)->Self{Self{h:14695981039346656037,n:0,s:0,verify:v}}
    pub fn add(&mut self,v:u64){self.h=(self.h^v).wrapping_mul(1099511628211);self.s+=v;self.n+=1;if self.verify{println!("{v}");}}
    pub fn print(&self,id:u32){if !self.verify{println!("case={} n={} sum={} digest={}",id,self.n,self.s,self.h);}}
}
