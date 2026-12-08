#define WIN32_LEAN_AND_MEAN
#include <windows.h>

/* No C runtime calls; link with /NODEFAULTLIB and use kernel32 imports only. */
int main(void)
{
    static const char msg[] = "E-01A: stdout, allocation, timing, exit\r\n";
    HANDLE out = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD written = 0;
    void *page;
    LARGE_INTEGER before, after, frequency;

    if (!WriteFile(out, msg, (DWORD)(sizeof(msg) - 1), &written, NULL) ||
        written != sizeof(msg) - 1) ExitProcess(2);
    page = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    if (!page) ExitProcess(3);
    *(volatile DWORD *)page = 0xE01A;
    if (*(volatile DWORD *)page != 0xE01A) ExitProcess(6);
    if (!QueryPerformanceFrequency(&frequency) ||
        !QueryPerformanceCounter(&before) ||
        !QueryPerformanceCounter(&after) || after.QuadPart < before.QuadPart)
        ExitProcess(4);
    if (!VirtualFree(page, 0, MEM_RELEASE)) ExitProcess(5);
    ExitProcess(0);
}


