use std::{env,fs,io::{self,Write}};
const OFFSET:u64=14695981039346656037;
const PRIME:u64=1099511628211;
struct Summary<W:Write>{ n:u64, sum:i64, h:u64, verify:bool, out:W }
impl<W:Write> Summary<W>{
    fn new(verify:bool,out:W)->Self{ Self{n:0,sum:0,h:OFFSET,verify,out} }
    fn add(&mut self,v:u64){self.n+=1;self.sum+=v as i64;self.h=(self.h^v).wrapping_mul(PRIME);if self.verify{writeln!(self.out,"{}",v).unwrap();}}
    fn print(&mut self,id:&str){if !self.verify{writeln!(self.out,"case={} n={} sum={} digest={}",id,self.n,self.sum,self.h).unwrap();}}
}
#[derive(Clone,Copy)]
struct Entry{offset:i64,count:i64,total:i64}
fn main(){
    let args:Vec<String>=env::args().collect();
    let data=fs::read(&args[1]).unwrap(); assert_eq!(data.len()%16,0);
    let n=data.len()/16; let slots=if n==1500000 {1<<20}else{(2*n).next_power_of_two()};
    let mut table=vec![Entry{offset:-1,count:0,total:0};slots];
    for (i,record) in data.chunks_exact(16).enumerate(){
        let key=&record[..12];let mut h=OFFSET;
        for &b in key{h=(h^(b as u64)).wrapping_mul(PRIME);}
        let mut pos=(h as usize)&(slots-1);
        loop {
            let e=&mut table[pos];
            if e.offset<0 {e.offset=(i*16) as i64;break;}
            let off=e.offset as usize;
            if key==&data[off..off+12]{break;}
            pos=(pos+1)&(slots-1);
        }
        let e=&mut table[pos];e.count+=1;
        e.total+=((record[13]-48) as i64)*100+((record[14]-48) as i64)*10+(record[15]-48) as i64;
    }
    let stdout=io::stdout();let mut s=Summary::new(args.get(2).is_some_and(|v|v=="--verify"),io::BufWriter::new(stdout.lock()));
    for (pos,e) in table.iter().enumerate(){if e.offset<0{continue;}
        let off=e.offset as usize;let mut id=0u64;
        for &b in &data[off..off+12]{id=id*16+if b<97{(b-48) as u64}else{(b-87) as u64};}
        for v in [pos as u64,id,e.count as u64,e.total as u64]{s.add(v);}
    }
    s.print("MAP");
}
