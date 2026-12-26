using System;
using System.Collections.Generic;
using System.Numerics;
using System.Threading.Tasks;

/// A lake in the hills at night: spruces round it, stars over it, and all of it again in the water.
public static class NightLake {
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  /// Stars as a dark sky has them: a few bright, very many faint, their colours from red to blue. `share` says how many there are at a place.
  public static void Stars(Kit.Img m, int count, float floor, float gain, Func<float, float, float> share) {
    float k = m.W / 1920f; for (int i = 0; i < count; i++) {
      float x = Kit.R(-2, 1922), y = Kit.R(-2, floor); if (Kit.R(0, 1) > share(x, y)) continue; float b = gain * .0050f / Kit.Pow(Kit.R(.00006, 1), .82f); b = Math.Min(b, gain * 5.5f) * (1 - .75f * Kit.Ease(floor - 330, floor, y)); float heat = Kit.Sat(.55f + .28f * Kit.Gauss()); var c = Kit.Ramp(heat, new[] { 0f, .35f, .6f, 1f }, new[] { V(1, .62f, .36f), V(1, .88f, .72f), V(.95f, .97f, 1), V(.66f, .79f, 1.08f) });
      float s = (.62f + .10f * Kit.Pow(b, .4f)) * Math.Max(k, .6f), px = x * k, py = y * k; int r = (int)(s * 3 + 1.5f); float norm = b * k * k / (s * s);
      for (int j = (int)py - r; j <= py + r; j++) for (int q = (int)px - r; q <= px + r; q++) { if (j < 0 || q < 0 || j >= m.H || q >= m.W) continue; float dx = q + .5f - px, dy = j + .5f - py; m.P[j * m.W + q] += c * (norm * Kit.Exp(-(dx * dx + dy * dy) / (2 * s * s))); }
    }
  }
  /// The hills behind, blue with distance.
  public static void Hills(Kit.Img m, float shore, float seed, float high, Vector3 far, Vector3 near) {
    for (int l = 0; l < 4; l++) { float q = l / 3f; int ll = l; m.Each((x, y, c) => { float e = high * (1 - .52f * q) * (.60f + .95f * Kit.Fbm(x / (620 - 100 * ll) + seed + ll * 7.7f, ll * 3.1f + seed, 7)) + high * .13f * (Kit.Ridge(x / (330 - 50 * ll) + seed * 2 + ll * 5, ll * 2.3f, 6) - .4f) * (1 - .3f * q); float a = Kit.Sat(y - (shore - 8 - e) + .5f); if (a <= 0 || y > shore + 40) return c; float down = Kit.Sat((y - (shore - 8 - e)) / 150); return Kit.Mix(c, Kit.Mix(Kit.Mix(far, near, q), far, down * .55f * (1 - q * .6f)), a); }); }
  }
  /// The near shore of the wood and its spruces, over the picture. `glow` is the light the sky gives them, `edge` what shines through at their rims.
  public static Vector4[] Wood(Kit.Stage cam, float eye, float reach, Func<float, float, float> land, Func<float, float, float> want, Vector3 glow, Vector3 edge, Vector3 mist, float snow, float tallest) {
    const int NX = 700, NZ = 420; Kit.Ground(cam.Things, 1, NX, NZ, (i, j) => { float z = 9 * Kit.Exp(j / (float)NZ * 4.4f), x = (i / (float)NX - .5f) * z * 1.6f; return V(x, land(x, z) - eye, z); }, (i, j) => new Vector4(0, 0, 0, 1));
    foreach (var t in cam.Things) { var dry = new List<int>(); var g = t.M; for (int k = 0; k < g.I.Length; k += 3) if (Math.Max(g.P[g.I[k]].Y, Math.Max(g.P[g.I[k + 1]].Y, g.P[g.I[k + 2]].Y)) > -eye) for (int e = 0; e < 3; e++) dry.Add(g.I[k + e]); g.I = dry.ToArray(); } // what lies under water is not drawn
    var fine = new Kit.Mesh[9][]; for (int i = 0; i < 9; i++) fine[i] = Trees.Spruce(1, snow, Kit.R(.8, 1.25)); var some = new Kit.Mesh[14][]; for (int i = 0; i < 14; i++) some[i] = Trees.Spruce(.42f, snow, Kit.R(.8, 1.3)); int stood = 0;
    for (int k = 0; k < 26000; k++) { float z = 14 * Kit.Exp(Kit.R(0, 1) * 3.75f), x = Kit.R(-.72, .72) * z, h = land(x, z); if (h < .25f || Kit.R(0, 1) > want(x, z)) continue; float tall = tallest * Kit.R(.55, 1.05) * (Kit.R(0, 1) < .22f ? .5f : 1) * (.72f + 1.1f * Kit.Fbm(x / 22 + 9, z / 22, 3)); var kind = z < 70 ? fine : some; Trees.Stand(cam.Things, kind[(int)Kit.R(0, kind.Length - .01)], V(x, h - eye - .2f, z), tall, Kit.R(.85, 1.2), new Vector3(Kit.R(.75, 1.25))); stood++; }
    Console.WriteLine("  {0} trees", stood);
    cam.Paint = delegate(ref Kit.Surf s) {
      var n = s.N; float open = s.X, air = 1 - Kit.Exp(-Math.Max(0, s.D - 30) / 620); Vector3 c;
      if (s.Mat == 1) { float g = Kit.Fbm(s.P.X * 1.3f, s.P.Z * 1.3f, 5); n = Vector3.Normalize(n + V(Kit.N2(s.P.X * 4, s.P.Z * 4), 0, Kit.N2(s.P.X * 4 + 9, s.P.Z * 4)) * .5f); c = Kit.Mix(V(.05f, .055f, .045f), V(.10f, .10f, .085f), Kit.Sat(.5f + g)); open = .6f; if (snow > 0) c = Kit.Mix(c, V(.75f, .8f, .88f), Kit.Ease(-.1f, .15f, g + .1f)); } else c = s.C * s.Tint * (s.Mat == Trees.SNOW ? 1 : 1.5f);
      var r = c * glow * (open * (.45f + .55f * n.Y)); r += edge * (Kit.Pow(1 - Math.Abs(Vector3.Dot(n, s.V)), 3) * open * .06f); return Kit.Mix(r, mist, air); };
    return cam.Draw();
  }
  static void Finish(Kit.Img m, Kit.Stage cam, float shore, float eye, Vector4[] wood, float calm, Vector3 deep, Func<Vector3, Vector3> above) {
    Kit.Over(m, wood); Nature.Water(m, cam, shore, eye, 72, (x, z, far) => { var w = Nature.Waves(x, z, far, eye, cam.Lens, 1.5f, .012f, 6, 2.4f) * (.35f + 1.1f * Kit.Ease(-.15f, .3f, Kit.Fbm(x / 13, z / 34, 3))) * calm; w.Z = Kit.Sqrt(w.Z * w.Z + .00004f); return w; }, deep, above); Kit.Over(m, wood);
  }
  /// How far the water reaches: a bay, with a spit of land on either side.
  static float Shore(float x, float z, float at, float left, float right) { float w = 6 * Kit.N2(x / 26, 4) + 2.2f * Kit.N2(x / 8, 7); float back = z - at - w; float l = left - (x + 3 * Kit.N2(z / 14, 2)) - .16f * z, r = (x + 3 * Kit.N2(z / 14, 9)) - right - .16f * z; float side = Math.Max(l * Kit.Ease(16, 30, z), r * Kit.Ease(20, 38, z)); float d = Math.Max(back, side); return d < 0 ? Math.Max(-3, d * .25f) : 3.2f * (1 - Kit.Exp(-d * .10f)) + Kit.Ease(8, 90, d) * (9 + 22 * Kit.N2(x / 75 + at, z / 160)) + .25f * Kit.N2(x / 4, z / 4) * Kit.Ease(0, 4, d); }

