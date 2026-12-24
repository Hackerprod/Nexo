// Como envios_vistas.rs, pero cada guía se copia a un texto propio, como hace ejemplos/validacion/envios.
use std::{env,fs,collections::HashMap,io::{self,Write}};
#[derive(Default)] struct G {n:i64, delivered:i64, grams:i64, cents:i64,max:i64}
fn number(s:&str)->Option<i64>{let s=s.trim_matches(' ');let (neg,s)=match s.strip_prefix('-'){Some(s)=>(true,s),None=>(false,s)};if s.is_empty()||s.len()>18{return None}let mut n=0;for b in s.bytes(){if !b.is_ascii_digit(){return None}n=n*10+(b-b'0') as i64;}Some(if neg{-n}else{n})}
fn esc(s:&str)->String{let mut r=String::new();for c in s.chars(){match c{'\\'=>r.push_str("\\\\"),'"'=>r.push_str("\\\""),'\t'=>r.push_str("\\t"),'\r'=>r.push_str("\\r"),'\n'=>r.push_str("\\n"),_=>r.push(c)}}r}
fn main()->io::Result<()>{
 let path=env::args().nth(1).expect("path");let data=fs::read_to_string(path)?;
 let countries=["AR","BR","CL","CO","CU","DO","EC","GT","HN","MX","PE","VE"];
 let mut seen:HashMap<String,usize>=HashMap::new();let mut groups:HashMap<String,G>=HashMap::new();let mut rejects=Vec::new();let mut lines=0;
 for raw in data.split_terminator('\n'){lines+=1;let line=raw.strip_suffix('\r').unwrap_or(raw);if line.is_empty()||line.starts_with('#'){continue}if line.len()>4096{rejects.push((lines,"la línea es demasiado larga".into()));continue}
  let mut parts=["";5];let mut count=0;for p in line.split(';'){if count<5{parts[count]=p}count+=1}
  if count!=5{rejects.push((lines,format!("tiene {count} campos y son 5")));continue}
  let id=parts[0].trim().to_string();if id.is_empty(){rejects.push((lines,"no tiene guía".into()));continue}
  let country=parts[1].trim().to_ascii_uppercase();if !countries.contains(&country.as_str()){rejects.push((lines,format!("no enviamos a `{country}`")));continue}
  let mut nums=[0,0];let mut why=None;
  for j in 0..2{let p=parts[2+j];match number(p){None=>{why=Some(format!("`{}` no es un número entero",p.trim()));break},Some(n)=>{if n<0||n>if j==0{70000}else{100000000}{why=Some(format!("{} está fuera de lo que se admite",p.trim()));break}nums[j]=n}}}
  if let Some(w)=why{rejects.push((lines,w));continue}
  if let Some(&previous)=seen.get(&id){rejects.push((lines,format!("su guía ya salió {} líneas antes",lines-previous)));continue}seen.insert(id,lines);
  let g=groups.entry(country).or_default();g.n+=1;g.delivered+=parts[4].trim().eq_ignore_ascii_case("si") as i64;g.grams+=nums[0];g.cents+=nums[1];g.max=g.max.max(nums[0]);
 }
 let mut rows:Vec<_>=groups.into_iter().collect();rows.sort_by(|a,b|b.1.cents.cmp(&a.1.cents).then_with(||a.0.cmp(&b.0)));
 let mut out=io::BufWriter::new(io::stdout().lock());write!(out,"{{\"leidas\":{},\"grupos\":[",lines)?;
 for (i,(country,g)) in rows.iter().enumerate(){if i>0{write!(out,",")?}write!(out,"{{\"pais\":\"{}\",\"envios\":{},\"entregados\":{},\"gramos\":{},\"centimos\":{},\"masPesado\":{}}}",country,g.n,g.delivered,g.grams,g.cents,g.max)?}
 write!(out,"],\"rechazos\":[")?;for(i,(line,why))in rejects.iter().enumerate(){if i>0{write!(out,",")?}write!(out,"{{\"linea\":{},\"motivo\":\"{}\"}}",line,esc(why))?}writeln!(out,"]}}")?;out.flush()
}
