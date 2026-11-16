# Prints the shapes of the loading indicator (fm/crates/fm-app/src/ui/loading.rs): closed outlines with the same number of points each, so that
# one can turn into the next. Soft, a little irregular forms, as Material 3 Expressive uses them. Run: python3 scripts/fm-shapes.py
import math
N = 72
def outline(radius):
    pts = []
    for i in range(N):
        a = 2 * math.pi * i / N - math.pi / 2
        r = radius(a) * 19
        pts.append(f"{24 + r * math.cos(a):.1f} {24 + r * math.sin(a):.1f}")
    return "M" + "L".join(pts) + "Z"
lobes = lambda n, depth: (lambda a: 1 + depth * math.cos(n * a))
oval = lambda a: 0.92 / math.sqrt((0.8 * math.cos(a)) ** 2 + (1.15 * math.sin(a)) ** 2)
square = lambda a: 0.9 * (abs(math.cos(a)) ** 4 + abs(math.sin(a)) ** 4) ** -0.25
shapes = [lobes(8, 0.11), lobes(5, 0.13), oval, lobes(9, 0.07), square, lobes(4, 0.16), lobes(6, 0.1)]
paths = [outline(s) for s in shapes]
print(";".join(paths + paths[:1]))
