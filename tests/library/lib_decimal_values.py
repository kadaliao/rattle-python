from decimal import *
a=Decimal('1.25'); b=Decimal(3)
print(a+b, a-b, a*b, a/b, a//b, a%b, a**b, -a, +a, abs(-a), divmod(b,a))
print(a+1, 1+a, 2*a, 1/a, a<b, a==b, a!=b, a>1, 1<a, repr(a), f"{a:.1f}", a==1.25)
print(b.sqrt(), a.exp(), b.ln(), b.log10(), Decimal(2)**Decimal('0.5'))
print(getcontext())
with localcontext(prec=50) as c:
    print(b.sqrt(), a.exp(), b.ln(), b.log10(), Decimal(2)**Decimal('0.5'), Decimal(1)/3)
s=Decimal(0)
for i in range(10): s+=Decimal(i)/7
print(s, isinstance(s, Decimal), hash(Decimal(5)), hash(5), {Decimal(5):1}[5], sum([a,b]), max([a,b]), round(a,1), int(a), float(a))
print(a.quantize(Decimal('.1')), a.quantize(Decimal('.1'), rounding=ROUND_UP))
try: a/0
except ZeroDivisionError as e: print('zde', type(e), e)
print(Decimal('1e-7'), Decimal('1.00e10'), Decimal('123456789012345678901234567890123456789012345678901234567890'))
