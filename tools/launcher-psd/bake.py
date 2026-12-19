"""Bakes the launcher's Home pictures from the design file (mvsclassiclauncher.psd) and writes their places.

    python -I tools/launcher-psd/bake.py <mvsclassiclauncher.psd> [<press-kit "MultiVersus Logo - White.png">]

Needs Python 3 with Pillow and numpy. Writes crates/mvs-ui/launcher/art/home/*.png and
crates/mvs-ui/src/launcher/home_art.rs (each picture's box on the design's page).

The PSD holds two groups, "Launcher classic copia" (Classic: the official game) and "Launcher classic plus"
(Classic +: the game with mods). Its canvas is the launcher's page cropped to 1078 x 658: page pixels are canvas
pixels. What the painter cannot blend (soft light, the effects) is baked here:

- the background: the base and its gradient (stretched over the page's 22 columns and 2 rows past the canvas by a
  fit of the gradient), the two soft-light dot layers with their fill opacity;
- the fighters from the smart objects' own 1152 x 1280 pictures, placed as the PSD places them (Jason mirrored), the
  dot layer that lies over Jason baked into him;
- the logo from the press kit's white logo (sharper than the PSD's copy), its shield cut where the PSD's copy has
  none, with the PSD's darker copy 5 px under it baked as a shade; CLASSIC and the "+" mark with its drop shadow;
- PLAY!'s and the small buttons' shapes: the white base with its drop shadow, the face in its colour overlay, the
  linear-dodge ledge (drawn added by the launcher's painter).

Hard edges are redrawn at SCALE times the page (the layer's edge upsampled smooth, cut at half, then supersampled), so
they stay sharp on a large window.
"""

import json
import os
import struct
import sys
import zlib

import numpy as np
from PIL import Image, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
OUT = os.path.join(ROOT, 'crates', 'mvs-ui', 'launcher', 'art', 'home')
RS = os.path.join(ROOT, 'crates', 'mvs-ui', 'src', 'launcher', 'home_art.rs')

PAGE = (1100, 660)
CANVAS = (1078, 658)
SCALE = 3
BACK_SCALE = 2
GROUPS = {'classic': 'Launcher classic copia', 'plus': 'Launcher classic plus'}


# ----------------------------------------------------------------------------------------------------------------
# The PSD: layer records, channel pixels, effects, smart objects' files.

class R:
    def __init__(self, b, o=0):
        self.b, self.o = b, o

    def u8(self):
        v = self.b[self.o]; self.o += 1; return v

    def u16(self):
        v = struct.unpack_from('>H', self.b, self.o)[0]; self.o += 2; return v

    def i16(self):
        v = struct.unpack_from('>h', self.b, self.o)[0]; self.o += 2; return v

    def u32(self):
        v = struct.unpack_from('>I', self.b, self.o)[0]; self.o += 4; return v

    def i32(self):
        v = struct.unpack_from('>i', self.b, self.o)[0]; self.o += 4; return v

    def f64(self):
        v = struct.unpack_from('>d', self.b, self.o)[0]; self.o += 8; return v

    def skip(self):
        n = self.u32(); self.o += n

    def raw(self, n):
        v = self.b[self.o:self.o + n]; self.o += n; return v

    def ustr(self):
        n = self.u32(); return self.raw(2 * n).decode('utf-16-be').rstrip('\0')

    def key(self):
        n = self.u32(); return self.raw(n if n else 4).decode('latin1')


def desc_item(r, t):
    if t in ('Objc', 'GlbO'):
        return desc(r)
    if t == 'VlLs':
        n = r.u32(); return [desc_item(r, r.raw(4).decode('latin1')) for _ in range(n)]
    if t == 'doub':
        return r.f64()
    if t == 'UntF':
        r.raw(4); return r.f64()
    if t == 'TEXT':
        return r.ustr()
    if t == 'enum':
        return (r.key(), r.key())
    if t == 'long':
        return r.i32()
    if t == 'bool':
        return bool(r.u8())
    if t in ('type', 'GlbC'):
        r.ustr(); return r.key()
    if t == 'tdta':
        n = r.u32(); return r.raw(n)
    if t == 'UnFl':
        r.raw(4); return [r.f64() for _ in range(r.u32())]
    if t == 'comp':
        return r.raw(8)
    raise ValueError('descriptor item ' + t)


