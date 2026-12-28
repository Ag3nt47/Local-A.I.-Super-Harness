def fib(n, memo={}):
    if n < 2:
        return n
    if n not in memo:
        memo[n] = fib(n - 1) + fib(n - 2)
    return memo[n]

def safe(f, *args, **kw):
    try:
        return f(*args, **kw)
    except (ValueError, KeyError, ZeroDivisionError, IndexError) as e:
        return type(e).__name__
    finally:
        pass

def counter():
    count = 0
    def step(by=1):
        nonlocal count
        count += by
        return count
    return step

text = "The quick brown fox, the lazy dog"
step = counter()
step()
print(fib(15), step(4), safe(int, 'x'), safe(lambda d: d['k'], {}), safe(lambda: 1 // 0), safe(lambda: [][1]))
print(text.title().swapcase()[:9], text.find('fox'), text.count('the'), text.replace('the', 'a', 1).split()[:3])
print('%5.2f|%-4s|%03d' % (3.14159, 'ab', 7), '{:>6}|{:,}|{!r}'.format('x', 1234567, 'q'), f"{2**10:x} {1/3:.3f} {'pad':^7}")
