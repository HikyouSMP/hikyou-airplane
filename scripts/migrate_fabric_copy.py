"""Offline migration. Requires a stopped source and explicit acceptance for the new copy."""
import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import subprocess
import tempfile
import uuid

from stage_fabric import stage, check
from prepare_fabric import prepare_runtime


def prepare(mc, runtime, dest, tools, jdk):
    subprocess.run([tools / "fabric_stage", mc, runtime], check=True)
    return prepare_runtime(runtime, dest, jdk)


def migrate(source, jdk, tools):
    source = source.absolute()
    parent = source.parent
    check(parent)
    check(source)
    if parent.name != "hosted-servers":
        raise ValueError("expected Airplane hosted server")
    check(source / "server.json")
    manifest = json.loads((source / "server.json").read_bytes())
    if (manifest["id"] != source.name or manifest["mcVersion"] != "26.3"
            or manifest.get("fabric") or manifest["javaMajor"] != 25):
        raise ValueError("expected a 26.3 Paper server using Java 25")
    name = manifest["name"] + " (Fabric)"
    for sibling in parent.iterdir():
        if (sibling / "server.json").is_file():
            metadata = json.loads((sibling / "server.json").read_bytes())
            if metadata["groupId"] == manifest["groupId"] and metadata["name"] == name:
                raise ValueError("copy already exists")
    new_id = str(uuid.uuid4())
    with tempfile.TemporaryDirectory(dir=parent, prefix=".migration-") as temporary:
        work = Path(temporary)
        dest = work / "copy"
        runtime = work / "runtime"
        mc, count = stage(source, dest, True)
        fabric = prepare(mc, runtime, dest, tools, jdk)
        now = datetime.now(timezone.utc).isoformat()
        manifest.update(id=new_id, name=name, createdAt=now, eulaAcceptedAt=now, plugins=[],
                        paperBuild=0, paperSha256="", fabric=fabric)
        (dest / "server.json").write_text(json.dumps(manifest), encoding="utf-8")
        (dest / "eula.txt").write_text("eula=true\n", encoding="ascii")
        (dest / "fabric-plan.json").unlink()
        dest.rename(parent / new_id)
    print("Verified world files:", count, "Runtime files:", len(fabric["artifacts"]))
    subprocess.run([tools / "register_fabric", parent.parent, new_id], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("jdk", type=Path)
    parser.add_argument("tools", type=Path)
    parser.add_argument("--accept-eula", action="store_true", required=True)
    args = parser.parse_args()
    migrate(args.source, args.jdk.resolve(strict=True), args.tools.resolve(strict=True))
