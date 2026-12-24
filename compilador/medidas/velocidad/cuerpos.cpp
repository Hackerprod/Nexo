#include <cmath>
#include <cstdio>
#include <vector>
struct Cuerpo { double x, y, z, vx, vy, vz, masa; };
static void paso(std::vector<Cuerpo>& cs, double dt) {
    for (size_t i = 0; i < cs.size(); i++) for (size_t j = i + 1; j < cs.size(); j++) {
        double dx = cs[i].x - cs[j].x, dy = cs[i].y - cs[j].y, dz = cs[i].z - cs[j].z, d2 = dx * dx + dy * dy + dz * dz + 0.01;
        double f = dt / (d2 * std::sqrt(d2)), mj = cs[j].masa * f, mi = cs[i].masa * f;
        cs[i].vx -= dx * mj; cs[i].vy -= dy * mj; cs[i].vz -= dz * mj;
        cs[j].vx += dx * mi; cs[j].vy += dy * mi; cs[j].vz += dz * mi;
    }
    for (auto& c : cs) { c.x += c.vx * dt; c.y += c.vy * dt; c.z += c.vz * dt; }
}
int main() {
    std::vector<Cuerpo> cs; for (int i = 0; i < 5; i++) { double k = i; cs.push_back({k, k * k * 0.5, 1.0 - k, 0.1 * k, 0.0, 0.05, 1.0 + k}); }
    for (int i = 0; i < 3000000; i++) paso(cs, 0.001);
    double suma = 0; for (auto& c : cs) suma += c.x + c.y + c.z;
    size_t n = 400; std::vector<double> a, b, c;
    for (size_t i = 0; i < n * n; i++) { a.push_back((double)(i % 97)); b.push_back((double)(i % 89)); c.push_back(0.0); }
    for (size_t i = 0; i < n; i++) for (size_t k = 0; k < n; k++) { double x = a[i * n + k]; for (size_t j = 0; j < n; j++) c[i * n + j] += x * b[k * n + j]; }
    printf("%.17g %.17g %.17g\n", suma, c[0], c[n * n - 1]);
}
