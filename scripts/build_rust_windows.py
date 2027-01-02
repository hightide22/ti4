"""Build a portable Windows Rust game folder from pinned local resources."""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

from fetch_assets import DESTINATION, ROOT, blob_hash

RESOURCE_PATH = Path("assets/source/asyncti4/src/main/resources")


def imports(path: Path) -> list[str]:
    """Read the PE import table without requiring a compiler utility."""
    data = path.read_bytes()
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\0\0":
        raise ValueError(f"Invalid PE file: {path}")
    sections, optional_size = struct.unpack_from("<H12xH", data, pe + 6)
    optional = pe + 24
    magic = struct.unpack_from("<H", data, optional)[0]
    directory = optional + {0x10B: 96, 0x20B: 112}[magic]
    import_rva = struct.unpack_from("<I", data, directory + 8)[0]
    table = optional + optional_size
    ranges = []
    for index in range(sections):
        size, rva, raw_size, raw = struct.unpack_from("<IIII", data, table + index * 40 + 8)
        ranges.append((rva, max(size, raw_size), raw))

    def offset(rva: int) -> int:
        for start, size, raw in ranges:
            if start <= rva < start + size:
                return raw + rva - start
        raise ValueError(f"Unmapped RVA in {path}")

    if not import_rva:
        return []
    pos = offset(import_rva)
    names = []
    while any(data[pos:pos + 20]):
        name_rva = struct.unpack_from("<I", data, pos + 12)[0]
        start = offset(name_rva)
        names.append(data[start:data.index(b"\0", start)].decode("ascii"))
        pos += 20
    return names


def stage_dlls(folder: Path, executables: list[Path]) -> None:
    system = Path(os.environ["SystemRoot"]) / "System32"
    search = [Path(p) for p in os.environ.get("PATH", "").split(os.pathsep) if p]
    pending = list(executables)
    while pending:
        for name in imports(pending.pop()):
            if name.lower().startswith(("api-ms-win-", "ext-ms-win-")) or (system / name).is_file():
                continue
            if (folder / name).is_file():
                continue
            source = next((p / name for p in search if (p / name).is_file()), None)
            if source is None:
                raise FileNotFoundError(f"Missing runtime DLL {name}")
            destination = folder / name
            shutil.copy2(source, destination)
            pending.append(destination)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "release/rust-windows/TI4")
    parser.add_argument("--toolchain")
    parser.add_argument("--target")
    parser.add_argument("--include-policy", action="store_true")
    args = parser.parse_args()
    if os.name != "nt":
        raise SystemExit("Build this bundle on Windows.")
    output = args.output.resolve()
    if output.exists():
        raise SystemExit(f"Output already exists, choose a new directory: {output}")
    command = ["cargo"] + ([f"+{args.toolchain}"] if args.toolchain else [])
    command += ["build", "--release", "--locked", "--manifest-path", str(ROOT / "rust/Cargo.toml"),
                "--features", "viewer", "--bins"]
    if args.target:
        command += ["--target", args.target]
    subprocess.run(command, cwd=ROOT, check=True)
    binaries = ROOT / "rust/target"
    if args.target:
        binaries /= args.target
    binaries /= "release"
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as temporary:
        stage = Path(temporary) / "TI4"
        stage.mkdir()
        executables = []
        for name in ("ti4-viewer", "simulate", "train"):
            destination = stage / f"{name}.exe"
            shutil.copy2(binaries / destination.name, destination)
            executables.append(destination)
        stage_dlls(stage, executables)
        manifest = json.loads((ROOT / "assets/resources.lock.json").read_text(encoding="utf-8"))
        for entry in manifest["files"]:
            relative = Path(entry["path"])
            if relative.is_absolute() or ".." in relative.parts:
                raise ValueError("Invalid resource path")
            source = DESTINATION / relative
            data = source.read_bytes()
            if len(data) != entry["size"] or blob_hash(data) != entry["sha"]:
                raise ValueError(f"Resource verification failed: {relative}")
            target = stage / RESOURCE_PATH / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, target)
        shutil.copytree(ROOT / "maps", stage / "maps")
        (stage / "data").mkdir()
        shutil.copy2(ROOT / "data/ai_faction_profiles.json", stage / "data")
        if args.include_policy:
            shutil.copy2(ROOT / "data/ai_neural_policy.json", stage / "data")
        (stage / "Play.cmd").write_text('@echo off\ncd /d "%~dp0"\nstart "" ti4-viewer.exe --setup\n',
                                        encoding="ascii")
        stage.rename(output)
    print(f"PASS: {output}")


if __name__ == "__main__":
    main()
