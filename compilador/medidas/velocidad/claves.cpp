#include <cstdint>
#include <iostream>
#include <unordered_map>
int main() {
    std::unordered_map<int64_t, int64_t> mapa; int64_t suma = 0;
    for (int64_t i = 0; i < 2000000; i++) mapa[i * 7919 % 100000007] = i;
    for (int64_t i = 0; i < 8000000; i++) { auto f = mapa.find(i * 104729 % 100000007); suma += (f == mapa.end() ? 1 : f->second) % 1000; }
    for (int64_t i = 0; i < 1000000; i++) mapa.erase(i * 2 * 7919 % 100000007);
    for (int64_t i = 0; i < 2000000; i++) if (mapa.count(i * 7919 % 100000007)) suma += 1;
    std::cout << suma << " " << mapa.size() << "\n";
}
