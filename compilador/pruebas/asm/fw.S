.text
.globl w1
.p2align 5
w1: mov x2,#1
 mov x3,#2
1: str x2,[x1]
 str x3,[x1,#8]
 ldr x2,[x1]
 ldr x3,[x1,#8]
 add x2,x2,#1
 add x3,x3,#1
 subs x0,x0,#1
 b.ne 1b
 ret
.globl w2
.p2align 5
w2: mov x2,#1
 mov x3,#2
1: stp x2,x3,[x1]
 ldr x2,[x1]
 ldr x3,[x1,#8]
 add x2,x2,#1
 add x3,x3,#1
 subs x0,x0,#1
 b.ne 1b
 ret
.globl w3
.p2align 5
w3: mov x2,#1
 mov x3,#2
1: str x2,[x1]
 str x3,[x1,#8]
 ldp x2,x3,[x1]
 add x2,x2,#1
 add x3,x3,#1
 subs x0,x0,#1
 b.ne 1b
 ret
.globl w4
.p2align 5
w4: mov x2,#1
 mov x3,#2
1: stp x2,x3,[x1]
 ldp x2,x3,[x1]
 add x2,x2,#1
 add x3,x3,#1
 subs x0,x0,#1
 b.ne 1b
 ret
.globl w5
.p2align 5
w5: mov x2,#1
 mov x3,#2
1: str x2,[x1]
 str x3,[x1,#8]
 ldr q0,[x1]
 fmov x2,d0
 mov x3,v0.d[1]
 add x2,x2,#1
 add x3,x3,#1
 subs x0,x0,#1
 b.ne 1b
 ret
.globl w6
.p2align 5
w6: mov x2,#1
 mov x3,#2
1: stp x2,x3,[x1]
 ldr q0,[x1]
 fmov x2,d0
 mov x3,v0.d[1]
 add x2,x2,#1
 add x3,x3,#1
 subs x0,x0,#1
 b.ne 1b
 ret
