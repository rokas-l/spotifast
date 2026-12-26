"""Renders Spotifast's background plates.  blender -b --factory-startup -P scenes.py -- <scene> <out.png> [scale%] [samples]"""
import bpy, sys, math, random
import numpy as np
from mathutils import Vector, Matrix, noise

args = sys.argv[sys.argv.index("--") + 1:]
NAME, OUT = args[0], args[1]
SCALE = int(args[2]) if len(args) > 2 else 100
SAMPLES = int(args[3]) if len(args) > 3 else 96

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

def setup():
    r = scene.render
    r.engine = "CYCLES"
    r.resolution_x, r.resolution_y, r.resolution_percentage = 1920, 1080, SCALE
    c = scene.cycles
    c.samples, c.use_denoising = SAMPLES, True
    c.max_bounces, c.transparent_max_bounces = 6, 12
    c.sample_clamp_indirect = 4.0
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA"):
        try:
            prefs.compute_device_type = kind
            prefs.get_devices()
            gpus = [d for d in prefs.devices if d.type == kind]
            if gpus:
                for d in prefs.devices: d.use = d.type == kind
                c.device = "GPU"
                break
        except Exception as e:
            print("device", kind, e)
    print("DEVICE", c.device)
    r.image_settings.file_format = "PNG"
    r.filepath = OUT
    scene.view_settings.view_transform = "AgX"

