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
uint32_t crc(const B* input,size_t n,const std::array<uint32_t,256>&t){
    uint32_t s=0xffffffffu;
    for(size_t i=0;i<n;++i)s=(s>>8)^t[(s^input[i])&255];
    return s^0xffffffffu;
}
int main(int argc,char**argv){
    if(argc<2)return 1; auto data=read(argv[1]);
    std::array<uint32_t,256> t;
    for(uint32_t i=0;i<256;++i){uint32_t x=i;for(int j=0;j<8;++j)x=(x>>1)^((x&1)?0xedb88320u:0);t[i]=x;}
    Summary s{.verify=argc>2&&std::string(argv[2])=="--verify"};
    for(size_t i=0;i<data.size();i+=4096)s.add(crc(data.data()+i,std::min<size_t>(4096,data.size()-i),t));
    s.add(crc(data.data(),data.size(),t));s.print("CRC32");
}
