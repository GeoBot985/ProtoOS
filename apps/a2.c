#include <stdint.h>
static inline void report(uint64_t value) {
    register uint64_t command __asm__("rax") = 1;
    register uint64_t result __asm__("rbx") = value;
    __asm__ volatile ("int $0x83" : "+a"(command) : "b"(result) : "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "memory", "cc");
}
static inline void start(void) {
    register uint64_t command __asm__("rax") = 5;
    __asm__ volatile ("int $0x82" : "+a"(command) : : "rbx", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "memory", "cc");
}
static inline __attribute__((noreturn)) void finish(void) {
    register uint64_t command __asm__("rax") = 2;
    register uint64_t status __asm__("rbx") = 0;
    __asm__ volatile ("int $0x83" : "+a"(command) : "b"(status) : "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "memory", "cc");
    __builtin_unreachable();
}
__attribute__((noreturn, used)) void _start(void) {
    start();
    for (volatile uint64_t spin = 0; spin < 20000000; ++spin) __asm__ volatile ("pause");
    volatile uint64_t product = 1;
    for (uint64_t i = 1; i <= 10; ++i) product = (product * 33 + i) & 0xffffffffffffffffULL;
    report(product);
    finish();
}
