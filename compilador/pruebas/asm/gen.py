# x0=prev x1=cur x2=seq x3=m (elementos+1) w4=a w5=left ; j de 1 a m-1
V={}
def own(al=32, mid='', head=None):
    return None
pre="""  mov x14,x0
  mov x20,x1
  add x16,x0,#-4
  sub x13,x2,#1
  mov x19,x3
  mov x11,#1
  uxtb w23,w4
"""
V['propio']=pre+"""  .p2align 5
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
"""
V['sin_avisos']=V['propio'].replace('adds w0,w0,#1\n  b.cs 9f','add w0,w0,#1').replace('adds w10,w5,#1\n  b.cs 9f','add w10,w5,#1').replace('adds w4,w4,w1\n  b.cs 9f','add w4,w4,w1')
V['cinc']=V['propio'].replace("""  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
""","""  cinc w4,w4,ne
  cbz w4,9f
""")
V['add_cont']=V['propio'].replace('adds x11,x11,#1','add x11,x11,#1')
V['csel32']=V['propio'].replace('cmp x0,x10\n  csel x5,x0,x10,lt\n  cmp x4,x5\n  csel x5,x4,x5,lt','cmp w0,w10\n  csel w5,w0,w10,lo\n  cmp w4,w5\n  csel w5,w4,w5,lo')
V['otro_orden']=V['propio'].replace("""  cmp x0,x10
  csel x5,x0,x10,lt
  cmp x4,x5
  csel x5,x4,x5,lt
""","""  cmp x4,x0
  csel x0,x4,x0,lt
  cmp x0,x10
  csel x5,x0,x10,lt
""")
V['cuenta_atras']=V['propio'].replace('  mov x11,#1\n','  mov x11,#1\n  sub x12,x19,#1\n').replace('  adds x11,x11,#1\n  cmp x11,x19\n  b.lt 1b','  add x11,x11,#1\n  subs x12,x12,#1\n  b.ne 1b')
B=V['csel32']
V['cmp32']=V['propio'].replace('cmp x0,x10\n  csel x5,x0,x10,lt\n  cmp x4,x5\n  csel x5,x4,x5,lt','cmp w0,w10\n  csel x5,x0,x10,lo\n  cmp w4,w5\n  csel x5,x4,x5,lo')
V['csel32_solo']=V['propio'].replace('csel x5,x0,x10,lt','csel w5,w0,w10,lt').replace('csel x5,x4,x5,lt','csel w5,w4,w5,lt')
V['c32_seq32']=B.replace('cmp x23,x1','cmp w23,w1')
V['c32_cinc']=B.replace("""  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
""","""  cinc w4,w4,ne
  cbz w4,9f
""")
V['c32_atras']=V['cuenta_atras'].replace('cmp x0,x10\n  csel x5,x0,x10,lt\n  cmp x4,x5\n  csel x5,x4,x5,lt','cmp w0,w10\n  csel w5,w0,w10,lo\n  cmp w4,w5\n  csel w5,w4,w5,lo')
V['c32_todo']=V['c32_atras'].replace('cmp x23,x1','cmp w23,w1').replace("""  cset w1,ne
  adds w4,w4,w1
  b.cs 9f
""","""  cinc w4,w4,ne
  cbz w4,9f
""")
V['c32_add']=B.replace('adds x11,x11,#1','add x11,x11,#1')
for k in ['sin_avisos','otro_orden','add_cont']: del V[k]
V['punteros']="""  mov x15,x1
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
"""
o=[".text"]
for k,b in V.items():
    o.append(f".global {k}\n.p2align 6\n{k}:\n  stp x19,x20,[sp,#-48]!\n  stp x21,x22,[sp,#16]\n  str x23,[sp,#32]\n{b}  mov w0,w5\n8: ldp x21,x22,[sp,#16]\n  ldr x23,[sp,#32]\n  ldp x19,x20,[sp],#48\n  ret\n9: mov w0,#-1\n  b 8b")
open('v.S','w').write('\n'.join(o)+'\n')
open('m.c','w').write('''#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <time.h>
typedef uint32_t F(uint32_t*,uint32_t*,uint8_t*,long,uint8_t,uint32_t);
'''+''.join(f'extern F {k};\n' for k in V)+'''
static double t(){struct timespec s;clock_gettime(CLOCK_MONOTONIC,&s);return s.tv_sec+s.tv_nsec/1e9;}
int main(){ long m=10001; uint32_t*a=malloc(4*m+64),*b=malloc(4*m+64); uint8_t*q=malloc(m),*s=malloc(m); uint32_t r=1; for(long i=0;i<m;i++){r=r*1664525u+1013904223u;q[i]="ACGT"[r>>30];r=r*1664525u+1013904223u;s[i]="ACGT"[r>>30];}
 F*f[]={'''+','.join(V)+'''}; const char*n[]={'''+','.join('"%s"'%k for k in V)+'''}; int N=sizeof f/sizeof*f;
 for(int vuelta=0;vuelta<3;vuelta++) for(int k=0;k<N;k++){ double best=1e9; uint32_t x=0; for(int z=0;z<5;z++){ for(long j=0;j<m;j++)a[j]=j; double t0=t(); uint32_t*p=a,*c=b; for(int i=1;i<2000;i++){ c[0]=i; x=f[k](p,c,s,m,q[i],i); uint32_t*w=p;p=c;c=w; } double d=t()-t0; if(d<best)best=d; } printf("%-14s %.3f ns por celda  %u\\n",n[k],best*1e9/(1999.0*10000),x);} }
''')
