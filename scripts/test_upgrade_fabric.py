import tempfile
import json
from pathlib import Path
import unittest
from unittest.mock import patch
from uuid import uuid4
from upgrade_fabric import upgrade


class UpgradeTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.src = root / "hosted-servers" / str(uuid4())
        self.backup = root / "fabric-backups" / (self.src.name + "-26.3")
        self.prepared = root / "prepared"
        for path in [self.src / "world", self.src / "mods", self.prepared / "install", self.prepared / "runtime"]:
            path.mkdir(parents=True)
        (self.src / "server.json").write_text(json.dumps(dict(id=self.src.name, mcVersion="26.3", fabric={"artifacts":{}})))
        (self.src / "world/level.dat").write_bytes(b"terrain")
        (self.src / "server.jar").write_bytes(b"old")
        (self.prepared / "install/server.jar").write_bytes(b"new")
        (self.prepared / "runtime/plan.json").write_text('{"minecraft":"26.4","loader":"x","missing":[]}')
        (self.prepared / "installation.json").write_text('{"loader":"x"}')

    @patch("upgrade_fabric.subprocess.run")
    def test_upgrade(self, register):
        upgrade(self.src,self.prepared,"register")
        register.assert_called_once()
        self.assertEqual((self.backup / "server.jar").read_bytes(),b"old")
        self.assertEqual((self.src / "server.jar").read_bytes(),b"new")
        self.assertEqual((self.src / "world/level.dat").read_bytes(), b"terrain")

    @patch("upgrade_fabric.subprocess.run", side_effect=OSError("registration failed"))
    def test_restore(self, register):
        with self.assertRaises(OSError):
            upgrade(self.src,self.prepared,"register")
        self.assertEqual((self.src / "server.jar").read_bytes(),b"old")
        self.assertEqual((self.src / "world/level.dat").read_bytes(), b"terrain")
