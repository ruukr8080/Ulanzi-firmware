"""Print third-party notices for the default Fedora desktop release."""

import json
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path


HERE = Path(__file__).resolve().parent
TARGET = "x86_64-unknown-linux-gnu"
LICENSES = ("LICENSE", "LICENCE", "UNLICENSE", "COPYING")
NOTICES = ("COPYRIGHT", "NOTICE", "AUTHORS")

# These crates omit the workspace license files. Keep the upstream MIT
# option locally, pinned to the crate versions reviewed for this release.
EGUI = ("emilk/egui", "841a328ba2dd8f6996beb7189ebb7fc00e668a2a")  # 0.37.0
UPSTREAM = {
    ("accesskit", "0.25.2"): ("AccessKit/accesskit", "f3026222559c7f5f46d8f25cb7404de68eb149f0"),
    ("profiling", "1.0.18"): ("aclysma/profiling", "8271551172eb6fa4cba47369aedd93790c623df9"),
    **{
        (name, "0.37.0"): EGUI
        for name in (
            "ecolor", "eframe", "egui", "egui-winit", "egui_glow", "emath",
            "epaint", "epaint_default_fonts",
        )
    },
}


def cargo(command, *args):
    return subprocess.check_output(
        ["cargo", command, "--locked", "--color", "never", *args],
        cwd=HERE.parent, encoding="utf-8",
    )


def dependencies():
    # metadata alone can include dev dependencies and their extra features.
    metadata = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))
    tree = cargo("tree", "--target", TARGET, "--edges", "normal", "--prefix", "none", "--format", "{p}")
    keys = {tuple(line.split()[:2]) for line in tree.splitlines()}
    packages = {}
    for package in metadata["packages"]:
        key = package["name"], "v" + package["version"]
        if key in keys:
            if key in packages:
                raise SystemExit(f"Ambiguous Cargo package: {key}")
            packages[key] = package
    if keys != packages.keys() or len(keys) < 2:
        raise SystemExit("Could not match the release dependency tree to Cargo metadata")
    for key in sorted(packages):
        if packages[key]["id"] != metadata["resolve"]["root"]:
            yield packages[key]


def notices(package):
    name, version = package["name"], package["version"]
    root = Path(package["manifest_path"]).parent
    files = {
        f for f in root.iterdir()
        if f.is_file() and f.name.upper().startswith(LICENSES + NOTICES)
    }
    if package["license_file"]:
        files.add(root / package["license_file"])
    if (name, version) in UPSTREAM:
        repo, revision = UPSTREAM[name, version]
        names = ["LICENSE-MIT"]
        if name == "accesskit":
            names.append("LICENSE.chromium")
        for filename in names:
            local = HERE / "licenses" / f"{repo.split('/')[-1]}-{filename}"
            yield f"https://github.com/{repo}/blob/{revision}/{filename}", local.read_text("utf-8")
    elif not package["license_file"] and not any(f.name.upper().startswith(LICENSES) for f in files):
        raise SystemExit(f"Missing license text for {name} {version}")

    if name == "epaint_default_fonts":
        fonts = root / "fonts"
        files.update(fonts / f for f in (
            "Hack-Regular.txt", "OFL.txt", "UFL.txt", "egui-icons.txt", "emoji-icon-font-mit-license.txt"
        ))
        # OFL and UFL files omit the copyright stored in the TrueType name table.
        for font, notice in (
            ("Ubuntu-Light.ttf", "Copyright 2011 Canonical Ltd.  Licensed under the Ubuntu Font Licence 1.0"),
            ("NotoEmoji-Regular.ttf", "Copyright 2013 Google Inc. All Rights Reserved."),
        ):
            if notice.encode("utf-16be") not in (fonts / font).read_bytes():
                raise SystemExit(f"Review updated copyright in {font}")
            yield f"fonts/{font}", notice
    if name == "tracing-core":
        files.add(root / "src/spin/LICENSE")
    if name == "wayland-client" or name.startswith("wayland-protocols"):
        files.update(root.rglob("COPYING*"))
        files.update(root.glob("*/LICENSES/*.txt"))
        for xml in sorted(root.rglob("*.xml")):
            notice = ET.parse(xml).findtext("copyright")
            if notice:
                yield xml.relative_to(root), notice
    for path in sorted(files):
        yield path.relative_to(root), path.read_text("utf-8")

    # Some authors put their copyright only in Rust source headers.
    copyrights = set()
    for source in sorted((root / "src").rglob("*.rs")):
        text = source.read_text("utf-8")
        copyrights.update(re.findall(r"^// ([Cc]opyright .+)$", text, re.M))
        if "BEGINNING OF W3C LICENSE" in text:
            start = text.index("// This file contains")
            end = text.index("\n", text.index("END OF W3C SHORT NOTICE"))
            yield source.relative_to(root), text[start:end]
    if copyrights:
        yield "Source copyright notices", "\n".join(sorted(copyrights))


def main():
    lines = [
        f"Neuzot Dial Desktop — third-party notices ({TARGET})",
        "Normal Cargo dependencies and their declared licenses.",
        "Numbers refer to the original texts below.\n",
    ]
    texts = {}
    for package in dependencies():
        label = f"{package['name']} {package['version']}"
        lines.append(f"{label}   {package['license'] or 'See license file'}")
        for source, text in notices(package):
            text = text.strip()
            if not text:
                raise SystemExit(f"Empty notice for {label}: {source}")
            number = texts.setdefault(text, len(texts) + 1)
            lines.append(f"    [{number}] {source}")
    for text, number in texts.items():
        lines.append(f"\n[{number}]\n{text}")
    sys.stdout.buffer.write(("\n".join(lines) + "\n").encode("utf-8"))


if __name__ == "__main__":
    main()
