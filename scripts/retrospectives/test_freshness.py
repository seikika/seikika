"""Negative controls for the narrow legacy review bridge."""
from contextlib import chdir
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from freshness import check, hashes, same_design, links_only


BEFORE = b'[package]\nname = "widget"\n'
AFTER = BEFORE + b'homepage = "https://example.com"\n'


class Freshness(unittest.TestCase):
    def test_only_publication_links(self):
        self.assertTrue(same_design(BEFORE, AFTER))
        for change in [b'version = "2"', b'[dependencies]\ndocumentation = "1"',
                       b'[features]\ndefault = ["docs"]']:
            self.assertFalse(same_design(BEFORE, AFTER + change))

    def test_reproduce_both_pins(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / 'src').mkdir()
            code = root / 'src/lib.rs'
            code.write_text('pub fn old() {}')
            pins = hashes(root, BEFORE, AFTER)
            self.assertNotEqual(*pins)
            code.write_text('pub fn new() {}')
            self.assertNotEqual(pins[0], hashes(root, BEFORE, AFTER)[0])
            self.assertNotEqual(pins[1], hashes(root, BEFORE, AFTER)[1])

    def test_new_release_already_contains_the_links(self):
        with tempfile.TemporaryDirectory() as folder, chdir(folder):
            def git(*args):
                subprocess.run(['git', '-c', 'user.name=Test', '-c', 'user.email=test@example.org',
                                '-c', 'commit.gpgsign=false', *args], check=True, capture_output=True)
            git('init')
            root = Path('crates/widget')
            (root / 'src').mkdir(parents=True)
            code = root / 'src/lib.rs'
            code.write_text('pub fn old() {}')
            manifest = root / 'Cargo.toml'
            manifest.write_bytes(BEFORE)
            git('add', 'crates')
            git('commit', '-m', 'reviewed')
            manifest.write_bytes(AFTER)
            git('commit', '-am', 'publish links')
            git('tag', 'v1.0.1')
            old, new = hashes(root, BEFORE, AFTER)
            subject = dict(recorded=old, current=new, field='hash')
            rubric = dict(recorded='original', current='original')
            row = dict(entity='crate:widget', rubric='crate-design', reasons=['subject-changed'],
                       versions=dict(subject=subject, rubric=rubric), verdict='fail')
            self.assertTrue(links_only(row, 'v1.0.1'))
            self.assertFalse(links_only(row, 'missing'))
            self.assertEqual(row['verdict'], 'fail')
            subject['recorded'] = 'not-found'
            self.assertFalse(links_only(row, 'v1.0.1'))
            subject['recorded'] = old
            code.write_text('pub fn changed() {}')
            subject['current'] = hashes(root, BEFORE, AFTER)[1]
            self.assertFalse(links_only(row, 'v1.0.1'))

    def test_scope_and_reviewer(self):
        row = dict(entity='crate:widget', rubric='crate-design', state='stale',
                   reasons=['subject-changed'], verdict='fail')
        for reasons in [['rubric-changed'], ['subject-changed','self-review']]:
            self.assertFalse(links_only(dict(row, reasons=reasons), 'base'))
        queue = dict(invalid={}, scope={}, returned=1, totalPending=1, queue=[row])
        with patch('freshness.links_only', return_value=False):
            self.assertEqual(check(queue, 'base'), ['crate:widget'])
        with patch('freshness.links_only', return_value=True):
            self.assertFalse(check(queue, 'base'))
        self.assertEqual(row['verdict'], 'fail')
        for change in [dict(invalid={'bad':1}), dict(totalPending=2), dict(scope={'entities':['x']})]:
            with self.assertRaises(ValueError):
                check(queue | change, 'base')


if __name__ == '__main__':
    unittest.main()