def camera(at, look, lens=35, focus=None, fstop=2.8):
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    cam.location = at
    cam.rotation_euler = (Vector(look) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    cam.data.lens = lens
    cam.data.clip_end = 100000
    if focus:
        cam.data.dof.use_dof = True
        cam.data.dof.focus_distance = focus
        cam.data.dof.aperture_fstop = fstop
    scene.camera = cam
    return cam

class Nodes:
    def __init__(self, tree):
        self.t = tree
        tree.nodes.clear()
    def add(self, kind, _in=None, **props):
        n = self.t.nodes.new(kind)
        for k, v in props.items(): setattr(n, k, v)
        for k, v in (_in or {}).items(): self.plug(v, n.inputs[k])
        return n
    def plug(self, v, socket):
        if isinstance(v, bpy.types.NodeSocket): self.t.links.new(v, socket)
        else: socket.default_value = v
    def math(self, op, a, b=0.0, clamp=False):
        n = self.add("ShaderNodeMath", {0: a, 1: b}, operation=op, use_clamp=clamp)
        return n.outputs[0]
    def ramp(self, fac, stops, ease="EASE"):
        n = self.add("ShaderNodeValToRGB", {0: fac})
        e = n.color_ramp.elements
        n.color_ramp.interpolation = ease
        while len(e) > 1: e.remove(e[-1])
        e[0].position, e[0].color = stops[0][0], col(stops[0][1])
        for p, cc in stops[1:]: e.new(p).color = col(cc)
        return n.outputs[0]
    def mix(self, fac, a, b, mode="MIX"):
        n = self.add("ShaderNodeMix", data_type="RGBA", blend_type=mode)
        self.plug(fac, n.inputs[0]); self.plug(a, n.inputs[6]); self.plug(b, n.inputs[7])
        return n.outputs[2]
    def fbm(self, vec, scale, detail=8, rough=0.55, distort=0.0):
        return self.add("ShaderNodeTexNoise", {"Vector": vec, "Scale": scale, "Detail": detail, "Roughness": rough, "Distortion": distort}).outputs[0]

def col(c):
    if isinstance(c, (int, float)) and not isinstance(c, bool) and c <= 1: return (c, c, c, 1)
    if isinstance(c, int):
        f = lambda v: ((v / 255 + 0.055) / 1.055) ** 2.4 if v > 10 else v / 255 / 12.92
        return (f(c >> 16), f(c >> 8 & 255), f(c & 255), 1)
    return c

def world():
    w = bpy.data.worlds.new("w"); scene.world = w; w.use_nodes = True
    return Nodes(w.node_tree)

def sky(n, stops, sun=None, sun_colour=0xffb070, glow=1.0, clouds=None, strength=1.0):
    """Vertical colours by elevation, a glow round the sun, and drifted clouds lit from it."""
    d = n.add("ShaderNodeTexCoord").outputs["Generated"]
    xyz = n.add("ShaderNodeSeparateXYZ", {0: d}).outputs
    c = n.ramp(xyz[2], stops)
    near = None
    if sun:
        s = Vector(sun).normalized()
        dot = n.add("ShaderNodeVectorMath", {0: d, 1: s}, operation="DOT_PRODUCT").outputs["Value"]
        near = n.math("POWER", n.math("MAXIMUM", dot, 0), 6)
        c = n.mix(n.math("MULTIPLY", near, 0.55 * glow, True), c, col(sun_colour))
        c = n.mix(n.math("MULTIPLY", n.math("POWER", n.math("MAXIMUM", dot, 0), 90), 0.8 * glow, True), c, col(sun_colour))
    if clouds:
        up = n.math("ADD", n.math("MAXIMUM", xyz[2], 0), 0.12)
        flat = n.add("ShaderNodeCombineXYZ", {0: n.math("DIVIDE", xyz[0], up), 1: n.math("DIVIDE", xyz[1], up), 2: clouds.get("seed", 0.0)}).outputs[0]
        flat = n.add("ShaderNodeMapping", {0: flat, "Scale": clouds.get("stretch", (0.55, 1.3, 1))}).outputs[0]
        body = n.fbm(flat, clouds["scale"], 12, 0.58, 0.25)
        off = n.add("ShaderNodeVectorMath", {0: flat, 1: (0.05, -0.10, 0.0)}, operation="ADD").outputs[0]
        lit = n.math("SUBTRACT", body, n.fbm(off, clouds["scale"], 12, 0.58, 0.25))
        lit = n.math("ADD", n.math("MULTIPLY", lit, 4.0), 0.45, True)
        cover = n.ramp(body, [(clouds["from"], 0.0), (clouds["to"], 1.0)])
        cover = n.math("MULTIPLY", cover, n.ramp(xyz[2], [(0.0, 0.25), (0.08, 1.0)]))
        shade = n.mix(lit, col(clouds["dark"]), col(clouds["light"]))
        c = n.mix(n.math("MULTIPLY", cover, clouds.get("amount", 0.9)), c, shade)
    return d, xyz, c

def finish_world(n, c, strength=1.0):
    bg = n.add("ShaderNodeBackground", {0: c, 1: strength})
    n.add("ShaderNodeOutputWorld", {0: bg.outputs[0]})

def material(name):
    m = bpy.data.materials.new(name); m.use_nodes = True
    return m, Nodes(m.node_tree)

def mesh(name, verts, faces, mat=None, smooth=True, link=True):
    me = bpy.data.meshes.new(name); me.from_pydata([tuple(v) for v in verts], [], faces); me.update()
    if smooth: me.shade_smooth()
    if mat: me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    if link: scene.collection.objects.link(ob)
    return ob

def haze(n, shader, colour, start, end, power=1.0, amount=1.0):
    """Fades a surface into the air by distance: no noisy volumes needed."""
    dist = n.add("ShaderNodeCameraData").outputs["View Distance"]
    f = n.add("ShaderNodeMapRange", {0: dist, 1: start, 2: end}).outputs[0]
    f = n.math("MULTIPLY", n.math("POWER", f, power), amount)
    air = n.add("ShaderNodeEmission", {0: col(colour), 1: 1.0}).outputs[0]
    return n.add("ShaderNodeMixShader", {0: f, 1: shader, 2: air}).outputs[0]

def sun_lamp(direction, colour, power, angle=1.0):
    l = bpy.data.lights.new("sun", "SUN"); l.energy = power; l.color = col(colour)[:3]; l.angle = math.radians(angle)
    o = bpy.data.objects.new("sun", l); scene.collection.objects.link(o)
    o.rotation_euler = Vector(direction).to_track_quat("Z", "Y").to_euler()

def scatter(name, protos, points):
    """Instances as linked duplicates: (proto index, matrix)."""
    for i, m in points:
        o = bpy.data.objects.new(name, protos[i].data); o.matrix_world = m; scene.collection.objects.link(o)

# --- sea ---------------------------------------------------------------------
def sea(colour, rough=0.09, wave=0.5, y0=0, haze_colour=None, far=900):
    bpy.ops.mesh.primitive_plane_add(size=1)
    o = bpy.context.object
    m = o.modifiers.new("ocean", "OCEAN")
    m.geometry_mode, m.repeat_x, m.repeat_y = "GENERATE", 9, 14
    m.resolution = m.viewport_resolution = 16
    m.spatial_size, m.size, m.wave_scale, m.choppiness, m.wind_velocity = 70, 1.0, wave, 1.0, 7
    m.wave_scale_min, m.random_seed, m.time = 0.02, 4, 3.0
    o.location = (-35 * 9 + 35, y0, 0)
    mat, n = material("sea")
    p = n.add("ShaderNodeBsdfPrincipled", {"Base Color": col(colour), "Roughness": rough, "IOR": 1.33}).outputs[0]
    if haze_colour: p = haze(n, p, haze_colour, 60, far, 0.8, 0.75)
    n.add("ShaderNodeOutputMaterial", {0: p})
    o.data.materials.append(mat)
    for poly in o.data.polygons: poly.use_smooth = True
    flat = mesh("far sea", [(-9000, y0 + 5, -0.35), (9000, y0 + 5, -0.35), (9000, 9000, -0.35), (-9000, 9000, -0.35)], [(0, 1, 2, 3)], mat)
    return o

def ocean_sunset():
    sun = (0.10, 1, 0.045)
    n = world()
    _, _, c = sky(n, [(0.0, 0xe88a5a), (0.05, 0xd9775c), (0.16, 0x9a5a72), (0.36, 0x47446e), (0.8, 0x1b2342)], sun, 0xffc890, 1.0,
                  dict(scale=1.1, **{"from": 0.47, "to": 0.72}, dark=0x4a3a5c, light=0xf0a184, amount=0.85, seed=2.3))
    finish_world(n, c, 0.8)
    sun_lamp(sun, 0xffb47a, 2.2, 1.2)
    sea(0x04141f, 0.07, 0.75, haze_colour=0xb56a5e)
    camera((0, -4, 2.6), (0.6, 60, 6.5), 30)

# --- mountains ---------------------------------------------------------------
def terrain(x0, x1, y0, y1, nx, ny, height):
    xs, ys = np.linspace(x0, x1, nx), np.linspace(y0, y1, ny)
    verts = [(x, y, height(x, y)) for y in ys for x in xs]
    faces = [(j * nx + i, j * nx + i + 1, (j + 1) * nx + i + 1, (j + 1) * nx + i) for j in range(ny - 1) for i in range(nx - 1)]
    return verts, faces

def fir_proto(seed, mat):
    rng = random.Random(seed); v, f = [], []
    layers = 26
    for k in range(layers):
        t = k / layers; z = 0.08 + t * 0.92; reach = 0.21 * (1 - t) ** 0.85 + 0.008
        for a in range(max(5, int(15 * (1 - t * 0.6)))):
            ang = rng.uniform(0, math.tau); r = reach * rng.uniform(0.7, 1.12); d = Vector((math.cos(ang), math.sin(ang), 0)); s = Vector((-d.y, d.x, 0))
            b = len(v); w = r * 0.24; droop = r * rng.uniform(0.35, 0.6)
            v += [Vector((0, 0, z + 0.012)), d * r * 0.55 + s * w + Vector((0, 0, z - droop * 0.4)), d * r + Vector((0, 0, z - droop)), d * r * 0.55 - s * w + Vector((0, 0, z - droop * 0.4))]
            f.append((b, b + 1, b + 2, b + 3))
    b = len(v)
    for z, r in ((0, 0.014), (1, 0.001)):
        for a in range(6): v.append(Vector((math.cos(a * math.tau / 6) * r, math.sin(a * math.tau / 6) * r, z)))
    for a in range(6): f.append((b + a, b + (a + 1) % 6, b + 6 + (a + 1) % 6, b + 6 + a))
    return mesh("fir", v, f, mat, False, False)

def snowy_mountains():
    air = 0x7d93b8
    n = world(); sun = (-0.8, 0.45, 0.22)
    d, xyz, c = sky(n, [(0.0, 0xc7a6ad), (0.07, 0xa3a0bd), (0.22, 0x5a74a4), (0.6, 0x22365f)], sun, 0xffd0b0, 0.7,
                    dict(scale=0.8, **{"from": 0.5, "to": 0.8}, dark=0x7383a8, light=0xe6c6c6, amount=0.6, seed=7.0))
    finish_world(n, c, 0.75)
    sun_lamp(sun, 0xffc9a0, 2.6, 2)
    def h(x, y):
        p = Vector((x * 0.00042, y * 0.00042, 1.7))
        ridge = noise.hetero_terrain(p * 1.0, 0.9, 2.1, 3, 0.4)
        sharp = noise.ridged_multi_fractal(p * 1.7, 1.0, 2.05, 9, 0.95, 2.1)
        rise = min(1, max(0, (y - 1500) / 4200)) ** 1.25
        return (sharp * 560 + ridge * 120) * rise - 60 + noise.fractal(p * 14, 1, 2, 4) * 24
    mat, n = material("peak")
    geo = n.add("ShaderNodeNewGeometry"); pos = geo.outputs["Position"]
    slope = n.add("ShaderNodeSeparateXYZ", {0: geo.outputs["Normal"]}).outputs[2]
    rough = n.fbm(pos, 0.006, 10, 0.65)
    snow = n.ramp(n.math("ADD", slope, n.math("MULTIPLY", n.math("SUBTRACT", rough, 0.5), 0.55)), [(0.60, 0.0), (0.72, 1.0)])
    base = n.mix(snow, n.mix(rough, col(0x2c3140), col(0x565a66)), col(0xe9eef7))
    bump = n.add("ShaderNodeBump", {"Height": n.fbm(pos, 0.03, 12, 0.7), "Strength": 0.7, "Distance": 22}).outputs[0]
    p = n.add("ShaderNodeBsdfPrincipled", {"Base Color": base, "Roughness": 0.75, "Normal": bump}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: haze(n, p, air, 1500, 12500, 0.9, 0.8)})
    v, f = terrain(-6500, 6500, 300, 10500, 620, 460, h)
    mesh("peaks", v, f, mat)
    firm, n = material("fir")
    slope = n.add("ShaderNodeSeparateXYZ", {0: n.add("ShaderNodeNewGeometry").outputs["Normal"]}).outputs[2]
    dust = n.math("MULTIPLY", n.ramp(slope, [(0.5, 0.0), (0.95, 1.0)]), 0.5)
    p = n.add("ShaderNodeBsdfPrincipled", {"Base Color": n.mix(dust, col(0x0d1a1c), col(0xc4d2e6)), "Roughness": 0.9}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: haze(n, p, air, 60, 2600, 0.7, 0.85)})
    protos = [fir_proto(s, firm) for s in range(5)]
    rng = random.Random(3); pts = []
    ground = lambda x, y: noise.fractal(Vector((x * 0.004, y * 0.004, 5)), 1, 2, 4) * 16 - 46 + abs(x) * 0.028
    for _ in range(5200):
        y = 70 + 1900 * rng.random() ** 1.5; x = rng.uniform(-0.75, 0.75) * y + rng.uniform(-10, 10)
        s = rng.uniform(13, 27)
        pts.append((rng.randrange(5), Matrix.Translation((x, y, ground(x, y) - 0.5)) @ Matrix.Rotation(rng.uniform(0, 6.3), 4, "Z") @ Matrix.Diagonal((s, s, s * rng.uniform(0.9, 1.25), 1))))
    scatter("fir", protos, pts)
    gm, n = material("snowfield")
    p = n.add("ShaderNodeBsdfPrincipled", {"Base Color": col(0xdfe7f3), "Roughness": 0.8}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: haze(n, p, air, 100, 2600, 0.7, 0.85)})
    v, f = terrain(-2200, 2200, 5, 2300, 160, 120, ground); mesh("ground", v, f, gm)
    camera((0, 0, 14), (120, 3000, 420), 40)

