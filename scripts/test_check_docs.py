"""Verify that the real documentation gate rejects mislabeled diagrams."""
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

SOURCE = pathlib.Path(__file__).resolve().with_name("check-docs.py")
SVG = "{http://www.w3.org/2000/svg}"


class DocumentationGateTests(unittest.TestCase):
    def test_swapped_node_labels_are_not_accepted_as_a_fresh_export(self):
        with tempfile.TemporaryDirectory() as scratch:
            checkout = pathlib.Path(scratch)
            scripts = checkout / "scripts"
            diagrams = checkout / "docs" / "diagrams"
            scripts.mkdir()
            diagrams.mkdir(parents=True)
            shutil.copyfile(SOURCE, scripts / SOURCE.name)
            (checkout / "README.md").write_text("# Sample\n")
            graph = 'digraph { a [label="Dispatcher"]; b [label="Worker"]; a -> b; }'
            fixture = subprocess.run(
                ["dot", "-Tsvg"], input=graph, text=True, capture_output=True,
                check=True, timeout=10,
            ).stdout
            for index in range(12):
                (diagrams / f"example{index}.dot").write_text(graph)
                (diagrams / f"example{index}.svg").write_text(fixture)

            cmd = [sys.executable, str(scripts / SOURCE.name)]
            fresh = subprocess.run(cmd, capture_output=True, text=True, timeout=15)
            self.assertEqual(fresh.returncode, 0, fresh.stderr)

            path = diagrams / "example0.svg"
            tree = ET.parse(path)
            groups = [node for node in tree.iter(SVG + "g") if node.get("class") == "node"]
            first, second = (group.find(SVG + "text") for group in groups)
            first.text, second.text = second.text, first.text
            tree.write(path, encoding="utf-8")
            stale = subprocess.run(cmd, capture_output=True, text=True, timeout=15)
            self.assertEqual(stale.returncode, 1, stale.stdout + stale.stderr)
            self.assertIn("Diagram export is stale: example0.dot", stale.stderr)
            # A deleted arrowhead changes the directed semantics even when
            # all edge and node labels and graph identities still match.
            path.write_text(fixture)
            tree = ET.parse(path)
            edge = next(node for node in tree.iter(SVG + "g") if node.get("class") == "edge")
            arrow = edge.find(SVG + "polygon")
            self.assertIsNotNone(arrow)
            edge.remove(arrow)
            tree.write(path, encoding="utf-8")
            missing_arrow = subprocess.run(cmd, capture_output=True, text=True, timeout=15)
            self.assertEqual(missing_arrow.returncode, 1, missing_arrow.stdout + missing_arrow.stderr)
            self.assertIn("Diagram export is stale: example0.dot", missing_arrow.stderr)



if __name__ == "__main__":
    unittest.main()
