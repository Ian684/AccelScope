#include <array>
#include <cstdint>
#include <iostream>
#include <stdexcept>
#include <string>
#include "models.inc"

extern "C" void blend_u32(const unsigned *, const unsigned *, unsigned *, int);
static_assert(sizeof(unsigned)==4);

struct Rng {
    uint32_t state=0x7314a261;
    uint32_t next(){
        state ^= state<<13;
        state ^= state>>17;
        state ^= state<<5;
        return state;
    }
};

// Sample signals just before each active edge. The independent reference
// is a queue of expected data from the bundled C kernel, including bubbles.
template<class Dut, int N, int Depth>
void exercise(const char *name) {
    constexpr int cycles=4096;
    struct Beat {
        unsigned a[N]{},b[N]{},y[N]{};
        unsigned mask=0;
        bool valid=false,last=false;
        int id=0;
    };
    std::array<Beat, Depth> pipe{};
    Beat in;
    Dut dut;
    Rng rng;
    int sent=0,received=0,canceled=0,stalls=0,tails=0,packets=0,resets=0,remaining=0,serial=0;
    std::cout<<"{\"name\":\""<<name<<"\",\"cycles\":"<<cycles<<",\"lanes\":"<<N<<",\"depth\":"<<Depth<<",\"trace\":[";
    for(int t=0;t<cycles;++t){
        const bool reset=t==0 || t==26 || t==27 || t==62 || (t>100 && t<cycles-32 && rng.next()%251==0);
        const bool draining=t>=cycles-32;
        const bool pop=draining || (t<72 ? !(t>=10&&t<=16) && !(t>=22&&t<=26) && !(t>=44&&t<=48) : rng.next()%5!=0);
        if(reset){ in={}; remaining=0; }
        if(!reset&&!draining&&!in.valid && (t<32 || rng.next()%4!=0)){
            if(!remaining) remaining=(serial==0 ? 2*N+1 : 1+int(rng.next()%(N*7)));
            const int count=remaining<N ? remaining:N;
            remaining-=count;
            in.valid=true; in.id=++serial; in.last=remaining==0;
            in.mask=(1u<<count)-1;
            for(int j=0;j<N;j++){in.a[j]=rng.next();in.b[j]=rng.next();}
            blend_u32(in.a,in.b,in.y,N);
        }
        dut.p_clk.data[0]=0;
        dut.p_rst.data[0]=reset;
        dut.p_in__valid.data[0]=in.valid;
        dut.p_in__last.data[0]=in.last;
        dut.p_out__ready.data[0]=pop;
        dut.p_keep.data[0]=in.mask;
        for(int j=0;j<N;j++){dut.p_a.data[j]=in.a[j];dut.p_b.data[j]=in.b[j];}
        dut.step();
        const auto &out=pipe.back();
        const bool ready=dut.p_in__ready.data[0],valid=dut.p_out__valid.data[0];
        const bool last=dut.p_out__last.data[0];
        const unsigned mask=dut.p_out__keep.data[0];
        auto check=[&](bool ok,const char* field){
            if(!ok) throw std::runtime_error(std::string(name)+" cycle "+std::to_string(t)+": "+field);
        };
        check(ready==(!reset&&(!out.valid||pop)),"in_ready");
        check(valid==(!reset&&out.valid),"out_valid");
        check(last==(valid&&out.last),"out_last");
        if(valid){
            check(mask==out.mask,"out_keep");
            for(int j=0;j<N;++j) check(dut.p_y.data[j]==out.y[j],"output data");
        }
        if(t<128){
            if(t)std::cout<<",";
            std::cout<<"["<<reset<<","<<in.valid<<","<<ready<<","<<valid<<","<<pop<<","<<last
                     <<","<<(valid?mask:0)<<","<<(in.valid?in.id:0)<<","<<(valid?out.id:0)
                     <<","<<(valid?dut.p_y.data[0]:0)<<","<<in.last<<","<<in.mask<<"]";
        }
        dut.p_clk.data[0]=1;
        dut.step();
        if(reset){
            ++resets;
            for(auto &b:pipe){canceled+=b.valid;b={};}
        }else if(ready){
            if(valid){
                ++received;
                packets+=last;
                tails+=mask!=((1u<<N)-1);
            }
            for(int k=Depth-1;k>0;--k)pipe[k]=pipe[k-1];
            pipe[0]=in;
            sent+=in.valid;
            in={};
        }else ++stalls;
    }
    if(sent!=received+canceled || !canceled || !stalls || !packets || (N>1&&!tails))
        throw std::runtime_error("incomplete coverage or transaction mismatch");
    std::cout<<"],\"sent\":"<<sent<<",\"received\":"<<received<<",\"canceled\":"<<canceled
             <<",\"stalls\":"<<stalls<<",\"packets\":"<<packets<<",\"partial\":"<<tails<<",\"resets\":"<<resets<<"}";
}

int main() {
    try {
        std::cout<<"[";
        #include "cases.inc"
        std::cout<<"]\n";
    } catch(const std::exception &e) { std::cerr<<e.what()<<"\n"; return 1; }
}
