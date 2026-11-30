#!/usr/bin/env python3
"""Terminal demo for the README: demo.gif and demo.png (a still of the last scene).

    python bench/demo/demo.py --bykit target/release/bykit.exe --out assets

Needs Pillow, pytest, git, ffmpeg and a Chromium-family browser (--browser, else BYKIT_BROWSER or
the first one found). Nothing is downloaded.

Everything on screen is recorded: the script creates a small project in a temp folder, runs each
command with the given binary and draws what it printed. It stops with an error when a command
fails or its result is not the expected one. The output is never edited, except:
- Two things that differ per machine become placeholders: pytest's duration becomes `<time>` and
  the path of bykit's log file becomes `<log file>`.
- An output with too many lines is cut, and the cut is marked with `…`. A cut that would hide the
  point of a scene (the changed lines, the failure, the file names) is an error.
- Long lines wrap: output at the right edge, as in a terminal, and commands before an option.
  The +/- lines of a diff get a colour.
The commands are the ones that ran, but bykit's path is shown as `bykit`. Captions are written
here; the line counts in them are measured. Port 5173 is really used (--port changes it, and the
picture). The script stops if any text to be drawn holds a user, host or home name, or an absolute
path.

Font: a monospace font whose licence allows this. Default: an installed Ubuntu Mono (Ubuntu Font
Licence 1.0, which puts no conditions on documents and images made with it). It also draws the demo
page, so the screenshots contain no other font. A character the font does not have is an error.

Same bykit, pytest, Pillow, font and browser: same frames (the script prints a checksum). The
browser draws the screenshots, so another browser version can change a few pixels. Another
ffmpeg version can change the GIF's colours and size, but not the frames.

The frames have no transparent pixels: with them, ffmpeg stores every frame whole, and the GIF
becomes almost three times as large. So the window has square corners; its border and dark
background work on GitHub's light and dark pages. The script also prints the Markdown that shows
demo.png to people who ask their system for less motion.
"""
import argparse
import functools
import hashlib
import html
import http.server
import io
import os
import re
import shutil
import socketserver
import subprocess
import sys
import threading
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import benchenv as E  # noqa: E402
from PIL import Image, ImageChops, ImageDraw, ImageFont, __version__ as PILLOW  # noqa: E402

