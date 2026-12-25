#include "../shared.hpp"
#include <array>
void pass(const vector<uint32_t>& src,vector<uint32_t>& dst,array<size_t,256>& buckets,unsigned shift){
    buckets.fill(0);
    for(auto v:src)++buckets[(v>>shift)&255];
    size_t offset=0;
    for(auto& b:buckets){auto count=b;b=offset;offset+=count;}
    for(auto v:src)dst[buckets[(v>>shift)&255]++]=v;
}
int main(int argc,char** argv){
    auto a=read_words(argv[1]);vector<uint32_t>b(a.size());
    array<size_t,256> buckets{};
    for(unsigned shift=0;shift<32;shift+=8){pass(a,b,buckets,shift);a.swap(b);}
    Stats stats(argc>2&&string_view(argv[2])=="--verify");
    for(auto v:a)stats.add(v);
    stats.print(4);
}
