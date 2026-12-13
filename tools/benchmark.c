#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <stdint.h>
void add_u32(const unsigned*,const unsigned*,unsigned*,int);
void mix_u32(const unsigned*,const unsigned*,unsigned*,int);
unsigned dot_u16(const unsigned short*,const unsigned short*,int);
enum { N=1048576 };
static unsigned a[N], b[N], o[N];
static unsigned short x[N], y[N];
static volatile unsigned sink;
#ifdef BLEND
void blend_u32(const unsigned*,const unsigned*,unsigned*,int);
static void blend(void){ blend_u32(a,b,o,N); sink=o[93]; }
#else
static void add(void){ add_u32(a,b,o,N); sink=o[93]; }
static void mix(void){ mix_u32(a,b,o,N); sink=o[93]; }
static void dot(void){ sink=dot_u16(x,y,N); }
#endif
static void bench(const char *name,void (*f)(void)){
    f();
    printf("\"%s\":[",name);
    for(int j=0;j<7;++j){
        clock_t start=clock(),elapsed;
        unsigned runs=0;
        do { f(); ++runs; elapsed=clock()-start; } while(elapsed<CLOCKS_PER_SEC/20);
        printf("%s%.9f",j?",":"",1e9*elapsed/CLOCKS_PER_SEC/runs/N);
    }
    printf("]");
}
int main(void){
    for(unsigned i=0;i<N;i++){
        a[i]=i*577u; b[i]=i+49; x[i]=(unsigned short)i; y[i]=(unsigned short)(i+1);
    }
    printf("{");
#ifdef BLEND
    bench("blend_u32",blend); puts("}");
#else
    bench("add_u32",add); printf(",");
    bench("mix_u32",mix); printf(",");
    bench("dot_u16",dot); puts("}");
#endif
    return 0;
}
