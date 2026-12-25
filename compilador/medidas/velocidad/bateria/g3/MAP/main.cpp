#include <algorithm>
#include <array>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <stdexcept>
#include <string>
#include <vector>
using B=uint8_t;
using U=uint64_t;
using I=int64_t;
constexpr U OFFSET=14695981039346656037ULL, PRIME=1099511628211ULL;
struct Summary {
    U n=0,h=OFFSET; I sum=0;
    bool verify;
    void add(U v) { ++n; sum+=static_cast<I>(v); h=(h^v)*PRIME; if(verify) std::cout<<v<<'\n'; }
    void print(const char* id) const {if(!verify) std::cout<<"case="<<id<<" n="<<n<<" sum="<<sum<<" digest="<<h<<'\n';}
};
std::vector<B> read(const char* path) {
    std::ifstream f(path,std::ios::binary|std::ios::ate);
    if(!f) throw std::runtime_error("open");
    auto len=f.tellg(); if(len<0) throw std::runtime_error("size");
    std::vector<B> data(static_cast<size_t>(len));f.seekg(0);
    if(!data.empty()&&!f.read(reinterpret_cast<char*>(data.data()),len))throw std::runtime_error("read");
    return data;
}
struct Entry{I offset=-1,count=0,total=0;};
int main(int argc,char**argv){
    if(argc<2)return 1; auto data=read(argv[1]);if(data.size()%16) return 2;
    size_t n=data.size()/16, slots=1;
    if(n==1500000)slots=1<<20;else while(slots<2*n)slots*=2;
    std::vector<Entry> table(slots);
    for(size_t off=0;off<data.size();off+=16){
        const B* key=data.data()+off; U h=OFFSET;
        for(size_t i=0;i<12;++i)h=(h^key[i])*PRIME;
        size_t pos=h&(slots-1);
        for(;;){
            auto &e=table[pos];
            if(e.offset<0){e.offset=static_cast<I>(off);break;}
            if(std::equal(key,key+12,data.data()+e.offset))break;
            pos=(pos+1)&(slots-1);
        }
        auto &e=table[pos]; ++e.count;
        e.total+=(key[13]-48)*100+(key[14]-48)*10+key[15]-48;
    }
    Summary s{.verify=argc>2&&std::string(argv[2])=="--verify"};
    for(size_t pos=0;pos<slots;++pos){auto &e=table[pos];if(e.offset<0)continue;
      U id=0;for(size_t j=0;j<12;++j){B b=data[e.offset+j];id=id*16+(b<97?b-48:b-87);}
      s.add(pos);s.add(id);s.add(e.count);s.add(e.total);
    }
    s.print("MAP");
}
