# Independent check of docs/specs/markets-money-identity.md sections 3 and 7 (integer arithmetic only).
# Market SOL/USDC (DR-0110, proposed); spot base fees maker 400 ppm, taker 700 ppm (DR-0007).
# Run: python3 docs/evidence/M0/logs/11-money-examples-check.py
def ceil_div(a, b):
    return -(-a // b)


TICK_Q, LOT_B, BASE_DEC = 10**4, 10**5, 9
assert (TICK_Q * LOT_B) % 10**BASE_DEC == 0
NU = TICK_Q * LOT_B // 10**BASE_DEC
MAKER, TAKER = 400, 700


def ticks(p):
    w, f = p.split(".")
    assert len(f) == 2
    return int(w) * 100 + int(f)


def lots(q):
    w, f = q.split(".")
    assert len(f) == 4
    return int(w) * 10**4 + int(f)


checks = []


def check(name, got, want):
    checks.append((name, got, want, got == want))


check("notional_unit", NU, 1)
check("3 min_price ticks", ticks("1.00"), 100)
check("3 max_price ticks", ticks("10000000.00"), 1_000_000_000)
check("3 max_quantity lots", lots("1000.0000"), 10_000_000)
check("3 min_notional atomic", 10 * 10**6, 10_000_000)
p, q = ticks("65000.00"), lots("0.0150")
N = p * q * NU
check("7.1 price_ticks", p, 6_500_000)
check("7.1 qty_lots", q, 150)
check("7.1 N", N, 975_000_000)
R = N + ceil_div(N * max(MAKER, TAKER), 10**6) + 1
check("7.1 reserve", R, 975_682_501)
check("7.1 available after", 10_000 * 10**6 - R, 9_024_317_499)
n1 = ticks("64990.00") * lots("0.0100") * NU
f1 = ceil_div(n1 * TAKER, 10**6)
check("7.2 fill1 notional", n1, 649_900_000)
check("7.2 fill1 fee", f1, 454_930)
left1 = R - n1 - f1
check("7.2 left after fill1 (= 7.6 cancel release)", left1, 325_327_571)
n2 = ticks("65000.00") * lots("0.0050") * NU
f2 = ceil_div(n2 * MAKER, 10**6)
check("7.2 fill2 notional", n2, 325_000_000)
check("7.2 fill2 fee", f2, 130_000)
left2 = left1 - n2 - f2
check("7.2 released at final", left2, 197_571)
check("7.2 total debit", n1 + f1 + n2 + f2, 975_484_930)
check("7.2 total fees", f1 + f2, 584_930)
check("7.2 buyer SOL atomic", (lots("0.0100") + lots("0.0050")) * LOT_B, 15_000_000)
check("7.2 maker1 proceeds", n1 - ceil_div(n1 * MAKER, 10**6), 649_640_040)
check("7.2 maker1 SOL atomic", lots("0.0100") * LOT_B, 10_000_000)
n3 = ticks("65000.01") * 1 * NU
check("7.3 notional", n3, 6_500_001)
check("7.3 fee", ceil_div(n3 * TAKER, 10**6), 4_551)
check("7.4 min notional 0.0001 SOL", ticks("65000.00") * lots("0.0001") * NU < 10 * 10**6, True)
check("6 max notional", ticks("10000000.00") * lots("1000.0000") * NU, 10**16)
check("6 max notional < 2^63", 10**16 < 2**63, True)

for name, got, _want, ok in checks:
    print(("OK  " if ok else "FAIL"), name, got)
print("all ok" if all(c[3] for c in checks) else "MISMATCH")
