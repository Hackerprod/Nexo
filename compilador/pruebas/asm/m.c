#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <time.h>
typedef uint32_t F(uint32_t*,uint32_t*,uint8_t*,long,uint8_t,uint32_t);
extern F propio;
extern F cinc;
extern F csel32;
extern F cuenta_atras;
extern F cmp32;
extern F csel32_solo;
extern F c32_seq32;
extern F c32_cinc;
extern F c32_atras;
extern F c32_todo;
extern F c32_add;
extern F punteros;

static double t(){struct timespec s;clock_gettime(CLOCK_MONOTONIC,&s);return s.tv_sec+s.tv_nsec/1e9;}
int main(){ long m=10001; uint32_t*a=malloc(4*m+64),*b=malloc(4*m+64); uint8_t*q=malloc(m),*s=malloc(m); uint32_t r=1; for(long i=0;i<m;i++){r=r*1664525u+1013904223u;q[i]="ACGT"[r>>30];r=r*1664525u+1013904223u;s[i]="ACGT"[r>>30];}
 F*f[]={propio,cinc,csel32,cuenta_atras,cmp32,csel32_solo,c32_seq32,c32_cinc,c32_atras,c32_todo,c32_add,punteros}; const char*n[]={"propio","cinc","csel32","cuenta_atras","cmp32","csel32_solo","c32_seq32","c32_cinc","c32_atras","c32_todo","c32_add","punteros"}; int N=sizeof f/sizeof*f;
 for(int vuelta=0;vuelta<3;vuelta++) for(int k=0;k<N;k++){ double best=1e9; uint32_t x=0; for(int z=0;z<5;z++){ for(long j=0;j<m;j++)a[j]=j; double t0=t(); uint32_t*p=a,*c=b; for(int i=1;i<2000;i++){ c[0]=i; x=f[k](p,c,s,m,q[i],i); uint32_t*w=p;p=c;c=w; } double d=t()-t0; if(d<best)best=d; } printf("%-14s %.3f ns por celda  %u\n",n[k],best*1e9/(1999.0*10000),x);} }
