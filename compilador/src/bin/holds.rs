use nexo::*;
use std::collections::HashMap;
// uso: holds std | holds archivo.n…  (escribe lo que cumple hoy; en la biblioteca, con las reglas de abajo)
const KEEP: &[(&str,&str)] = &[("arena","Of Relink Has Len IsEmpty"),("core","*"),("math","*"),("memory","Free Pop"),("parse","I64 F64"),("json","IsNull AsBool AsInt AsFloat"),
 ("prelude","TryAdd IsSome IsNone IsOk IsErr ByteLen ScalarLen IsEmpty StartsWith EndsWith Contains IndexOf LastIndexOf Len Pop Reverse RemoveAt"),("random","*"),
 ("persistent","Len IsEmpty CanUndo CanRedo"),("table","Len IsEmpty Pop Set"),("time","*"),("http","Name IsOk Get"),("log","Enabled"),("console","*")];
fn rule(m:&str,n:&str,h:&str)->String{
  let mut w:Vec<&str>=h.split(", ").collect();
  if !KEEP.iter().any(|k|k.0==m&&(k.1=="*"||k.1.split(' ').any(|x|x==n))) { w.retain(|x|*x!="no_alloc"); }
  if m=="console" { w.retain(|x|*x!="no_block"); }
  if (m=="http"&&(n=="Serve"||n=="ServeOne"))||(m=="task"&&n=="Run") { w.clear(); }
  if w.is_empty(){"unrestricted".into()}else{w.join(", ")}
}
fn asy(h:&str,m:&str,n:&str)->String{ let small=m=="task"&&(n=="Sleep"||n=="Yield");
  format!(" with {{ create(no_block, no_suspend, no_io), resume({h}), cancel({}), drop({}) }}", if small{"no_alloc, no_block, no_io"}else{"unrestricted"}, if small {"no_alloc, no_block, no_suspend, no_io"} else {"no_suspend"}) }
fn main(){ std::thread::Builder::new().stack_size(1<<28).spawn(||{
 let args:Vec<String>=std::env::args().skip(1).collect();
 let std_=args[0]=="std";
 let mut jobs:Vec<(std::path::PathBuf,String,HashMap<u32,String>,String)>=vec![];
 if std_ {
  let mut c=check::Checker::library(); c.threads=true; c.finish(check::Want::Check).unwrap();
  for e in &c.errors { eprintln!("{} {}",e.code,e.msg); }
  let k=own::kept(&mut c);
  for (i,m) in c.modules.iter().enumerate() { let (n,t)=&c.files[m.file as usize]; if !n.starts_with("std/"){continue}
   let name=n.trim_start_matches("std/").trim_end_matches(".n").to_string();
   jobs.push((n.into(),t.clone(),k.iter().filter(|x|x.0.0==i).map(|x|(x.0.1,x.1.clone())).collect(),name)); }
 } else { for a in &args { let src=std::fs::read_to_string(a).unwrap();
  let mut c=check::Checker::new(); 
  if let Err(e)=c.run(a,&src,check::Want::Check) { eprintln!("{a}: {}",e.msg); let x=contracts::add(0,&src); if let Ok(x)=x { if !x.gaps.is_empty() && !src.contains("super.") { std::fs::write(a,x.text).unwrap(); println!("{a}: a secas"); } } continue }
  if !c.errors.is_empty() { eprintln!("{a}: {}",c.errors[0].msg); if let Ok(x)=contracts::add(0,&src) { if !x.gaps.is_empty() { std::fs::write(a,x.text).unwrap(); println!("{a}: a secas"); } } continue }
  let k=own::kept(&mut c);
  for (i,m) in c.modules.iter().enumerate() { let (n,t)=&c.files[m.file as usize]; if n.starts_with("std/"){continue}
   jobs.push((n.into(),t.clone(),k.iter().filter(|x|x.0.0==i).map(|x|(x.0.1,x.1.clone())).collect(),String::new())); } } }
 for (path,text,kept,name) in jobs {
  let (_,bad,gaps)=parse::parse_all(0,lex::lex(0,&text).unwrap()); assert!(bad.is_empty());
  if gaps.is_empty(){continue}
  let mut e=contracts::Edits::new();
  for g in &gaps { let h=kept.get(&g.span.start).cloned();
   let mut ed=g.edits.clone();
   match (&g.kind,h) { (parse::Lack::Fn(n),Some(h)) => ed[0].2=format!(" with {}", if std_{rule(&name,n,&h)}else{h}),
     (parse::Lack::Async(n),Some(h)) if ed.len()==1 && ed[0].0==ed[0].1 => ed[0].2= if std_ {asy(&h,&name,n)} else {format!(" with {{ create(no_block, no_suspend, no_io), resume({h}), cancel(unrestricted), drop(no_suspend) }}")},
     _=>{} }
   for (a,b,t) in ed { contracts::put(&mut e,a,b,&t); } }
  let bom=std::fs::read(&path).unwrap().starts_with(b"\xEF\xBB\xBF");
  std::fs::write(&path,format!("{}{}",if bom{"\u{feff}"}else{""},contracts::apply(&text,e.iter().map(|(k,v)|(*k,v))))).unwrap();
  println!("{}: {}",path.display(),gaps.len());
 }
}).unwrap().join().unwrap(); }
