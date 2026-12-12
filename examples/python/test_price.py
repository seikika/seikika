import unittest


def price(units):
    return units * 12


class Pricing(unittest.TestCase):
    def test_two_units(self):
        self.assertEqual(price(2), 24)