  public static class Starry { public static void Draw(string to) {
    Kit.Rnd = new Random(1609); const float shore = 864, eye = 1.9f; var cam = new Kit.Stage { Eye = Vector3.Zero, Lens = 1500, Horizon = 849, Near = 2 };
    var m = Kit.Img.From(1, (x, y) => Night(x, y)); Stars(m, 110000, 860, .55f, (x, y) => .30f + .9f * Milky(x, y).X); Hills(m, shore, 3.3f, 300, Kit.Hex(0x22355a) * .55f, Kit.Hex(0x0d1628) * .55f);
    var wood = Wood(cam, eye, 0, (x, z) => Shore(x, z, 170, -30, 36), (x, z) => .30f + .7f * Kit.Ease(-.25f, .15f, Kit.Fbm(x / 26, z / 26, 3)), Kit.Hex(0x7f9ad0) * .20f, Kit.Hex(0x9fb4e0) * .20f, Kit.Hex(0x1a2a4a) * .42f, 0, 18);
    Finish(m, cam, shore, eye, wood, 1, Kit.Hex(0x060d18) * .5f, d => Night(960 + 1500 * d.X / Math.Max(.05f, d.Z), 864 - 1500 * d.Y / Math.Max(.05f, d.Z))); Kit.Bloom(m, .10f); Kit.Save(m, to, "starry_night", 1.0f, 1.10f, 2.2f); }
    /// The Milky Way at a place: its glow, its dust, and how near the bright heart of it.
    static Vector3 Milky(float x, float y) { float ax = 600, ay = -60, bx = 1235, by = 800, dx = bx - ax, dy = by - ay, len = Kit.Sqrt(dx * dx + dy * dy); dx /= len; dy /= len; float s = ((x - ax) * dx + (y - ay) * dy) / len, t = (x - ax) * dy - (y - ay) * dx; t += 46 * Kit.Fbm(s * 3 + 2, 5, 3); float heart = Kit.Exp(-Kit.Pow((s - .80f) / .30f, 2)), wide = 105 + 60 * heart; float g = Kit.Exp(-t * t / (2 * wide * wide));
      float wx = Kit.Fbm(x / 170 + 3, y / 170, 5), wy = Kit.Fbm(x / 170 + 41, y / 170 + 7, 5); float a = (x * dx + y * dy) / 260 + wx * .9f, b = t / 105 + wy * 1.1f; float dust = 1.35f * Kit.Fbm(a * 1.6f + 6, b * 1.15f, 7) + .42f * Kit.Exp(-Kit.Pow((t + 14) / 46, 2)) - .06f; dust = Kit.Ease(-.12f, .56f, dust) * Kit.Exp(-t * t / (2 * wide * wide * 1.2f)); float cloud = Math.Max(.15f, 1 + 1.5f * Kit.Fbm(x / 120 + 8 + wx, y / 120 + wy, 7)); return V(g * cloud * (.55f + .75f * heart), dust, heart); }
    static Vector3 Night(float x, float y) { float v = y / 864; var c = Kit.Ramp(v, new[] { -.4f, .25f, .7f, 1f }, new[] { Kit.Hex(0x0a1330) * .55f, Kit.Hex(0x101d42) * .62f, Kit.Hex(0x1d3460) * .75f, Kit.Hex(0x36547c) * .80f }); c += Kit.Hex(0x3f6a60) * (.10f * Kit.Ease(.55f, .95f, v) * (1 + Kit.Fbm(x / 500, y / 60, 4))); var g = Milky(x, y); float glow = Math.Max(0, g.X), keep = 1 - .86f * g.Y; var tone = Kit.Mix(Kit.Hex(0x8fa3d2), Kit.Hex(0xf2d3b4), Kit.Sat(g.Z * .9f * glow + .12f)); c = c * (1 - .25f * g.Y * glow) + tone * (glow * keep * (.165f - .035f * g.Z)); c += Kit.Hex(0x9a5a3a) * (glow * g.Y * .010f);
      float neb = Kit.Ease(.36f, .62f, Kit.Fbm(x / 58 + 90, y / 58, 5)); return c + Kit.Hex(0xe0607a) * (neb * glow * .05f); } }

