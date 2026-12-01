import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..")))

import rusty_py_bridge
from rusty_py_bridge.importer import RustyFinder


class TestRustyPyBridge(unittest.TestCase):
    def tearDown(self):
        rusty_py_bridge.uninstall_hook()

    def test_install_and_uninstall_hook(self):
        rusty_py_bridge.install_hook()
        self.assertTrue(any(isinstance(f, RustyFinder) for f in sys.meta_path))

        rusty_py_bridge.uninstall_hook()
        self.assertFalse(any(isinstance(f, RustyFinder) for f in sys.meta_path))

    def test_finder_discovers_only_rusty_extension(self):
        finder = RustyFinder()
        self.assertEqual(finder.EXTENSIONS, [".rusty"])

        with tempfile.TemporaryDirectory() as tmpdir:
            rusty_file = os.path.join(tmpdir, "sample_mod.rusty")
            with open(rusty_file, "w", encoding="utf-8") as f:
                f.write("def hello() { return 42 }\n")

            spec = finder.find_spec("sample_mod", [tmpdir])
            self.assertIsNotNone(spec)
            self.assertEqual(spec.origin, rusty_file)

            rsty_file = os.path.join(tmpdir, "ignored_mod.rsty")
            with open(rsty_file, "w", encoding="utf-8") as f:
                f.write("def hello() { return 1 }\n")
            self.assertIsNone(finder.find_spec("ignored_mod", [tmpdir]))

    def test_runtime_eval_via_cdll(self):
        rt = rusty_py_bridge.RustyRuntime()
        if rt._lib is not None:
            res = rt.eval("def mul(a, b = 3) { return a * b }\nreturn mul(14)")
            self.assertEqual(res, 42)


if __name__ == "__main__":
    unittest.main()

