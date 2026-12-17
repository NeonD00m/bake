"""Validate a Bake release tag and package the binaries produced by Cargo."""

import argparse
import json
import platform
import subprocess
import tarfile
import tempfile
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile


ROOT = Path(__file__).resolve().parents[2]
MANIFEST_DIRS = {
    "todo": "todoCli",
    "palmtree": "palmtree",
    "spaghetti": "spaghetti",
    "butternut": "butternut",
    "bake-mcp": "bake-mcp",
}
PLATFORMS = {
    ("Windows", "amd64"): "windows-x64",
    ("Linux", "x86_64"): "linux-x64",
    ("Darwin", "arm64"): "macos-arm64",
}


def cargo_metadata():
    return json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"],
        cwd=ROOT,
    ))


def package_version(metadata, name):
    manifest = ROOT / MANIFEST_DIRS[name] / "Cargo.toml"
    for package in metadata["packages"]:
        if (package["id"] in metadata["workspace_members"]
                and package["name"] == name
                and Path(package["manifest_path"]).resolve() == manifest):
            return package["version"]
    raise SystemExit(f"Could not find workspace package {name} at {manifest}")


def resolve_tag(tag):
    name, separator, tagged_version = tag.partition("-v")
    if not separator or name not in MANIFEST_DIRS:
        raise SystemExit(f"Unrecognized package tag: {tag}")
    version = package_version(cargo_metadata(), name)
    if tagged_version != version:
        raise SystemExit(f"{tag}: {name} Cargo.toml declares {version}")
    print(f"package={name}")
    print(f"version={version}")


def write_archive(archive, binary, license_file):
    if archive.suffix == ".zip":
        with ZipFile(archive, "w", compression=ZIP_DEFLATED) as bundle:
            bundle.write(binary, binary.name)
            bundle.write(license_file, license_file.name)
    else:
        with tarfile.open(archive, "w:gz") as bundle:
            bundle.add(binary, arcname=binary.name)
            bundle.add(license_file, arcname=license_file.name)


def verify_archive(archive, directory, binary_name, name, version):
    expected = sorted([binary_name, "LICENSE"])
    if archive.suffix == ".zip":
        with ZipFile(archive) as bundle:
            if sorted(bundle.namelist()) != expected:
                raise SystemExit(f"{archive.name}: expected {expected}")
            bundle.extractall(directory)
    else:
        with tarfile.open(archive) as bundle:
            if sorted(bundle.getnames()) != expected:
                raise SystemExit(f"{archive.name}: expected {expected}")
            bundle.extractall(directory, filter="data")

    output = subprocess.check_output(
        [directory / binary_name, "--version"], cwd=directory, text=True, timeout=15,
    ).strip()
    if output not in {f"{name} {version}", f"Version - {version}"}:
        raise SystemExit(f"{archive.name}: expected version {version}, got {output!r}")


def package_binaries(platform_name, output, selected_package):
    host = (platform.system(), platform.machine().lower())
    if PLATFORMS.get(host) != platform_name:
        raise SystemExit(f"Cannot label binaries from {host} as {platform_name}")
    metadata = cargo_metadata()
    release_dir = Path(metadata["target_directory"]) / "release"
    windows = platform_name == "windows-x64"
    extension = ".zip" if windows else ".tar.gz"
    names = [selected_package] if selected_package else MANIFEST_DIRS
    output.mkdir(parents=True, exist_ok=True)

    for name in names:
        version = package_version(metadata, name)
        binary = release_dir / (f"{name}.exe" if windows else name)
        if not binary.is_file():
            raise SystemExit(f"Missing release binary: {binary}")
        archive_name = f"{name}-{version}-{platform_name}{extension}"
        with tempfile.TemporaryDirectory(dir=output) as scratch:
            archive = Path(scratch) / archive_name
            write_archive(archive, binary, ROOT / "LICENSE")
            verify_archive(archive, Path(scratch) / "extracted", binary.name, name, version)
            archive.replace(output / archive_name)
        print(f"Verified {archive_name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    tag = commands.add_parser("resolve-tag")
    tag.add_argument("tag")
    package = commands.add_parser("package")
    package.add_argument("--platform", choices=PLATFORMS.values(), required=True)
    package.add_argument("--output", type=Path, required=True)
    package.add_argument("--package", choices=MANIFEST_DIRS)
    args = parser.parse_args()

    if args.command == "resolve-tag":
        resolve_tag(args.tag)
    else:
        package_binaries(args.platform, args.output, args.package)


if __name__ == "__main__":
    main()
