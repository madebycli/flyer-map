# Prints the spring tokens of fm/crates/fm-app/style/00-tokens.css: a damped spring (stiffness, damping ratio, mass 1) sampled as a CSS linear()
# easing, and the time it takes to settle. The values are those of Material 3 Expressive (expressive scheme). Run: python3 scripts/fm-springs.py
import math
def spring(k, z, n=36):
    w0 = math.sqrt(k)
    # time until the envelope is within 0.1 %
    if z < 1: T = 6.9 / (z * w0)
    else:
        T = 0.0
        while (1 + w0 * T) * math.exp(-w0 * T) > 0.001: T += 0.0005
    pts = []
    for i in range(n + 1):
        t = T * i / n
        if z < 1:
            wd = w0 * math.sqrt(1 - z * z)
            x = 1 - math.exp(-z * w0 * t) * (math.cos(wd * t) + (z * w0 / wd) * math.sin(wd * t))
        else:
            x = 1 - math.exp(-w0 * t) * (1 + w0 * t)
        pts.append(x)
    pts[-1] = 1.0
    body = ", ".join(f"{p:.3f}".rstrip('0').rstrip('.') if p not in (0.0, 1.0) else str(int(p)) for p in pts)
    return round(T * 1000), f"linear({body})"
for name, k, z in [("fast-spatial", 800, 0.6), ("spatial", 380, 0.8), ("slow-spatial", 200, 0.8), ("fast-effects", 3800, 1.0), ("effects", 1600, 1.0), ("slow-effects", 800, 1.0)]:
    ms, fn = spring(k, z)
    print(f"  --spring-{name}: {fn};\n  --spring-{name}-ms: {ms}ms;")
