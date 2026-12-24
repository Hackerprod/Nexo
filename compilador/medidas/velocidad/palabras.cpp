#include <algorithm>
#include <cstdint>
#include <iostream>
#include <string>
#include <unordered_map>
#include <vector>
int main() {
    int64_t semilla = 12345; std::string texto;
    for (int i = 0; i < 2000000; i++) {
        semilla = (semilla * 1103515245 + 12345) % 2147483648LL;
        int64_t n = semilla / 65536 % 50000;
        if (i % 3 == 0) { texto += "Palabra"; texto += std::to_string(n); texto += " "; } else { texto += "p"; texto += std::to_string(n); texto += ", "; }
    }
    std::unordered_map<std::string, int64_t> veces; size_t letras = 0, at = 0;
    while (at < texto.size()) {
        while (at < texto.size() && texto[at] == ' ') at++;
        size_t from = at; while (at < texto.size() && texto[at] != ' ') at++;
        if (at == from) break;
        std::string limpia = texto.substr(from, at - from);
        if (limpia.back() == ',') limpia.pop_back();
        for (char& c : limpia) if (c >= 'A' && c <= 'Z') c += 32;
        letras += limpia.size(); veces[limpia]++;
    }
    std::vector<std::pair<std::string, int64_t>> pares(veces.begin(), veces.end());
    std::sort(pares.begin(), pares.end(), [](auto& a, auto& b) { return a.second != b.second ? a.second > b.second : a.first < b.first; });
    std::cout << letras << " " << veces.size() << "\n";
    for (int i = 0; i < 5; i++) std::cout << pares[i].first << " " << pares[i].second << "\n";
}
