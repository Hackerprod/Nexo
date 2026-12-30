// Lo mismo que las tres primeras partes de ejemplos/calculo.n, para comparar:
//   gcc -O2 calculo.c -o calculo_c -lm && ./calculo_c 20
//   nexo build ../ejemplos/calculo.n -o calculo && ./calculo 20 --tiempos
// 24 dic 2026, gcc 13 en Linux, Nexo y C: cuerpos 12 y 12 ms; matrices 218 y 222 ms; primos 12 y 7 ms.
// Con clang, matrices 169 y 250. Nexo comprueba cada índice y cada desbordamiento. Antes tardaba 545: lo caro no era mirar el
// límite, sino comprobar aparte la suma de `i * n + j`, que ahora se mira junto con él (`Postponed`, en nexo/cgen/flow.n).
#include <stdio.h>
#include <stdlib.h>
#include <math.h>
#include <time.h>
#include <stdint.h>
static double ms(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}
typedef struct{double x,y,z;}V; typedef struct{V p,v;double m;}C;
static V sub(V a,V b){return (V){a.x-b.x,a.y-b.y,a.z-b.z};} static V add(V a,V b){return (V){a.x+b.x,a.y+b.y,a.z+b.z};}
static V mul(V a,double k){return (V){a.x*k,a.y*k,a.z*k};} static double dot(V a,V b){return a.x*b.x+a.y*b.y+a.z*b.z;}
int main(int c,char**a){int64_t e=atoi(a[1]); double t;
 double A=365.24,S=4*M_PI*M_PI;
 C*b=malloc(5*sizeof(C)); C init[5]={{{0,0,0},{0,0,0},S},{{4.84143144246472090,-1.16032004402742839,-0.103622044471123109},{0.00166007664274403694*A,0.00769901118419740425*A,-0.0000690460016972063023*A},0.000954791938424326609*S},{{8.34336671824457987,4.12479856412430479,-0.403523417114321381},{-0.00276742510726411831*A,0.00499852801234917238*A,0.0000230417297573763929*A},0.000285885980666130812*S},{{12.8943695621391310,-15.1111514016986312,-0.223307578892655734},{0.00296460137564761618*A,0.00237847173959480950*A,-0.0000296589568540237556*A},0.0000436624404335156298*S},{{15.3796971148509165,-25.9193146099879641,0.179258772950371181},{0.00268067772490389322*A,0.00162824170038242295*A,-0.0000951592254519715870*A},0.0000515138902046611451*S}};
 V mo={0,0,0};for(int i=0;i<5;i++){b[i]=init[i];mo=add(mo,mul(b[i].v,b[i].m));} b[0].v=mul(mo,-1/S);
 t=ms();
 for(int64_t s=0;s<10000*e;s++){for(int64_t i=0;i<5;i++)for(int64_t j=i+1;j<5;j++){V d=sub(b[i].p,b[j].p);double d2=dot(d,d),f=0.01/(d2*sqrt(d2));b[i].v=sub(b[i].v,mul(d,b[j].m*f));b[j].v=add(b[j].v,mul(d,b[i].m*f));}for(int i=0;i<5;i++)b[i].p=add(b[i].p,mul(b[i].v,0.01));}
 double E=0;for(int i=0;i<5;i++){E+=.5*b[i].m*dot(b[i].v,b[i].v);for(int j=i+1;j<5;j++){V d=sub(b[i].p,b[j].p);E-=b[i].m*b[j].m/sqrt(dot(d,d));}}
 printf("cuerpos: %.9f (%.1f ms)\n",E,ms()-t);
 t=ms();int64_t n=40*e;double*x=malloc(n*n*8),*y=malloc(n*n*8),*z=calloc(n*n,8);
 for(int64_t i=0;i<n;i++)for(int64_t j=0;j<n;j++){x[i*n+j]=(double)(i+j)/n;y[i*n+j]=(double)(2*i-j)/n;}
 for(int64_t i=0;i<n;i++)for(int64_t k=0;k<n;k++){double q=x[i*n+k];for(int64_t j=0;j<n;j++)z[i*n+j]+=q*y[k*n+j];}
 double tr=0;for(int64_t i=0;i<n;i++)tr+=z[i*n+i];printf("matrices: %.6f (%.1f ms)\n",tr,ms()-t);
 t=ms();int64_t N=100000*e;char*w=calloc(N+1,1);int64_t cnt=0,l=0;for(int64_t i=2;i<=N;i++){if(w[i])continue;cnt++;l=i;for(int64_t m=i*i;m<=N;m+=i)w[m]=1;}
 printf("primos: %ld, el último %ld (%.1f ms)\n",cnt,l,ms()-t);}