def desc(r):
    r.ustr()
    d = {'_class': r.key()}
    for _ in range(r.u32()):
        k = r.key()
        d[k] = desc_item(r, r.raw(4).decode('latin1'))
    return d


def packbits(b, o, rows, width):
    out = bytearray()
    for _ in range(rows):
        row = bytearray()
        while len(row) < width:
            n = struct.unpack_from('b', b, o)[0]; o += 1
            if n >= 0:
                row += b[o:o + n + 1]; o += n + 1
            elif n != -128:
                row += bytes([b[o]]) * (1 - n); o += 1
        out += row[:width]
    return bytes(out)


def read_psd(path):
    b = open(path, 'rb').read()
    assert b[:4] == b'8BPS' and struct.unpack_from('>H', b, 12)[0] == 3, 'an 8-bit RGB PSD'
    r = R(b, 26)
    r.skip()  # colour mode data
    r.skip()  # image resources
    r.u32()  # layer and mask info
    r.u32()  # layer info
    count = abs(r.i16())
    layers = []
    for _ in range(count):
        t, l, bt, rt = r.i32(), r.i32(), r.i32(), r.i32()
        chans = [(r.i16(), r.u32()) for _ in range(r.u16())]
        assert r.raw(4) == b'8BIM'
        blend = r.raw(4).decode('latin1')
        opacity, clipping, flags = r.u8(), r.u8(), r.u8()
        r.u8()
        end = r.u32(); end += r.o
        r.skip()  # mask
        r.skip()  # blending ranges
        n = r.u8(); name = r.raw(n).decode('latin1'); r.o += (4 - (1 + n) % 4) % 4
        L = dict(name=name, box=[l, t, rt, bt], chans=chans, blend=blend, opacity=opacity, clipping=clipping,
                 visible=not flags & 2, fill=255, section=None, fx={}, overlay=None, place=None)
        while r.o < end:
            r.raw(4); key = r.raw(4).decode('latin1'); ln = r.u32(); at = r.o
            if key == 'luni':
                k = struct.unpack_from('>I', b, at)[0]; L['name'] = b[at + 4:at + 4 + 2 * k].decode('utf-16-be')
            elif key in ('lsct', 'lsdk'):
                L['section'] = struct.unpack_from('>I', b, at)[0]
            elif key == 'iOpa':
                L['fill'] = b[at]
            elif key == 'lfx2':
                d = desc(R(b, at + 8))
                for k2, v in d.items():
                    for e in (v if isinstance(v, list) else [v]):
                        if isinstance(e, dict) and e.get('enab'):
                            L['fx'][e['_class']] = e
            elif key == 'SoCo':
                c = desc(R(b, at + 4))['Clr ']
                L['overlay'] = (c['Rd  '], c['Grn '], c['Bl  '])
            elif key == 'SoLd':
                # (only the file's id and the four corners: the rest holds warp arrays this reader skips)
                blk = b[at:at + ln]
                i = blk.find(b'Idnt' + b'TEXT')
                ident = R(blk, i + 8).ustr()
                i = blk.find(b'Trnf' + b'VlLs')
                rr = R(blk, i + 8)
                corners = [(rr.raw(4), rr.f64())[1] for _ in range(rr.u32())]
                L['place'] = dict(id=ident, corners=corners)
            r.o = at + ln
        r.o = end
        layers.append(L)
    for L in layers:
        l, t, rt, bt = L['box']
        w, h = rt - l, bt - t
        planes = {}
        for cid, ln in L['chans']:
            start = r.o
            comp = r.u16()
            if cid >= -1 and w > 0 and h > 0:
                if comp == 0:
                    planes[cid] = b[r.o:r.o + w * h]
                elif comp == 1:
                    planes[cid] = packbits(b, r.o + 2 * h, h, w)
                else:
                    raise ValueError(f'{L["name"]}: compression {comp}')
            r.o = start + ln
        if 0 in planes:
            rgb = [np.frombuffer(planes.get(c, bytes(w * h)), np.uint8).reshape(h, w) for c in (0, 1, 2)]
            a = np.frombuffer(planes[-1], np.uint8).reshape(h, w) if -1 in planes else np.full((h, w), 255, np.uint8)
            L['px'] = np.dstack(rgb + [a]).astype(np.float64) / 255
    # groups: a divider (section 3) opens one, its folder record (1 or 2) closes it
    stack = []
    for L in layers:
        if L['section'] == 3:
            stack.append([])
        elif L['section'] in (1, 2):
            kids = stack.pop()
            for c in kids:
                c['group'] = L['name'] + ('/' + c['group'] if c['group'] else '')
            if stack:
                stack[-1].extend(kids)
        else:
            L['group'] = ''
            if stack:
                stack[-1].append(L)
    files = {}
    at = 0
    while True:
        at = b.find(b'liFD', at)
        if at < 0:
            break
        rr = R(b, at + 8)
        uid = rr.raw(rr.u8()).decode('latin1')
        rr.ustr()
        start = b.find(b'\x89PNG', rr.o)
        files[uid] = Image.open(__import__('io').BytesIO(b[start:b.find(b'IEND', start) + 8])).convert('RGBA')
        at += 4
    pictures = [L for L in layers if L['section'] is None]
    return pictures, files


