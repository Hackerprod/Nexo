#include "../shared.hpp"
int main(int argc,char** argv){
    auto a=read_bytes(argv[1]),p=read_bytes(argv[2]);
    if(p.empty())throw runtime_error("empty pattern");
    vector<size_t> pre(p.size());
    size_t j=0;
    for(size_t i=1;i<p.size();++i){
        while(j&&p[i]!=p[j])j=pre[j-1];
        if(p[i]==p[j])++j;
        pre[i]=j;
    }
    Stats stats(argc>3&&string_view(argv[3])=="--verify");
    j=0;
    for(size_t i=0;i<a.size();++i){
        while(j&&a[i]!=p[j])j=pre[j-1];
        if(a[i]==p[j])++j;
        if(j==p.size()){stats.add(i+1-j);j=pre[j-1];}
    }
    stats.print(6);
}
