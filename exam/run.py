"""Scores Noira on a fixed list of checks. See README.md.

    python exam/run.py               all of them
    python exam/run.py --list        print every item and what it takes to pass
    python exam/run.py --only PART   only the items whose name has PART in it, such as `speed` or `run.errors`

NOIRA is the path of the Noira to score. Without it, this takes the one that bootstrap.bat made.
What isn't built yet is on the list too and fails, so the list doubles as the roadmap.
Exits with 0 when everything that is built passes, 1 when something fails, 2 when the options are wrong.
"""

import json
import os
import random
import re
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORK = ROOT / "exam/build"
NOIRA = os.path.abspath(os.environ.get("NOIRA") or ROOT / "build/bootstrap/stage2.exe")
EXAMPLES = [f"examples/{name}" for name in ["asteroids", "chase", "flappy", "follow", "hits", "swarm"]]
RULES = [f"benchmarks/rules/{name}" for name in ["chase", "follow", "game", "hits", "spray"]]
PLAYER = "noir-scene 1\n[player]\nPosition\n"
HEAD = "noira 1\ncomponent Enemy speed=30 target:Enemy\n\n"


class Failed(Exception):
    """What was measured, when it isn't good enough."""


def passes(good, measured):
    if not good:
        raise Failed(measured)
    return measured


def run(*command, **options):
    """The exit code, and what a program printed."""
    done = subprocess.run([str(c) for c in command], capture_output=True, encoding="utf-8", errors="replace", **options)
    return done.returncode, done.stdout, done.stderr


def good(*command):
    code, said, wrong = run(*command)
    if code:
        raise Failed(f"{Path(command[0]).name} {' '.join(map(str, command[1:]))}: exit {code}, {(said + wrong).strip()[-500:]}")
    return said


def folder(name):
    path = WORK / name
    shutil.rmtree(path, ignore_errors=True)
    path.mkdir(parents=True)
    return path


def write(place, source, scene=PLAYER):
    (place / "main.scene").write_text(scene, encoding="utf-8", newline="\n")
    (place / "main.na").write_text(source, encoding="utf-8", newline="\n")
    return place / "main.na"


def copy(example, name):
    place = folder(name)
    for file in "main.na", "main.scene":
        shutil.copy(ROOT / example / file, place)
    return place / "main.na"


def fastest(work):
    """In milliseconds, and of five tries, because anything else on the PC can only make one slower."""
    times = []
    for _ in range(5):
        start = time.perf_counter()
        work()
        times.append((time.perf_counter() - start) * 1000)
    return min(times)


def examples():
    for example in EXAMPLES + RULES:
        good(NOIRA, "check", ROOT / example / "main.na")
    return f"{len(EXAMPLES + RULES)} files"


# A broken body, the line of the first mistake, and a word that its message must have.
MISTAKES = [
    ("on tick\n  for e in all Enemy\n    e.sped = 1", 6, "`speed`"),
    ("on tick\n  for e in all Enmy\n    e.x = 1", 5, "`Enemy`"),
    ("on tick\n  plyer.x = 1", 5, "`player`"),
    ("on tick\n  player.x = sqrtt(4)", 5, "`sqrt`"),
    ("on tick\n  player.x = true", 5, "number"),
    ("on tick\n  if 1\n    player.x = 1", 5, "true"),
    ("on tick\n  player.x = sqrt(1, 2)", 5, ""),
    ("on tick\n  let a = 1\n  let a = 2", 6, "`a`"),
    ("on tick\n  a = 1", 5, "`a`"),
    ("on tick\n    player.x = 1", 5, ""),
    ("on tick\n\tplayer.x = 1", 5, ""),
    ("on tik\n  player.x = 1", 4, ""),
    ("on tick\n  if player.x > 1\n  player.x = 1", 5, ""),
    ("on tick\n  player.x = (1 + 2", 5, ""),
    ("on tick\n  break", 5, ""),
    ("on tick\n  for e in all Enemy\n    e.target.x = 1", 6, "if"),
    ("on tick\n  player.speed = 1", 5, ""),
    ("on tick\n  spawn\n    Positon x=1", 6, "`Position`"),
    ("fn a()\n  b()\nfn b()\n  a()", None, ""),
    ("on tick\n  while true\n    player.x = 1", 5, ""),
]


