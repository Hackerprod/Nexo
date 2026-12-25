#include <algorithm>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <iterator>
#include <vector>
#include <string>
#include <cassert>
using namespace std;
template<class T> void report(const char* name,const vector<T>& out,bool verify) {
    uint64_t sum=0,h=14695981039346656037ULL;
    for(auto v:out){auto x=uint64_t(v);sum+=x;h=(h^x)*1099511628211ULL;}
    cout<<"case="<<name<<" n="<<out.size()<<" sum="<<sum<<" digest="<<h<<"\n";
    if(verify)for(auto v:out)cout<<uint64_t(v)<<"\n";
}
int main(int argc,char**argv){
 size_t n=stoull(argv[2]), nn=n*n;
 ifstream f(argv[1],ios::binary|ios::ate);
 if(!f)return 2; auto len=f.tellg(); if(len<0)return 2;
 vector<uint8_t> raw(static_cast<size_t>(len)); f.seekg(0);
 if(!raw.empty()&&!f.read(reinterpret_cast<char*>(raw.data()),raw.size()))return 2;
 if(raw.size()!=2*nn)return 2;
 vector<double>a(nn),bt(nn); vector<uint64_t>c(nn);
 for(size_t i=0;i<n;++i)for(size_t j=0;j<n;++j){a[i*n+j]=raw[i*n+j];bt[j*n+i]=raw[nn+i*n+j];}
 for(size_t i=0;i<n;++i)for(size_t j=0;j<n;++j){
  auto ar=a.data()+i*n;auto br=bt.data()+j*n;double v=0;
  for(size_t k=0;k<n;++k)v+=ar[k]*br[k];c[i*n+j]=uint64_t(v);
 }
 report("MATMUL",c,argc>3&&string(argv[3])=="--verify");
}
