#pragma once
#include <algorithm>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <stdexcept>
#include <string_view>
#include <vector>
using namespace std;
vector<uint8_t> read_bytes(const char* path){
    ifstream f(path,ios::binary|ios::ate);
    if(!f) throw runtime_error("input open");
    auto n=f.tellg(); if(n<0)throw runtime_error("input size");
    vector<uint8_t> b(static_cast<size_t>(n));
    f.seekg(0); if(!f.read(reinterpret_cast<char*>(b.data()),n))throw runtime_error("input read");
    return b;
}
vector<uint32_t> read_words(const char* path){
    auto b=read_bytes(path); if(b.size()%4)throw runtime_error("word alignment");
    vector<uint32_t> a(b.size()/4);
    for(size_t i=0;i<a.size();++i){
        auto j=i*4;
        a[i]=uint32_t(b[j])|(uint32_t(b[j+1])<<8)|(uint32_t(b[j+2])<<16)|(uint32_t(b[j+3])<<24);
    }
    return a;
}
struct Stats{
    uint64_t h=14695981039346656037ULL, n=0,s=0;
    bool verify;
    explicit Stats(bool v):verify(v){}
    void add(uint64_t v){h=(h^v)*1099511628211ULL;s+=v;++n;if(verify)cout<<v<<'\n';}
    void print(int id) const {if(!verify)cout<<"case="<<id<<" n="<<n<<" sum="<<s<<" digest="<<h<<'\n';}
};