def mistake_lines(file):
    """The lines that `noira check` complains about, and everything that it says."""
    code, said, wrong = run(NOIRA, "check", file)
    said += wrong
    return code, [int(line) for line in re.findall(r"main\.na:(\d+):\d+: ", said)], said


def mistakes():
    place = folder("mistakes")
    for body, line, word in MISTAKES:
        code, lines, said = mistake_lines(write(place, HEAD + body + "\n"))
        first = said.splitlines()[0] if said else ""
        if code != 1 or not lines or line not in (None, lines[0]) or word not in first:
            raise Failed(f"expected line {line} and {word!r} for {body!r}, but got: {first}")
    return f"{len(MISTAKES)} mistakes"


def together():
    file = write(folder("together"), HEAD + "on tick\n  plyer.x = 1\n  player.x = true\nfn go()\n  oops()\n")
    lines = mistake_lines(file)[1]
    return passes(lines == [5, 6, 8], f"mistakes on lines 5, 6 and 8, reported: {lines}")


def fuzz():
    chance = random.Random(1)
    place = folder("fuzz")
    (place / "keys.replay").write_text("noir-replay 1\nseed 42\nframes 20\ninput 5 flap\ninput 5 fire\n", newline="\n")
    pieces = [re.findall(r"[^ \n().,]*[ \n().,]|[^ \n().,]+$", (ROOT / e / "main.na").read_text(encoding="utf-8")) for e in EXAMPLES]
    broken = []
    for i in range(20_000):
        parts = pieces[i % len(pieces)].copy()
        for _ in range(chance.randint(1, 3)):
            a, b, how = chance.randrange(len(parts)), chance.randrange(len(parts)), chance.randrange(3)
            if how == 0:
                del parts[a]
            elif how == 1:
                parts[a], parts[b] = parts[b], parts[a]
            else:
                parts.insert(a, parts[b])
        broken.append("".join(parts))

    def play(i):
        own = place / str(i)
        own.mkdir()
        shutil.copy(ROOT / EXAMPLES[i % len(EXAMPLES)] / "main.scene", own)
        file = own / "main.na"
        file.write_text(broken[i], encoding="utf-8", newline="\n")
        program = own / "game.exe"
        code, said, wrong = run(NOIRA, "build", file, "--out", program)
        fine = code == 0
        if fine:
            code, said, wrong = run(program, "--replay", place / "keys.replay")
        # A mistake in the game gives 1, and says where in the game it is.
        if code != 0 and (code != 1 or "main.na:" not in said + wrong):
            return f"file {i} crashed Noira: exit {code}. It is {file}"
        shutil.rmtree(own)
        return fine

    with ThreadPoolExecutor(os.cpu_count()) as pool:
        results = list(pool.map(play, range(len(broken))))
    for result in results:
        if isinstance(result, str):
            raise Failed(result)
    return f"20,000 files, {sum(results)} of them still fine and played for 20 frames"


def check_speed():
    body = "fn walk{}(px)\n  for e in all Enemy\n    let dx = px - e.x\n    let far = sqrt(dx * dx + 1)\n    if far > 4\n      e.vx = dx / far * e.speed\n    else\n      e.vx = 0\n"
    source = "noira 1\ncomponent Enemy speed=30\n" + "".join(body.format(i) for i in range(1_250))
    file = write(folder("long"), source)
    good(NOIRA, "check", file)
    ms = fastest(lambda: run(NOIRA, "check", file))
    return passes(ms < 100, f"{source.count(chr(10))} lines in {ms:.1f} ms")


def recording(example, replay=None):
    """The hash after each frame, and what comes after them."""
    said = good(NOIRA, "run", ROOT / example / "main.na", "--replay", replay or ROOT / example / "exam.replay", "--hashes").splitlines()
    hashes = [line for line in said if re.fullmatch(r"\d+ [0-9a-f]{16}", line)]
    return hashes, said[len(hashes) :]


def same_twice():
    frames = 0
    for example in "examples/asteroids", "examples/flappy", "examples/swarm":
        once, twice = recording(example), recording(example)
        passes(once == twice and once[0], f"{example} played out differently the second time")
        frames += len(once[0])
    return f"{frames} frames"


def recordings():
    for example, text in ("flappy", "score: SCORE 10"), ("swarm", "banner: WAVE CLEAR"), ("asteroids", "banner: FIELD CLEAR"):
        said = recording(f"examples/{example}")[1]
        passes(text in said, f"{example} should end with {text}, but it says {said}")
    return "Flappy ends with SCORE 10, Swarm with WAVE CLEAR and Asteroids with FIELD CLEAR"


