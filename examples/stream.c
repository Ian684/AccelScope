/* All arrays are disjoint. Arithmetic wraps modulo 2^32. */
void blend_u32(const unsigned *a, const unsigned *b, unsigned *out, int n) {
    for (int i = 0; i < n; ++i)
        out[i] = ((a[i] + b[i]) ^ 0x9e3779b9u) - (a[i] ^ b[i]);
}
