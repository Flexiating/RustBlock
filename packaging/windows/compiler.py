#!/usr/bin/env python3
"""Makes the C++ compiler that comes with RustBlock on Windows, out of packages of MSYS2.

    compiler.py <folder for downloads> <output folder> <folder for licences>

It holds what compiling and debugging one C++ file needs: GCC, GDB with its Python, and the headers
and libraries of Windows. Everything else is left out, because students download this. The exact
packages are in compiler.txt, with their checksums. To take newer ones, change that file, then try
the result as `.claude/skills/compile-and-run/SKILL.md` says.

GCC only finds the headers of Windows when the folder that holds it is called `ucrt64`, so the
output folder needs that name.

Needs zstd, and objdump for Windows programs (binutils-mingw-w64-x86-64).
"""

import hashlib
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
PACKAGES = "https://repo.msys2.org/mingw/ucrt64/"
SOURCES = "https://repo.msys2.org/mingw/sources/"

PROGRAMS = ["g++.exe", "as.exe", "ld.exe", "gdb.exe"]
# `cc1` and `lto1` compile C and link-time optimised code.
COMPILER = ["cc1plus.exe", "collect2.exe", "lto-wrapper.exe", "liblto_plugin.dll", "*.o", "*.a", "include", "include-fixed"]
# What GDB and the code that shows vectors and maps import.
NO_PYTHON = [
    "test", "idlelib", "tkinter", "turtledemo", "turtle.py", "ensurepip", "venv", "pydoc_data",
    "asyncio", "sqlite3", "dbm", "curses", "unittest", "xml", "xmlrpc", "wsgiref", "http", "email",
    "multiprocessing", "concurrent", "config-*", "site-packages", "__pycache__", "lib-dynload",
    "ctypes", "logging", "json", "urllib", "zoneinfo", "_pyrepl", "pathlib", "compression",
]  # fmt: skip


def download(name, checksum, folder):
    path = folder / name
    if not path.is_file():
        with urllib.request.urlopen(PACKAGES + name) as answer:
            path.write_bytes(answer.read())
    if hashlib.sha256(path.read_bytes()).hexdigest() != checksum:
        path.unlink()
        sys.exit(f"{name} is not the file that compiler.txt names")
    return path


def copy(source, target):
    target.parent.mkdir(parents=True, exist_ok=True)
    if source.is_dir():
        shutil.copytree(source, target, dirs_exist_ok=True)
    else:
        shutil.copy2(source, target)


def needed(program):
    """The names of the DLLs that a program or DLL loads."""
    text = subprocess.check_output(["x86_64-w64-mingw32-objdump", "-p", program], text=True)
    return re.findall(r"DLL Name: (\S+)", text)


def main():
    downloads, output, licences = (Path(name) for name in sys.argv[1:4])
    if output.name != "ucrt64":
        sys.exit("The output folder must be called ucrt64")
    downloads.mkdir(parents=True, exist_ok=True)
    for folder in (output, licences):
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
    packages = [line.split() for line in (HERE / "compiler.txt").read_text().splitlines()]
    with tempfile.TemporaryDirectory() as temporary:
        for name, checksum, _ in packages:
            path = download(name, checksum, downloads)
            subprocess.check_call(["tar", "--zstd", "-xf", path, "-C", temporary])
        whole = Path(temporary) / "ucrt64"

        for name in PROGRAMS:
            copy(whole / "bin" / name, output / "bin" / name)
        [gcc] = (whole / "lib/gcc").glob("*/*")
        for pattern in COMPILER:
            for path in gcc.glob(pattern):
                copy(path, output / path.relative_to(whole))
        copy(whole / "include", output / "include")
        for path in whole.glob("lib/*"):
            # Import libraries of Windows and the parts of a program that start it.
            if path.suffix in (".a", ".o") and "python" not in path.name:
                copy(path, output / path.relative_to(whole))
        for name in ("etc/gdbinit", "share/gdb"):
            copy(whole / name, output / name)
        [printers] = whole.glob("share/gcc*")
        copy(printers / "python", output / printers.relative_to(whole) / "python")
        [python] = whole.glob("lib/python3.*")
        shutil.copytree(
            python, output / python.relative_to(whole), ignore=shutil.ignore_patterns(*NO_PYTHON)
        )
        # Python writes a warning when this folder is missing.
        (output / python.relative_to(whole) / "lib-dynload").mkdir()

        # Programs that students write are linked to the static libraries or to these DLLs.
        waiting = list(output.rglob("*.exe")) + list(output.rglob("*.dll"))
        waiting += [whole / "bin/libstdc++-6.dll", whole / "bin/libwinpthread-1.dll"]
        done = set()
        while waiting:
            program = waiting.pop()
            for name in needed(program):
                source = whole / "bin" / name
                if source.is_file() and name not in done:
                    done.add(name)
                    waiting.append(source)
                elif not source.is_file() and name.startswith("lib"):
                    sys.exit(f"{program.name} needs {name}, whose package is not in compiler.txt")
        for name in done | {"libstdc++-6.dll", "libwinpthread-1.dll"}:
            copy(whole / "bin" / name, output / "bin" / name)

        # Headers of Windows' newest interfaces, which are most of the size.
        for path in (output / "include").glob("windows.*.h"):
            path.unlink()
        for path in list(output.rglob("*.idl")) + list(output.rglob("__pycache__")):
            shutil.rmtree(path) if path.is_dir() else path.unlink()

        copy(whole / "share/licenses", licences)
    sources = sorted({SOURCES + source + ".src.tar.zst" for _, _, source in packages})
    (licences / "SOURCES-LICENSE").mkdir()
    (licences / "SOURCES-LICENSE" / "LICENSE").write_text(
        "The C++ compiler and debugger in the folder compiler are unchanged programs of MSYS2.\n"
        "Their source code, with the build scripts:\n\n" + "\n".join(sources) + "\n"
    )
    size = sum(path.stat().st_size for path in output.rglob("*") if path.is_file())
    print(f"{size >> 20} MB, {sum(1 for path in output.rglob('*') if path.is_file())} files")


main()
