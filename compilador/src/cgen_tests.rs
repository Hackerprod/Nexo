//! IR escrita a mano: cada instrucción del generador, compilada y ejecutada de verdad.
use crate::ir::*;
use std::process::Command;

#[test]
fn every_instruction_compiles_and_runs() {

 let types=vec![TyDef::Unit,TyDef::Bool,TyDef::Int(IntKind::I64),TyDef::F64,TyDef::String,TyDef::List(2),
  TyDef::Enum{name:"Option<I64>".into(),variants:vec![("None".into(),vec![]),("Some".into(),vec![2])],labels:vec![],close:false},
  TyDef::Gen{func:1,item:2},TyDef::Struct{name:"m.Punto".into(),fields:vec![("x".into(),2),("s".into(),4),("h".into(),9)],close:false},TyDef::List(8),
  TyDef::Closure{func:2,caps:vec![("a".into(),CapMode::Ref,5),("k".into(),CapMode::Own,4)]},TyDef::Int(IntKind::I8),TyDef::Int(IntKind::U64),TyDef::F32];
 let l=|t|Local{ty:t,is_ref:false,name:None}; let r=|t|Local{ty:t,is_ref:true,name:None};
 let p=Place::local; let lo=Opnd::Local; let ci=|v|Opnd::Const(Const::Int(v)); let f=|b,i|Place{base:b,proj:vec![Proj::Field(i)]};
 let mut main=vec![
  Inst::MakeList(0,vec![ci(3),ci(4)]), Inst::Push(p(0),ci(i64::MIN as i128)), Inst::Print(p(0)),
  Inst::Copy(1,p(0)), Inst::Store(Place{base:1,proj:vec![Proj::Index(ci(0))]},ci(9)), Inst::Eq(2,p(0),p(1)), Inst::Print(p(2)), Inst::Cmp(3,p(0),p(1)), Inst::Print(p(3)),
  Inst::Const(4,Const::Str("ho\"la\n¿?".into())), Inst::MakeList(5,vec![]), Inst::MakeStruct(6,vec![ci(1),lo(4),lo(5)]), Inst::Print(p(6)), Inst::Print(f(6,1)),
  Inst::Copy(7,p(6)), Inst::Push(f(6,2),lo(7)), Inst::Print(p(6)), Inst::Hash(8,p(6)), Inst::Print(p(8)),
  Inst::MakeGen(9,vec![Arg::Val(ci(3))]), // 19
  Inst::Next(10,p(9)), Inst::Print(p(10)), Inst::Tag(3,p(10)), Inst::Bin(2,Bin::Eq,lo(3),ci(1),2), Inst::Br(lo(2),20,25),
  Inst::Copy(11,f(6,1)), Inst::MakeClosure(12,vec![Arg::Ref(p(0)),Arg::Val(lo(11))]), Inst::Call(3,2,vec![Arg::Ref(p(12)),Arg::Val(ci(5))]), Inst::Print(p(3)), Inst::Print(p(0)),
  Inst::Drop(p(12)),
 ];
 for v in [1.0,0.1,1e16,1.5e-7,-0.0,5e-324,1.7976931348623157e308,2f64.powi(-44),123456.789,1e15,9007199254740993.0,f64::NAN]{ main.push(Inst::Const(13,Const::Float(v))); main.push(Inst::Print(p(13))); main.push(Inst::Cast(14,lo(13),3)); main.push(Inst::Print(p(14)));}
 main.extend([Inst::Const(4,Const::Str("a".into())),Inst::Concat(11,vec![p(4),p(4),f(6,1)]),Inst::Concat(15,vec![p(11),p(4)]),Inst::Print(p(15)),Inst::Print(p(11)),Inst::Drop(p(15)),Inst::Drop(p(11)),Inst::Drop(p(4)),
  Inst::Drop(p(6)),Inst::Drop(p(9)),Inst::Drop(p(1)), Inst::Const(3,Const::Int(300)),
  Inst::Copy(3,Place{base:0,proj:vec![Proj::Index(ci(2))]}), Inst::Print(p(3)), Inst::Cast(16,lo(3),2), Inst::Print(p(16)), Inst::Bin(16,Bin::Add,lo(16),ci(127),11), Inst::Copy(3,Place{base:0,proj:vec![Proj::Index(lo(3))]}), Inst::Ret(Opnd::Const(Const::Unit))]);
 let n=main.len();
 let fs=vec![
  Func{name:"Main".into(),params:0,ret:0,locals:vec![l(5),l(5),l(1),l(2),l(4),l(9),l(8),l(8),l(12),l(7),l(6),l(4),l(10),l(3),l(13),l(4),l(11)],code:main,locs:(0..n).map(|i|Loc{file:0,start:i as u32,end:0}).collect(),generator:None,task:None},
  Func{name:"Gen".into(),params:1,ret:0,locals:vec![l(2),l(2),l(1)],code:vec![Inst::Const(1,Const::Int(0)),Inst::Bin(2,Bin::Lt,lo(1),lo(0),2),Inst::Br(lo(2),3,6),Inst::Yield(lo(1)),Inst::Bin(1,Bin::Add,lo(1),ci(1),2),Inst::Jump(1),Inst::Ret(Opnd::Const(Const::Unit))],locs:vec![Loc::default();7],generator:Some(2),task:None},
  Func{name:"$c".into(),params:2,ret:2,locals:vec![r(10),l(2),l(2),l(2)],code:vec![Inst::Push(f(0,0),lo(1)),Inst::Len(2,f(0,0)),Inst::Print(f(0,1)),Inst::Bin(3,Bin::Mul,lo(1),lo(2),2),Inst::Ret(lo(3))],locs:vec![Loc::default();5],generator:None,task:None},
 ];
 let prog=Program{types,funcs:fs,main:0,report:0,foreign:vec![],links:vec![],files:vec![("a.n".into(),"x\n".repeat(200))],threads:false,names:vec![],upgrades:vec![]};

 let expected=(include_str!("cgen_tests.out").to_owned(),"fallo: -9223372036854775808 no cabe en I8 en a.n:47:2\n".to_owned(),101);
 assert_eq!(interpreted(&prog),expected);
 assert_eq!(compiled(&prog),expected);
}