def changed_input():
    lines = (ROOT / "examples/flappy/exam.replay").read_text(encoding="utf-8").splitlines()
    flaps = [line.split()[1] for line in lines if re.fullmatch(r"input \d+ flap", line)]
    at = flaps[len(flaps) // 2]
    other = folder("input") / "other.replay"
    other.write_text("\n".join(line for line in lines if not line.startswith(f"input {at} ")) + "\n", newline="\n")
    right, changed = recording("examples/flappy")[0], recording("examples/flappy", other)[0]
    first = next((a.split()[0] for a, b in zip(right, changed) if a != b), "none")
    return passes(first == at, f"without the flap in frame {at}, the first other hash is in frame {first}")


# Stops in frame 3, on line 6.
STOPS = "noira 1\non tick\n  let items = [1, 2, 3]\n  # The list has no fourth item.\n  let i = frame()\n  player.x = items[i]\n"


def run_errors():
    file = write(folder("stops"), STOPS)
    good(NOIRA, "run", file, "--frames", "3")
    code, said, wrong = run(NOIRA, "run", file, "--frames", "4")
    return passes(code == 1 and "main.na:6:" in wrong, f"frame 3: {(said + wrong).strip()}")


class Live:
    """A game that plays while its file is changed."""

    def __init__(self, name, source):
        self.place = folder(name)
        self.file = write(self.place, source)
        self.said = self.place / "said.txt"
        with self.said.open("w") as out:
            self.game = subprocess.Popen([NOIRA, "run", str(self.file)], stdout=out, stderr=out)

    def waits_for(self, start, times=1):
        end = time.monotonic() + 30
        while time.monotonic() < end:
            if sum(line.startswith(start) for line in self.lines()) >= times:
                return
            time.sleep(0.02)
        raise Failed(f"no line {times} with `{start}`: {self.lines()}")

    def lines(self):
        return self.said.read_text(encoding="utf-8").splitlines()

    def frames(self):
        return sum(line.startswith("frame ") for line in self.lines())

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.game.kill()
        self.game.wait()


# Moves the player only once, so the next version of the file can ask whether they are still there.
WALK = "noira 1\non tick\n  if frame() == 0\n    player.x = 10\n"
STILL_THERE = "noira 1\non tick\n  if player.x < 10\n    let gone = [0][1]\n  player.x += 5\n"


def keeps_state():
    with Live("keeps", WALK) as live:
        live.waits_for("frame ")
        live.file.write_text(STILL_THERE, newline="\n")
        live.waits_for("Reloaded in ")
        live.waits_for("frame ", live.frames() + 1)
        passes(not any("waits in frame" in line for line in live.lines()), str(live.lines()))
    return "the player was at 10 before an edit, and went on from there with the new rule"


def broken_edit():
    with Live("broken", WALK) as live:
        live.waits_for("frame ")
        live.file.write_text(WALK.replace("player", "plyer"), newline="\n")
        live.waits_for("Not reloaded")
        live.waits_for("frame ", live.frames() + 1)
    return "the edit was refused, and the game went on"


def reload_speed():
    file = copy("examples/swarm", "reload")
    file.write_text(file.read_text(encoding="utf-8").replace("speed=12", "speed=13"), encoding="utf-8", newline="\n")
    program = file.with_name("next.exe")
    ms = fastest(lambda: good(NOIRA, "build", file, "--out", program))
    return passes(ms < 16, f"{ms:.0f} ms to build the new version. The game plays on with the old one until then")


def build(file):
    program = file.with_name("game.exe")
    good(NOIRA, "build", file, "--out", program)
    return program


def build_same():
    frames = 0
    for example in EXAMPLES + RULES:
        file = copy(example, example.replace("/", "-"))
        replay = ROOT / example / "exam.replay"
        how = ["--replay", replay] if replay.exists() else ["--frames", 10 if example in RULES else 300]
        built, ran = good(build(file), *how, "--hashes"), good(NOIRA, "run", file, *how, "--hashes")
        passes(built == ran and built, f"{example} differs")
        frames += len(re.findall(r"^\d+ [0-9a-f]{16}$", built, re.M))
    return f"{len(EXAMPLES + RULES)} games, {frames} frames"


def build_errors():
    file = write(folder("stops"), STOPS)
    expected = run(NOIRA, "run", file, "--frames", "9")
    said = run(build(file), "--frames", "9")
    return passes(said == expected and said[0] == 1, f"expected {expected}, and it said {said}")


def build_time():
    file = copy("examples/swarm", "time")
    start = time.perf_counter()
    build(file)
    first = time.perf_counter() - start
    file.write_text(file.read_text(encoding="utf-8").replace("speed=12", "speed=13"), encoding="utf-8", newline="\n")
    start = time.perf_counter()
    build(file)
    again = time.perf_counter() - start
    return passes(first < 10 and again < 5, f"{first:.2f} s, and {again:.2f} s after an edit")


def build_size():
    size = build(copy("examples/swarm", "size")).stat().st_size / 1e6
    return passes(size < 1, f"{size:.2f} MB")


TIMES = {}


def speed(rule, style, limit):
    """The game from benchmarks/rules, the Rust version to beat, and how many times its time Noira may take."""

    def test():
        if not TIMES:
            said = good(sys.executable, ROOT / "benchmarks/run.py", "--only", "noira,rust", "--rounds", "3", "--lines")
            # Lines such as `Rust chase tuned 0.0061`.
            TIMES.update((key, float(ms)) for key, ms in (line.rsplit(" ", 1) for line in said.splitlines() if " " in line))
        keys = f"Noira {rule} plain", f"Rust {rule} {style}"
        for key in keys:
            passes(key in TIMES, f"no time for {key}")
        noira, rust = (TIMES[key] for key in keys)
        return passes(noira / rust <= limit, f"{noira:.4f} ms against {rust:.4f} ms, {noira / rust:.2f} times")

    return test


def game_size():
    count = lambda name: sum(bool(line.strip()) for line in (ROOT / f"examples/{name}/main.na").read_text(encoding="utf-8").splitlines())
    lines = {name: count(name) for name in ["asteroids", "flappy", "swarm"]}
    return passes(max(lines.values()) < 150, ", ".join(f"{name} {n}" for name, n in lines.items()))


def docs_work():
    # Every other piece between the fences is code.
    pieces = [piece.lstrip() for piece in (ROOT / "README.md").read_text(encoding="utf-8").split("```")[1::2]]
    programs = [piece for piece in pieces if piece.startswith(("noira 1", "noira 2"))]
    for program in programs:
        good(NOIRA, "check", write(folder("readme"), program))
    return passes(programs, f"{len(programs)} programs")


def same_hashes():
    # One PC can't check this, but the CI run compares them, so this asks GitHub how the last one went.
    how = ["--workflow", "ci.yml", "--branch", "main", "--status", "completed", "--limit", "1", "--json", "conclusion,displayTitle"]
    code, said, wrong = run("gh", "run", "list", *how, "--jq", '.[] | .conclusion + ": " + .displayTitle', cwd=ROOT)
    return passes(code == 0 and said.startswith("success"), f"CI: {(said or wrong).strip()}")


# The id, what it takes to pass, and the test. A text instead of a test is what is still needed for it.
ITEMS = [
    ("check.examples", "Every example and benchmark rule passes the checker", examples),
    ("check.mistakes", "20 common mistakes are each reported on the right line, and typos with the right name", mistakes),
    ("check.together", "Mistakes in different places are reported in one go", together),
    ("check.fuzz", "20,000 broken files give errors, never a crash", fuzz),
    ("check.speed", "A file of 10,000 lines is checked in under 100 ms", check_speed),
    ("run.same_twice", "A game with the same input gives the same hash on every frame, twice", same_twice),
    ("run.recordings", "Games recorded in NoirEngine end the same way in Noira", recordings),
    ("run.changed_input", "One changed key press shows in the hash from that frame on, and not before", changed_input),
    ("run.errors", "A mistake while playing stops the game with its line and column", run_errors),
    ("reload.keeps_state", "After an edit the game goes on where it was, with the new rule", keeps_state),
    ("reload.broken_edit", "After a broken edit the game goes on with the old rules", broken_edit),
    ("reload.speed", "Swarm checks and reloads in under 16 ms, less than a frame", reload_speed),
    ("build.same", "Built examples and benchmark rules match `noira run` on every frame", build_same),
    ("build.errors", "A built game stops on the same mistake, with the same words", build_errors),
    ("build.time", "Swarm builds from nothing in under 10 s, and again after an edit in under 5 s", build_time),
    ("build.size", "Built Swarm is under 1 MB", build_size),
    ("speed.game", "A whole game with 20,000 things: no slower than plain Rust", speed("game", "plain", 1)),
    ("speed.game_tuned", "The same, at most twice the time of Rust tuned by hand", speed("game", "tuned", 2)),
    ("speed.chase", "10,000 enemies walk to the player: no slower than plain Rust", speed("chase", "plain", 1)),
    ("speed.follow", "10,000 enemies follow each other: no slower than plain Rust", speed("follow", "plain", 1)),
    ("speed.hits", "1,000 shots against 10,000 enemies: no slower than plain Rust", speed("hits", "plain", 1)),
    ("speed.spray", "100 shots appear and vanish each frame: no slower than plain Rust", speed("spray", "plain", 1)),
    ("speed.chase_tuned", "The same, at most twice the time of Rust tuned by hand", speed("chase", "tuned", 2)),
    ("speed.follow_tuned", "The same, at most twice the time of Rust tuned by hand", speed("follow", "tuned", 2)),
    ("speed.hits_tuned", "The same, at most twice the time of Rust tuned by hand", speed("hits", "tuned", 2)),
    ("speed.spray_tuned", "The same, at most twice the time of Rust tuned by hand", speed("spray", "tuned", 2)),
    ("agent.game_size", "Each whole game is under 150 lines that aren't blank", game_size),
    ("agent.docs_work", "Every Noira program in the README passes the checker", docs_work),
    ("agent.guide", "One page has the whole language, under 16 KB", "a language guide next to the README's summary"),
    ("language.files", "A game can have more than one file", "a way to use one file from another"),
    ("language.touch", "A rule can run when two things touch", "`on touch`"),
    ("language.text", "A rule can put numbers into text", "text formatting"),
    ("language.stable", "A game that works keeps working in later versions", "a promise about the syntax"),
    ("engine.window", "A game opens a window, draws and plays sound", "Noira inside NoirEngine"),
    ("engine.components", "Rules can use every NoirEngine component", "all but 8 of them, outside a library"),
    ("engine.gamepad", "Recorded gamepad sticks play back", "stick input in replays"),
    ("engine.web", "A game runs in a browser", "a page that shows it"),
    ("engine.phone", "A game runs on Android", "an Android build"),
    ("platform.same_hashes", "Windows, Linux and macOS give the same hashes in the last finished CI run", same_hashes),
    ("tools.editor", "Editors show mistakes while you type", "a language server"),
    ("tools.format", "A command puts a file in the standard layout", "a formatter"),
    ("tools.debugger", "You can stop a game at a line and look at its values", "a debugger"),
]


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    words = sys.argv[1:]
    show, only = words == ["--list"], words[1] if len(words) == 2 and words[0] == "--only" else ""
    if words and not show and not only:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    items = [item for item in ITEMS if only in item[0]]
    if not items:
        print(f"no item has `{only}` in its name. --list shows them all.", file=sys.stderr)
        sys.exit(2)
    if show:
        for name, bar, test in items:
            print(f"{name:22} {bar}{' (not built yet)' if isinstance(test, str) else ''}")
        return
    if not os.path.exists(NOIRA):
        print(f"There is no {NOIRA}. Run bootstrap.bat, or put the path of a Noira in NOIRA.", file=sys.stderr)
        sys.exit(2)
    os.environ["NOIRA"] = NOIRA
    results = []
    for name, bar, test in items:
        start = time.perf_counter()
        if isinstance(test, str):
            status, detail = "todo", f"not built yet, needs {test}"
        else:
            try:
                status, detail = "pass", test()
            except (Failed, OSError) as e:
                status, detail = "fail", str(e)
        print(f"{status if status != 'fail' else 'FAIL'}  {name:22} {detail}", flush=True)
        results.append(dict(id=name, bar=bar, status=status, detail=detail, seconds=round(time.perf_counter() - start, 2)))
    count = lambda status: sum(result["status"] == status for result in results)
    print(f"\n{count('pass')} of {len(items)} pass, {count('fail')} fail, {count('todo')} not built yet")
    file = WORK / "exam-result.json"
    file.parent.mkdir(exist_ok=True)
    file.write_text(json.dumps(results, indent=1) + "\n", encoding="utf-8")
    print(f"The same as JSON: {file}")
    sys.exit(count("fail") > 0)


main()
