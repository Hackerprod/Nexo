#[path="../shared.rs"] mod shared;
use shared::*;
fn main(){
    let args:Vec<_>=std::env::args().collect();
    let a=std::fs::read(&args[1]).unwrap();let p=std::fs::read(&args[2]).unwrap();assert!(!p.is_empty());
    let mut pre=vec![0usize;p.len()];let mut j=0;
    for i in 1..p.len(){
        while j!=0&&p[i]!=p[j]{j=pre[j-1];}
        if p[i]==p[j]{j+=1;}
        pre[i]=j;
    }
    let mut stats=Stats::new(args.get(3).is_some_and(|s|s=="--verify"));j=0;
    for (i,&v) in a.iter().enumerate(){
        while j!=0&&v!=p[j]{j=pre[j-1];}
        if v==p[j]{j+=1;}
        if j==p.len(){stats.add((i+1-j)as u64);j=pre[j-1];}
    }
    stats.print(6);
}