def layer(layers, group, name):
    found = [L for L in layers if L['group'] == group and L['name'] == name]
    assert len(found) == 1, (group, name, len(found))
    return found[0]


# ----------------------------------------------------------------------------------------------------------------
# Compositing

def soft_light(b, s):
    d = np.where(b <= 0.25, ((16 * b - 12) * b + 4) * b, np.sqrt(b))
    return np.where(s <= 0.5, b - (1 - 2 * s) * b * (1 - b), b + (2 * s - 1) * (d - b))


def on_page(L, size, scale):
    """The layer's pixels on a page-sized RGBA canvas at `scale` (bicubic)."""
    out = np.zeros((size[1] * scale, size[0] * scale, 4))
    if 'px' not in L:
        return out
    l, t = L['box'][:2]
    im = Image.fromarray((L['px'] * 255 + 0.5).astype(np.uint8), 'RGBA')
    if scale != 1:
        im = premul_resize(im, (im.width * scale, im.height * scale))
    a = np.asarray(im, np.float64) / 255
    x, y = l * scale, t * scale
    x0, y0 = max(x, 0), max(y, 0)
    x1, y1 = min(x + a.shape[1], out.shape[1]), min(y + a.shape[0], out.shape[0])
    if x1 > x0 and y1 > y0:
        out[y0:y1, x0:x1] = a[y0 - y:y1 - y, x0 - x:x1 - x]
    return out


def premul_resize(im, size):
    a = np.asarray(im, np.float64) / 255
    p = np.dstack([a[..., :3] * a[..., 3:], a[..., 3:]])
    chans = [np.asarray(Image.fromarray(p[..., c].astype(np.float32), 'F').resize(size, Image.BICUBIC)) for c in range(4)]
    q = np.clip(np.dstack(chans), 0, 1)
    rgb = q[..., :3] / np.maximum(q[..., 3:], 1e-6)
    return Image.fromarray((np.dstack([np.clip(rgb, 0, 1), q[..., 3:]]) * 255 + 0.5).astype(np.uint8), 'RGBA')


def over(base, top, alpha):
    """`top`'s colour over `base` (RGB) with coverage `alpha` (H x W x 1)."""
    return base * (1 - alpha) + top * alpha