# ------------------------------------------------------------------ looks (sizes before SCALE)
SCALE = 2  # drawn at twice the size, so text stays sharp on high-density screens
WIDTH, HEIGHT, PAD = 830, 572, 24
BAR, TOP = 42, 108  # title bar; first terminal line
SIZE, ADVANCE, LEADING, ROWS = 22, 12.5, 31, 14  # font size at most, width of one character, line height
COLS = int((WIDTH - 2 * PAD) // ADVANCE)
COLORS = dict(bg="#161b22", bar="#21262d", border="#57606a", text="#d7dee6", bright="#ffffff", dim="#9aa4af",
              prompt="#56d364", plus="#56d364", minus="#ff8a80")
TYPE_STEP, TYPE_TIME = 4, 8  # characters per frame, hundredths of a second per frame
FADE_OUT = (0.66, 0.33)  # how visible a scene is while it goes away
FADE_IN = (0.33, 0.66)  # and while it comes in; the other way round would flicker
MAX_BYTES, GOAL_BYTES = 3_000_000, 1_500_000


def stop(text):
    sys.exit("error: " + E.scrub(text))


# ------------------------------------------------------------------ the example project
REFUND = """\
  async refund(id: string, amount: number) {
    const order = await this.load(id);
    if (amount > order.paid) {
      throw new Error("refund exceeds payment");
    }
    const result = await this.bank.refund(order, amount);
    await this.audit("refund", id, amount);
    return result;
  }
"""
YAML = """\
# Reviewed by hand: keep the order.
server:
  host: 0.0.0.0
  port: 8080  # also set in the load balancer
  tags: [web, 'blue']
"""
PAGE = """<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Orders</title>
<link rel="icon" href="data:,"><style>
@font-face{font-family:demo;src:url(font.ttf);font-weight:400 700}
:root{color-scheme:light dark;--bg:#f6f8fa;--card:#fff;--ink:#1f2328;--soft:#59636e;--line:#d1d9e0;--go:#1a6fd4}
@media (prefers-color-scheme:dark){:root{--bg:#0d1117;--card:#1c2330;--ink:#f0f6fc;--soft:#a5b0bb;--line:#3d444d;--go:#2f81f7}}
*{box-sizing:border-box}body{margin:0;padding:28px;background:var(--bg);color:var(--ink);font:28px/1.3 demo}
h1{margin:0 0 18px;font-size:44px}
.card{display:flex;justify-content:space-between;background:var(--card);border:2px solid var(--line);
border-radius:12px;padding:18px 22px;margin-bottom:14px}.card span{color:var(--soft)}
button{font:700 28px demo;color:#fff;background:var(--go);border:0;border-radius:10px;padding:12px 26px}
</style></head><body><h1>Orders</h1>
<div class="card"><b>Desk lamp</b><span>paid</span></div>
<div class="card"><b>Notebook</b><span>refunded</span></div>
<button>New order</button></body></html>
"""


def make_project(root, font):
    names = [f"{verb}{noun}" for verb in ("create", "update", "cancel", "archive", "export")
             for noun in ("Order", "Item", "Invoice", "Shipment")]
    lines = ['import { Bank } from "./bank";', "", "export class Orders {", "  constructor(private bank: Bank) {}", ""]
    for i, name in enumerate(names):
        if i == len(names) // 2:
            lines += REFUND.splitlines() + [""]
        lines += [f"  async {name}(id: string) {{", "    const order = await this.load(id);"]
        lines += [f'    await this.audit("{name}", id, {step});' for step in range(20)]
        lines += ["    return order;", "  }", ""]
    lines.append("}")
    tests = ["from orders import refund", ""]
    for amount in range(1, 81):
        tests += ["", f"def test_refund_of_{amount}():", f"    assert refund({amount}, paid=100) == {amount}", ""]
    tests += ["", "def test_refund_cap():", "    assert refund(50, paid=30) == 30"]
    for name, text in (("src/orders.ts", "\n".join(lines) + "\n"), ("config.yaml", YAML), ("site/index.html", PAGE),
                       ("orders.py", "def refund(amount, paid):\n    return amount\n"),
                       ("test_orders.py", "\n".join(tests) + "\n")):
        p = root / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(text.encode("utf-8"))
    shutil.copyfile(font, root / "site/font.ttf")
    return len(lines)


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


class Server(http.server.ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = False  # on Windows, reuse would hide that the port is taken

    def server_bind(self):  # HTTPServer looks up the host name here, which can be slow
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address[:2]


# ------------------------------------------------------------------ recording
def need(ok, what, out=""):
    if not ok:
        stop(f"{what}\n{out}" if out else what)


class Recorder:
    def __init__(self, bykit, root, env):
        self.bykit, self.root, self.env = bykit, root, env

    def call(self, args):
        try:
            r = E.run_capture(args, 120, cwd=self.root, env=self.env)
        except (OSError, subprocess.TimeoutExpired) as e:
            stop(f"{Path(args[0]).name} could not run ({type(e).__name__})")
        try:
            return r.returncode, (r.stdout + r.stderr).decode("utf-8").replace("\r\n", "\n").rstrip("\n")
        except UnicodeDecodeError:
            stop(f"{Path(args[0]).name} printed text that is not UTF-8")

    def bykit_call(self, args, code=0):
        """(the command as shown, its real output); any other exit code is an error."""
        rc, out = self.call([self.bykit, *args])
        shown = "bykit " + " ".join(args)
        need(rc == code, f"`{shown}` exited {rc}, expected {code}:", out)
        return shown, out


def once(pattern, placeholder, text, what):
    """Replace one part that differs per machine; it must be there exactly once."""
    text, n = re.subn(pattern, placeholder, text)
    need(n == 1, f"expected {what} once, found it {n} times:", text)
    return text


def record(rec, total_lines, port):
    """The scenes: dict(caption=, steps=[(command, output)], keys=[text a cut must not hide], images=[...])."""
    root, scenes = rec.root, []

    cmd, out = rec.bykit_call(["read", "src/orders.ts", "--symbol", "Orders.refund"])
    bodies = [re.sub(r"^\s*\d+: ", "", ln) for ln in out.split("\n")]
    need(bodies == REFUND.rstrip("\n").split("\n"), "`bykit read --symbol` did not print exactly the method:", out)
    scenes.append(dict(caption=f"Read one method of a {total_lines}-line file", steps=[(cmd, out)],
                       keys=out.split("\n")))

    git = ["git", "-c", "user.name=demo", "-c", "user.email=demo@example.com"]
    for args in (["git", "init", "-q"], ["git", "config", "core.autocrlf", "false"], [*git, "add", "-A"],
                 [*git, "commit", "-qm", "demo"]):
        rc, out = rec.call(args)
        need(rc == 0, "git could not prepare the example project:", out)
    set_step = rec.bykit_call(["json", "config.yaml", "--set", "server.port=8443"])
    need("config.yaml" in set_step[1], "`bykit json --set` did not name the file:", set_step[1])
    need((root / "config.yaml").read_bytes() == YAML.replace("8080", "8443").encode(),
         "`bykit json --set` changed more than the one value")
    diff_step = rec.bykit_call(["diff", "--file", "config.yaml"])
    changed = [ln for ln in diff_step[1].split("\n") if re.match(r"[+-](?![+-])", ln)]
    comment = "  # also set in the load balancer"
    need(changed == [f"-  port: 8080{comment}", f"+  port: 8443{comment}"], "`bykit diff` shows another change:", diff_step[1])
    scenes.append(dict(caption="Change one YAML value, keep the comment", steps=[set_step, diff_step], diff=True, keys=changed))

    pytest = ["python", "-m", "pytest", "-v"]
    rc, raw = rec.call([shutil.which("python", path=rec.env["PATH"]) or "python", *pytest[1:]])
    passed = raw.count(" PASSED ")
    need(rc == 1 and passed == 80 and "1 failed, 80 passed" in raw, "pytest did not give 1 failure and 80 passes (is it installed?):", raw[-600:])
    cmd, out = rec.bykit_call(["run", "--", *pytest], code=1)
    keys = ["FAILED test_orders.py::test_refund_cap - assert 50 == 30", "1 failed, 80 passed", "log: "]
    need(all(k in out for k in keys)
         and " PASSED" not in out, "`bykit run` did not show just the failure:", out)
    log = re.search(r"(?m)^log: (.+)$", out)
    need(log and Path(log.group(1)).is_file(), "`bykit run` named no log file:", out)
    need(Path(log.group(1)).read_text(encoding="utf-8", errors="replace").count(" PASSED ") == passed, "the log is not complete")
    out = once(r"(?<=80 passed in )\d+\.\d+s\b", "<time>", out, "pytest's duration")
    out = once(r"(?m)(?<=^log: ).+$", "<log file>", out, "the log path")
    scenes.append(dict(caption=f"{len(raw.splitlines())} lines of pytest output: see the failure, keep the log", steps=[(cmd, out)],
                       keys=keys))

    cmd, out = rec.bykit_call(["shot", f"http://127.0.0.1:{port}/", "--out", "ui.png", "--size", "640x400", "--theme", "light,dark"])
    files = [root / f"ui-{theme}.png" for theme in ("light", "dark")]
    images = []
    for f in files:
        need(f.is_file() and f.name in out, f"`bykit shot` did not write and name {f.name}:", out)
        with Image.open(f) as im:
            need(im.format == "PNG" and im.size == (640, 400), f"{f.name} is not a 640×400 PNG")
            images.append(im.convert("RGB"))
    tone = [im.resize((1, 1), Image.Resampling.BOX).convert("L").getpixel((0, 0)) for im in images]
    need(tone[0] > 180 and tone[1] < 80, f"the two screenshots are not light and dark (average brightness {tone})")
    scenes.append(dict(caption="Take real screenshots, light and dark", steps=[(cmd, out)], images=images,
                       keys=[f.name for f in files]))
    return scenes


# ------------------------------------------------------------------ text to lines
def to_lines(text):
    """As a terminal shows it: wrapped at the right edge."""
    return [ln[i:i + COLS] for ln in text.split("\n") for i in range(0, max(1, len(ln)), COLS)]


def command_lines(text):
    """Wrapped before an option, which stays with its value. Joined again, the lines are the command."""
    lines = []
    while len(text) > COLS:
        end = text.rfind(" --", 0, COLS) + 1 or COLS
        lines.append(text[:end])
        text = text[end:]
    return lines + [text]


def lay_out(scene, number):
    """[(kind, text)] per step, cut to the rows on screen. Only outputs are cut, and the cut is marked."""
    rows = ROWS
    if scene.get("images"):
        rows -= 8  # the pictures
    steps = [(command_lines("$ " + cmd), to_lines(out)) for cmd, out in scene["steps"]]
    free = rows - sum(len(c) for c, _ in steps) - sum(len(o) for _, o in steps[:-1])
    last = steps[-1][1]
    need(free >= 2 or len(last) <= free, f"scene {number} does not fit on the screen")
    if len(last) > free:
        hidden = len(last) - free + 1
        last[free - 1:] = [f"… {hidden} more lines"]
    for key in scene["keys"]:
        need(key in "".join(last), f"scene {number} would not show `{key}`; it needs more rows")
    for text in [scene["caption"]] + [ln for pair in steps for part in pair for ln in part]:
        leak = E.leaks(text) or re.findall(r"(?i)(?<![\w/])[a-z]:[\\/]|(?<![\w.:/<])/(?:tmp|var|home|users|private|mnt|root)/|\\\\", text)
        need(not leak, f"scene {number} would show private data or an absolute path")
    need(len(scene["caption"]) <= COLS, f"the caption of scene {number} is too long")
    return steps


# ------------------------------------------------------------------ drawing
class Screen:
    def __init__(self, font_path):
        make = lambda size: ImageFont.truetype(str(font_path), size, layout_engine=ImageFont.Layout.BASIC)
        size = next((n for n in range(SIZE * SCALE, 20, -1) if make(n).getlength("M") <= ADVANCE * SCALE), 21)
        self.font, self.bold = make(size), make(size)
        try:
            self.bold.set_variation_by_name("Bold")
        except OSError:  # not a variable font: captions are drawn in its one weight
            pass
        for font in (self.font, self.bold):
            need(len({font.getlength(c) for c in "iW.…"}) == 1 and font.getlength("M") <= ADVANCE * SCALE,
                 "the font is not monospaced")
        self.missing = bytes(self.font.getmask("\U0010fffe"))
        w, h = WIDTH * SCALE, HEIGHT * SCALE
        self.empty = Image.new("RGB", (w, h), COLORS["bg"])
        d = ImageDraw.Draw(self.empty)
        d.rectangle((0, 0, w, BAR * SCALE), fill=COLORS["bar"])
        for i in range(3):
            x, y = (PAD + i * 24) * SCALE, BAR * SCALE // 2
            d.ellipse((x, y - 6 * SCALE, x + 12 * SCALE, y + 6 * SCALE), fill=COLORS["border"])
        d.rectangle((0, 0, w - 1, h - 1), outline=COLORS["border"], width=SCALE)

    def text(self, d, row, text, color, col=0, font=None, y=None):
        y = TOP + row * LEADING if y is None else y
        for i, c in enumerate(text):
            if c == " ":
                continue
            need(bytes(self.font.getmask(c)) != self.missing, f"the font has no character for U+{ord(c):04X}")
            x = int((PAD + (col + i) * ADVANCE) * SCALE)
            d.text((x, y * SCALE), c, font=font or self.font, fill=COLORS[color])

    def draw(self, caption, lines, cursor=None, images=(), seen=1.0):
        """lines: [(kind, text)]; cursor: (row, column); seen < 1: the scene fades."""
        im = self.empty.copy()
        d = ImageDraw.Draw(im)
        self.text(d, 0, caption, "bright", font=self.bold, y=BAR + 18)
        for row, (kind, text) in enumerate(lines):
            if kind == "command" and text.startswith("$ "):
                self.text(d, row, "$", "prompt")
                self.text(d, row, text[2:], "bright", 2)
            else:
                self.text(d, row, text, "bright" if kind == "command" else kind)
        if cursor:
            row, col = cursor
            x, y = PAD + col * ADVANCE, TOP + row * LEADING
            d.rectangle((x * SCALE, (y + 1) * SCALE, (x + ADVANCE - 1) * SCALE, (y + SIZE + 1) * SCALE), fill=COLORS["dim"])
        if images:
            gap = 18
            w = (WIDTH - 2 * PAD - gap) // 2
            for i, shot in enumerate(images):
                h = w * shot.height // shot.width
                x, y = PAD + i * (w + gap), HEIGHT - 20 - h
                im.paste(shot.resize((w * SCALE, h * SCALE), Image.Resampling.LANCZOS), (x * SCALE, y * SCALE))
                d.rectangle((x * SCALE, y * SCALE, (x + w) * SCALE - 1, (y + h) * SCALE - 1), outline=COLORS["border"], width=SCALE)
        if seen < 1:
            im = Image.blend(self.empty, im, seen)
        return im


def kind_of(line, scene):
    if scene.get("diff") and re.match(r"\+(?!\+\+)", line):
        return "plus"
    if scene.get("diff") and re.match(r"-(?!--)", line):
        return "minus"
    return "dim" if line.startswith("… ") else "text"


def film(screen, scenes, laid_out, reading):
    """[(frame, hundredths of a second)] and the still. The film starts and ends in the last scene's
    pause: the first frame shows something where animation is off, and the loop has no jump."""
    frames, still = [], None
    add = lambda t, *args, **kw: frames.append((screen.draw(*args, **kw), t))
    for scene, steps, pause in zip(scenes, laid_out, reading):
        caption, shown = scene["caption"], []
        for seen in FADE_IN:
            add(8, caption, [("command", "$ ")], (0, 2), seen=seen)
        add(35, caption, [("command", "$ ")], (0, 2))
        for n, (command, output) in enumerate(steps):
            text = "".join(command)
            for end in [*range(2 + TYPE_STEP, len(text), TYPE_STEP), len(text)]:
                typed, left = [], end
                for part in command:
                    if left > 0:
                        typed.append(part[:left])
                        left -= len(part)
                at = (len(shown) + len(typed) - 1, len(typed[-1]))
                if at[1] == COLS:
                    at = (at[0] + 1, 0)
                add(TYPE_TIME, caption, shown + [("command", t) for t in typed], at)
            shown += [("command", t) for t in command]
            add(20, caption, shown, (len(shown) - 1, min(len(command[-1]), COLS - 1)))
            shown = shown + [(kind_of(ln, scene) if n == len(steps) - 1 else "text", ln) for ln in output]
            if n < len(steps) - 1:
                add(50, caption, shown + [("command", "$ ")], (len(shown), 2))
        images = scene.get("images", ())
        if images:
            add(40, caption, shown)
            for seen in FADE_IN:
                soft = [Image.blend(Image.new("RGB", im.size, COLORS["bg"]), im, seen) for im in images]
                add(8, caption, shown, images=soft)
        if scene is scenes[-1]:
            still = screen.draw(caption, shown, images=images)
            frames.append((still, pause // 2))
            first = [(still, pause - pause // 2)]
            for seen in FADE_OUT:
                first.append((screen.draw(caption, shown, images=images, seen=seen), 8))
            frames = first + frames
        else:
            add(pause, caption, shown)
            for seen in FADE_OUT:
                add(8, caption, shown, seen=seen)
    return frames, still


# ------------------------------------------------------------------ files
def write_gif(ffmpeg, frames, target, work):
    """One ffmpeg palette for the whole film; each frame keeps its own time."""
    lines = ["ffconcat version 1.0"]
    for i, (im, t) in enumerate(frames):
        im.save(work / f"{i:04}.png", compress_level=1)
        lines += [f"file '{i:04}.png'", "option framerate 100",  # otherwise times are rounded to 1/25 s
                  f"duration {t / 100:.2f}"]
    (work / "list.txt").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    graph = ("split[a][b];[a]palettegen=max_colors=64:reserve_transparent=1:stats_mode=full[p];"
             "[b][p]paletteuse=dither=none:diff_mode=rectangle")
    r = subprocess.run([ffmpeg, "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", "list.txt", "-filter_complex", graph,
                        "-fps_mode", "passthrough", "-threads", "1", "-fflags", "+bitexact", "-flags:v", "+bitexact",
                        "-loop", "0", "-final_delay", str(frames[-1][1]), "-f", "gif", str(target)],
                       cwd=work, capture_output=True, stdin=subprocess.DEVNULL)
    need(r.returncode == 0, "ffmpeg failed:", r.stderr.decode("utf-8", "replace")[-600:])
    with Image.open(target) as gif:
        times = []
        for i in range(gif.n_frames):
            gif.seek(i)
            times.append(gif.info["duration"] // 10)
        need(gif.info.get("loop", 0) == 0 and sum(times) == sum(t for _, t in frames),
             f"the GIF lasts {sum(times) / 100:.2f} s instead of {sum(t for _, t in frames) / 100:.2f} s")
    size = target.stat().st_size
    need(size <= MAX_BYTES, f"the GIF has {size:,} bytes, more than {MAX_BYTES:,}")
    return size, len(times)


def find_font(chosen):
    if chosen:
        need(chosen.is_file(), "--font is not a file")
        return chosen
    roots = [Path(os.environ[k]) / rel for k, rel in (("LOCALAPPDATA", "Microsoft/Windows/Fonts"), ("WINDIR", "Fonts"))
             if os.environ.get(k)]
    roots += [Path.home() / ".local/share/fonts", Path.home() / "Library/Fonts", Path("/Library/Fonts"), Path("/usr/share/fonts")]
    for root in roots:
        for name in ("UbuntuMono[[]wght].ttf", "UbuntuMono-R.ttf"):
            found = sorted(root.rglob(name)) if root.is_dir() else []
            if found:
                return found[0]
    stop("Ubuntu Mono is not installed; give a monospace font with --font (its licence must allow this use)")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bykit", type=Path, required=True, help="the binary to record")
    ap.add_argument("--out", type=Path, required=True, help="folder for demo.gif and demo.png")
    ap.add_argument("--font", type=Path, help="monospace font file (default: an installed Ubuntu Mono)")
    ap.add_argument("--browser", help="Chromium-family browser for the screenshot")
    ap.add_argument("--link", help="path of that folder in the README (default: its name)")
    ap.add_argument("--ffmpeg", default=shutil.which("ffmpeg"))
    ap.add_argument("--port", type=int, default=5173, help="free port for the demo page; it is visible in the demo")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    E.exit_on_signals()
    need(a.bykit.is_file(), "--bykit is not a file")
    need(a.ffmpeg, "ffmpeg not found (--ffmpeg)")
    browser = a.browser or E.find_browser()
    need(browser, "no Chromium-family browser found (--browser)")
    font = find_font(a.font)
    screen = Screen(font)  # checks the font before anything runs
    top = Path(E.temp_dir("bykit-demo-", browser=True))
    root, state, work = top / "project", top / "state", top / "frames"
    for d in (root, state, work):
        d.mkdir()
    env = dict(os.environ, **E.child_tmp(), BYKIT_STATS="off", BYKIT_BROWSER=browser, NO_COLOR="1",
               LOCALAPPDATA=str(state), APPDATA=str(state), XDG_STATE_HOME=str(state), XDG_CONFIG_HOME=str(state),
               GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1", PYTHONDONTWRITEBYTECODE="1", COLUMNS="80",
               PYTEST_ADDOPTS="", PYTEST_DISABLE_PLUGIN_AUTOLOAD="1",
               PATH=str(Path(sys.executable).parent) + os.pathsep + os.environ.get("PATH", ""))
    for name in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"):  # set when started from a git hook
        env.pop(name, None)
    total_lines = make_project(root, font)
    rec = Recorder(str(a.bykit.resolve()), root, env)
    try:
        server = Server(("127.0.0.1", a.port), functools.partial(Quiet, directory=str(root / "site")))
    except OSError:
        stop(f"port {a.port} is not free; stop what uses it, or choose another with --port")
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        version = rec.bykit_call(["--version"])[1]
        scenes = record(rec, total_lines, a.port)
    finally:
        server.shutdown()
        server.server_close()
    laid_out = [lay_out(s, i) for i, s in enumerate(scenes, 1)]
    frames, still = film(screen, scenes, laid_out, reading=(340, 390, 350, 400))
    length = sum(t for _, t in frames) / 100
    need(15 <= length <= 25, f"the demo lasts {length:.1f} s, not 15 to 25 s")
    check = hashlib.sha256()
    for im, t in frames:
        check.update(im.tobytes() + t.to_bytes(4, "big"))
    gif = work / "demo.gif"
    size, count = write_gif(a.ffmpeg, frames, gif, work)
    png = io.BytesIO()
    still.save(png, "PNG", optimize=True)
    need(not ImageChops.difference(Image.open(io.BytesIO(png.getvalue())), still).getbbox(), "the still was not saved correctly")
    a.out.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(gif, a.out / "demo.gif")
    (a.out / "demo.png").write_bytes(png.getvalue())
    print(f"recorded: {version}; {len(scenes)} scenes, {length:.2f} s, {len(frames)} frames drawn, {count} in the GIF")
    for s, steps in zip(scenes, laid_out):
        print(f"\n# {s['caption']}")
        for command, output in steps:
            print("\n".join(["".join(command), *output]))
    print(f"\ndemo.gif: {size:,} bytes" + (f" (more than the goal of {GOAL_BYTES:,})" if size > GOAL_BYTES else "")
          + f"; demo.png: {len(png.getvalue()):,} bytes; {WIDTH * SCALE}×{HEIGHT * SCALE} px, shown at {WIDTH}")
    link = html.escape((a.link or a.out.resolve().name).rstrip("/"))
    alt = html.escape("bykit in a terminal. " + ". ".join(s["caption"] for s in scenes) + ".")
    print(f'''
<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="{link}/demo.png">
  <img src="{link}/demo.gif" width="{WIDTH}" alt="{alt}">
</picture>
''')
    print(f"checksum of the frames: {check.hexdigest()}")
    print(f"font: {' '.join(screen.font.getname())}; Pillow {PILLOW}; {E.browser_version(browser)}; "
          f"{(E.version([a.ffmpeg, '-version']) or 'ffmpeg (version unknown)').split(' Copyright')[0]}")


if __name__ == "__main__":
    main()
