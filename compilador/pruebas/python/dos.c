int doble(int x) { return 2 * x; }
void cada(int n, void (*f)(int, void*), void* u) { for (int i = 0; i < n; i++) f(i, u); }
