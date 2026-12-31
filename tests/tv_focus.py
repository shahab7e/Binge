"""Finds the way for a remote control: which key brings the focus nearer to what is called NAME.

    tv_focus.py <screen.xml> <name>   prints "here", a key such as DPAD_DOWN, or "none" if it is not on the screen
"""
import re
import sys

text = open(sys.argv[1], encoding="utf-8", errors="replace").read()
name = sys.argv[2]


def value(node, key):
    found = re.search(rf' {key}="([^"]*)"', node)
    return found[1].replace("&amp;", "&").replace("&#39;", "'") if found else ""


nodes = []
for node in re.findall(r"<node [^>]*>", text):
    box = [int(n) for n in re.findall(r"-?\d+", value(node, "bounds"))]
    if len(box) == 4 and value(node, "focusable") == "true":
        nodes.append((value(node, "content-desc") or value(node, "text"), box, value(node, "focused") == "true"))
now = next((n for n in nodes if n[2]), None)
wanted = [n for n in nodes if n[0] == name] or [n for n in nodes if name in n[0]]
if not wanted:
    print("none")
elif now is None:
    print("DPAD_DOWN")
elif name in now[0]:
    print("here")
else:
    middle = lambda b: ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
    x, y = middle(now[1])
    goal = min(wanted, key=lambda n: abs(middle(n[1])[0] - x) + 3 * abs(middle(n[1])[1] - y))[1]
    gx, gy = middle(goal)
    if goal[1] < y < goal[3] or now[1][1] < gy < now[1][3]:
        print("DPAD_RIGHT" if gx > x else "DPAD_LEFT")
    else:
        print("DPAD_DOWN" if gy > y else "DPAD_UP")
