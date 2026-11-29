"""Reference linear insertion-point search, restricted to ascending integers."""


def locate(a, x):
    for index in range(len(a)):
        if a[index] >= x:
            return index
    return len(a)
