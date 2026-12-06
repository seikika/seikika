"""Check the public receipt calculation independently of the file-size rule."""

from src.receipt import total

assert total(2, 3) == 5
assert total(-2, 3) == 1
