"""Prepare a fresh server from Airplane's verified server Mod stage. Never starts the game."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import urllib.request
from urllib.parse import urlsplit


def fetch(url, host, limit=8 << 20):
    if urlsplit(url).netloc != host or not url.startswith("https://"):
        raise ValueError("unexpected distribution origin")
    with urllib.request.urlopen(url, timeout=90) as response:
        if urlsplit(response.url).netloc != host or not response.url.startswith("https://"):
            raise ValueError("unexpected redirect")
        data = response.read(limit + 1)
    if len(data) > limit:
        raise ValueError("response too large")
    return data


def verified(data, algorithm, expected):
    if hashlib.new(algorithm, data).hexdigest() != expected.lower():
        raise ValueError("artifact hash mismatch")
    return data


def install(root, java):
    if {p.name for p in root.iterdir()} != {"mods", "plan.json"}:
        raise ValueError("expected a fresh server stage")
    plan = json.loads((root / "plan.json").read_bytes())
    mc, loader = plan["minecraft"], plan["loader"]
    if plan["missing"] or not all(re.fullmatch(r"[0-9]+(?:\.[0-9]+)+", v) for v in (mc, loader)):
        raise ValueError("incomplete plan")
    manifest = json.loads(fetch("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json", "piston-meta.mojang.com"))
    meta = next(m for m in manifest["versions"] if m["id"] == mc and m["type"] == "release")
    server = json.loads(verified(fetch(meta["url"], "piston-meta.mojang.com"), "sha1", meta["sha1"]))["downloads"]["server"]
    jar = verified(fetch(server["url"], "piston-data.mojang.com", 128 << 20), "sha1", server["sha1"])
    if len(jar) != server["size"]:
        raise ValueError("server size mismatch")
    installers = json.loads(fetch("https://meta.fabricmc.net/v2/versions/installer", "meta.fabricmc.net"))
    url = next(i["url"] for i in installers if i["stable"])
    host = "maven.fabricmc.net"
    checksum = fetch(url + ".sha256", host, 256).decode().strip()
    installer = verified(fetch(url, host), "sha256", checksum)
    for name, data in [("server.jar", jar), ("installer.jar", installer)]:
        with (root / name).open("xb") as output:
            output.write(data)
    subprocess.run([java, "-jar", "installer.jar", "server", "-mcversion", mc, "-loader", loader],
                   cwd=root, check=True, timeout=180)
    if not (root / "fabric-server-launch.jar").is_file():
        raise RuntimeError("installer did not produce a launcher")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("stage", type=Path)
    parser.add_argument("java", type=Path)
    args = parser.parse_args()
    install(args.stage.resolve(strict=True), args.java.resolve(strict=True))
