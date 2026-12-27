// Compiled into programs that call system(), on systems other than Windows. A generator of tests is
// usually written for Windows: system("bai.exe"), system("fc bai.out bai.ans > nul"). The shell of a
// Mac has an `fc` of its own that compares nothing and always succeeds, so a wrong answer would look
// right. Other commands reach the shell as they are.
#include <cctype>
#include <cstdlib>
#include <cstring>
#include <dlfcn.h>
#include <string>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

namespace {
// `fc` compares as the one of Windows does for text: line by line, without looking at how lines end.
const char *const rustblock_functions = R"RB(
PATH="$PATH:."
fc() {
    rb_c=0; rb_w=0
    while [ $# -gt 0 ]; do
        case "$1" in
            /[cC]) rb_c=1; shift ;;
            /[wW]) rb_w=1; shift ;;
            /[aAbBlLnNtTuU]|/[lL][bB]*|/[0-9]*) shift ;;
            *) break ;;
        esac
    done
    for rb_f in "$1" "$2"; do
        if [ ! -f "$rb_f" ] || [ ! -r "$rb_f" ]; then
            echo "FC: cannot open $rb_f - No such file or folder"
            return 2
        fi
    done
    echo "Comparing files $1 and $2"
    LC_ALL=C awk -v c="$rb_c" -v w="$rb_w" '
        function plain(s) {
            sub(/\r$/, "", s)
            if (c) s = tolower(s)
            if (w) { gsub(/[ \t]+/, " ", s); sub(/^ /, "", s); sub(/ $/, "", s) }
            return s
        }
        BEGIN {
            a = ARGV[1]; b = ARGV[2]
            if (a !~ /^\//) a = "./" a
            if (b !~ /^\//) b = "./" b
            while (1) {
                x = ""; y = ""
                p = (getline x < a) > 0; q = (getline y < b) > 0
                if (!p && !q) break
                n++
                if (p != q || plain(x) "" != plain(y) "") {
                    bad = 1
                    if (++shown > 10) { print "..."; break }
                    print "***** " ARGV[1] " (" n ")"; if (p) print x
                    print "***** " ARGV[2] " (" n ")"; if (q) print y
                    print "*****"
                }
            }
            if (!bad) print "FC: no differences encountered"
            exit bad + 0
        }' "$1" "$2"
}
cls() { clear; }
pause() {
    printf 'Press any key to continue . . . '
    if [ -t 0 ]; then
        rb_t=$(stty -g); stty -icanon -echo
        dd bs=1 count=1 >/dev/null 2>&1
        stty "$rb_t"
    else
        read -r rb_t
    fi
    echo
}
del() {
    while :; do case "$1" in /[a-zA-Z]) shift ;; *) break ;; esac; done
    rm -f -- "$@"
}
copy() {
    while :; do case "$1" in /[a-zA-Z]|-[yY]) shift ;; *) break ;; esac; done
    cp -- "$@"
}
)RB";

std::string rustblock_lower(std::string text) {
    for (char &c : text) c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    return text;
}

bool rustblock_there(const std::string &path) { return access(path.c_str(), F_OK) == 0; }

bool rustblock_program(const std::string &name) {
    struct stat about;
    return name.find('/') == std::string::npos && stat(("./" + name).c_str(), &about) == 0 &&
           S_ISREG(about.st_mode) && access(("./" + name).c_str(), X_OK) == 0;
}

// The command for the shell. `windows` says whether anything in it was one of Windows.
std::string rustblock_translate(const std::string &from, bool &windows) {
    std::string to;
    bool first = true;     // The next word is a command.
    bool output = false;   // The next word is where the output goes.
    bool files = false;    // The words after fc, del and copy are files.
    std::size_t at = 0;
    while (at < from.size()) {
        const char c = from[at];
        if (std::strchr(" \t\r\n;&|<>()", c)) {
            to += c;
            at++;
            if (c == '>') output = true;
            else if (std::strchr(";&|()\n", c)) {
                // `2>&1` goes on with the same command.
                if (!(c == '&' && output)) first = true, files = false;
                output = false;
            } else if (c == '<') output = false;
            continue;
        }
        // One word, with what is in quotes.
        const std::size_t start = at;
        char quote = 0;
        std::string plain;
        bool simple = true;
        for (; at < from.size(); at++) {
            const char d = from[at];
            if (quote) {
                if (d == quote) quote = 0;
                else plain += d;
            } else if (d == '"' || d == '\'') {
                quote = d;
            } else if (std::strchr(" \t\r\n;&|<>()", d)) {
                break;
            } else {
                plain += d;
            }
            if (d == '$' || d == '`' || d == '*' || d == '?') simple = false;
        }
        const std::string word = from.substr(start, at - start);
        const std::string lower = rustblock_lower(plain);
        const bool target = output, command = first && !output;
        output = false;
        if (command) first = false;
        if (target && lower == "nul") {
            to += "/dev/null";
            windows = true;
            continue;
        }
        if (command && (lower == "fc" || lower == "cls" || lower == "pause" || lower == "del" ||
                        lower == "copy")) {
            to += lower;
            files = lower == "fc" || lower == "del" || lower == "copy";
            windows = true;
            continue;
        }
        const bool program =
            lower.size() > 4 && lower.compare(lower.size() - 4, 4, ".exe") == 0;
        const bool here = command && lower.compare(0, 2, ".\\") == 0;
        const bool slashes = files && plain.find('\\') != std::string::npos;
        // Windows also looks for a program in the folder itself. The shell then finds it last.
        if (command && simple && rustblock_program(plain)) windows = true;
        if (!simple || !(program || here || slashes)) {
            to += word;
            continue;
        }
        windows = true;
        for (char &d : plain)
            if (d == '\\') d = '/';
        if (program && !rustblock_there(plain)) plain.resize(plain.size() - 4);
        if (command && plain.find('/') == std::string::npos) plain = "./" + plain;
        to += '\'';
        for (const char d : plain) {
            if (d == '\'') to += "'\\''";
            else to += d;
        }
        to += '\'';
    }
    return to;
}
}  // namespace

extern "C" int system(const char *command) {
    using System = int (*)(const char *);
    static const System real = reinterpret_cast<System>(dlsym(RTLD_NEXT, "system"));
    if (!real) return -1;
    if (!command) return real(command);
    bool windows = false;
    const std::string translated = rustblock_translate(command, windows);
    if (!windows) return real(command);
    const int status = real((rustblock_functions + translated).c_str());
    // On Windows, system() returns the number itself.
    if (status == -1) return status;
    return WIFEXITED(status) ? WEXITSTATUS(status) : 128 + WTERMSIG(status);
}
