seed = 12345
nums = []
for i in range(200000):
    seed = (seed * 1103515245 + 12345) % 2147483648
    nums.append(seed % 100000)
s = sorted(nums)
print(s[0], s[len(s) // 2], s[-1], sum(s))
sq = [x * x for x in nums if x % 3 == 0]
print(len(sq), sum(sq) % 1000007)
