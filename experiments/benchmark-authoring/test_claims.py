"""Fault injection at the comparison boundary. Fixtures are simulations."""
import unittest

from claims import digest, preference


class Comparison(unittest.TestCase):
    def setUp(self):
        self.plan = dict(population='simulation', designer='owner', arms=['A', 'B'], schedule={})
        self.responses = {}
        for i in range(4):
            key = f'p{i}'
            self.plan['schedule'][key] = [dict(arm=a, task=f't{j}') for j, a in enumerate('AB' if i%2 else 'BA')]
            self.responses[key] = dict(work=[dict(start=1, finish=2, artifact=key+'1'),
                                             dict(start=3, finish=4, artifact=key+'2')],
                                       choice='tie', reference=key+'2', grounds='same result',
                                       recognition='unsure', feedbackAt=5)
        self.decision = dict(judge='reviewer', masked=True, grounded=True, independent=True,
                             reason='both outputs graded before unmasking')
        self.seal()

    def seal(self):
        self.decision.update(plan=digest(self.plan), responses=digest(self.responses))

    def evaluate(self):
        return preference(self.plan, self.responses, self.decision)

    def test_professional_judgment_is_required(self):
        self.assertEqual(self.evaluate(), 'pass')
        for field in ['grounded', 'independent', 'masked']:
            self.decision[field] = False
            self.assertEqual(self.evaluate(), 'fail')
            self.decision[field] = True

    def test_cherry_pick(self):
        del self.responses['p0']
        self.seal()
        with self.assertRaisesRegex(ValueError, 'every attempt'):
            self.evaluate()

    def test_assignment(self):
        self.plan['schedule']['p0'] = self.plan['schedule']['p1']
        self.seal()
        with self.assertRaisesRegex(ValueError, 'unmatched|imbalance'):
            self.evaluate()

    def test_balanced_positions_can_hide_pairwise_order_bias(self):
        self.plan['arms'] = list('ABC')
        self.plan['schedule'].clear()
        self.responses.clear()
        for i, order in enumerate(['ABC', 'BCA', 'CAB']):
            self.plan['schedule'][str(i)] = [dict(arm=a, task=str(j)) for j, a in enumerate(order)]
            self.responses[str(i)] = dict(work=[dict(start=j*2+1, finish=j*2+2, artifact=str(j))
                                                for j in range(3)], choice='A', reference='1',
                                          grounds='trace', recognition='none', feedbackAt=7)
        self.seal()
        with self.assertRaisesRegex(ValueError, 'pairwise'):
            self.evaluate()

    def test_use(self):
        for field, bad in [('grounds',''), ('feedbackAt',3), ('reference','other'),
                           ('recognition',''), ('choice','Seikika'), ('work',[])]:
            original = self.responses['p0'][field]
            self.responses['p0'][field] = bad
            self.seal()
            with self.assertRaises(ValueError):
                self.evaluate()
            self.responses['p0'][field] = original

    def test_independent_judge_and_seal(self):
        self.decision['judge'] = 'p0'
        with self.assertRaisesRegex(ValueError, 'separate'):
            self.evaluate()
        self.decision['judge'] = 'outsider'
        self.responses['p0']['choice'] = 'A'
        with self.assertRaisesRegex(ValueError, 'frozen'):
            self.evaluate()


if __name__ == '__main__':
    unittest.main()
