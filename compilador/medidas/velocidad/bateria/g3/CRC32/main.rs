use std::{env,fs,io::{self,Write}};
const OFFSET:u64=14695981039346656037;
const PRIME:u64=1099511628211;
struct Summary<W:Write>{ n:u64, sum:i64, h:u64, verify:bool, out:W }
impl<W:Write> Summary<W>{
    fn new(verify:bool,out:W)->Self{ Self{n:0,sum:0,h:OFFSET,verify,out} }
    fn add(&mut self,v:u64){self.n+=1;self.sum+=v as i64;self.h=(self.h^v).wrapping_mul(PRIME);if self.verify{writeln!(self.out,"{}",v).unwrap();}}
    fn print(&mut self,id:&str){if !self.verify{writeln!(self.out,"case={} n={} sum={} digest={}",id,self.n,self.sum,self.h).unwrap();}}
}
fn crc(data:&[u8],table:&[u32;256])->u32{
    let mut s=0xffffffffu32;
    for &b in data {s=(s>>8)^table[((s^b as u32)&255) as usize];}
    s^0xffffffff
}
fn main(){
    let args:Vec<String>=env::args().collect(); let data=fs::read(&args[1]).unwrap();
    let mut t=[0u32;256];
    for (i,v) in t.iter_mut().enumerate(){let mut x=i as u32;for _ in 0..8{x=(x>>1)^if x&1!=0{0xedb88320}else{0};}*v=x;}
    let stdout=io::stdout();let mut s=Summary::new(args.get(2).is_some_and(|v|v=="--verify"),io::BufWriter::new(stdout.lock()));
    for block in data.chunks(4096){s.add(crc(block,&t) as u64);}
    s.add(crc(&data,&t) as u64);s.print("CRC32");
}
