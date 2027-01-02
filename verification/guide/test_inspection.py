"""Challenge the actual handbook roster and consumer policy."""
from collections import Counter
from datetime import date, timedelta
from hashlib import sha256
import unittest

from catalog import HERE, catalog
from inspection import CRITICAL, handoff, lane, plan, rotation

TODAY = date(2026, 12, 14)
REV = 'd' * 40


class Inspection(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.pages = catalog(HERE.parents[1])

    def schedule(self, phase='release', paths=('verification/core/src/lib.rs',), **kwargs):
        return plan(self.pages, REV, paths, phase, TODAY,
                    kwargs.get('minutes', {'agent': 0, 'human': 0}), kwargs.get('incidents', []), kwargs.get('case'))

    def test_handoff_keeps_deferred_judgments_and_holds(self):
        result = self.schedule(paths=('verification/core/src/lib.rs', 'unmapped-file'))
        text = handoff(result)
        self.assertIn(f"{len(result['holds'])} holds", text)
        self.assertIn('deferred (unknown)', text)
        for r in result['inspections']:
            if r['required'] and r['status'] != 'pass':
                self.assertIn(r['slug'], text)
                self.assertIn(r['edition'], text)
        self.assertIn('unmapped paths', text)
        self.assertIn('unmapped-scope', text)
        self.assertIn('remaining budget', text)

    def test_roles_and_rotation(self):
        first = self.schedule('sample', (), minutes={'agent': 5, 'human': 20})
        self.assertEqual(first['counts']['review'], 2)
        self.assertGreater(first['counts']['measure'], 0)
        self.assertEqual(first['remaining'], {'agent': 0, 'human': 0})
        expected = {s for s, page in self.pages.items() if lane(s, page['guide']) != 'sensor'}
        self.assertEqual(set.union(*(rotation(self.pages, w) for w in range(len(self.pages)))), expected)
        with self.assertRaises(ValueError):
            self.schedule(minutes={'agent': -1, 'human': 10})

    def test_review_policy_changes_reopen_governance_once(self):
        paths = ('.seikika/assessment-pr.json', 'scripts/assessment-pr.py', 'verification/guide/inspection.py')
        change = self.schedule('change', paths)
        review, = [r for r in change['inspections'] if r['slug'] == 'governance-review']
        self.assertEqual(review['paths'], sorted(paths))
        self.assertNotEqual(review['role'], 'sensor')
        self.assertEqual(review['status'], 'unknown')

    def test_calendar_rotation_keeps_the_week_stable_and_visits_every_control(self):
        def selected(phase, day):
            result = plan(self.pages, REV, (), phase, day, {'agent': 5, 'human': 20}, [])
            return {r['slug'] for r in result['inspections'] if r['role'] != 'sensor'}
        audits = Counter()
        for month in range(1, 13):
            audits.update(selected('audit', date(2027, month, 1)))
        self.assertEqual(set(audits), CRITICAL)
        self.assertEqual(sum(audits.values()), 12)
        visits = Counter()
        for week in range(52):
            monday = TODAY + timedelta(weeks=week)
            group = selected('sample', monday)
            self.assertEqual(group, selected('sample', monday + timedelta(days=6)))
            visits.update(group)
        for role in ('agent', 'human'):
            counts = [visits[s] for s, p in self.pages.items() if lane(s, p['guide']) == role]
            self.assertEqual(sum(counts), max(52, len(counts)))
            self.assertGreater(min(counts), 0)
            self.assertLessEqual(max(counts) - min(counts), 1)

    def test_rotation_spreads_extra_work_without_losing_controls(self):
        for size in (0, 1, 9, 51, 52, 53, 79, 104, 105):
            with self.subTest(size=size):
                pages = {f'item-{i}': {'guide': {}} for i in range(size)}
                weeks = [rotation(pages, week) for week in range(37, 89)]
                self.assertEqual(set.union(*weeks), set(pages))
                self.assertEqual(sum(map(len, weeks)), max(52, size) if size else 0)
                self.assertLessEqual(max(map(len, weeks)) - min(map(len, weeks)), 1)

    def test_extra_sample_is_deferred_when_only_one_slot_is_funded(self):
        pages = {f'item-{i}': self.pages['module-review'] for i in range(53)}
        busy = TODAY + timedelta(weeks=(51 - (TODAY.toordinal() - 1) // 7) % 52)
        result = plan(pages, REV, (), 'sample', busy, {'agent': 5, 'human': 0}, [])
        self.assertEqual(result['demandMinutes']['agent'], 10)
        self.assertEqual(result['counts']['review'], 1)
        self.assertEqual(result['counts']['deferred'], 1)
        self.assertEqual(result['remaining']['agent'], 0)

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
        expected = old | rotation(self.pages, (later.toordinal() - 1) // 7)
        self.assertEqual(next_week['counts']['deferred'], len(expected) - 2)
        self.assertEqual(next_week['demandMinutes'], {
            role: cost * sum(lane(s, self.pages[s]['guide']) == role for s in expected)
            for role, cost in [('agent', 5), ('human', 20)]})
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
