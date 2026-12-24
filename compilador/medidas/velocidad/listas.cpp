#include <algorithm>
#include <cstdint>
#include <iostream>
#include <vector>
int main() {
    int64_t semilla = 12345; std::vector<int64_t> xs;
    for (int i = 0; i < 3000000; i++) { semilla = (semilla * 1103515245 + 12345) % 2147483648LL; xs.push_back(semilla); }
    std::stable_sort(xs.begin(), xs.end());
    int64_t suma = 0;
    for (int64_t v = 0; v < 20; v++) for (size_t i = 1; i < xs.size(); i++) suma += (xs[i] - xs[i - 1]) % (v + 2);
    std::vector<uint8_t> criba; for (int i = 0; i < 20000000; i++) criba.push_back(1);
    int64_t primos = 0;
    for (size_t i = 2; i < criba.size(); i++) if (criba[i]) { primos++; for (size_t j = i * i; j < criba.size(); j += i) criba[j] = 0; }
    std::cout << suma << " " << xs[0] << " " << xs[xs.size() / 2] << " " << primos << "\n";
}