# --- sakura ------------------------------------------------------------------
def blossom(seed, mat, core):
    rng = random.Random(seed); v, f = [], []; steps = 5
    for petal in range(5):
        a0 = petal * math.tau / 5 + rng.uniform(-0.08, 0.08); lift = rng.uniform(0.25, 0.6); b = len(v)
        for i in range(steps + 1):
            t = i / steps; half = 0.36 * math.sin(math.pi * min(1, t * 0.86 + 0.06)) ** 0.8
            r = t * (1.0 - (0.0 if i < steps else 0.0))
            for j in (-1, -0.5, 0, 0.5, 1):
                notch = -0.13 if (i == steps and j == 0) else 0
                x, y = r + notch - abs(j) * 0.05 * t, j * half
                z = lift * t * t + 0.16 * j * j * t
                v.append(Vector((x * math.cos(a0) - y * math.sin(a0), x * math.sin(a0) + y * math.cos(a0), z)))
        for i in range(steps):
            for j in range(4): q = b + i * 5 + j; f.append((q, q + 1, q + 6, q + 5))
    n0 = len(f)
    for s in range(12):
        a = rng.uniform(0, math.tau); r = rng.uniform(0.12, 0.3); b = len(v); tip = Vector((math.cos(a) * r, math.sin(a) * r, rng.uniform(0.28, 0.42)))
        side = Vector((-math.sin(a), math.cos(a), 0)) * 0.012
        v += [side, -side, tip - side * 2.5, tip + side * 2.5]; f.append((b, b + 1, b + 2, b + 3))
    o = mesh("blossom", v, f, mat, True, False); o.data.materials.append(core)
    for i in range(n0, len(f)): o.data.polygons[i].material_index = 1
    return o

