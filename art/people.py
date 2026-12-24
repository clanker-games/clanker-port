"""The people of the port, one set of poses in each person's own colors, and
writes assets/people.sprites. Run with `python3 art/people.py` from the game
folder.

You wear a yellow hard hat and an orange vest. A hire wears a white hat and a
red vest, so you can tell them from you, and comes in one of four looks, so
you can tell them from each other.
"""

import os

PARTS = {
    "head": ["..hhhh..", ".hhhhhh.", "..ssaks.", "..ssss.."],
    "body": ["..vvvv..", ".vvvvvv.", ".svvvvs.", "..tttt.."],
    "arms_up": [".s....s.", ".vvvvvv.", ".vvvvvv.", "..tttt.."],
    "stand": ["..t..t..", "..t..t..", ".kk..kk."],
    "stride": [".tt..tt.", ".t....t.", "kk....kk"],
    "pass": ["...tt...", "...tt...", "..kkk..."],
    "swing": ["..vvvv..", "svvvvvv.", "..vvvvs.", "..tttt.."],
    "crossed": ["..vvvv..", ".vvvvvv.", ".vssssv.", "..tttt.."],
    "hips": ["..vvvv..", "vvvvvvvv", ".svvvvs.", "..tttt.."],
    "sip": ["..vvvv..", ".vvvvvv.", ".svvvv..", "..tttt.."],
    "mug": ["w", "s"],
    "lean_head": ["...hhhh.", "..hhhhhh", "...ssaks", "...ssss."],
    "lean_body": ["...vvvv.", "..vvvvvv", "..vssssv", "...tttt."],
    "lean_legs": ["...t.t..", "..t.t...", ".kk.kk.."],
    "sit": ["..tttttt", "......tk"],
    # An arm out in front, to work something.
    "reach": ["..vvvv..", ".vvvvvss", ".vvvvv..", "..tttt.."],
    # Leaning back on a rope, both hands on it, the front foot braced.
    "heave_head": [".hhhh...", "hhhhhh..", ".ssaks..", ".ssss..."],
    "heave_body": [".vvvv...", ".vvvvsss", "..vvvv..", "..tttt.."],
    "heave_legs": ["..tt.t..", "..t...t.", ".kk...kk"],
}

# Each frame: its parts and where they go. Frames 0 to 12 are idle.rs's.
POSES = [
    "stand 0 8 body 0 4 head 0 0",
    "stride 0 8 swing 0 5 head 0 1",
    "pass 0 8 body 0 4 head 0 0",
    "stand 0 8 arms_up 0 4 head 0 0",
    "stand 0 8 body 0 5 head 0 1",
    "stand 0 8 crossed 0 4 head 0 0",
    "stand 0 8 crossed 0 5 head 0 1",
    "stand 0 8 hips 0 4 head 0 0",
    "stand 0 8 sip 0 4 head 0 0 mug 6 2",
    "lean_legs 0 8 lean_body 0 4 lean_head 0 0",
    "lean_legs 0 8 lean_body 0 5 lean_head 0 1",
    "sit 0 9 body 0 6 head 0 2",
    "sit 0 9 crossed 0 6 head 0 2",
    # 13, 14: walking with something held up; 15, 16: working with an arm
    # out; 17, 18: heaving on a rope.
    "stride 0 8 arms_up 0 5 head 0 1",
    "pass 0 8 arms_up 0 4 head 0 0",
    "stand 0 8 reach 0 4 head 0 0",
    "stand 0 8 reach 0 5 head 0 1",
    "heave_legs 0 8 heave_body 0 4 heave_head 0 0",
    "stand 0 8 reach 0 5 head 0 1",
]

# hat, vest, trousers, skin, the hair or skin by the ear.
PEOPLE = {
    "worker": ("j", "o", "b", "s", "s"),
    "hire": ("w", "r", "b", "s", "s"),
    "hire_b": ("w", "r", "m", "q", "k"),
    "hire_c": ("w", "r", "b", "p", "k"),
    "hire_d": ("w", "r", "l", "s", "p"),
}


def sprite(name):
    hat, vest, trousers, skin, ear = PEOPLE[name]
    keys = {"h": hat, "v": vest, "t": trousers, "s": skin, "a": ear}
    out = [f"sprite {name}", "origin 4 11", "shade topleft", "outline ramp k", ""]
    for part, rows in PARTS.items():
        rows = ["".join(keys.get(k, k) for k in row) for row in rows]
        out += [f"part {part}", *rows, ""]
    return "\n".join(out + [f"pose {p}" for p in POSES]) + "\n"


def main():
    game = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    head = (
        "# The people of the port, facing right, the origin between the feet.\n"
        "# Written by art/people.py: change that, not this file. It says what each frame is.\n\n"
    )
    open(os.path.join(game, "assets", "people.sprites"), "w").write(head + "\n".join(sprite(n) for n in PEOPLE))


if __name__ == "__main__":
    main()
