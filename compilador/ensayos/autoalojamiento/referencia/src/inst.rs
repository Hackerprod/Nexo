// Escrito por ir/gen_ir.py.
use crate::irtext::*;
use nexo::ir::*;
pub fn inst(o: &mut String, i: &Inst) {
    match i {
        Inst::Const(a0, a1) => { o.push_str("Const"); num(o,*a0 as i64); konst(o,a1); }
        Inst::Copy(a0, a1) => { o.push_str("Copy"); num(o,*a0 as i64); place(o,a1); }
        Inst::Take(a0, a1) => { o.push_str("Take"); num(o,*a0 as i64); place(o,a1); }
        Inst::Store(a0, a1) => { o.push_str("Store"); place(o,a0); opnd(o,a1); }
        Inst::Ref(a0, a1) => { o.push_str("Ref"); num(o,*a0 as i64); place(o,a1); }
        Inst::Peek(a0, a1) => { o.push_str("Peek"); num(o,*a0 as i64); place(o,a1); }
        Inst::Slice(a0, a1, a2, a3) => { o.push_str("Slice"); num(o,*a0 as i64); place(o,a1); opnd(o,a2); opnd(o,a3); }
        Inst::Gather(a0, a1) => { o.push_str("Gather"); num(o,*a0 as i64); many(o,a1,place); }
        Inst::Wrap(a0, a1, a2) => { o.push_str("Wrap"); num(o,*a0 as i64); num(o,*a1 as i64); place(o,a2); }
        Inst::Scatter(a0, a1) => { o.push_str("Scatter"); many(o,a0,place); num(o,*a1 as i64); }
        Inst::Drop(a0) => { o.push_str("Drop"); place(o,a0); }
        Inst::Bin(a0, a1, a2, a3, a4) => { o.push_str("Bin"); num(o,*a0 as i64); num(o,*a1 as i64); opnd(o,a2); opnd(o,a3); num(o,*a4 as i64); }
        Inst::Un(a0, a1, a2, a3) => { o.push_str("Un"); num(o,*a0 as i64); num(o,(*a1==Un::Not) as i64); opnd(o,a2); num(o,*a3 as i64); }
        Inst::Cast(a0, a1, a2) => { o.push_str("Cast"); num(o,*a0 as i64); opnd(o,a1); num(o,*a2 as i64); }
        Inst::Trunc(a0, a1, a2) => { o.push_str("Trunc"); num(o,*a0 as i64); opnd(o,a1); num(o,*a2 as i64); }
        Inst::Eq(a0, a1, a2) => { o.push_str("Eq"); num(o,*a0 as i64); place(o,a1); place(o,a2); }
        Inst::Cmp(a0, a1, a2) => { o.push_str("Cmp"); num(o,*a0 as i64); place(o,a1); place(o,a2); }
        Inst::Hash(a0, a1) => { o.push_str("Hash"); num(o,*a0 as i64); place(o,a1); }
        Inst::Format(a0, a1) => { o.push_str("Format"); num(o,*a0 as i64); place(o,a1); }
        Inst::Concat(a0, a1) => { o.push_str("Concat"); num(o,*a0 as i64); many(o,a1,place); }
        Inst::MakeStruct(a0, a1) => { o.push_str("MakeStruct"); num(o,*a0 as i64); many(o,a1,opnd); }
        Inst::MakeEnum(a0, a1, a2) => { o.push_str("MakeEnum"); num(o,*a0 as i64); num(o,*a1 as i64); many(o,a2,opnd); }
        Inst::MakeList(a0, a1) => { o.push_str("MakeList"); num(o,*a0 as i64); many(o,a1,opnd); }
        Inst::MakeClosure(a0, a1) => { o.push_str("MakeClosure"); num(o,*a0 as i64); many(o,a1,arg); }
        Inst::MakeGen(a0, a1) => { o.push_str("MakeGen"); num(o,*a0 as i64); many(o,a1,arg); }
        Inst::MakeFuture(a0, a1, a2, a3) => { o.push_str("MakeFuture"); num(o,*a0 as i64); num(o,*a1 as i64); many(o,a2,arg); num(o,a3.map_or(-1,|x| x as i64)); }
        Inst::Poll(a0, a1) => { o.push_str("Poll"); num(o,*a0 as i64); place(o,a1); }
        Inst::Finish(a0, a1) => { o.push_str("Finish"); num(o,*a0 as i64); place(o,a1); }
        Inst::Keep(a0, a1) => { o.push_str("Keep"); opnd(o,a0); opnd(o,a1); }
        Inst::Fetch(a0, a1) => { o.push_str("Fetch"); num(o,*a0 as i64); opnd(o,a1); }
        Inst::Runs(a0, a1, a2) => { o.push_str("Runs"); num(o,a0.map_or(-1,|x| x as i64)); num(o,*a1 as i64); num(o,*a2 as i64); }
        Inst::Lock(a0, a1) => { o.push_str("Lock"); num(o,*a0 as i64); place(o,a1); }
        Inst::Last(a0, a1) => { o.push_str("Last"); num(o,*a0 as i64); place(o,a1); }
        Inst::Live(a0, a1) => { o.push_str("Live"); num(o,*a0 as i64); place(o,a1); }
        Inst::Tag(a0, a1) => { o.push_str("Tag"); num(o,*a0 as i64); place(o,a1); }
        Inst::Call(a0, a1, a2) => { o.push_str("Call"); num(o,*a0 as i64); num(o,*a1 as i64); many(o,a2,arg); }
        Inst::Static(a0, a1) => { o.push_str("Static"); num(o,*a0 as i64); num(o,*a1 as i64); }
        Inst::CallExt(a0, a1, a2) => { o.push_str("CallExt"); num(o,*a0 as i64); text(o,a1); many(o,a2,arg); }
        Inst::CallC(a0, a1, a2) => { o.push_str("CallC"); num(o,*a0 as i64); num(o,*a1 as i64); many(o,a2,arg); }
        Inst::Next(a0, a1) => { o.push_str("Next"); num(o,*a0 as i64); place(o,a1); }
        Inst::Len(a0, a1) => { o.push_str("Len"); num(o,*a0 as i64); place(o,a1); }
        Inst::Push(a0, a1) => { o.push_str("Push"); place(o,a0); opnd(o,a1); }
        Inst::Extend(a0, a1) => { o.push_str("Extend"); place(o,a0); place(o,a1); }
        Inst::OpenRegion(a0, a1) => { o.push_str("OpenRegion"); num(o,*a0 as i64); opnd(o,a1); }
        Inst::MakeRegional(a0, a1) => { o.push_str("MakeRegional"); num(o,*a0 as i64); place(o,a1); }
        Inst::Room(a0, a1, a2) => { o.push_str("Room"); num(o,*a0 as i64); place(o,a1); opnd(o,a2); }
        Inst::Raw(a0, a1, a2, a3) => { o.push_str("Raw"); num(o,*a0 as i64); text(o,&format!("{:?}",a1)); match a2 { Some(p) => { num(o,1); place(o,p); } None => num(o,0) }; many(o,a3,opnd); }
        Inst::Unique(a0) => { o.push_str("Unique"); place(o,a0); }
        Inst::Alone(a0, a1) => { o.push_str("Alone"); num(o,*a0 as i64); place(o,a1); }
        Inst::Left(a0, a1) => { o.push_str("Left"); num(o,*a0 as i64); place(o,a1); }
        Inst::Pop(a0, a1) => { o.push_str("Pop"); num(o,*a0 as i64); place(o,a1); }
        Inst::Print(a0) => { o.push_str("Print"); place(o,a0); }
        Inst::Jump(a0) => { o.push_str("Jump"); num(o,*a0 as i64); }
        Inst::Br(a0, a1, a2) => { o.push_str("Br"); opnd(o,a0); num(o,*a1 as i64); num(o,*a2 as i64); }
        Inst::Ret(a0) => { o.push_str("Ret"); opnd(o,a0); }
        Inst::Yield(a0) => { o.push_str("Yield"); opnd(o,a0); }
        Inst::Fault(a0) => { o.push_str("Fault"); opnd(o,a0); }
    }
}
