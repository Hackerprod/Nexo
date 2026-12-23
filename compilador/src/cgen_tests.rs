//! IR escrita a mano: cada instrucción del generador, compilada y ejecutada de verdad.
use crate::ir::*;
use std::{cell::RefCell,process::Command,rc::Rc};

#[test]
fn every_instruction_compiles_and_runs() {

 let types=vec![TyDef::Unit,TyDef::Bool,TyDef::Int(IntKind::I64),TyDef::F64,TyDef::String,TyDef::Array(2),
  TyDef::Enum{name:"Option<I64>".into(),variants:vec![("None".into(),vec![]),("Some".into(),vec![2])]},
  TyDef::Gen{func:1,item:2},TyDef::Struct{name:"m.Punto".into(),fields:vec![("x".into(),2),("s".into(),4),("h".into(),9)]},TyDef::Array(8),
  TyDef::Closure{func:2,caps:vec![("a".into(),CapMode::Ref,5),("k".into(),CapMode::Own,4)]},TyDef::Int(IntKind::I8),TyDef::Int(IntKind::U64),TyDef::F32];
 let l=|t|Local{ty:t,is_ref:false,name:None}; let r=|t|Local{ty:t,is_ref:true,name:None};
 let p=Place::local; let lo=Opnd::Local; let ci=|v|Opnd::Const(Const::Int(v)); let f=|b,i|Place{base:b,proj:vec![Proj::Field(i)]};
 let mut main=vec![
  Inst::MakeArray(0,vec![ci(3),ci(4)]), Inst::Push(p(0),ci(i64::MIN as i128)), Inst::Print(p(0)),
  Inst::Copy(1,p(0)), Inst::Store(Place{base:1,proj:vec![Proj::Index(ci(0))]},ci(9)), Inst::Eq(2,p(0),p(1)), Inst::Print(p(2)), Inst::Cmp(3,p(0),p(1)), Inst::Print(p(3)),
  Inst::Const(4,Const::Str("ho\"la\n¿?".into())), Inst::MakeArray(5,vec![]), Inst::MakeStruct(6,vec![ci(1),lo(4),lo(5)]), Inst::Print(p(6)), Inst::Print(f(6,1)),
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
  Func{name:"Main".into(),params:0,ret:0,locals:vec![l(5),l(5),l(1),l(2),l(4),l(9),l(8),l(8),l(12),l(7),l(6),l(4),l(10),l(3),l(13),l(4),l(11)],code:main,locs:(0..n).map(|i|Loc{file:0,start:i as u32,end:0}).collect(),generator:None},
  Func{name:"Gen".into(),params:1,ret:0,locals:vec![l(2),l(2),l(1)],code:vec![Inst::Const(1,Const::Int(0)),Inst::Bin(2,Bin::Lt,lo(1),lo(0),2),Inst::Br(lo(2),3,6),Inst::Yield(lo(1)),Inst::Bin(1,Bin::Add,lo(1),ci(1),2),Inst::Jump(1),Inst::Ret(Opnd::Const(Const::Unit))],locs:vec![Loc::default();7],generator:Some(2)},
  Func{name:"$c".into(),params:2,ret:2,locals:vec![r(10),l(2),l(2),l(2)],code:vec![Inst::Push(f(0,0),lo(1)),Inst::Len(2,f(0,0)),Inst::Print(f(0,1)),Inst::Bin(3,Bin::Mul,lo(1),lo(2),2),Inst::Ret(lo(3))],locs:vec![Loc::default();5],generator:None},
 ];
 let prog=Program{types,funcs:fs,main:0,files:vec![("a.n".into(),"x\n".repeat(200))]};

 let expected=(include_str!("cgen_tests.out").to_owned(),"fallo: -9223372036854775808 no cabe en I8 en a.n:47:2\n".to_owned(),101);
 assert_eq!(interpreted(&prog),expected);
 assert_eq!(compiled(&prog),expected);
}

/// Salida, errores y código de salida.
type Ran=(String,String,i32);

fn interpreted(p:&Program)->Ran{
 #[derive(Clone,Default)] struct Sink(Rc<RefCell<Vec<u8>>>);
 impl std::io::Write for Sink{
  fn write(&mut self,b:&[u8])->std::io::Result<usize>{self.0.borrow_mut().extend_from_slice(b);Ok(b.len())}
  fn flush(&mut self)->std::io::Result<()>{Ok(())}
 }
 let (out,err)=(Sink::default(),Sink::default());
 let mut host=crate::rt::Host::with_streams(Box::new(std::io::empty()),Box::new(out.clone()),Box::new(err.clone()),vec![]);
 let code=crate::interp::run(p,&mut host);
 let text=|s:&Sink|String::from_utf8(s.0.borrow().clone()).unwrap();
 (text(&out),text(&err),code)
}

fn compiled(p:&Program)->Ran{
 let output=std::env::temp_dir().join(format!("nexo-prueba-{}{}",std::process::id(),std::env::consts::EXE_SUFFIX));
 let options=crate::toolchain::Options{output:output.clone(),..Default::default()};
 crate::toolchain::build(&crate::cgen::generate(p),&options).unwrap();
 let run=Command::new(&output).output().unwrap();
 let _=std::fs::remove_file(&output);
 (String::from_utf8(run.stdout).unwrap(),String::from_utf8(run.stderr).unwrap(),run.status.code().unwrap())
}
