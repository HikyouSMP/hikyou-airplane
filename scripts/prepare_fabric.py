"""Build a complete isolated runtime. Never open the live world."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import zipfile
import shutil
import subprocess
from install_fabric_stage import install
from build_fabric_presence import build

def extract_server(runtime):
    # Never run the server to prepare a compiler classpath.
    with zipfile.ZipFile(runtime / "server.jar") as bundle:
        for group in ("libraries", "versions"):
            lines = bundle.read(f"META-INF/{group}.list").decode("utf-8").splitlines()
            for line in lines:
                digest, _, name = line.split("\t")
                if not name.endswith(".jar") or ":" in name or "\\" in name or any(
                        p in ("", ".", "..") for p in name.split("/")):
                    raise ValueError("invalid bundled jar path")
                data = bundle.read(f"META-INF/{group}/{name}")
                if hashlib.sha256(data).hexdigest() != digest:
                    raise ValueError("bundled jar checksum mismatch")
                path = runtime / group / name
                path.parent.mkdir(parents=True, exist_ok=True)
                if path.exists() and path.read_bytes() == data:
                    continue
                with path.open("xb") as out:
                    out.write(data)


def prepare_runtime(runtime, dest, jdk):
    install(runtime, jdk / "bin" / ("java.exe" if os.name == "nt" else "java"))
    extract_server(runtime)
    build(runtime, jdk)
    for item in ("libraries", "mods", "server.jar", "fabric-server-launch.jar"):
        (runtime / item).rename(dest / item)
    (runtime / "hikyou-presence.jar").rename(dest / "mods/hikyou-presence.jar")
    artifacts = {}
    for base in (dest / "libraries", dest / "mods"):
        for jar in base.rglob("*.jar"):
            with jar.open("rb") as stream:
                artifacts[jar.relative_to(dest).as_posix()] = hashlib.file_digest(stream,"sha256").hexdigest()
    for jar in dest.glob("*.jar"):
        with jar.open("rb") as stream:
            artifacts[jar.name] = hashlib.file_digest(stream,"sha256").hexdigest()
    return dict(loader=json.loads((runtime / "plan.json").read_bytes())["loader"], artifacts=artifacts)



def auto(runtime, dest, jdk, source):
    from upgrade_fabric import copy_state
    runtime, dest, jdk, source = map(Path, (runtime, dest, jdk, source))
    result = prepare_runtime(runtime, dest, jdk)
    # Resolve Fabric dependencies in isolation, without the user's world or EULA.
    java = jdk / "bin" / ("java.exe" if os.name == "nt" else "java")
    probe = runtime / "probe"
    shutil.copytree(dest, probe)
    subprocess.run([java, "-Djava.awt.headless=true", "-jar", "fabric-server-launch.jar", "--initSettings", "--nogui"],
                   cwd=probe, check=True, timeout=120)
    if not all((probe / name).is_file() for name in ("server.properties", "eula.txt")) or (probe/"world").exists():
        raise RuntimeError("Fabric did not complete isolated preflight")
    copy_state(source, dest)
    (runtime / "installation.json").write_text(json.dumps(result), encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("runtime", type=Path)
    parser.add_argument("dest", type=Path)
    parser.add_argument("jdk", type=Path)
    args = parser.parse_args()
    result = prepare_runtime(args.runtime, args.dest, args.jdk)
    (args.runtime / "installation.json").write_text(json.dumps(result), encoding="utf-8")
