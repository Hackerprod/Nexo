#include <stdio.h>
#include <time.h>
long w1(long,long*),w2(long,long*),w3(long,long*),w4(long,long*),w5(long,long*),w6(long,long*);
static double t(void){struct timespec a;clock_gettime(CLOCK_MONOTONIC,&a);return a.tv_sec*1e9+a.tv_nsec;}
int main(void){static _Alignas(64) long b[64];long(*f[])(long,long*)={w1,w2,w3,w4,w5,w6};
const char*n[]={"str,str->ldr,ldr","stp->ldr,ldr","str,str->ldp","stp->ldp","str,str->ldr q","stp->ldr q"};
for(int k=0;k<6;k++){double m=1e18;for(int i=0;i<7;i++){double a=t();f[k](20000000,b);a=t()-a;if(a<m)m=a;}printf("%-20s %.3f ns\n",n[k],m/2e7);}}