/// Salida, errores y código de salida.
type Ran=(String,String,i32);

fn interpreted(p:&Program)->Ran{
 #[derive(Clone,Default)] struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
 impl std::io::Write for Sink{
  fn write(&mut self,b:&[u8])->std::io::Result<usize>{self.0.lock().unwrap().extend_from_slice(b);Ok(b.len())}
  fn flush(&mut self)->std::io::Result<()>{Ok(())}
 }
 let (out,err)=(Sink::default(),Sink::default());
 let mut host=crate::rt::Host::with_streams(Box::new(std::io::empty()),Box::new(out.clone()),Box::new(err.clone()),vec![]);
 let code=crate::interp::run(p,&mut host);
 let text=|s:&Sink|String::from_utf8(s.0.lock().unwrap().clone()).unwrap();
 (text(&out),text(&err),code)
}

fn compiled(p:&Program)->Ran{
 let output=std::env::temp_dir().join(format!("nexo-prueba-{}-{:?}{}",std::process::id(),std::thread::current().id(),std::env::consts::EXE_SUFFIX));
 let options=crate::toolchain::Options{output:output.clone(),extra:std::env::var("NEXO_PRUEBA_ARGS").map_or(vec![],|a|a.split(' ').map(str::to_owned).collect()),..Default::default()};
 crate::toolchain::build(&crate::cgen::generate(p),&options).unwrap();
 let run=Command::new(&output).output().unwrap();
 let _=std::fs::remove_file(&output);
 (String::from_utf8(run.stdout).unwrap(),String::from_utf8(run.stderr).unwrap(),run.status.code().unwrap())
}

/// Programas aleatorios bien formados: aritmética de todos los tipos, conversiones, y
/// valores compuestos que se copian, mueven, comparan y sueltan.
struct Random(u64);
impl Random{
 fn next(&mut self,n:usize)->usize{self.0^=self.0<<13;self.0^=self.0>>7;self.0^=self.0<<17;(self.0>>20) as usize%n}
 fn integer(&mut self,k:IntKind)->i128{
  let (lo,hi)=k.range();
  match self.next(6){0=>lo,1=>hi,2=>lo+self.next(3) as i128,3=>hi-self.next(3) as i128,_=>(self.next(41) as i128-20).clamp(lo,hi)}
 }
}
const INTS:[IntKind;8]=[IntKind::I8,IntKind::I16,IntKind::I32,IntKind::I64,IntKind::U8,IntKind::U16,IntKind::U32,IntKind::U64];