def petal_material(near, far, name="petal"):
    m, n = material(name)
    r = n.add("ShaderNodeObjectInfo").outputs["Random"]
    pc = n.add("ShaderNodeTexCoord").outputs["Object"]
    out = n.add("ShaderNodeVectorMath", {0: pc}, operation="LENGTH").outputs["Value"]
    c = n.mix(n.ramp(out, [(0.05, 0.0), (0.75, 1.0)]), col(far), n.mix(r, col(near), col(0xfff0f2)))
    a = n.add("ShaderNodeBsdfDiffuse", {0: c}).outputs[0]; b = n.add("ShaderNodeBsdfTranslucent", {0: c}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeMixShader", {0: 0.45, 1: a, 2: b}).outputs[0]})
    return m

def branch_system(starts, seed, bark, tips):
    """Curves that wander, thin out and fork; blossom sites go to `tips`."""
    rng = random.Random(seed); cu = bpy.data.curves.new("branch", "CURVE"); cu.dimensions = "3D"; cu.bevel_depth = 1.0; cu.bevel_resolution = 3
    def grow(p, d, length, r, depth):
        pts, steps = [(p.copy(), r)], 9
        for i in range(steps):
            d = (d + Vector([rng.gauss(0, 0.17) for _ in range(3)]) + Vector((0, 0, 0.035 if depth > 1 else -0.03))).normalized()
            p = p + d * length / steps; rr = r * (1 - 0.62 * (i + 1) / steps); pts.append((p.copy(), rr))
            if depth <= 2 and i > 0: tips.append((p.copy(), d.copy(), depth))
            if depth > 0 and i > 1 and rng.random() < (0.62 if depth > 1 else 0.5):
                side = d.orthogonal().normalized(); side.rotate(Matrix.Rotation(rng.uniform(0, math.tau), 3, d))
                grow(p, (d * 0.62 + side * rng.uniform(0.55, 0.95)).normalized(), length * rng.uniform(0.42, 0.68), rr * 0.62, depth - 1)
        s = cu.splines.new("POLY"); s.points.add(len(pts) - 1)
        for q, (at, rad) in zip(s.points, pts): q.co = (*at, 1); q.radius = rad
    for p, d, l, r, k in starts: grow(Vector(p), Vector(d).normalized(), l, r, k)
    o = bpy.data.objects.new("branch", cu); scene.collection.objects.link(o); cu.materials.append(bark)

def bark_material(c1=0x2a1c1c, c2=0x5b4540):
    m, n = material("bark"); at = n.add("ShaderNodeTexCoord").outputs["Object"]
    f = n.fbm(at, 30, 10, 0.7)
    bump = n.add("ShaderNodeBump", {"Height": f, "Strength": 0.8, "Distance": 0.02}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeBsdfPrincipled", {"Base Color": n.mix(f, col(c1), col(c2)), "Roughness": 0.85, "Normal": bump}).outputs[0]})
    return m

def bloom(tips, protos, seed, size, per, spread):
    rng = random.Random(seed); pts = []
    for p, d, depth in tips:
        for _ in range(rng.randint(*per)):
            off = Vector([rng.gauss(0, spread) for _ in range(3)])
            face = (off.normalized() + Vector((0, -0.7, -0.15))).normalized()
            s = size * rng.uniform(0.75, 1.15)
            pts.append((rng.randrange(len(protos)), Matrix.Translation(p + off) @ face.to_track_quat("Z", "Y").to_matrix().to_4x4() @ Matrix.Rotation(rng.uniform(0, 6.3), 4, "Z") @ Matrix.Diagonal((s, s, s, 1))))
    print("BLOSSOMS", len(pts)); scatter("blossom", protos, pts)

def sakura():
    n = world(); sun = (0.7, 0.6, 0.5)
    _, _, c = sky(n, [(0.0, 0x8c6f86), (0.15, 0x6d6488), (0.45, 0x3b4468), (0.9, 0x232c4c)], sun, 0xffc4b8, 0.8,
                  dict(scale=0.7, **{"from": 0.42, "to": 0.85}, dark=0x5a5678, light=0xd9a8b4, amount=0.5, seed=1.0))
    finish_world(n, c, 0.85)
    sun_lamp(sun, 0xffdcc4, 2.6, 3); sun_lamp((-0.5, -0.8, 0.5), 0xaebcf0, 0.5, 20)
    core, cn = material("core"); cn.add("ShaderNodeOutputMaterial", {0: cn.add("ShaderNodeBsdfDiffuse", {0: col(0xd9925c)}).outputs[0]})
    petals = [blossom(s, petal_material(0xf7c3d2, 0xd96a8e), core) for s in range(4)]
    bark = bark_material()
    tips = []
    branch_system([((3.3, 6.0, 2.6), (-1, 0.05, -0.22), 3.3, 0.085, 3), ((3.2, 6.3, 0.9), (-0.9, -0.05, -0.12), 2.0, 0.05, 3), ((-3.6, 6.4, 2.5), (1, 0, -0.25), 1.9, 0.05, 3)], 11, bark, tips)
    bloom(tips, petals, 5, 0.062, (3, 7), 0.075)
    back = []
    branch_system([((9, 17, 6), (-1, 0, -0.1), 9, 0.2, 3), ((-9, 18, 5), (1, 0, 0.0), 7, 0.18, 3), ((8, 19, 0), (-1, 0, 0.15), 6, 0.16, 3)], 23, bark, back)
    bloom(back, petals[:2], 6, 0.13, (2, 5), 0.22)
    camera((0, 0, 0.9), (0, 6, 1.0), 38, 6.0, 0.55)

# --- shared night things -------------------------------------------------------
def stars_node(n, d, density=0.5, scale=210, seed=0.0):
    v = n.add("ShaderNodeTexVoronoi", {"Vector": d, "Scale": scale})
    size = n.add("ShaderNodeSeparateColor", {0: v.outputs["Color"]}).outputs
    core = n.math("SUBTRACT", 1.0, n.math("DIVIDE", v.outputs["Distance"], n.math("ADD", n.math("MULTIPLY", n.math("POWER", size[0], 14), 0.16), 0.045)), True)
    on = n.math("GREATER_THAN", size[1], 1 - density)
    return n.math("MULTIPLY", n.math("MULTIPLY", n.math("POWER", core, 1.5), on), n.math("ADD", 0.25, n.math("MULTIPLY", n.math("POWER", size[0], 8), 5.0))), n.mix(size[2], col(0xbfd2ff), col(0xffe6cc))

def firs(colour, air, count, y0, y1, height, seed, ground, power=1.4, haze_far=900, spread=0.75, clear=0.0, amount=0.8):
    m, n = material("fir")
    p = n.add("ShaderNodeBsdfPrincipled", {"Base Color": col(colour), "Roughness": 0.95}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: haze(n, p, air, y0, haze_far, 0.7, amount)})
    protos = [fir_proto(s, m) for s in range(5)]; rng = random.Random(seed); pts = []
    while len(pts) < count:
        y = y0 + (y1 - y0) * rng.random() ** power; x = rng.uniform(-spread, spread) * y
        if abs(x) / y < clear * rng.uniform(0.75, 1.2): continue
        if noise.noise(Vector((x * 0.02, y * 0.02, seed))) < -0.12: continue
        s = height * rng.uniform(0.55, 1.25)
        pts.append((rng.randrange(5), Matrix.Translation((x, y, ground(x, y) - 0.3)) @ Matrix.Rotation(rng.uniform(0, 6.3), 4, "Z") @ Matrix.Diagonal((s, s, s * rng.uniform(0.9, 1.3), 1))))
    scatter("fir", protos, pts)

def snowy_mountains():
    air = 0x8699bd; sun = (-0.75, -0.15, 0.30)
    n = world()
    _, _, c = sky(n, [(0.0, 0xd0a9a8), (0.10, 0xa99fbb), (0.28, 0x5f78a8), (0.7, 0x24396a)], (-0.7, 0.7, 0.1), 0xffd0b0, 0.5,
                  dict(scale=0.8, **{"from": 0.5, "to": 0.8}, dark=0x7383a8, light=0xe6c6c6, amount=0.55, seed=7.0))
    finish_world(n, c, 0.62)
    sun_lamp(sun, 0xffb98c, 3.4, 1.5)
    def h(x, y):
        p = Vector((x * 0.00030 + 3.1, y * 0.00030, 1.7))
        warp = Vector((noise.fractal(p * 2, 1, 2, 4), noise.fractal(p * 2 + Vector((5, 1, 0)), 1, 2, 4), 0)) * 0.22
        sharp = noise.ridged_multi_fractal(p * 1.5 + warp, 0.92, 2.1, 10, 0.98, 2.2)
        rise = min(1, max(0, (y - 1300) / 3800)); rise = rise * rise * (3 - 2 * rise)
        centre = 0.62 + 0.75 * math.exp(-((x - 900) / 1500) ** 2) + 0.45 * math.exp(-((x + 2600) / 900) ** 2)
        return sharp * 760 * rise * centre - 80 + noise.fractal(p * 20, 1, 2, 5) * 30 * rise
    mat, n = material("peak"); geo = n.add("ShaderNodeNewGeometry"); pos = geo.outputs["Position"]
    slope = n.add("ShaderNodeSeparateXYZ", {0: geo.outputs["Normal"]}).outputs[2]
    rough = n.fbm(pos, 0.010, 12, 0.7)
    snow = n.ramp(n.math("ADD", slope, n.math("MULTIPLY", n.math("SUBTRACT", rough, 0.5), 0.9)), [(0.50, 0.0), (0.66, 1.0)])
    base = n.mix(snow, n.mix(rough, col(0x23262f), col(0x5b5a62)), col(0xeef2fa))
    bump = n.add("ShaderNodeBump", {"Height": n.fbm(pos, 0.012, 9, 0.62), "Strength": 0.8, "Distance": 30}).outputs[0]
    p = n.add("ShaderNodeBsdfPrincipled", {"Base Color": base, "Roughness": 0.8, "Normal": bump}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: haze(n, p, air, 1500, 15000, 0.9, 0.75)})
    v, f = terrain(-5200, 5200, 700, 8200, 780, 560, h); mesh("peaks", v, f, mat)
    ground = lambda x, y: noise.fractal(Vector((x * 0.004, y * 0.004, 5)), 1, 2, 4) * 14 - 62 + (abs(x) * 0.10 if y > 0 else 0)
    gm, n = material("snowfield")
    p = n.add("ShaderNodeBsdfPrincipled", {"Base Color": col(0xe3eaf5), "Roughness": 0.8}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: haze(n, p, air, 200, 5000, 0.8, 0.8)})
    v, f = terrain(-2600, 2600, 20, 2600, 200, 160, ground); mesh("ground", v, f, gm)
    firs(0x101d20, air, 2600, 150, 1900, 24, 3, ground, 1.2, 4500, 0.65, 0.10, 0.75)
    camera((0, 0, 14), (130, 3000, 330), 42)