  public static class Aurora { public static void Draw(string to) {
    Kit.Rnd = new Random(88); const float shore = 886, eye = 1.9f; var cam = new Kit.Stage { Eye = Vector3.Zero, Lens = 1500, Horizon = 871, Near = 2 }; Func<float, float, Vector3> dark = (x, y) => Kit.Ramp(y / 886, new[] { -.3f, .3f, .75f, 1f }, new[] { Kit.Hex(0x081430) * .5f, Kit.Hex(0x0d2040) * .55f, Kit.Hex(0x15405a) * .60f, Kit.Hex(0x1f5a66) * .62f });
    var m = Kit.Img.From(1, dark); Stars(m, 60000, 880, .50f, (x, y) => .33f); Curtains(m); Hills(m, shore, 8.1f, 310, Kit.Hex(0x1d5560) * .50f, Kit.Hex(0x0a2028) * .5f);
    var wood = Wood(cam, eye, 0, (x, z) => Shore(x, z, 160, -36, 30), (x, z) => .30f + .7f * Kit.Ease(-.25f, .15f, Kit.Fbm(x / 26 + 7, z / 26, 3)), Kit.Hex(0x78e0b8) * .20f, Kit.Hex(0x80f0c0) * .24f, Kit.Hex(0x14404a) * .40f, 0, 18);
    var sky = new Kit.Img(m.W, m.H); Array.Copy(m.P, sky.P, m.P.Length); Finish(m, cam, shore, eye, wood, 1.1f, Kit.Hex(0x04121a) * .5f, d => dark(960, -200)); Kit.Bloom(m, .16f); Kit.Save(m, to, "aurora", 1.0f, 1.08f, 2.2f); }
    /// Curtains of light hanging along winding lines far to the north, seen by adding up the sheet edge on and face on.
    static void Curtains(Kit.Img m) {
      float k = m.W / 1920f; var add = new Kit.Img(m.W, m.H); var arcs = new[] { V(620, 1.0f, 1.9f), V(470, .85f, 7.3f), V(900, .7f, 13.1f) }; int arc = 0;
      foreach (var A in arcs) { arc++; const int N = 60000; float px = 0; bool first = true; for (int i = 0; i < N; i++) {
          float u = i / (float)N, w = (u - .5f) * 2; float x = w * A.X * 1.25f, bend = Kit.N2(u * 3.1f + A.Z, A.Z) * .42f + Kit.N2(u * 7.3f + A.Z, 3) * .20f + Kit.N2(u * 19 + A.Z, 6) * .045f; float z = A.X * (1 + bend); x += A.X * (.42f * Kit.N2(u * 4.1f + A.Z + 9, 1) + .085f * Kit.N2(u * 13 + A.Z, 2) + .006f * Kit.N2(u * 60, A.Z)); float sx = 960 + 1500 * x / z; float step = first ? 0 : Math.Abs(sx - px); px = sx; first = false; if (sx < -60 || sx > 1980) continue;
          float fold = Kit.Pow(step * step / (step * step + .006f), 2) * 2.6f, len = 1.25f * 2 * A.X / N * fold * 1.7f; float power = Kit.Ease(-.34f, .48f, Kit.N2(u * 5.2f + A.Z * 2, 8)) * A.Y; if (power <= .003f) continue; float uu = u + .030f * Kit.N2(u * 11 + A.Z, 21) + .006f * Kit.N2(u * 47, A.Z + 5), keen = .12f + .75f * Kit.Ease(-.25f, .55f, Kit.N2(u * 16 + A.Z, 31)); float ray = 1 - keen + keen * 1.5f * Kit.Ease(-.35f, .9f, Kit.N2(uu * 75 + A.Z, 1) + .55f * Kit.N2(uu * 290, A.Z) + .22f * Kit.N2(uu * 900, A.Z)); float tall = (34 + 62 * Kit.Ease(-.4f, .6f, Kit.N2(u * 34, A.Z + 4) + .5f * Kit.N2(u * 240, 2))) * (.7f + .6f * power); float foot = 98 + 6 * Kit.N2(u * 22, 9);
          float lens = 1500 / z, y0 = 871 - (foot - z * z / 12800) * lens, unit = power * ray * len / z * 640; int from = (int)((y0 + 16) * k), till = (int)Math.Max(0, (y0 - tall * 4.2f * lens) * k); float pull = (sx - 1010) * .10f + 26 * Kit.N2(u * 14 + A.Z, 41);
          for (int y = Math.Min(m.H - 1, from); y >= till; y--) { float hgt = (y0 - (y + .5f) / k) / lens; float low = Kit.Ease(-6.5f, 9f, hgt), up = Math.Max(0, hgt); float green = low * Kit.Exp(-up / (tall * .42f)), high = Kit.Ease(20, 95, up) * Kit.Exp(-up / (tall * 1.15f)), hem = Kit.Exp(-Kit.Pow((hgt - .5f) / 3.2f, 2)) * power; var c = V(.13f, 1f, .46f) * green + V(.36f, .12f, .62f) * (high * .34f) + V(.08f, .30f, .55f) * (Kit.Ease(5, 50, up) * Kit.Exp(-up / (tall * .8f)) * .30f) + V(.85f, .22f, .45f) * (hem * .10f);
            float at = (sx - pull * up * lens / 900) * k - .5f; int b = (int)Math.Floor(at); float f = at - b; if (b < 0 || b + 1 >= m.W) continue; add.P[y * m.W + b] += c * (unit * (1 - f)); add.P[y * m.W + b + 1] += c * (unit * f); }
        } }
      add = add.Blur(1.1f * k); var soft = add.Blur(26 * k); for (int i = 0; i < add.P.Length; i++) { var c = add.P[i] * k * .92f + soft.P[i] * k * .30f; m.P[i] = m.P[i] + c; }
    } }
}
