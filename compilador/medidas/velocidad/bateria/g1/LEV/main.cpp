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
 size_t n=stoull(argv[2]),m=stoull(argv[3]);
 ifstream f(argv[1],ios::binary|ios::ate);
 if(!f)return 2; auto len=f.tellg(); if(len<0)return 2;
 vector<uint8_t> raw(static_cast<size_t>(len)); f.seekg(0);
 if(!raw.empty()&&!f.read(reinterpret_cast<char*>(raw.data()),raw.size()))return 2;
 if(raw.size()!=n+m)return 2;
 vector<uint32_t> prev(m+1),cur(m+1);
 for(size_t j=0;j<=m;++j)prev[j]=j;
 for(size_t i=1;i<=n;++i){
  cur[0]=i;uint8_t a=raw[i-1];uint32_t left=cur[0];
  for(size_t j=1;j<=m;++j){uint32_t v=min(min(prev[j]+1,left+1),prev[j-1]+uint32_t(a!=raw[n+j-1]));cur[j]=v;left=v;}
  prev.swap(cur);
 }
 report("LEV",prev,argc>4&&string(argv[4])=="--verify");
}