def frond(length, rng, mat):
    v, f = [], []; n = 46; p = Vector((0, 0, 0)); pitch = rng.uniform(0.35, 0.95); spine = []
    for i in range(n + 1):
        spine.append((p.copy(), pitch)); p += Vector((math.cos(pitch), 0, math.sin(pitch))) * length / n; pitch -= rng.uniform(0.034, 0.05)
    for i, (at, a) in enumerate(spine):
        t = i / n; fwd = Vector((math.cos(a), 0, math.sin(a))); up = Vector((-math.sin(a), 0, math.cos(a)))
        if i < n:
            b = len(v); w = 0.022 * (1 - t) + 0.004; q = spine[i + 1][0]
            v += [at + Vector((0, w, 0)), at - Vector((0, w, 0)), q - Vector((0, w, 0)), q + Vector((0, w, 0))]; f.append((b, b + 1, b + 2, b + 3))
        if t < 0.1: continue
        leaf = length * 0.27 * math.sin(math.pi * min(1, 0.13 + t * 0.82)) ** 0.7
        for side in (-1, 1):
            for half in (0, 0.5):
                L = leaf * rng.uniform(0.85, 1.1); d = (Vector((0, side, 0)) * 0.86 + fwd * 0.55 + up * 0.12).normalized(); o = at + fwd * half * length / n; w = fwd * 0.024
                mid = o + d * L * 0.5; tip = o + d * L * 0.92 + Vector((0, 0, -L * rng.uniform(0.28, 0.5))); b = len(v)
                v += [o - w * 0.6, o + w * 0.6, mid + w, mid - w, tip]; f += [(b, b + 1, b + 2, b + 3), (b + 3, b + 2, b + 4)]
    return mesh("frond", v, f, mat, False, False)

