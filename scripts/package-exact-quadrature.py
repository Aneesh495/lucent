#!/usr/bin/env python3
"""Reproducible standalone source archive for exact rational quadrature."""
import argparse
import hashlib
import io
from pathlib import Path
import re
import tarfile

ROOT = Path(__file__).resolve().parents[1]
FILES = (
    "LICENSE", "rust-toolchain.toml", "docs/exact-quadrature-study.md",
    "examples/quadrature-simpson.cert", "scripts/package-exact-quadrature.py",
    "src/exact_quadrature.rs", "src/exact_quadrature_certificate.rs",
    "src/exact_quadrature_codec.rs", "src/exact_quadrature_composite.rs",
    "src/bin/quadrature-study.rs",
    "tests/exact_quadrature.rs", "tests/exact_quadrature_certificate.rs",
    "tests/exact_quadrature_codec.rs", "tests/exact_quadrature_composite.rs",
    "tests/exact_quadrature_cli.rs", "tests/exact_quadrature_hard.rs",
)

MANIFEST = """[package]
name = "lucent"
version = "0.1.0"
edition = "2024"
license = "MIT"
default-run = "quadrature-study"

[dependencies]
num-bigint = "=0.4.6"
num-rational = "=0.4.2"
num-traits = "=0.2.19"
"""

LIBRARY = """pub mod exact {
    pub type Rational = num_rational::BigRational;
}
pub mod exact_quadrature;
pub mod exact_quadrature_certificate;
pub mod exact_quadrature_codec;
pub mod exact_quadrature_composite;
"""

ROOT_LOCK = """name = "lucent"
version = "0.1.0"
dependencies = [
 "num-bigint",
 "num-rational",
 "num-traits",
]"""
LOCK_NAMES = {"autocfg", "num-bigint", "num-integer", "num-rational", "num-traits"}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def reduced_lock():
    """Keep the exact selected registry versions and checksums from Cargo.lock."""
    header, *blocks = (ROOT / "Cargo.lock").read_text(encoding="utf-8").split("\n[[package]]\n")
    selected = {}
    for block in blocks:
        name = re.match(r'name = "([^"]+)"', block).group(1)
        if name in LOCK_NAMES:
            if name in selected:
                raise ValueError("ambiguous locked dependency")
            selected[name] = block.strip()
    if set(selected) != LOCK_NAMES:
        raise ValueError("required exact dependency absent")
    selected["lucent"] = ROOT_LOCK
    return (header.rstrip() + "\n\n" + "\n\n".join(
        "[[package]]\n" + selected[name] for name in sorted(selected)
    ) + "\n").encode("utf-8")


def create(output):
    entries = {name: (ROOT / name).read_bytes() for name in FILES}
    entries["Cargo.toml"] = MANIFEST.encode("utf-8")
    entries["Cargo.lock"] = reduced_lock()
    # Only the existing Rational type alias is needed by the copied core.
    entries["src/lib.rs"] = LIBRARY.encode("utf-8")
    entries["MANIFEST.sha256"] = "".join(
        f"{digest(data)}  {name}\n" for name, data in sorted(entries.items())
    ).encode("ascii")
    with tarfile.open(output, "w", format=tarfile.USTAR_FORMAT) as archive:
        for name, data in sorted(entries.items()):
            info = tarfile.TarInfo(name)
            info.size = len(data)
            info.mode = 0o644
            info.mtime = info.uid = info.gid = 0
            archive.addfile(info, io.BytesIO(data))
    print(f"{digest(output.read_bytes())}  {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    create(parser.parse_args().output)
