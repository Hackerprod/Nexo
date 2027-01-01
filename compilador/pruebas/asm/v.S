.text
.global propio
.p2align 6
propio:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp x23,x1
  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
  cmp x0,x10
  csel x5,x0,x10,lt
  cmp x4,x5
  csel x5,x4,x5,lt
  str w5,[x20,x11,lsl #2]
  adds x11,x11,#1
  cmp x11,x19
  b.lt 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global cinc
.p2align 6
cinc:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp x23,x1
  cinc w4,w4,ne
  cbz w4,9f
  cmp x0,x10
  csel x5,x0,x10,lt
  cmp x4,x5
  csel x5,x4,x5,lt
  str w5,[x20,x11,lsl #2]
  adds x11,x11,#1
  cmp x11,x19
  b.lt 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global csel32
.p2align 6
csel32:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp x23,x1
  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
  cmp w0,w10
  csel w5,w0,w10,lo
  cmp w4,w5
  csel w5,w4,w5,lo
  str w5,[x20,x11,lsl #2]
  adds x11,x11,#1
  cmp x11,x19
  b.lt 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global cuenta_atras
.p2align 6
cuenta_atras:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  sub x12,x19,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp x23,x1
  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
  cmp x0,x10
  csel x5,x0,x10,lt
  cmp x4,x5
  csel x5,x4,x5,lt
  str w5,[x20,x11,lsl #2]
  add x11,x11,#1
  subs x12,x12,#1
  b.ne 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global cmp32
.p2align 6
cmp32:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp x23,x1
  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
  cmp w0,w10
  csel x5,x0,x10,lo
  cmp w4,w5
  csel x5,x4,x5,lo
  str w5,[x20,x11,lsl #2]
  adds x11,x11,#1
  cmp x11,x19
  b.lt 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global csel32_solo
.p2align 6
csel32_solo:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp x23,x1
  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
  cmp x0,x10
  csel w5,w0,w10,lt
  cmp x4,x5
  csel w5,w4,w5,lt
  str w5,[x20,x11,lsl #2]
  adds x11,x11,#1
  cmp x11,x19
  b.lt 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global c32_seq32
.p2align 6
c32_seq32:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp w23,w1
  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
  cmp w0,w10
  csel w5,w0,w10,lo
  cmp w4,w5
  csel w5,w4,w5,lo
  str w5,[x20,x11,lsl #2]
  adds x11,x11,#1
  cmp x11,x19
  b.lt 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global c32_cinc
.p2align 6
c32_cinc:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp x23,x1
  cinc w4,w4,ne
  cbz w4,9f
  cmp w0,w10
  csel w5,w0,w10,lo
  cmp w4,w5
  csel w5,w4,w5,lo
  str w5,[x20,x11,lsl #2]
  adds x11,x11,#1
  cmp x11,x19
  b.lt 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global c32_atras
.p2align 6
c32_atras:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  sub x12,x19,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp x23,x1
  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
  cmp w0,w10
  csel w5,w0,w10,lo
  cmp w4,w5
  csel w5,w4,w5,lo
  str w5,[x20,x11,lsl #2]
  add x11,x11,#1
  subs x12,x12,#1
  b.ne 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global c32_todo
.p2align 6
c32_todo:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  sub x12,x19,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp w23,w1
  cinc w4,w4,ne
  cbz w4,9f
  cmp w0,w10
  csel w5,w0,w10,lo
  cmp w4,w5
  csel w5,w4,w5,lo
  str w5,[x20,x11,lsl #2]
  add x11,x11,#1
  subs x12,x12,#1
  b.ne 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global c32_add
.p2align 6
c32_add:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  uxtb w23,w4
  .p2align 5
1: ldr w0,[x14,x11,lsl #2]
  adds w0,w0,#1
  b.cs 9f
  adds w10,w5,#1
  b.cs 9f
  ldr w4,[x16,x11,lsl #2]
  ldrb w1,[x13,x11]
  cmp x23,x1
  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
  cmp w0,w10
  csel w5,w0,w10,lo
  cmp w4,w5
  csel w5,w4,w5,lo
  str w5,[x20,x11,lsl #2]
  add x11,x11,#1
  cmp x11,x19
  b.lt 1b
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
.global punteros
.p2align 6
punteros:
  stp x19,x20,[sp,#-48]!
  stp x21,x22,[sp,#16]
  str x23,[sp,#32]
  mov x15,x1
  add x15,x15,#4
  add x16,x0,#4
  mov x17,x2
  sub x14,x3,#1
  uxtb w11,w4
  mov w7,w5
  mov w18,#0
  .p2align 5
1: ldp w20,w4,[x16,#-4]
  ldrb w19,[x17],#1
  add w21,w7,#1
  orr w18,w4,w18
  add w22,w4,#1
  cmp w19,w11
  add x16,x16,#4
  cinc w19,w20,ne
  cmp w22,w21
  orr w18,w18,w20
  csinc w7,w22,w7,lo
  cmp w19,w7
  csel w7,w19,w7,lo
  subs x14,x14,#1
  orr w18,w18,w7
  str w7,[x15],#4
  b.ne 1b
  mov w5,w7
  mov w0,w5
8: ldp x21,x22,[sp,#16]
  ldr x23,[sp,#32]
  ldp x19,x20,[sp],#48
  ret
9: mov w0,#-1
  b 8b