def palm_beach():
    sun = (-0.10, 1, 0.075); n = world()
    _, _, c = sky(n, [(0.0, 0xf0a070), (0.08, 0xd88a78), (0.25, 0x7f7396), (0.55, 0x3d5580), (0.9, 0x22365c)], sun, 0xffd2a0, 0.9,
                  dict(scale=0.9, **{"from": 0.46, "to": 0.76}, dark=0x5b4a6c, light=0xf6b49a, amount=0.8, seed=5.1))
    finish_world(n, c, 0.8); sun_lamp(sun, 0xffb880, 2.5, 1.2)
    sea(0x06202b, 0.07, 0.35, y0=13, haze_colour=0xc08070)
    m, n = material("sand"); pos = n.add("ShaderNodeNewGeometry").outputs["Position"]
    wet = n.ramp(n.math("ADD", n.math("MULTIPLY", n.add("ShaderNodeSeparateXYZ", {0: pos}).outputs[1], 0.1), n.math("MULTIPLY", n.fbm(pos, 0.5), 0.3)), [(0.95, 0.0), (1.25, 1.0)])
    bump = n.add("ShaderNodeBump", {"Height": n.fbm(pos, 5, 12, 0.7), "Strength": 0.6, "Distance": 0.08}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeBsdfPrincipled", {"Base Color": n.mix(wet, col(0xa58668), col(0x4d3b30)), "Roughness": n.mix(wet, 0.9 and col(0.9), col(0.42)), "Normal": bump}).outputs[0]})
    g = lambda x, y: 0.55 - max(0, y - 2) * 0.052 + noise.fractal(Vector((x * 0.25, y * 0.25, 0)), 1, 2, 5) * 0.10
    v, f = terrain(-45, 45, -3, 24, 300, 120, g); mesh("sand", v, f, m)
    leaf, n = material("leaf"); c1 = n.mix(n.add("ShaderNodeObjectInfo").outputs["Random"], col(0x24401f), col(0x4d6128))
    n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeMixShader", {0: 0.4, 1: n.add("ShaderNodeBsdfPrincipled", {"Base Color": c1, "Roughness": 0.45}).outputs[0], 2: n.add("ShaderNodeBsdfTranslucent", {0: c1}).outputs[0]}).outputs[0]})
    rng = random.Random(8); protos = [frond(3.3, rng, leaf) for _ in range(7)]; bark = bark_material(0x3a2c22, 0x6d5744)
    for x, y, tall, lean in ((-7.2, 10, 7.6, 0.24), (-9.3, 12, 9.4, 0.10), (8.4, 11, 8.6, -0.26), (10.8, 14, 7.4, -0.08), (-15, 19, 9, 0.1)):
        cu = bpy.data.curves.new("trunk", "CURVE"); cu.dimensions = "3D"; cu.bevel_depth = 1; cu.materials.append(bark); s = cu.splines.new("POLY"); s.points.add(40)
        for i, q in enumerate(s.points):
            t = i / 40; at = Vector((x + lean * tall * t ** 1.7, y, g(x, y) - 0.2 + tall * t)); q.co = (*at, 1); q.radius = (0.17 - 0.07 * t + 0.10 * (1 - t) ** 8) * (1 + 0.06 * (i % 2))
        o = bpy.data.objects.new("trunk", cu); scene.collection.objects.link(o); pts = []
        for k in range(30):
            a = k * 2.39996 + rng.uniform(-0.2, 0.2); tilt = -0.55 + 1.35 * (k / 30); s = rng.uniform(0.85, 1.1)
            pts.append((rng.randrange(7), Matrix.Translation(at) @ Matrix.Rotation(a, 4, "Z") @ Matrix.Rotation(-tilt + 0.25, 4, "Y") @ Matrix.Rotation(rng.uniform(-0.3, 0.3), 4, "X") @ Matrix.Scale(s, 4)))
        scatter("frond", protos, pts)
    camera((0, -7.5, 2.1), (0, 10, 4.1), 27)

def sakura_dusk():
    """The same trees at blue hour, along a lake."""
    sun = (0.35, 1, 0.03); n = world()
    _, _, c = sky(n, [(0.0, 0xd98a86), (0.09, 0xa36f8c), (0.28, 0x4f4a7a), (0.8, 0x171d3c)], sun, 0xffb08c, 0.8,
                  dict(scale=0.9, **{"from": 0.48, "to": 0.78}, dark=0x3e3a60, light=0xd98f9c, amount=0.7, seed=9.0))
    finish_world(n, c, 0.75); sun_lamp((-0.4, -0.7, 0.55), 0xd8c4ff, 1.5, 12); sun_lamp(sun, 0xffa880, 1.4, 2)
    o = sea(0x0a1022, 0.04, 0.05, y0=6)
    m, n = material("hill"); n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeEmission", {0: col(0x43406a)}).outputs[0]})
    v, f = terrain(-420, 420, 480, 640, 240, 30, lambda x, y: (noise.fractal(Vector((x * 0.008, 2, 0)), 0.8, 2, 6) * 26 + 30) * min(1, (y - 480) / 60) - 2); mesh("hill", v, f, m)
    core, cn = material("core"); cn.add("ShaderNodeOutputMaterial", {0: cn.add("ShaderNodeBsdfDiffuse", {0: col(0xc07a5c)}).outputs[0]})
    petals = [blossom(s, petal_material(0xf3b9cc, 0xcf6288), core) for s in range(4)]; bark = bark_material(0x1c1418, 0x3f3034); tips = []
    branch_system([((8.6, 9, 3.4), (-1, -0.05, 0.22), 5.6, 0.17, 4), ((8.4, 9.3, 2.4), (-1, 0.05, 0.02), 4.4, 0.12, 3), ((8.0, 8.6, 5.4), (-1, 0, -0.12), 4.2, 0.12, 3)], 31, bark, tips)
    bloom(tips, petals, 7, 0.085, (3, 6), 0.13)
    camera((0, -1.5, 1.7), (0.2, 9, 3.05), 30, 10.5, 1.2)

def lake_shore(air, seed, clear=0.0):
    m, n = material("shore"); n.add("ShaderNodeOutputMaterial", {0: haze(n, n.add("ShaderNodeBsdfDiffuse", {0: col(0x0b1016)}).outputs[0], air, 100, 2500, 0.8, 0.7)})
    h = lambda x, y: (noise.fractal(Vector((x * 0.0016, y * 0.0016, seed)), 0.8, 2, 7) * 95 + 105) * min(1, max(0, (y - 260) / 900)) - 3 + abs(x) * 0.05 * min(1, max(0, (y - 245) / 160))
    v, f = terrain(-1900, 1900, 240, 2200, 260, 150, h); mesh("shore", v, f, m)
    firs(0x070d12, air, 2600, 290, 900, 20, seed, h, 1.3, 2500, 0.8, 0.0, 0.7)

def starry_night():
    n = world(); d = n.add("ShaderNodeTexCoord").outputs["Generated"]; z = n.add("ShaderNodeSeparateXYZ", {0: d}).outputs[2]
    c = n.ramp(z, [(0.0, 0x33446a), (0.08, 0x1d2c50), (0.3, 0x0c1530), (0.8, 0x060a1a)])
    axis = Vector((0.80, -0.22, 0.52)).normalized(); dot = n.add("ShaderNodeVectorMath", {0: d, 1: axis}, operation="DOT_PRODUCT").outputs["Value"]
    wob = n.math("ADD", dot, n.math("MULTIPLY", n.math("SUBTRACT", n.fbm(d, 2.2, 6), 0.5), 0.16))
    band = n.math("POWER", n.math("SUBTRACT", 1, n.math("ABSOLUTE", wob), True), 11)
    dust = n.ramp(n.fbm(d, 6.5, 15, 0.70), [(0.36, 0.0), (0.74, 1.0)])
    milky = n.math("MULTIPLY", band, n.math("ADD", 0.12, n.math("MULTIPLY", dust, 0.5)))
    c = n.mix(milky, c, n.mix(n.fbm(d, 3.0, 4), col(0x7f8fc4), col(0xd9b0a8)), "ADD")
    for density, scale in ((0.55, 150), (0.45, 330)):
        s, tint = stars_node(n, d, density, scale); s = n.math("MULTIPLY", s, n.math("ADD", 0.5, n.math("MULTIPLY", band, 1.2)))
        c = n.add("ShaderNodeVectorMath", {0: c, 1: n.add("ShaderNodeVectorMath", {0: tint, "Scale": s}, operation="SCALE").outputs[0]}, operation="ADD").outputs[0]
    finish_world(n, c, 1.0); sun_lamp((-0.3, 0.6, 0.6), 0x9db4ff, 0.10, 5)
    lake_shore(0x2a395c, 4); sea(0x03060c, 0.05, 0.04, y0=0); camera((0, -4, 5), (0, 100, 34), 22)

def aurora():
    n = world(); d = n.add("ShaderNodeTexCoord").outputs["Generated"]; z = n.add("ShaderNodeSeparateXYZ", {0: d}).outputs[2]
    c = n.ramp(z, [(0.0, 0x20405a), (0.12, 0x122a44), (0.45, 0x081428), (0.9, 0x050a18)]); s, tint = stars_node(n, d, 0.5, 170)
    c = n.add("ShaderNodeVectorMath", {0: c, 1: n.add("ShaderNodeVectorMath", {0: tint, "Scale": n.math("MULTIPLY", s, 0.7)}, operation="SCALE").outputs[0]}, operation="ADD").outputs[0]
    finish_world(n, c, 1.0)
    for k, (dist, base, tall, seed, power, x0, x1) in enumerate(((2600, 500, 1500, 1, 1.5, -2600, 2400), (3300, 620, 1900, 7, 0.95, -1200, 3600), (4300, 560, 2100, 12, 0.7, -4200, 1500))):
        v, f, uv = [], [], []; N = 420
        for i in range(N + 1):
            t = i / N; x = x0 + (x1 - x0) * t; w = noise.fractal(Vector((t * 2.6, seed, 0)), 1, 2, 3)
            y = dist + w * 900; x += noise.fractal(Vector((t * 2.6, seed, 4)), 1, 2, 3) * 420; lift = base + 160 * noise.noise(Vector((t * 2, seed, 9)))
            v += [Vector((x, y, lift)), Vector((x + 90, y + 160, lift + tall))]
        f = [(2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1) for i in range(N)]
        m, n = material("curtain"); o = mesh("curtain", v, f, m); layer = o.data.uv_layers.new(name="uv")
        for loop in o.data.loops: layer.data[loop.index].uv = ((loop.vertex_index // 2) / N, loop.vertex_index % 2)
        u = n.add("ShaderNodeSeparateXYZ", {0: n.add("ShaderNodeTexCoord").outputs["UV"]}).outputs
        along = n.add("ShaderNodeCombineXYZ", {0: u[0], 1: float(seed)}).outputs[0]
        ray = n.math("ADD", 0.35, n.math("MULTIPLY", n.fbm(along, 55, 5, 0.6), 0.9)); broad = n.ramp(n.fbm(along, 4, 3), [(0.36, 0.05), (0.62, 1.0)])
        ends = n.math("MULTIPLY", n.ramp(u[0], [(0, 0.0), (0.2, 1.0)]), n.ramp(u[0], [(0.8, 1.0), (1.0, 0.0)]))
        fall = n.ramp(u[1], [(0.0, 0.0), (0.07, 1.0), (0.25, 0.42), (0.6, 0.1), (1.0, 0.0)])
        e = n.math("MULTIPLY", n.math("MULTIPLY", n.math("MULTIPLY", ray, broad), n.math("MULTIPLY", fall, ends)), power * 0.62)
        em = n.add("ShaderNodeEmission", {0: n.ramp(u[1], [(0.0, 0x7dffb0), (0.2, 0x3fe0a0), (0.5, 0x4a90c8), (0.85, 0x8a5ac0)]), 1: e}).outputs[0]
        n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeAddShader", {0: em, 1: n.add("ShaderNodeBsdfTransparent").outputs[0]}).outputs[0]})
    lake_shore(0x17344a, 9); sea(0x03070c, 0.06, 0.05, y0=0); camera((0, -4, 5), (0, 100, 36), 21)

def sunset_sky():
    sun = (0.45, 1, 0.10); n = world()
    _, _, c = sky(n, [(0.0, 0xf2a67e), (0.12, 0xd58088), (0.30, 0x85689a), (0.55, 0x45558c), (0.95, 0x25376a)], sun, 0xffdcae, 0.9,
                  dict(scale=1.0, **{"from": 0.40, "to": 0.66}, stretch=(0.7, 0.95, 1), dark=0x5a4a78, light=0xffb9a0, amount=0.95, seed=14.2))
    finish_world(n, c, 0.8); camera((0, 0, 0), (0, 10, 4.6), 26)

def rainy_city():
    """A window in the rain: drops in focus, the city behind them not."""
    n = world(); _, _, c = sky(n, [(0.0, 0x3a3550), (0.2, 0x1e2440), (0.7, 0x0c1122)]); finish_world(n, c, 0.35); rng = random.Random(12)
    dark, n = material("block"); n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeEmission", {0: col(0x0d1222), 1: 0.6}).outputs[0]})
    lamps = []
    for colour, power in ((0xffb866, 7), (0xffd9a0, 6), (0x8fc4ff, 5), (0xff6a5a, 6), (0xff8fc0, 4), (0x7ff0d8, 3)):
        m, n = material("lamp"); n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeEmission", {0: col(colour), 1: float(power)}).outputs[0]}); lamps.append(m)
    ball = []
    for m in lamps:
        bpy.ops.mesh.primitive_uv_sphere_add(segments=10, ring_count=6, radius=1, location=(0, -500, 0)); b = bpy.context.object; b.data.materials.append(m); ball.append(b)
    pts = []
    for row in range(3):
        y = 55 + row * 40; x = -80 - row * 20
        while x < 80 + row * 20:
            w = rng.uniform(9, 18); top = rng.uniform(6, 20) + row * 9
            v = [(x, y, -30), (x + w, y, -30), (x + w, y, top), (x, y, top)]; mesh("block", v, [(0, 1, 2, 3)], dark, False)
            for gx in range(int(w / 1.8)):
                for gz in range(int((top + 14) / 2.3)):
                    if rng.random() < 0.17: pts.append((rng.choices(range(6), (5, 6, 2, 0.3, 0.3, 0.3))[0], Matrix.Translation((x + 1 + gx * 1.8, y - 0.5, top - 1.4 - gz * 2.3)) @ Matrix.Scale(rng.uniform(0.16, 0.34), 4)))
            x += w + rng.uniform(0.3, 2)
    for _ in range(110):
        y = rng.uniform(22, 60); pts.append((rng.choices(range(6), (5, 3, 1, 4, 1.4, 1))[0], Matrix.Translation((rng.uniform(-0.8, 0.8) * y, y, rng.uniform(-9, -4.5))) @ Matrix.Scale(rng.uniform(0.12, 0.30), 4)))
    scatter("lamp", ball, pts)
    glass, n = material("water"); n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeBsdfGlass", {"Roughness": 0.0, "IOR": 1.33}).outputs[0]})
    bpy.ops.mesh.primitive_uv_sphere_add(segments=20, ring_count=12, radius=1, location=(0, -500, 0)); drop = bpy.context.object; drop.data.materials.append(glass); drop.data.shade_smooth(); pts = []
    for i in range(1500):
        r = 0.0011 + 0.0085 * rng.random() ** 5; x, z = rng.uniform(-0.62, 0.62), rng.uniform(-0.36, 0.36)
        pts.append((0, Matrix.Translation((x, 1, z)) @ Matrix.Diagonal((r * rng.uniform(0.85, 1.1), r * 0.5, r * rng.uniform(1.0, 1.45), 1))))
    for i in range(16):
        x, z = rng.uniform(-0.6, 0.6), rng.uniform(-0.1, 0.36); 
        for k in range(rng.randint(8, 26)):
            r = 0.0075 * (0.9 ** k) + 0.0012; pts.append((0, Matrix.Translation((x + math.sin(z * 40) * 0.002, 1, z)) @ Matrix.Diagonal((r, r * 0.5, r * 1.3, 1)))); z += r * 2.4 + rng.random() * 0.008
    scatter("drop", [drop], pts); camera((0, 0, 0), (0, 1, 0.0), 35, 1.0, 0.75)

def fireflies():
    air = 0x36544f; n = world(); _, _, c = sky(n, [(0.0, 0x4a6f66), (0.25, 0x34524f), (0.7, 0x101f22)]); finish_world(n, c, 0.55); sun_lamp((0.35, 0.75, 0.6), 0xc8e4e0, 3.0, 4)
    rng = random.Random(21); bark, n = material("bark"); at = n.add("ShaderNodeNewGeometry").outputs["Position"]
    f0 = n.fbm(n.add("ShaderNodeMapping", {0: at, "Scale": (9, 9, 1.3)}).outputs[0], 1.6, 12, 0.7)
    bump = n.add("ShaderNodeBump", {"Height": f0, "Strength": 1.0, "Distance": 0.30}).outputs[0]
    moss = n.math("MULTIPLY", n.ramp(n.add("ShaderNodeSeparateXYZ", {0: at}).outputs[2], [(0.1, 1.0), (1.0, 0.25)]), n.ramp(n.fbm(at, 2.0), [(0.42, 0.0), (0.6, 1.0)]))
    p = n.add("ShaderNodeBsdfPrincipled", {"Base Color": n.mix(moss, n.mix(f0, col(0x120f0d), col(0x4a4038)), col(0x33502a)), "Roughness": 0.9, "Normal": bump}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: haze(n, p, air, 7, 66, 0.85, 0.94)})
    g = lambda x, y: noise.fractal(Vector((x * 0.12, y * 0.12, 3)), 1, 2, 5) * 0.55 - 0.2
    cu = bpy.data.curves.new("trunks", "CURVE"); cu.dimensions = "3D"; cu.bevel_depth = 1; cu.bevel_resolution = 5; cu.materials.append(bark)
    def limb(p, d, L, r, depth):
        s = cu.splines.new("POLY"); s.points.add(14)
        for i, q in enumerate(s.points):
            t = i / 14; q.co = (*p, 1); q.radius = r * (1 - 0.6 * t) * (1 + (0.9 * (1 - t * 7) ** 2 if depth == 2 and t < 0.143 else 0)); d = (d + Vector([rng.gauss(0, 0.05 if depth == 2 else 0.16) for _ in range(3)])).normalized()
            if depth and t > 0.3 and rng.random() < 0.5: limb(p.copy(), (Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), 0.55))).normalized(), L * rng.uniform(0.16, 0.3), r * 0.3, depth - 1)
            p = p + d * L / 14
    for x, y, r in [(-3.1, 7, 0.34), (3.7, 8.2, 0.42), (-6.2, 11, 0.38), (1.4, 15, 0.33)] + [(rng.uniform(-0.75, 0.75) * y, y, rng.uniform(0.2, 0.42)) for y in [rng.uniform(13, 62) for _ in range(75)]]:
        limb(Vector((x, y, g(x, y) - 0.3)), Vector((rng.gauss(0, 0.05), 0, 1)), rng.uniform(15, 22), r, 2)
    o = bpy.data.objects.new("trunks", cu); scene.collection.objects.link(o)
    gm, n = material("floor"); pos = n.add("ShaderNodeNewGeometry").outputs["Position"]
    p = n.add("ShaderNodeBsdfPrincipled", {"Base Color": n.mix(n.fbm(pos, 2, 10, 0.7), col(0x0c1409), col(0x33421d)), "Roughness": 0.95}).outputs[0]; n.add("ShaderNodeOutputMaterial", {0: haze(n, p, air, 7, 66, 0.85, 0.94)})
    v, f = terrain(-55, 55, 0.5, 70, 220, 160, g); mesh("floor", v, f, gm)
    lm, n = material("fern"); cc = n.mix(n.add("ShaderNodeObjectInfo").outputs["Random"], col(0x1d3a17), col(0x4a6a2a)); s = n.add("ShaderNodeMixShader", {0: 0.45, 1: n.add("ShaderNodeBsdfDiffuse", {0: cc}).outputs[0], 2: n.add("ShaderNodeBsdfTranslucent", {0: cc}).outputs[0]}).outputs[0]
    n.add("ShaderNodeOutputMaterial", {0: haze(n, s, air, 7, 66, 0.85, 0.94)}); protos = [frond(1.0, rng, lm) for _ in range(5)]; pts = []
    for _ in range(1500):
        y = 2.6 + 38 * rng.random() ** 1.7; x = rng.uniform(-0.8, 0.8) * y; size = rng.uniform(0.35, 0.8)
        for k in range(rng.randint(5, 8)): pts.append((rng.randrange(5), Matrix.Translation((x, y, g(x, y) - 0.03)) @ Matrix.Rotation(k * 0.95 + rng.uniform(-0.3, 0.3), 4, "Z") @ Matrix.Rotation(rng.uniform(-0.35, 0.05), 4, "Y") @ Matrix.Scale(size * rng.uniform(0.8, 1.1), 4)))
    scatter("fern", protos, pts); camera((0, 0, 1.35), (0.2, 12, 2.5), 28, 9, 1.4)


setup()
globals()[NAME]()
bpy.ops.render.render(write_still=True)
print("WROTE", OUT)
