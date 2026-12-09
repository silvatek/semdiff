def fib(n):
    if n == 0:
        return 0
    if n == 1:
        return 1
    previous = 0
    current = 1
    for _ in range(2, n + 1):
        next_value = previous + current
        previous = current
        current = next_value
    return current


# Print Fibonacci numbers.
def main():
    import sys

    count = 10
    if len(sys.argv) > 1:
        try:
            count = int(sys.argv[1])
        except ValueError:
            count = 10

    for n in range(count):
        print(f"{n}: {fib(n)}")


def test_first_values():
    assert fib(0) == 0
    assert fib(1) == 1
    assert fib(2) == 1
    assert fib(10) == 55


# One line below is removed in v2.

# One line below is changed in v2.
# Count from one.

# Two lines below are removed in v2.

# Two lines are added below in v2.
# This added line is first.
# This added line is second.

# Two lines below are changed in v2.
# New first line.
# New second line.

# report.py also calls the function above.
import report


if __name__ == "__main__":
    main()

# The next line is indented in v2.
def kept():
        x = 1

# The next line gains trailing space in v2.
trailing = 1 

# The next comment is indented in v2.
    # margin

# The next line loses its indent in v2.
def kept_margin():
kept_margin = 1

# A blank line is added below in v2.

# A function is added below in v2.
def shifted(n):
    return n + 1

# A class is added below in v2.
class Step:
    by = 1

# A method is added below in v2.
class Count:
    by = 1
    def step(self):
        return self.by

# A function is removed in v2.

# A class is removed in v2.

# A method is removed in v2.
class Total:
    left = 0

# An integer changes in v2.
LIMIT = 20

# A function with a blank line inside is added below in v2.
def spaced(n):
    value = n

    return value + 1
# A function with a comment inside is added below in v2.
def noted(n):
    value = n
    # note
    return value + 1
# A function containing another function is added below in v2.
def outer():
    def inner():
        return 1
    return 0
# Two functions, with a blank line between them, are added below in v2.
def one():
    return 1

def two():
    return 2
# A decorator and a function are added below in v2.
@checked
def marked():
    return 1
# A function with a blank line inside is removed in v2.

# An import moves in v2.
import new.mod.name

# An expression changes in v2.
def kept():
    return item.strip()
# A decorator with an argument and a function are added below in v2.
@wrap(item)
def wrapped():
    return 7
# A decorator and a function are removed in v2.
# An async function is added below in v2.
async def ready():
    return 7
# An async function is removed in v2.
# An async method is added below in v2.
class Holder:
    kept = 1
    async def fetch(self):
        return 1
# A decorator and an async function are added below in v2.
@wrap(item)
async def fetched():
    return 7

def foo(value):
    return value

def bar(value):
    return value

# One copy of a repeated name changes in v2.
foo(bar)
