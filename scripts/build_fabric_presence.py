"""Compile with the target server's own API, not placeholder ABI classes."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile
import json


def build(stage, jdk):
    source = Path(__file__).resolve().parents[1] / "src-tauri/presence/fabric"
    descriptor = json.loads((source / "fabric.mod.json").read_text())
    mc = json.loads((stage / "plan.json").read_bytes())["minecraft"]
    descriptor["depends"]["minecraft"] = mc
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        classes = work / "classes"
        jars = [stage / f"versions/{mc}/server-{mc}.jar", *(stage / "libraries").rglob("*.jar")]
        with zipfile.ZipFile(stage / "mods/P7dR8mSH.jar") as api:
            for path in api.namelist():
                if path.startswith(("META-INF/jars/fabric-api-base-", "META-INF/jars/fabric-lifecycle-events-v1-")):
                    jar = work / Path(path).name
                    jar.write_bytes(api.read(path))
                    jars.append(jar)
        subprocess.run([jdk / "bin/javac", "-proc:none", "--release", "25", "-classpath",
                        os.pathsep.join(map(str, jars)), "-d", classes, source / "FabricPresence.java"], check=True)
        with zipfile.ZipFile(stage / "hikyou-presence.jar", "x") as out:
            out.writestr("fabric.mod.json", json.dumps(descriptor))
            for path in classes.rglob("*.class"):
                out.write(path, path.relative_to(classes))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("stage", type=Path)
    parser.add_argument("jdk", type=Path)
    args = parser.parse_args()
    build(args.stage.resolve(strict=True), args.jdk.resolve(strict=True))
