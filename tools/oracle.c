#include <stdio.h>
#include <limits.h>
#include <stdint.h>
_Static_assert(UINT_MAX == UINT32_MAX, "32-bit unsigned required");
void blend_u32(const unsigned *, const unsigned *, unsigned *, int);
static unsigned seed = 0x7b41d357u;
static unsigned random_word(void) {
    seed ^= seed << 13;
    seed ^= seed >> 17;
    seed ^= seed << 5;
    return seed;
}
int main(void) {
    unsigned a[64], b[64], y[64];
    for (int i=0; i<64; ++i) {
        a[i] = random_word();
        b[i] = random_word();
    }
    a[0] = b[0] = 0;
    a[1] = ~0u; b[1] = 1;
    a[2] = 0x80000000u; b[2] = ~0u;
    a[3] = 0xaaaaaaaau; b[3] = 0x55555555u;
    blend_u32(a,b,y,64);
    for (int i=0; i<64; ++i) printf("%08x %08x %08x\n",a[i],b[i],y[i]);
}
