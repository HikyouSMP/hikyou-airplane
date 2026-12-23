# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Prepare an isolated Fabric world from a STOPPED, offline Airplane Paper backup.
Dry-run by default. No downloads, game launch, EULA acceptance or in-place changes.
https://docs.papermc.io/paper/migration/
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import tempfile

GLOBAL = {"game_rules.dat", "scheduled_events.dat", "wandering_trader.dat",
          "weather.dat", "world_gen_settings.dat"}
OVERWORLD = Path("world/dimensions/minecraft/overworld/data/minecraft")
ACCESS = {"ops.json", "whitelist.json", "banned-ips.json", "banned-players.json"}
MODS = ["polymer", "fabric-api", "lithium", "ferrite-core", "krypton", "debugify", "spark"]


def check(path):
    info = path.lstat()
    if (stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & 0x400
            or not (stat.S_ISDIR(info.st_mode) or stat.S_ISREG(info.st_mode))):
        raise ValueError("Linked or special file in backup")
    return info


def plan(root):
    check(root)
    for name in ("server.json", "server.properties", "world"):
        check(root / name)
    version = json.loads((root / "server.json").read_text(encoding="utf-8"))["mcVersion"]
    if not re.fullmatch(r"26\.[1-9]\d*(?:\.\d+)?", version):
        raise ValueError("Only 26.x release layouts are supported")
    props = (root / "server.properties").read_bytes()
    values = {}
    for line in props.decode("latin1").splitlines():
        if not line.strip() or line.lstrip().startswith(("#", "!")):
            continue
        key, sep, value = line.partition("=")
        if not sep or not re.fullmatch("[a-z0-9.-]+", key) or key in values or line.endswith("\\"):
            raise ValueError("Ambiguous server.properties")
        values[key] = value
    if (values.get("level-name", "world") != "world" or values.get("server-ip") != "127.0.0.1"
            or values.get("online-mode") != "true" or values.get("enable-rcon") != "false"
            or values.get("enable-query") != "false" or values.get("management-server-enabled","false") != "false"):
        raise ValueError("Expected a loopback-only authenticated Airplane server")
    if any(os.path.lexists(root / p) for p in ("world_nether","world_the_end","world/DIM1","world/DIM-1")):
        raise ValueError("Split or mixed world layout: manual review required")
    files = {}
    def visit(rel):
        if len(rel.parts)>64 or len(files)>=500000:
            raise ValueError("Backup exceeds migration limits")
        source = root / rel
        info = check(source)
        if stat.S_ISDIR(info.st_mode):
            for child in source.iterdir():
                visit(rel / child.name)
            return
        if rel == Path("world/session.lock"):
            return
        target = Path("world/data/minecraft") / rel.name if rel.parent == OVERWORLD and rel.name in GLOBAL else rel
        if target in files:
            raise ValueError("Conflicting global world data: " + target.name)
        files[target] = (rel, info.st_size, info.st_mtime_ns)
    visit(Path("world"))
    if Path("world/level.dat") not in files or not any(
            source.is_relative_to("world/dimensions/minecraft/overworld")
            for source, _, _ in files.values()):
        raise ValueError("Incomplete or unsupported world")
    for name in ACCESS | {"server.properties"}:
        if os.path.lexists(root / name):
            if not stat.S_ISREG(check(root/name).st_mode):
                raise ValueError("Invalid access file")
            visit(Path(name))
    if values.get("white-list")=="true" and Path("whitelist.json") not in files:
        raise ValueError("Missing whitelist")
    return version, files


def stage(root, destination, apply=False):
    if os.path.lexists(destination):
        raise FileExistsError(destination)
    if destination.resolve().is_relative_to(root.resolve()):
        raise ValueError("Output cannot be inside the backup")
    version, files = plan(root)
    if not apply:
        return version, len(files)
    with tempfile.TemporaryDirectory(dir=destination.parent, prefix=".fabric-") as temp:
        output = Path(temp) / "server"
        output.mkdir()
        for target, (source, size, _) in files.items():
            dest = output / target
            dest.parent.mkdir(parents=True, exist_ok=True)
            with (root/source).open("rb") as src, dest.open("xb") as dst:
                shutil.copyfileobj(src, dst)
            with (root/source).open("rb") as src, dest.open("rb") as dst:
                if dest.stat().st_size != size or hashlib.file_digest(src,"sha256").digest() != hashlib.file_digest(dst,"sha256").digest():
                    raise ValueError("Copy verification failed")
        if plan(root) != (version, files):
            raise ValueError("Backup changed while staging")
        (output / "fabric-plan.json").write_text(json.dumps({
            "minecraft": version, "loader":"fabric", "requestedProjects":MODS,
            "status":"world-only", "requires":["server-runtime","verified-mods","presence-replacement","eula"]
        },indent=2), encoding="utf-8")
        if os.path.lexists(destination):
            raise FileExistsError(destination)
        output.rename(destination)
    return version, len(files)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backup", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--apply", action="store_true")
    args = parser.parse_args()
    mc, count = stage(args.backup, args.destination, args.apply)
    print("Staged world only" if args.apply else "Preview only", mc, count, "files")
