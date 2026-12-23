from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from stage_fabric import stage, GLOBAL, OVERWORLD


class StageTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.src = Path(temp.name)/"backup"
        self.out = Path(temp.name)/"fabric"
        (self.src/OVERWORLD).mkdir(parents=True)
        (self.src/"world/level.dat").write_bytes(b"level")
        (self.src/"server.json").write_text('{"mcVersion":"26.3"}')
        (self.src/"server.properties").write_bytes(
            b"online-mode=true\nserver-ip=127.0.0.1\nenable-rcon=false\nenable-query=false\nwhite-list=true\n")
        (self.src/"whitelist.json").write_bytes(b"[]")
        for name in GLOBAL:
            (self.src/OVERWORLD/name).write_bytes(name.encode())

    def test_extract_without_executing_server(self):
        from prepare_fabric import extract_server
        import hashlib
        import zipfile
        for digest, name in (("bad", "sample.jar"), ("bad", "../escape.jar"),
                             (hashlib.sha256(b"example").hexdigest(), "lib/sample.jar")):
            with zipfile.ZipFile(self.src/"server.jar", "w") as jar:
                jar.writestr("META-INF/libraries.list", f"{digest}\tid\t{name}\n")
                jar.writestr("META-INF/libraries/"+name, b"example")
                jar.writestr("META-INF/versions.list", "")
            if digest == "bad":
                with self.assertRaises(ValueError):
                    extract_server(self.src)
            else:
                extract_server(self.src)
                self.assertEqual((self.src/"libraries/lib/sample.jar").read_bytes(), b"example")
        self.assertFalse((self.src/"escape.jar").exists())

    def test_preview_and_copy_are_separate(self):
        for name in ("paper.jar","eula.txt","world/session.lock"):
            (self.src/name).write_bytes(b"excluded")
        self.assertEqual(stage(self.src,self.out), ("26.3",8))
        self.assertFalse(self.out.exists())
        stage(self.src,self.out,True)
        for name in GLOBAL:
            self.assertEqual((self.out/"world/data/minecraft"/name).read_bytes(),(self.src/OVERWORLD/name).read_bytes())
            self.assertFalse((self.out/OVERWORLD/name).exists())
        self.assertTrue((self.out/"whitelist.json").is_file())
        for name in ("paper.jar","eula.txt","world/session.lock"):
            self.assertFalse((self.out/name).exists())
        with self.assertRaises(FileExistsError):
            stage(self.src,self.out,True)

    def test_collision(self):
        dest = self.src/"world/data/minecraft"
        dest.mkdir(parents=True)
        (dest/"weather.dat").write_bytes(b"conflict")
        with self.assertRaises(ValueError):
            stage(self.src,self.out,True)
        self.assertFalse(self.out.exists())

    def test_interruption(self):
        with patch("stage_fabric.shutil.copyfileobj",side_effect=OSError("interrupted")):
            with self.assertRaises(OSError):
                stage(self.src,self.out,True)
        self.assertFalse(self.out.exists())
        self.assertTrue((self.src/"world/level.dat").exists())

    def test_old_layout(self):
        (self.src/"world_nether").mkdir()
        with self.assertRaises(ValueError):
            stage(self.src,self.out,True)

    def test_no_unprotected_destination(self):
        (self.src/"whitelist.json").unlink()
        with self.assertRaises(ValueError):
            stage(self.src,self.out,True)
