"""Offline upgrade from a locally prepared Fabric installation. Keep the old tree intact."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
from uuid import UUID

from stage_fabric import check


def copy_state(source, dest, install=None):
    def verified_copy(src, dst):
        check(Path(src))
        shutil.copyfile(src, dst)
        with open(src,"rb") as a, open(dst,"rb") as b:
            if hashlib.file_digest(a,"sha256").digest() != hashlib.file_digest(b,"sha256").digest():
                raise ValueError("copy mismatch")
        return dst

    def reject_links(folder, entries):
        for entry in entries:
            check(Path(folder) / entry)
        return []

    if install is not None:
        shutil.copytree(install, dest, ignore=reject_links, copy_function=verified_copy)
    replaced = {"server.json","libraries","mods","versions",".fabric","server.jar",
                "fabric-server-launch.jar","logs","crash-reports"}
    for path in source.iterdir():
        if path.name in replaced:
            continue
        check(path)
        if path.is_dir():
            shutil.copytree(path, dest / path.name, ignore=reject_links, copy_function=verified_copy)
        else:
            verified_copy(path, dest / path.name)
    if not (dest / "world/level.dat").is_file():
        raise ValueError("missing world")


def upgrade(source, prepared, register):
    parent = source.parent.resolve(strict=True)
    if source.resolve(strict=True) != parent / str(UUID(source.name)) or parent.name != "hosted-servers":
        raise ValueError("expected hosted server directory")
    check(source)
    check(source / "server.json")
    manifest = json.loads((source / "server.json").read_bytes())
    plan = json.loads((prepared / "runtime/plan.json").read_bytes())
    version = plan["minecraft"]
    if not manifest.get("fabric") or manifest["id"] != source.name or plan["missing"]:
        raise ValueError("not a complete Fabric upgrade")
    old = manifest["mcVersion"]
    if tuple(map(int, version.split("."))) <= tuple(map(int, old.split("."))) or not version.startswith("26."):
        raise ValueError("expected newer 26.x release")
    for path in (source / "mods").iterdir():
        if "mods/" + path.name not in manifest["fabric"]["artifacts"]:
            raise ValueError("unmanaged mods need review")
    backup_root = parent.parent / "fabric-backups"
    backup_root.mkdir(exist_ok=True)
    check(backup_root)
    backup = backup_root / (source.name + "-" + old)
    if backup.exists() or backup.is_symlink():
        raise FileExistsError("backup already exists")
    manifest["fabric"] = json.loads((prepared / "installation.json").read_bytes())
    manifest["mcVersion"] = version
    if manifest["fabric"]["loader"] != plan["loader"]:
        raise ValueError("loader mismatch")

    with tempfile.TemporaryDirectory(dir=parent, prefix=".upgrade-") as tmp:
        dest = Path(tmp) / "server"
        copy_state(source, dest, prepared / "install")
        (dest / "server.json").write_text(json.dumps(manifest), encoding="utf-8")
        source.rename(backup)
        try:
            dest.rename(source)
            subprocess.run([register, parent.parent, source.name], check=True)
        except Exception:
            if source.exists():
                source.rename(dest)
            backup.rename(source)
            raise
    print("Upgraded", old, "to", version, "with backup")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("prepared", type=Path)
    parser.add_argument("register", type=Path)
    args = parser.parse_args()
    upgrade(args.source.absolute(), args.prepared.resolve(strict=True), args.register.resolve(strict=True))
