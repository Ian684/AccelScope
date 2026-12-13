/* One call processes n elements. Arrays must not overlap. */
void add_u32(const unsigned *a, const unsigned *b, unsigned *out, int n) {
    for (int i=0; i<n; ++i)
        out[i] = a[i] + b[i];
}

void mix_u32(const unsigned *a, const unsigned *b, unsigned *out, int n) {
    for (int i=0; i<n; ++i) {
        unsigned x = a[i] ^ b[i];
        x = (x ^ (x >> 16)) * 0x7feb352du;
        x = (x ^ (x >> 15)) * 0x846ca68bu;
        out[i] = x ^ (x >> 16);
    }
}

unsigned dot_u16(const unsigned short *a, const unsigned short *b, int n) {
    unsigned sum = 0;
    for (int i=0; i<n; ++i)
        sum += (unsigned)a[i] * b[i];
    return sum;
}

void prefix_u32(unsigned *a, int n) {
    for (int i=1; i<n; ++i)
        a[i] = a[i-1] + a[i];
}

void gather_u32(const unsigned *a, const unsigned *idx, unsigned *out, int n) {
    for (int i=0; i<n; ++i)
        out[i] = a[idx[i]];
}
