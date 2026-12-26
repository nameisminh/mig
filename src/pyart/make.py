# Runs the Python file given (pyart.rs starts this) and prints what it draws in letters. Its pauses
# take no time: they are written down among the letters, so it moves as evenly as it was meant to.
import builtins, os, runpy, sys, threading, time, types

clock, nap, system, main = time.perf_counter, time.sleep, os.system, threading.main_thread()
# how far its own time is, by its pauses; since when that is so; how much later it has seen it to be
at, since, seen = 0.0, clock(), 0.0


def now():
    global seen
    seen = max(seen, clock() - since)
    return at + seen


def out(b):
    sys.stdout.flush()
    while b:
        b = b[os.write(1, b):]


def sleep(s):
    if threading.current_thread() is not main:
        return nap(s)
    global at, since, seen
    at, since, seen = at + max(seen, float(s)), clock(), 0.0
    out(b'\x1b_%d\x1b\\' % int(at * 1000))


# "cls" and "color 4", with no window for them
def command(c):
    w = str(c).lower().split()
    if w in (['cls'], ['clear']):
        out(b'\f')
    elif len(w) == 2 and w[0] == 'color':
        n = int(w[1][-1], 16)
        out(b'\x1b[38;5;%dm' % (n // 8 * 8 + [0, 4, 2, 6, 1, 5, 3, 7][n % 8]))
    else:
        return system(c)
    return 0


time.sleep, os.system = sleep, command
for n in 'time', 'monotonic', 'perf_counter':
    setattr(time, n, lambda zero=getattr(time, n)(): zero + now())
os.get_terminal_size = lambda *a: os.terminal_size((100, 30))
builtins.exit = builtins.quit = sys.exit

# ---- pygame, as far as letters go: there is no window, what is written in it is printed
ALPHA, screen = 65536, None


class Nothing:
    def __getattr__(self, name):
        if name[:2] == '__':
            raise AttributeError(name)
        return self

    __call__ = lambda self, *a, **k: self
    __iter__ = lambda self: iter(())
    __getitem__ = __int__ = __index__ = __len__ = lambda self, *a: 0


nothing = Nothing()


class Surface:
    # marks: (x, y, letters, color, width, height), in the order they were written
    def __init__(self, size=(0, 0), flags=0, *a, marks=()):
        self.size, self.clear, self.marks, self.dim = (int(size[0]), int(size[1])), bool(flags & ALPHA), list(marks), 1

    get_size = lambda self: self.size
    get_width = lambda self: self.size[0]
    get_height = lambda self: self.size[1]
    get_rect = lambda self, **k: Rect(self.size, k)
    set_colorkey = lock = unlock = set_clip = set_at = scroll = lambda self, *a, **k: None

    def convert(self, *a):
        s = Surface(self.size, ALPHA * self.clear, marks=self.marks)
        s.dim = self.dim
        return s

    convert_alpha = copy = convert

    def set_alpha(self, a=255, *_):
        self.dim = (255 if a is None else a) / 255

    def fill(self, color=0, rect=None, special_flags=0):
        if not rect and not special_flags:
            self.marks = []

    def blit(self, s, to=(0, 0), area=None, special_flags=0):
        if special_flags:
            # (what is added to the picture is its own light, blurred: whoever shows it does that)
            out(b'\x1b_g\x1b\\')
        if special_flags or not isinstance(s, Surface):
            return
        x, y = to[0], to[1]
        if not s.clear and s.dim == 1 and x <= 0 and y <= 0 and x + s.size[0] >= self.size[0] and y + s.size[1] >= self.size[1]:
            self.marks = []
        for a, b, text, rgb, w, h in s.marks:
            self.marks.append((x + a, y + b, text, rgb if s.dim == 1 else tuple(int(v * s.dim) for v in rgb), w, h))

    def blits(self, all, doreturn=1):
        for b in all:
            self.blit(*b)


class Rect(tuple):
    # (where a text goes: center=…, topleft=…)
    def __new__(cls, size, k):
        x = y = 0
        w, h = size
        for name, v in k.items():
            two = isinstance(v, (tuple, list))
            a, b = v if two else (v, v)
            if 'right' in name: x = a - w
            elif 'left' in name or name == 'x': x = a
            elif name in ('center', 'centerx', 'midtop', 'midbottom'): x = a - w // 2
            if 'bottom' in name: y = b - h
            elif 'top' in name or name == 'y': y = b
            elif name in ('center', 'centery', 'midleft', 'midright'): y = b - h // 2
        return tuple.__new__(cls, (x, y, w, h))

    x = left = property(lambda r: r[0])
    y = top = property(lambda r: r[1])
    w = width = property(lambda r: r[2])
    h = height = property(lambda r: r[3])
    center = property(lambda r: (r[0] + r[2] // 2, r[1] + r[3] // 2))


def rgb(c):
    if isinstance(c, (tuple, list)):
        return tuple(int(v) for v in c[:3])
    if isinstance(c, str) and c[:1] == '#':
        return tuple(bytes.fromhex(c[1:7]))
    return NAMES.get(str(c), (237, 237, 242))


NAMES = dict(red=(255, 0, 0), green=(0, 255, 0), blue=(0, 0, 255), white=(255, 255, 255), black=(0, 0, 0), yellow=(255, 255, 0), pink=(255, 192, 203), cyan=(0, 255, 255), magenta=(255, 0, 255), orange=(255, 165, 0), gold=(255, 215, 0))


class Font:
    def __init__(self, name=None, size=12, *a, **k):
        self.cell = max(1, round(size * .6))

    size = lambda self, text: (self.cell * len(text), self.cell * 2)
    get_height = get_linesize = lambda self: self.cell * 2
    get_ascent = lambda self: self.cell * 2
    metrics = lambda self, text: [(0, self.cell, 0, self.cell * 2, self.cell)] * len(text)

    def render(self, text, aa=True, color='white', *a):
        size = self.size(text)
        return Surface(size, ALPHA, marks=[(0, 0, text, rgb(color), *size)] if text.strip() else ())


def scaled(s, to, *a):
    k, m = to[0] / max(1, s.size[0]), to[1] / max(1, s.size[1])
    r = Surface(to, ALPHA * s.clear, marks=[(x * k, y * m, t, c, w * k, h * m) for x, y, t, c, w, h in s.marks])
    r.dim = s.dim
    return r


def set_mode(size=(960, 720), *a, **k):
    global screen
    if not screen:
        # (what it prints from now on is beside the window)
        out(b'\x1b_w\x1b\\')
        sys.stdout = open(os.devnull, 'w')
    screen = Surface(size if size[0] else (960, 720))
    return screen


def flip(*a):
    (W, H), marks = screen.size, screen.marks[-20000:]
    screen.marks = marks
    cell = max([-(-W // 200), -(-H // 160)] + [min((m[5] for m in marks), default=0) // 2])
    cols, rows, cells = W // cell, H // (cell * 2), {}
    for x, y, text, color, w, h in marks:
        r, c = int((y + h / 2) // (cell * 2)), round((x + w / 2) / cell - len(text) / 2)
        if 0 <= r < rows:
            for i, t in enumerate(text, c):
                if t != ' ' and 0 <= i < cols:
                    cells[r, i] = t, color
    p, ink, r, c = ['\f'], None, 0, 0
    for (y, x), (t, color) in sorted(cells.items()):
        if y > r:
            p.append('\n' * (y - r))
            r, c = y, 0
        if x > c:
            p.append(' ' * (x - c))
        if color != ink:
            p.append('\x1b[38;2;%d;%d;%dm' % color)
            ink = color
        p.append(t)
        c = x + 1
    out(''.join(p).encode())


class Clock:
    # as long as a frame takes here, as it would on the screen
    def tick(self, fps=0):
        s = max(1 / fps if fps else 0, min(clock() - since, .05))
        sleep(s)
        return int(s * 1000)

    tick_busy_loop = tick
    get_fps = lambda self: 60.0
    get_time = lambda self: 16


class Module(types.ModuleType):
    def __getattr__(self, name):
        if name[:2] == '__':
            raise AttributeError(name)
        return 1 if name.isupper() or name[:2] == 'K_' else nothing


def pygame():
    p, local = Module('pygame'), Module('pygame.locals')
    p.__path__, p.SRCALPHA = [], ALPHA
    p.Surface, p.Rect, p.Color = Surface, lambda *a: tuple(a), lambda *a: rgb(a if len(a) > 1 else a[0])
    space = lambda **k: types.SimpleNamespace(**k)
    p.display, p.font, p.time, p.transform, p.event = Module('display'), Module('font'), Module('time'), Module('transform'), Module('event')
    p.display.set_mode, p.display.flip, p.display.update, p.display.get_surface = set_mode, flip, flip, lambda: screen
    p.font.Font = p.font.SysFont = Font
    p.time.Clock, p.time.get_ticks = Clock, lambda: int(time.perf_counter() * 1000)
    p.time.wait = p.time.delay = lambda ms: sleep(ms / 1000)
    p.transform.scale = p.transform.smoothscale = scaled
    p.transform.rotate = lambda s, a: s
    p.transform.rotozoom = lambda s, a, k: scaled(s, (int(s.size[0] * k), int(s.size[1] * k)))
    p.event.get = lambda *a, **k: []
    local.SRCALPHA = ALPHA
    local.__all__ = 'SRCALPHA QUIT KEYDOWN KEYUP K_ESCAPE K_SPACE K_q K_r FULLSCREEN RESIZABLE DOUBLEBUF HWSURFACE BLEND_ADD BLEND_RGB_ADD'.split()
    p.locals = local
    sys.modules.update({'pygame': p, 'pygame.locals': local})


pygame()
sys.argv = sys.argv[1:]
sys.path.insert(0, os.path.dirname(sys.argv[0]))
runpy.run_path(sys.argv[0], run_name='__main__')
