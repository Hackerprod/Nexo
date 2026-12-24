// Como envios_vistas.cpp, pero cada guía se copia a un texto propio, como hace ejemplos/validacion/envios.
#include <algorithm>
#include <array>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <optional>
#include <sstream>
#include <string>
#include <string_view>
#include <unordered_map>
#include <vector>
using namespace std;
using I=int64_t; using S=string_view;
struct G { I n=0, delivered=0, grams=0, cents=0, max=0; };
S trim(S s) { while(!s.empty() && (s.front()==' '||s.front()=='\t')) s.remove_prefix(1); while(!s.empty()&&(s.back()==' '||s.back()=='\t'))s.remove_suffix(1); return s; }
optional<I> number(S s) { while(!s.empty()&&s.front()==' ')s.remove_prefix(1);while(!s.empty()&&s.back()==' ')s.remove_suffix(1);bool neg=!s.empty()&&s.front()=='-';if(neg)s.remove_prefix(1);if(s.empty()||s.size()>18)return {};I n=0;for(char c:s){if(c<'0'||c>'9')return {};n=n*10+c-'0';}return neg?-n:n;}
string upper(S s){string r(s);for(char& c:r)if(c>='a'&&c<='z')c-=32;return r;}
string esc(S s){string r;for(char c:s){if(c=='"'||c=='\\') r+='\\'; if(c=='\t')r+="\\t";else if(c=='\r')r+="\\r";else if(c=='\n')r+="\\n";else r+=c;}return r;}
int main(int argc,char** argv){
 ios::sync_with_stdio(false); if(argc!=2)return 2; ifstream f(argv[1],ios::binary); if(!f)return 1;f.seekg(0,ios::end);auto size=f.tellg();if(size<0)return 1;string data(size,'\0');f.seekg(0);if(!f.read(data.data(),size))return 1;
 array<S,12> countries={"AR","BR","CL","CO","CU","DO","EC","GT","HN","MX","PE","VE"};
 unordered_map<string,I> seen; unordered_map<string,G> groups; vector<pair<I,string>> rejects;
 I lines=0;size_t start=0;S all(data);
 while(start<all.size()){
  size_t end=all.find('\n',start);if(end==S::npos)end=all.size();
  S line=all.substr(start,end-start);start=end+1;++lines;
  if(!line.empty()&&line.back()=='\r')line.remove_suffix(1);
  if(line.empty()||line.front()=='#')continue;
  string why;
  array<S,5> parts{};size_t pos=0,count=0;
  if(line.size()>4096){rejects.emplace_back(lines,"la línea es demasiado larga");continue;}
  while(true){size_t at=line.find(';',pos);if(at==S::npos)at=line.size();if(count<5)parts[count]=line.substr(pos,at-pos);++count;if(at==line.size())break;pos=at+1;}
  if(count!=5){rejects.emplace_back(lines,"tiene "+to_string(count)+" campos y son 5");continue;}
  string id(trim(parts[0]));if(id.empty()){rejects.emplace_back(lines,"no tiene guía");continue;}
  string country=upper(trim(parts[1]));if(find(countries.begin(),countries.end(),S(country))==countries.end()){rejects.emplace_back(lines,"no enviamos a `"+country+"`");continue;}
  auto weight=number(parts[2]),price=number(parts[3]);
  for(int i=2;i<=3;++i){auto v=i==2?weight:price;I max=i==2?70000:100000000;if(!v){why="`"+string(trim(parts[i]))+"` no es un número entero";break;}if(*v<0||*v>max){why=string(trim(parts[i]))+" está fuera de lo que se admite";break;}}
  if(!why.empty()){rejects.emplace_back(lines,why);continue;}
  auto [it,added]=seen.emplace(move(id),lines);if(!added){rejects.emplace_back(lines,"su guía ya salió "+to_string(lines-it->second)+" líneas antes");continue;}
  auto& g=groups[country];++g.n;g.delivered+=upper(trim(parts[4]))=="SI";g.grams+=*weight;g.cents+=*price;g.max=max(g.max,*weight);
 }
 vector<pair<string,G>> rows(groups.begin(),groups.end());sort(rows.begin(),rows.end(),[](auto&a,auto&b){return a.second.cents!=b.second.cents?a.second.cents>b.second.cents:a.first<b.first;});
 cout<<"{\"leidas\":"<<lines<<",\"grupos\":[";bool first=true;for(auto& [country,g]:rows){if(!first)cout<<",";first=false;cout<<"{\"pais\":\""<<country<<"\",\"envios\":"<<g.n<<",\"entregados\":"<<g.delivered<<",\"gramos\":"<<g.grams<<",\"centimos\":"<<g.cents<<",\"masPesado\":"<<g.max<<"}";}
 cout<<"],\"rechazos\":[";first=true;for(auto& [line,why]:rejects){if(!first)cout<<",";first=false;cout<<"{\"linea\":"<<line<<",\"motivo\":\""<<esc(why)<<"\"}";}cout<<"]}\n";return cout?0:1;
}
