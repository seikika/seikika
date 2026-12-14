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

    def test_audit_has_a_separate_subject_and_needs_independent_current_review(self):
        audit = self.schedule('audit', ())
        row, = audit['inspections']
        self.assertEqual(audit['holds'], [row['slug']])
        self.assertEqual(row['work'], 'deferred')
        self.assertEqual(audit['demandMinutes']['human'], 20)
        self.assertEqual(audit['subjectSha256'], sha256((REV+'\naudit 2026-12\n').encode()).hexdigest())
        page = self.pages[row['slug']]
        self.addCleanup(page['observations'].clear)
        receipt = dict(subject_sha256=audit['subjectSha256'], edition=row['edition'],
                       date=TODAY.isoformat(), status='pass', independent=True)
        for key, value in [('subject_sha256', self.schedule()['subjectSha256']),
                           ('independent', False), ('date', '2026-11-30')]:
            page['observations'].append(receipt | {key: value})
        self.assertEqual(self.schedule('audit', ())['holds'], audit['holds'])
        page['observations'].append(receipt)
        self.assertFalse(self.schedule('audit', ())['holds'])
        page['observations'].append(receipt | {'status': 'fail', 'independent': False})
        self.assertEqual(self.schedule('audit', ())['holds'], audit['holds'])

    def test_samples_carry_only_demand_and_prioritize_older_work(self):
        first = self.schedule('sample', ())
        old = {r['slug'] for r in first['inspections'] if r['work'] == 'deferred'}
        later = date(2026, 12, 21)
        def advance():
            return plan(self.pages, REV, (), 'sample', later, {'agent': 5, 'human': 20}, [], previous=first)
        next_week = advance()
        self.assertEqual({r['slug'] for r in next_week['inspections'] if 'carry' in r['reasons']}, old)
        self.assertEqual(next_week['counts']['deferred'], 2)
        self.assertEqual(next_week['demandMinutes'], {'agent': 10, 'human': 40})
        slug = sorted(old)[0]
        page = self.pages[slug]
        self.addCleanup(page['observations'].clear)
        receipt = dict(subject_sha256=first['subjectSha256'], edition=page['sha256']['clause'],
                       date=TODAY.isoformat(), status='pass')
        page['observations'].append(receipt)
        self.assertNotIn('verified', advance()['counts'])
        page['observations'].append(receipt | {'date': later.isoformat()})
        self.assertEqual(advance()['counts']['verified'], 1)
        first['day'] = '2099-01-01'
        with self.assertRaises(ValueError):
            advance()

    def test_sensors_and_risk_escalation_do_not_share_a_verdict(self):
        change = self.schedule('change', ())
        self.assertGreater(change['counts']['measure'], 0)
        self.assertEqual(change['demandMinutes'], {'agent': 0, 'human': 0})
        page = self.pages['behavior']
        self.addCleanup(page['observations'].clear)
        page['observations'].append(dict(subject_sha256=change['subjectSha256'],
            edition=page['sha256']['clause'], date=TODAY.isoformat(), status='fail'))
        alerted = plan(self.pages, REV, (), 'change', TODAY,
                       {'agent': 0, 'human': 0}, [])
        self.assertEqual(alerted['holds'], ['behavior'])
        self.assertEqual(alerted['inspections'][0]['status'], 'fail')
        self.assertEqual(alerted['counts']['deferred'], 1)
        self.assertEqual(alerted['inspections'][0]['role'], 'human')


if __name__ == '__main__':
    unittest.main()
