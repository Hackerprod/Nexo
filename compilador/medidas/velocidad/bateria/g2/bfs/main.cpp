#include "../shared.hpp"
int main(int argc,char** argv){
    auto a=read_words(argv[1]);
    if(a.empty()||a.size()%8)throw runtime_error("graph size");
    size_t n=a.size()/8;
    if(any_of(a.begin(),a.end(),[n](uint32_t w){return w>=n;}))throw runtime_error("invalid edge");
    vector<uint32_t> q(n);
    vector<int64_t> d(n);
    Stats stats(argc>2&&string_view(argv[2])=="--verify");
    for(size_t r=0;r<8;++r){
        fill(d.begin(),d.end(),-1);
        size_t h=0,t=1;uint32_t root=(r*7919)%n;
        q[0]=root;d[root]=0;
        while(h<t){
            auto v=q[h++];auto nd=d[v]+1;
            for(size_t j=size_t(v)*8;j<size_t(v)*8+8;++j){
                auto w=a[j];if(d[w]==-1){d[w]=nd;q[t++]=w;}
            }
        }
        for(auto x:d)stats.add(x+1);
    }
    stats.print(5);
}
