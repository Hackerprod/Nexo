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
int main(int argc,char**argv){
    if(argc<2)return 1;auto data=read(argv[1]);
    size_t n=data.size();std::vector<B> enc(2*n),dec(n);
    size_t e=0;
    for(size_t i=0;i<n;){
        B v=data[i];size_t k=1;
        while(k<255 && i+k<n && data[i+k]==v)++k;
        enc[e++]=static_cast<B>(k);enc[e++]=v;i+=k;
    }
    size_t d=0;
    for(size_t i=0;i<e;i+=2){
        size_t k=enc[i];if(!k||k>n-d)return 2;
        std::fill_n(dec.data()+d,k,enc[i+1]);d+=k;
    }
    if(d!=n||dec!=data) return 3;
    Summary s{.verify=argc>2&&std::string(argv[2])=="--verify"};
    for(size_t i=0;i<e;++i)s.add(enc[i]);
    for(B b:dec)s.add(b);s.print("RLE");
}