def gradient(L, scale):
    """The gradient layer (fully covering the canvas) over the page: its own pixels where it has them, a quadratic fit
    of each channel past the canvas."""
    px = L['px']
    h, w = px.shape[:2]
    yy, xx = np.mgrid[0:h, 0:w]
    terms = lambda x, y: np.stack([np.ones_like(x), x, y, x * y, x * x, y * y], -1)
    A = terms(xx.ravel() / w, yy.ravel() / h)
    coef = [np.linalg.lstsq(A, px[..., c].ravel(), rcond=None)[0] for c in range(4)]
    W, H = PAGE[0] * scale, PAGE[1] * scale
    YY, XX = np.mgrid[0:H, 0:W]
    fx, fy = (XX + 0.5) / scale - 0.5, (YY + 0.5) / scale - 0.5
    fit = np.dstack([terms(fx.ravel() / w, fy.ravel() / h) @ coef[c] for c in range(4)]).reshape(H, W, 4)
    own = np.asarray(premul_resize(Image.fromarray((px * 255 + 0.5).astype(np.uint8), 'RGBA'), (w * scale, h * scale)),
                     np.float64) / 255
    fit[:h * scale, :w * scale] = own
    return np.clip(fit, 0, 1)


def back(layers, g, scale):
    base = on_page(layer(layers, g, 'Capa 4'), PAGE, scale)
    canvas = np.ones((PAGE[1] * scale, PAGE[0] * scale, 3)) * base[..., :3].max()
    canvas[:] = base[0, 0, :3]
    grad = gradient(layer(layers, g, 'Capa 5'), scale)
    canvas = over(canvas, grad[..., :3], grad[..., 3:])
    for name in ('Capa 3', 'Capa 3 copia'):
        L = layer(layers, g, name)
        d = on_page(L, PAGE, scale)
        a = d[..., 3:] * L['opacity'] / 255 * L['fill'] / 255
        canvas = over(canvas, soft_light(canvas, d[..., :3]), a)
    return canvas


# ----------------------------------------------------------------------------------------------------------------
# Hard edges, redrawn larger

def sharp_alpha(a, scale, up=4):
    """A 1x coverage mask redrawn at `scale`: upsampled smooth to scale*up, cut at half, averaged down by `up`."""
    h, w = a.shape
    big = Image.fromarray(a.astype(np.float32), 'F').resize((w * scale * up, h * scale * up), Image.BICUBIC)
    cut = (np.asarray(big) >= 0.5).astype(np.float32)
    return cut.reshape(h * scale, up, w * scale, up).mean((1, 3))


def shadow_of(alpha, fx, scale):
    """A drop shadow's coverage (PS multiply of a near-black colour: drawn as black at that opacity)."""
    angle = np.radians(90.0)
    dist = fx['Dstn'] * scale
    dx, dy = -np.cos(angle) * dist, np.sin(angle) * dist
    im = Image.fromarray((alpha * 255).astype(np.uint8), 'L')
    im = im.transform(im.size, Image.AFFINE, (1, 0, -dx, 0, 1, -dy))
    im = im.filter(ImageFilter.GaussianBlur(fx['blur'] * scale / 2.5))
    return np.asarray(im, np.float64) / 255 * fx['Opct'] / 100


def save(name, rgba):
    os.makedirs(OUT, exist_ok=True)
    Image.fromarray((np.clip(rgba, 0, 1) * 255 + 0.5).astype(np.uint8), 'RGBA').save(os.path.join(OUT, name),
                                                                                      optimize=True)


def trim(rgba):
    ys, xs = np.nonzero(rgba[..., 3] > 1 / 255)
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    return rgba[y0:y1, x0:x1], x0, y0


PLACES = []


def place(name, file, box, doc):
    PLACES.append((name, file, [round(v, 2) for v in box], doc))