fn random_program(seed:u64)->Program{
 let mut r=Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)|1);
 // 0..8 enteros, 8 F32, 9 F64, 10 Bool, 11 Unit, 12 String, 13.. compuestos
 let mut types:Vec<TyDef>=INTS.iter().map(|k|TyDef::Int(*k)).collect();
 types.extend([TyDef::F32,TyDef::F64,TyDef::Bool,TyDef::Unit,TyDef::String]);
 for i in 0..8u32{
  let mut pick=||r.next(types.len()) as T;
  let (a,b,c)=(pick(),pick(),pick());
  types.push(match i%4{
   0=>TyDef::List(a),
   3=>TyDef::Array(b,u64::from(i/4)*2+1),
   1=>TyDef::Struct{name:format!("m.S{i}<x>"),fields:vec![("a".into(),a),("b".into(),b)],close:false},
   _=>TyDef::Enum{name:format!("E{i}"),variants:vec![("Nada".into(),vec![]),("Uno".into(),vec![a]),("Dos".into(),vec![b,c])],labels:vec![],close:false},
  });
 }
 let mut g=Builder{r,types,locals:vec![],code:vec![]};
 // List duplicado = mismo tipo con otro índice: no rompe nada, cada uno tiene su struct.
 let made=g.types.len();
 for _ in 0..10{
  let t=g.r.next(made) as T;
  let a=g.make(t,0);
  g.code.push(Inst::Print(Place::local(a)));
  let b=if g.r.next(2)==0{g.make(t,0)}else{let b=g.local(t);g.code.push(Inst::Copy(b,Place::local(a)));b};
  let x=g.local(10);g.code.push(Inst::Eq(x,Place::local(a),Place::local(b)));g.code.push(Inst::Print(Place::local(x)));
  let x=g.local(3);g.code.push(Inst::Cmp(x,Place::local(a),Place::local(b)));g.code.push(Inst::Print(Place::local(x)));
  let x=g.local(7);g.code.push(Inst::Hash(x,Place::local(a)));g.code.push(Inst::Print(Place::local(x)));
  if t<10{
   let op=[Bin::Add,Bin::Sub,Bin::Mul,Bin::Div,Bin::Rem,Bin::Lt,Bin::Le,Bin::Gt,Bin::Ge,Bin::Eq,Bin::Ne,Bin::WrapAdd,Bin::WrapSub,Bin::WrapMul,Bin::OverAdd,Bin::OverSub,Bin::OverMul][g.r.next(if t<8{17}else{11})];
   let compare=matches!(op,Bin::Lt|Bin::Le|Bin::Gt|Bin::Ge|Bin::Eq|Bin::Ne|Bin::OverAdd|Bin::OverSub|Bin::OverMul);
   let x=g.local(if compare{10}else{t});
   let right=if t<8&&g.r.next(3)==0{Opnd::Const(Const::Int(g.r.integer(INTS[t as usize])))}else{Opnd::Local(b)};
   g.code.push(Inst::Bin(x,op,Opnd::Local(a),right,t));g.code.push(Inst::Print(Place::local(x)));
   if g.r.next(4)==0{let x=g.local(t);g.code.push(Inst::Un(x,Un::Neg,Opnd::Local(a),t));g.code.push(Inst::Print(Place::local(x)));}
   if g.r.next(3)==0{let to=g.r.next(10) as T;let x=g.local(to);g.code.push(Inst::Cast(x,Opnd::Local(a),t));g.code.push(Inst::Print(Place::local(x)));}
  }
  if let TyDef::List(e)=g.types[t as usize].clone(){
   let v=g.make(e,1);g.code.push(Inst::Push(Place::local(a),Opnd::Local(v)));
   let i=g.local(3);g.code.push(Inst::Const(i,Const::Int(if g.r.next(8)==0{g.r.next(9) as i128-4}else{0})));
   let at=Place{base:a,proj:vec![Proj::Index(Opnd::Local(i))]};
   let v=g.make(e,1);g.code.push(Inst::Drop(at.clone()));g.code.push(Inst::Store(at.clone(),Opnd::Local(v)));
   g.code.push(Inst::Print(at));g.code.push(Inst::Print(Place::local(a)));
  }
  // Una vista de lo mismo, entera o sin el primero, se lee igual en los dos.
  if let TyDef::List(e)|TyDef::Array(e,_)=g.types[t as usize].clone(){
   g.types.push(TyDef::Slice(e));let st=g.types.len() as T-1;
   let n=g.local(3);g.code.push(Inst::Len(n,Place::local(a)));
   let s=g.local(st);g.code.push(Inst::Slice(s,Place::local(a),Opnd::Const(Const::Int(0)),Opnd::Local(n)));
   for i in [Inst::Print(Place::local(s))]{g.code.push(i);}
   let h=g.local(7);g.code.push(Inst::Hash(h,Place::local(s)));g.code.push(Inst::Print(Place::local(h)));
   if let TyDef::Array(_,k)=g.types[t as usize]{let u=g.local(st);g.code.push(Inst::Slice(u,Place::local(s),Opnd::Const(Const::Int(1)),Opnd::Const(Const::Int(i128::from(k)-1))));g.code.push(Inst::Print(Place::local(u)));let x=g.local(3);g.code.push(Inst::Cmp(x,Place::local(s),Place::local(u)));g.code.push(Inst::Print(Place::local(x)));}
  }
  let text=g.local(12);g.code.push(Inst::Format(text,Place::local(b)));
  let joined=g.local(12);g.code.push(Inst::Concat(joined,vec![Place::local(text),Place::local(text)]));
  let longer=g.local(12);g.code.push(Inst::Concat(longer,vec![Place::local(joined),Place::local(text)]));
  g.code.push(Inst::Print(Place::local(longer)));g.code.push(Inst::Print(Place::local(joined)));
  for l in [longer,text,joined,a,b]{g.code.push(Inst::Drop(Place::local(l)));}
 }
 g.code.push(Inst::Ret(Opnd::Const(Const::Unit)));
 let n=g.code.len() as u32;
 let main=Func{name:"Main".into(),params:0,ret:11,locals:g.locals,code:g.code,locs:(0..n).map(|i|Loc{file:0,start:i*2,end:0}).collect(),generator:None,task:None};
 Program{types:g.types,funcs:vec![main],main:0,report:0,foreign:vec![],links:vec![],files:vec![("r.n".into(),"x\n".repeat(n as usize))],threads:false,names:vec![],upgrades:vec![]}
}
struct Builder{r:Random,types:Vec<TyDef>,locals:Vec<Local>,code:Vec<Inst>}
impl Builder{
 fn local(&mut self,t:T)->L{self.locals.push(Local{ty:t,is_ref:false,name:None});self.locals.len() as L-1}
 fn make(&mut self,t:T,depth:u32)->L{
  let parts=|g:&mut Self,list:&[T]|list.iter().map(|t|Opnd::Local(g.make(*t,depth+1))).collect::<Vec<_>>();
  let ins:Box<dyn FnOnce(L)->Inst>=match self.types[t as usize].clone(){
   TyDef::Int(k)=>{let v=self.r.integer(k);Box::new(move|l|Inst::Const(l,Const::Int(v)))}
   TyDef::F32|TyDef::F64=>{let v=[0.0,-0.0,1.5,-2.25,0.1,1e16,3e9,1e-7,f64::NAN,f64::INFINITY,255.9,-128.5,1e300,18446744073709549568.0][self.r.next(14)];Box::new(move|l|Inst::Const(l,Const::Float(v)))}
   TyDef::Bool=>{let v=self.r.next(2)==0;Box::new(move|l|Inst::Const(l,Const::Bool(v)))}
   TyDef::Unit=>Box::new(|l|Inst::Const(l,Const::Unit)),
   TyDef::String=>{let v=["","a","ñandú","b\"\\\n","??/ trigrafo"][self.r.next(5)].to_owned();Box::new(move|l|Inst::Const(l,Const::Str(v)))}
   TyDef::List(e)=>{let n=if depth>2{0}else{self.r.next(4)};let v=parts(self,&vec![e;n]);Box::new(move|l|Inst::MakeList(l,v))}
   TyDef::Array(e,n)=>{let v=parts(self,&vec![e;n as usize]);Box::new(move|l|Inst::MakeStruct(l,v))}
   TyDef::Struct{fields,..}=>{let v=parts(self,&fields.iter().map(|f|f.1).collect::<Vec<_>>());Box::new(move|l|Inst::MakeStruct(l,v))}
   TyDef::Enum{variants,..}=>{let i=self.r.next(3);let v=parts(self,&variants[i].1);Box::new(move|l|Inst::MakeEnum(l,i as u32,v))}
   _=>unreachable!(),
  };
  let l=self.local(t);self.code.push(ins(l));l
 }
}

/// NEXO_ALEATORIOS=desde,cuantos prueba más.
#[test]
fn random_programs_match(){
 let range=std::env::var("NEXO_ALEATORIOS").ok().and_then(|v|{let (a,b)=v.split_once(',')?;Some((a.parse().ok()?,b.parse().ok()?))}).unwrap_or((1u64,16u64));
 let faults=std::sync::atomic::AtomicU32::new(0);
 let next=std::sync::atomic::AtomicU64::new(range.0);
 std::thread::scope(|s|{for _ in 0..4{s.spawn(||loop{
  let seed=next.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
  if seed>=range.0+range.1{break}
  let p=random_program(seed);
  let (a,b)=(interpreted(&p),compiled(&p));
  if a.2==101{faults.fetch_add(1,std::sync::atomic::Ordering::Relaxed);}
  assert!(a==b,"semilla {seed}:\n{}",a.0.lines().zip(b.0.lines()).enumerate().find(|(_,(a,b))|a!=b).map_or_else(||format!("{:?} {:?}",a.1,b.1),|(i,(a,b))|format!("línea {i}\n  {a}\n  {b}")));
 });}});
 eprintln!("{} programas, {} terminan en fallo",range.1,faults.into_inner());
}
