// Compiled into programs that RustBlock debugs, never into others. A program under a debugger shares
// the debugger's input and output, so this connects it to the Output panel before `main`.
#include <cstdio>
#include <cstdlib>
#include <fcntl.h>
#ifdef _WIN32
#include <io.h>
#define rustblock_open _open
#define rustblock_dup2 _dup2
#else
#include <unistd.h>
#define rustblock_open open
#define rustblock_dup2 dup2
#endif

namespace {
struct RustBlockStart {
    RustBlockStart() {
        const char *in = std::getenv("RUSTBLOCK_IN");
        const char *out = std::getenv("RUSTBLOCK_OUT");
        if (!in || !out) return;
        int input = rustblock_open(in, O_RDONLY);
        int output = rustblock_open(out, O_WRONLY);
        if (input >= 0) rustblock_dup2(input, 0);
        if (output >= 0) {
            rustblock_dup2(output, 1);
            rustblock_dup2(output, 2);
        }
        // A program that writes into a pipe would keep its prompts back.
        std::setvbuf(stdout, nullptr, _IONBF, 0);
    }
} rustblock_start;
}
