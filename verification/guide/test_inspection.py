"""Challenge the actual handbook roster and consumer policy."""
from datetime import date
from hashlib import sha256
import unittest

from catalog import HERE, catalog
from inspection import lane, plan, rotation

TODAY = date(2026, 12, 14)
REV = 'd' * 40


class Inspection(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.pages = catalog(HERE.parents[1])

    def schedule(self, phase='release', paths=('verification/core/src/lib.rs',), **kwargs):
        return plan(self.pages, REV, paths, phase, TODAY,
                    kwargs.get('minutes', {'agent': 0, 'human': 0}), kwargs.get('incidents', []), kwargs.get('case'))

    def test_roles_and_rotation(self):
        first = self.schedule('sample', (), minutes={'agent': 5, 'human': 20})
        self.assertEqual(first['counts']['review'], 2)
        self.assertGreater(first['counts']['measure'], 0)
        self.assertEqual(first['remaining'], {'agent': 0, 'human': 0})
        expected = {s for s, page in self.pages.items() if lane(s, page['guide']) != 'sensor'}
        self.assertEqual(set.union(*(rotation(self.pages, w) for w in range(len(self.pages)))), expected)
        with self.assertRaises(ValueError):
            self.schedule(minutes={'agent': -1, 'human': 10})

    def test_release_gate_cannot_spend_its_way_to_green(self):
        empty = self.schedule()
        paid = self.schedule(minutes={'agent': 1000, 'human': 1000})
        self.assertIn('module-review', empty['holds'])
        self.assertIn('release-advisories', empty['holds'])
        self.assertEqual(empty['holds'], paid['holds'])
        self.assertGreater(empty['counts']['deferred'], 0)
        self.assertNotIn('deferred', paid['counts'])
        self.assertIn('unmapped-scope', self.schedule(paths=['unowned/new'])['holds'])

    def test_first_article_and_containment(self):
        change = self.schedule('change')
        rows = {r['slug']: r for r in change['inspections']}
        self.assertEqual(rows['module-review']['work'], 'deferred')
        self.assertEqual(rows['module-review']['status'], 'unknown')
        self.assertFalse(change['holds'])
        with self.assertRaises(ValueError):
            self.schedule('incident', ())
        incident = self.schedule('incident', (), incidents=['rust-format'], case='open-7')
        self.assertEqual(incident['inspections'][0]['role'], 'human')
        self.assertEqual(incident['holds'], ['rust-format'])
        self.assertNotEqual(incident['subjectSha256'], change['subjectSha256'])
        another = self.schedule('incident', (), incidents=['rust-format'], case='open-8')
        self.assertNotEqual(incident['subjectSha256'], another['subjectSha256'])

    def test_current_receipts_preserve_dissent_and_ignore_other_subjects(self):
        page = self.pages['module-review']
        receipt = dict(subject_sha256=sha256((REV+'\n').encode()).hexdigest(),
                       edition=page['sha256']['clause'], date=TODAY.isoformat(), status='pass')
        self.addCleanup(page['observations'].clear)
        for key in ('subject_sha256', 'edition', 'date'):
            page['observations'].append(receipt | {key: 'wrong'})
        self.assertIn('module-review', self.schedule()['holds'])
        page['observations'].append(receipt)
        self.assertNotIn('module-review', self.schedule()['holds'])
        page['observations'].append(receipt | {'status': 'fail'})
        self.assertIn('module-review', self.schedule()['holds'])


if __name__ == '__main__':
    unittest.main()