def shape(L, color, fx_shadow=None, pad=0, overlay=None):
    """A flat shape layer redrawn at SCALE in `color` (its own colour, or its overlay's), its drop shadow under it
    (pad: room for the shadow, page pixels). Returns the picture and its page box."""
    a = sharp_alpha(L['px'][..., 3], SCALE)
    if overlay is not None:
        color = np.array(overlay) / 255
    elif color is None:
        opaque = L['px'][L['px'][..., 3] > 0.99][:, :3]
        color = opaque.mean(0)
    p = pad * SCALE
    A = np.pad(a, p)
    out = np.zeros(A.shape + (4,))
    if fx_shadow is not None:
        out[..., 3] = shadow_of(A, fx_shadow, SCALE)
    # (straight colour, as the painter samples it: the shape's colour over its black shadow, divided by the cover)
    alpha = A + out[..., 3] * (1 - A)
    rgb = np.ones(A.shape + (3,)) * color * (A / np.maximum(alpha, 1e-6))[..., None]
    rgb[alpha <= 0] = color
    out = np.dstack([rgb, alpha])
    l, t = L['box'][:2]
    pic, x0, y0 = trim(out)
    return pic, [l - pad + x0 / SCALE, t - pad + y0 / SCALE, pic.shape[1] / SCALE, pic.shape[0] / SCALE]


# ----------------------------------------------------------------------------------------------------------------

def fighter(layers, files, g, name, dots=None):
    L = layer(layers, g, name)
    src = files[L['place']['id']]
    c = L['place']['corners']
    xs, ys = c[0::2], c[1::2]
    mirrored = c[0] > c[2]
    pic = np.asarray(src, np.float64) / 255
    if mirrored:
        pic = pic[:, ::-1]
    x0, y0, x1, y1 = min(xs), min(ys), max(xs), max(ys)
    if dots is not None:
        # the soft-light dot layer over the fighter, sampled at each texel's page place
        h, w = pic.shape[:2]
        k = (x1 - x0) / w
        big = on_page(dots, PAGE, 1)
        u = (x0 + (np.arange(w) + 0.5) * k - 0.5)
        v = (y0 + (np.arange(h) + 0.5) * k - 0.5)
        ui, vi = np.clip(u.round().astype(int), 0, PAGE[0] - 1), np.clip(v.round().astype(int), 0, PAGE[1] - 1)
        inside = ((u >= 0) & (u < PAGE[0]))[None, :] & ((v >= 0) & (v < PAGE[1]))[:, None]
        d = big[vi][:, ui]
        a = d[..., 3:] * dots['opacity'] / 255 * dots['fill'] / 255 * inside[..., None]
        pic = np.dstack([over(pic[..., :3], soft_light(pic[..., :3], d[..., :3]), a), pic[..., 3:]])
    pic, tx, ty = trim(pic)
    k = (x1 - x0) / np.asarray(src).shape[1]
    return pic, [x0 + tx * k, y0 + ty * k, pic.shape[1] * k, pic.shape[0] * k]


