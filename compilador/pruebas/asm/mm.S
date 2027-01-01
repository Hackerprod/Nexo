.text
.global escalar
.p2align 6
escalar: fmov d4,xzr
 mov x3,#0
 .p2align 5
1: ldr d2,[x0,x3,lsl #3]
 ldr d3,[x1,x3,lsl #3]
 fmul d2,d2,d3
 fadd d4,d4,d2
 adds x3,x3,#1
 cmp x3,x2
 b.lt 1b
 fmov d0,d4
 ret
.global punteros
.p2align 6
punteros: fmov d4,xzr
 .p2align 5
1: ldr d2,[x0],#8
 ldr d3,[x1],#8
 fmul d2,d2,d3
 fadd d4,d4,d2
 subs x2,x2,#1
 b.ne 1b
 fmov d0,d4
 ret
.global x2
.p2align 6
x2: fmov d4,xzr
 mov x3,#0
 add x4,x0,#8
 add x5,x1,#8
 .p2align 5
1: ldr d2,[x0,x3,lsl #3]
 ldr d3,[x1,x3,lsl #3]
 fmul d2,d2,d3
 fadd d4,d4,d2
 ldr d2,[x4,x3,lsl #3]
 ldr d3,[x5,x3,lsl #3]
 fmul d2,d2,d3
 fadd d4,d4,d2
 add x3,x3,#2
 cmp x3,x2
 b.lt 1b
 fmov d0,d4
 ret
.global v2
.p2align 6
v2: fmov d4,xzr
 mov x3,#0
 mov x4,x0
 mov x5,x1
 .p2align 5
1: ldr q2,[x4],#16
 ldr q3,[x5],#16
 fmul v2.2d,v2.2d,v3.2d
 fadd d4,d4,d2
 mov d2,v2.d[1]
 fadd d4,d4,d2
 add x3,x3,#2
 cmp x3,x2
 b.lt 1b
 fmov d0,d4
 ret
.global fusion
.p2align 6
fusion: fmov d4,xzr
 mov x3,#0
 .p2align 5
1: ldr d2,[x0,x3,lsl #3]
 ldr d3,[x1,x3,lsl #3]
 fmadd d4,d2,d3,d4
 adds x3,x3,#1
 cmp x3,x2
 b.lt 1b
 fmov d0,d4
 ret
