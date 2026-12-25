#!/usr/bin/env python3
"""Writes the licence texts of everything inside RustBlock to one file.

    licences.py <target triple>[,<target triple>] <output> [<name>=<folder or file> ...]

The extra names are for programs beside RustBlock, such as the C++ compiler on Windows.
"""

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAMES = ("licen", "copying", "notice", "copyright", "unlicense")


def texts(folder):
    """The licence files of `folder`, also of those in it."""
    if folder.is_file():
        return [folder]
    files = [p for p in folder.rglob("*") if p.is_file() and p.name.lower().startswith(NAMES)]
    return sorted(p for p in files if p.suffix not in (".rs", ".py", ".html"))


def packages(target):
    """Every package that is compiled into the program for `target`."""
    command = ["cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", target]
    data = json.loads(subprocess.check_output(command, cwd=ROOT))
    all_packages = {package["id"]: package for package in data["packages"]}
    links = {
        node["id"]: [
            dep["pkg"]
            for dep in node["deps"]
            if any(kind["kind"] is None for kind in dep["dep_kinds"])
        ]
        for node in data["resolve"]["nodes"]
    }
    waiting, seen = [data["resolve"]["root"]], set()
    while waiting:
        package = waiting.pop()
        if package not in seen:
            seen.add(package)
            waiting.extend(links[package])
    return [all_packages[package] for package in seen]


def main():
    targets, output, extra = sys.argv[1], Path(sys.argv[2]), sys.argv[3:]
    parts = []
    found = {}
    for target in targets.split(","):
        for package in packages(target):
            found[package["name"], package["version"]] = package
    # Many packages share one text, so each text is written once, with all their names.
    shared = {}
    missing = []
    for (name, version), package in sorted(found.items()):
        folder = Path(package["manifest_path"]).parent
        if name.startswith("rustblock"):
            continue
        title = f"{name} {version} ({package['license'] or 'see text'})"
        files = [p for p in texts(folder) if len(p.relative_to(folder).parts) == 1]
        # A package from a repository with several has its licence one or two folders up.
        for parent in list(folder.parents)[:2]:
            files = files or [p for p in parent.iterdir() if p.is_file() and p.name.lower().startswith(NAMES)]
        if not files:
            missing.append(f"{title}  {package['repository'] or ''}")
        for file in files:
            text = file.read_text("utf-8", "replace").strip()
            shared.setdefault(" ".join(text.split()), (text, []))[1].append(title)
    own = [
        ("IBM Plex, the fonts", ROOT / "assets/fonts/LICENSE.txt"),
        ("Lucide, the icons", ROOT / "assets/icons/LICENSE.txt"),
    ]
    for entry in extra:
        name, _, path = entry.partition("=")
        own.append((name, Path(path)))
    for name, path in own:
        files = texts(path)
        if not files:
            sys.exit(f"no licence found for {name} in {path}")
        for file in files:
            parts.append((name, file.read_text("utf-8", "replace").strip()))
    parts += [("\n".join(sorted(set(names))), text) for text, names in shared.values()]
    if missing:
        parts.append(("Packages that come without a text. Their licence is named here.", "\n".join(missing)))
    line = "=" * 80
    whole = "RustBlock contains or comes with the works below. Each belongs to its authors.\n"
    for name, text in parts:
        whole += f"\n{line}\n{name}\n{line}\n\n{text}\n"
    # Notepad on older Windows needs these line ends.
    output.write_text(whole, "utf-8", newline="\r\n" if "windows" in targets else "\n")
    print(f"{len(found)} packages, {len(missing)} without a text, {len(whole) // 1024} KB")


main()