def logo(layers, g, kit):
    """The press kit's white logo cut as the PSD's copy, with the PSD's darker copy 5 px down as a shade."""
    L = layer(layers, g, 'MultiVersus Logo - White')
    shade = layer(layers, g, 'MultiVersus Logo - White copia')
    psd_a = L['px'][..., 3]
    h, w = psd_a.shape
    kit_a = np.asarray(Image.open(kit).convert('RGBA'), np.float64)[..., 3] / 255
    # register the kit's logo on the layer: the scale and offset that match the layer's coverage best
    ys, xs = np.nonzero(kit_a > 0.5)
    kx0, kx1 = xs.min(), xs.max() + 1
    best = None
    for s in np.linspace(0.97, 1.03, 13) * w / (kx1 - kx0):
        small = np.asarray(Image.fromarray(kit_a.astype(np.float32), 'F').resize(
            (round(kit_a.shape[1] * s), round(kit_a.shape[0] * s)), Image.BOX))
        for oy in range(0, small.shape[0] - h + 1):
            ox = round(kx0 * s)
            if ox + w > small.shape[1]:
                continue
            win = small[oy:oy + h, ox:ox + w]
            err = np.abs(win - psd_a)[psd_a > 0.5].mean() + np.abs(win - psd_a)[psd_a < 0.01].mean()
            if best is None or err < best[0]:
                best = (err, s, ox, oy)
    err, s, ox, oy = best
    print(f'logo: kit scale {s:.5f} offset {ox},{oy} mismatch {err:.3f}')
    # the kit at SCALE over the layer's box, cut where the layer is clear (the shield)
    k = s * SCALE
    big = Image.fromarray(kit_a.astype(np.float32), 'F').resize(
        (round(kit_a.shape[1] * k), round(kit_a.shape[0] * k)), Image.BOX)
    big = np.asarray(big)[oy * SCALE:(oy + h) * SCALE, ox * SCALE:(ox + w) * SCALE]
    keep = sharp_alpha(psd_a, SCALE)
    keep = np.asarray(Image.fromarray((keep * 255).astype(np.uint8), 'L').filter(ImageFilter.MaxFilter(5)),
                      np.float64) / 255
    a = np.clip(big, 0, 1) * keep
    # the shade: the copy's coverage under the logo, black at the hard-light darkening (1 - 2 * grey)
    grey = np.median(shade['px'][..., 0][shade['px'][..., 3] > 0.99])
    dark = 1 - 2 * grey
    dy = (shade['box'][1] - L['box'][1]) * SCALE
    sh = np.zeros_like(a)
    sh[dy:] = a[:a.shape[0] - dy] * dark
    p = dy
    A = np.pad(a, ((0, p), (0, 0)))
    S = np.pad(sh, ((0, p), (0, 0)))
    S[a.shape[0]:] = a[a.shape[0] - p:] * dark
    alpha = A + S * (1 - A)
    rgb = np.ones(A.shape + (3,)) * (A / np.maximum(alpha, 1e-6))[..., None]
    rgb[alpha <= 0] = 1
    pic = np.dstack([rgb, alpha])
    return pic, [L['box'][0], L['box'][1], w, h + p / SCALE]


