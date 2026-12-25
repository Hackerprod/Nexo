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
void pass(const vector<uint32_t>&src,vector<uint32_t>&dst,vector<uint32_t>&tmp,size_t w,size_t h){
 for(size_t y=0;y<h;++y){
  auto s=src.data()+y*w;auto t=tmp.data()+y*w;
  for(size_t x=1;x+1<w;++x)t[x]=s[x-1]+2*s[x]+s[x+1];
 }
 for(size_t y=0;y<h;++y){
  auto s=src.data()+y*w;auto d=dst.data()+y*w;
  if(y==0||y+1==h||w<3)copy(s,s+w,d);
  else{
   d[0]=s[0];d[w-1]=s[w-1];
   auto a=tmp.data()+(y-1)*w;auto b=a+w;auto c=b+w;
   for(size_t x=1;x+1<w;++x)d[x]=(a[x]+2*b[x]+c[x])/16;
  }
 }
}
int main(int argc,char**argv){
 size_t w=stoull(argv[2]),h=stoull(argv[3]),n=w*h;
 ifstream f(argv[1],ios::binary|ios::ate);
 if(!f)return 2; auto len=f.tellg(); if(len<0)return 2;
 vector<uint8_t> raw(static_cast<size_t>(len)); f.seekg(0);
 if(!raw.empty()&&!f.read(reinterpret_cast<char*>(raw.data()),raw.size()))return 2;
 if(raw.size()!=n||w==0||h==0)return 2;
 vector<uint32_t> a(raw.begin(),raw.end()),b(n),tmp(n);
 for(int i=0;i<12;++i){pass(a,b,tmp,w,h);a.swap(b);}
 report("STENCIL",a,argc>4&&string(argv[4])=="--verify");
}
