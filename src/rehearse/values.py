def stats(rows):
    out = {}
    for name, score, tags in rows:
        entry = out.setdefault(name, {'n': 0, 'sum': 0.0, 'tags': set()})
        entry['n'] += 1
        entry['sum'] += score
        entry['tags'] |= set(tags)
    return {k: (v['n'], round(v['sum'] / v['n'], 2), sorted(v['tags'])) for k, v in out.items()}

rows = [('ann', 3.5, ('a', 'b')), ('bob', 2, ['b']), ('ann', 4.25, 'c')]
matrix = [[i * j for j in range(4)] for i in range(3)]
flat = [x for row in matrix for x in row if x % 2 == 0]
pairs = list(zip('abc', range(3), [True, False, None]))
table = {k: v for k, v in zip('xyz', map(lambda n: n ** 2, [1, 2, 3]))}
nums = [9, -3, 7, 0, 7, 2]
nums.sort(reverse=True)
nums.insert(1, 8)
nums.extend([1, 1])
nums.remove(0)
last = nums.pop()
del nums[0]
a, *rest, z = nums
i = 0
while True:
    i += 3
    if i > 10:
        break
else:
    i = -1
x = 17
bits = bin(x)[2:].zfill(8), hex(255), oct(8), int('ff', 16), chr(ord('a') + 1), divmod(17, 5), abs(-2.5), pow(2, 10, 1000)
print(stats(rows), flat, pairs, table, nums, last, a, rest, z, i, bits)
print(sorted(rows, key=lambda r: (-r[1], r[0]))[0][0], min(nums), max(nums, key=lambda n: -n), sum(nums) / len(nums), any(n > 8 for n in nums), all(nums))
print(set('hello') & set('world'), {1, 2} ^ {2, 3}, {1, 2} <= {1, 2, 3}, frozenset([1]) | {2}, tuple(reversed(range(3))), list(enumerate('ab', 1)))
print(isinstance(1.0, (int, float)), 1 < 2 <= 2 != 3, not [] or None, 7 // -2, -7 % 3, 2 ** -1, 1e3, float('inf') > 10 ** 20, round(2.675, 2), str(3.0), repr('a\nb'), 'ab' * 2 + 'c', 'b' in 'abc', [1, 2] + [3], (1,) * 2, [0] * 3 == [0, 0, 0])
print(' x\t'.strip(), 'a,b,,c'.split(','), '-'.join(map(str, range(3))), 'Hello'.startswith(('He', 'x')), 'abc'.endswith('bc'), 'aXb'.lower().upper().capitalize(), 'a b'.partition(' '), 'x=1;y=2'.rsplit(';', 1), 'abc'[::-1], 'abcdef'[1:-1:2], '42'.isdigit(), 'ab1'.isalnum(), 'é'.encode('utf-8'), b'hi'.decode(), 'tab'.center(7, '*'), 'a'.ljust(3, '.') + 'b'.rjust(3, '.'), 'mississippi'.rfind('ss'), 'abc'.index('c'), ''.join(sorted('hello', reverse=True)), str.maketrans('ab', 'xy') and 'abc'.translate(str.maketrans('ab', 'xy')), 'A'.isupper(), ' '.isspace(), 'line1\nline2'.splitlines(), 'a-b'.replace('-', '+'), len('héllo'), 'x'.join(['1', '2']), 'Title Case'.istitle(), 'abc' < 'abd', max('apple', 'pear'), 'a%sb' % 1)