def main():
    psd = sys.argv[1]
    kit = sys.argv[2] if len(sys.argv) > 2 else None
    layers, files = read_psd(psd)
    for look, g in GROUPS.items():
        print('look', look)
        b = back(layers, g, BACK_SCALE)
        save(f'back-{look}.png', np.dstack([b, np.ones(b.shape[:2])]))
        place(f'BACK_{look.upper()}', f'back-{look}.png', [0, 0, PAGE[0], PAGE[1]],
              'The background: its base, gradient and soft-light dots')
        if look == 'classic':
            pic, box = fighter(layers, files, g, 'lebron-lg_1152x1280_official-site')
        else:
            pic, box = fighter(layers, files, g, 'jason_render_1152x1280_official-site',
                               dots=layer(layers, g, 'Capa 3 copia'))
        save(f'fighter-{look}.png', pic)
        place(f'FIGHTER_{look.upper()}', f'fighter-{look}.png', box, 'The fighter at the right')
        # PLAY!: base with its shadow, the added ledge, the face
        base = layer(layers, g, 'Capa 8')
        pic, box = shape(base, None, base['fx'].get('DrSh'), pad=24)
        save(f'play-base-{look}.png', pic)
        place(f'PLAY_BASE_{look.upper()}', f'play-base-{look}.png', box, "PLAY!'s white base and its shadow")
        pic, box = shape(layer(layers, g, 'Capa 8 copia'), None)
        save(f'play-ledge-{look}.png', pic)
        place(f'PLAY_LEDGE_{look.upper()}', f'play-ledge-{look}.png', box, "PLAY!'s ledge, added to what is under it")
        face = layer(layers, g, 'Capa 10')
        pic, box = shape(face, None, overlay=face['fx']['SoFi']['Clr '] and tuple(
            face['fx']['SoFi']['Clr '][k] for k in ('Rd  ', 'Grn ', 'Bl  ')))
        save(f'play-face-{look}.png', pic)
        place(f'PLAY_FACE_{look.upper()}', f'play-face-{look}.png', box, "PLAY!'s face")
        for grp, key in (('Grupo 1 copia', 'MODE'), ('Grupo 1', 'MORE')):
            gg = g + '/' + grp
            for nm, part, doc in (('Capa 14', 'BASE', 'white base'), ('Capa 14 copia 2', 'LEDGE', 'ledge, added'),
                                  ('Capa 14 copia', 'FACE', 'face')):
                pic, box = shape(layer(layers, gg, nm), None)
                f = f'{key.lower()}-{part.lower()}-{look}.png'
                save(f, pic)
                place(f'{key}_{part}_{look.upper()}', f, box, f"The {'mode' if key == 'MODE' else 'more'} button's {doc}")
            if key == 'MODE':
                plus = layer(layers, gg, '+')
                ov = plus['fx'].get('SoFi')
                col = tuple(ov['Clr '][k] for k in ('Rd  ', 'Grn ', 'Bl  ')) if ov else None
                pic, box = shape(plus, None, overlay=col)
                save(f'mode-plus-{look}.png', pic)
                place(f'MODE_PLUS_{look.upper()}', f'mode-plus-{look}.png', box, "The mode button's +")
        # the title: logo, CLASSIC, and Classic +'s mark
        if kit:
            pic, box = logo(layers, g, kit)
        else:
            L = layer(layers, g, 'MultiVersus Logo - White')
            pic, box = shape(L, (1, 1, 1))
        save(f'logo-{look}.png', pic)
        place(f'LOGO_{look.upper()}', f'logo-{look}.png', box, 'The MultiVersus logo and its shade')
        pic, box = shape(layer(layers, g, 'CLASSIC'), (1, 1, 1))
        save(f'classic-{look}.png', pic)
        place(f'CLASSIC_{look.upper()}', f'classic-{look}.png', box, 'CLASSIC under the logo')
        if look == 'plus':
            mark = layer(layers, g, '+')
            pic, box = shape(mark, (1, 1, 1), mark['fx'].get('DrSh'), pad=32)
            save('mark-plus.png', pic)
            place('MARK_PLUS', 'mark-plus.png', box, "Classic +'s + after CLASSIC, with its shadow")
    # identical pictures of both looks are kept once
    files_seen = {}
    rows = []
    for name, f, box, doc in PLACES:
        data = open(os.path.join(OUT, f), 'rb').read()
        crc = zlib.crc32(data)
        if crc in files_seen and open(os.path.join(OUT, files_seen[crc]), 'rb').read() == data and files_seen[crc] != f:
            os.remove(os.path.join(OUT, f))
            f = files_seen[crc]
        files_seen.setdefault(crc, f)
        rows.append((name, f, box, doc))
    # a part both looks share is written once, without its look's suffix
    by = {name: (f, box) for name, f, box, _ in rows}
    shared = []
    for name, f, box, doc in rows:
        if name.endswith('_PLUS') and by.get(name[:-5] + '_CLASSIC') == (f, box):
            continue
        if name.endswith('_CLASSIC') and by.get(name[:-8] + '_PLUS') == (f, box):
            name = name[:-8]
        shared.append((name, f, box, doc))
    write_rs(shared)


def write_rs(rows):
    files = []
    for _, f, _, _ in rows:
        if f not in files:
            files.append(f)
    lines = [
        "//! (the fork's own) Home's pictures baked from the design file by tools/launcher-psd/bake.py: each one's",
        "//! picture and its box on the design's page (x, y, width, height; the design is the page's left 1078 x 658).",
        '//! Written by the script: run it again rather than edit this.',
        '',
        '/// A baked picture: its index in `PNGS` and its box.',
        '#[derive(Clone, Copy, Debug)]',
        'pub struct Baked {',
        '    pub png: u32,',
        '    pub r#box: [f32; 4],',
        '}',
        '',
        '/// The pictures, each file once.',
        f'pub const PNGS: [&[u8]; {len(files)}] = [',
    ]
    for f in files:
        lines.append(f'    include_bytes!("../../launcher/art/home/{f}"),')
    lines += ['];', '']
    for name, f, box, doc in rows:
        lines.append(f'/// {doc}.')
        b = ', '.join(f'{v:.2f}' for v in box)
        lines.append(f'pub const {name}: Baked = Baked {{ png: {files.index(f)}, r#box: [{b}] }};')
    lines.append('')
    open(RS, 'w', newline='\n').write('\n'.join(lines))
    print('wrote', RS)


main()
