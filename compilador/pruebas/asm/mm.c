#include <stdio.h>
#include <stdlib.h>
#include <time.h>
typedef double F(double*,double*,long);
extern F escalar,punteros,x2,v2,fusion;
static double t(){struct timespec s;clock_gettime(CLOCK_MONOTONIC,&s);return s.tv_sec+s.tv_nsec/1e9;}
int main(){ long n=512; double*a=malloc(8*n+64),*b=malloc(8*n+64); for(int i=0;i<n;i++){a[i]=i*.5;b[i]=1.0/(i+1);} F*f[]={escalar,punteros,x2,v2,fusion}; const char*k[]={"escalar","punteros","x2","v2","fusion"};
 for(int v=0;v<3;v++) for(int j=0;j<5;j++){ double best=1e9,x=0; for(int z=0;z<5;z++){ double t0=t(); for(int i=0;i<20000;i++) x+=f[j](a,b,n); double d=t()-t0; if(d<best)best=d;} printf("mm %-10s %.3f ns  %g\n",k[j],best*1e9/(20000.0*n),x);} }
