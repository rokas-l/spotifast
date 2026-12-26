using System;
using System.Collections.Generic;
using System.Numerics;

/// Clouds with depth: light is followed through them step by step. Lengths are in km.
public static class Clouds {
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  /// How much cloud is at a place; `n` says how fine the detail is.
  public delegate float Mass(Vector3 p, int n);
  static float Phase(float c, float g) { return (1 - g * g) / (12.566f * Kit.Pow(1 + g * g - 2 * g * c, 1.5f)); }
  /// Along `d` from `eye`, between distances `a` and `b`: the light that comes back, and in W what still shines through. `reach` is how far towards the light its shade is followed.
  public static Vector4 March(Vector3 eye, Vector3 d, float a, float b, int steps, float start, Mass mass, float thick, Vector3 to, Vector3 sun, Func<Vector3, Vector3> dome, float reach, Func<float, Vector3, Vector3> air) {
    float through = 1; var sum = Vector3.Zero; float dt = (b - a) / steps; float cs = Vector3.Dot(d, to), front = Phase(cs, .55f) * .65f + Phase(cs, -.15f) * .35f, soft = Phase(cs, .20f) * .6f; float t = a + dt * start;
    for (int i = 0; i < steps && through > .012f; i++, t += dt) {
      var p = eye + d * t; float m = mass(p, 8); if (m <= .002f) continue; float ahead = 0, last = 0; for (int k = 1; k <= 5; k++) { float s = reach * k * k / 25f; ahead += mass(p + to * ((s + last) * .5f), 6 - k) * (s - last); last = s; }
      float sh = ahead * thick; float edge = 1 - .55f * Kit.Exp(-m * 9); var lit = sun * ((Kit.Exp(-sh) * front + Kit.Exp(-sh * .24f) * soft * .55f) * edge) + dome(p) * (.30f + .70f * Kit.Exp(-m * 2.2f)); float gone = Kit.Exp(-m * thick * dt); sum += air(t, lit) * (through * (1 - gone)); through *= gone;
    }
    return new Vector4(sum, through);
  }

  /// Broken cloud over a low sun that is itself out of sight.
  public static class Evening { public static void Draw(string to) {
    const float HY = 1290, LENS = 1250; var cam = new Kit.Stage { Eye = Vector3.Zero, Lens = LENS, Horizon = HY }; var sun = Vector3.Normalize(V(.50f, .050f, 1)); int steps = Kit.Passes < 20 ? 44 : 110, n = Kit.Passes < 20 ? 1 : 2; const float low = 2.0f, high = 3.0f;
    Mass mass = (p, o) => { float h = (p.Y - low) / (high - low); if (h <= 0 || h >= 1) return 0; float x = p.X, z = p.Z; float cover = Kit.Fbm(x * .30f + 4.4f, z * .22f + 2.0f, 3) * 1.15f + .55f * Kit.Fbm(x * .95f + 20, z * .70f, 3) - .12f; float round1 = h < .16f ? h / .16f : 1 - Kit.Pow((h - .16f) / .84f, 1.6f); float f = cover + .42f * round1 - .46f + .80f * Kit.Fbm3(x * 2.1f, p.Y * 2.6f, z * 2.1f + 7, o); return f <= 0 ? 0 : Math.Min(1, f * 4.2f); };
    var m = Kit.Img.From(n, (x, y) => { var d = cam.Ray(x, y); var back = Sky(d, sun); float a = low / d.Y, b = Math.Min(high / d.Y, a + 9); float r = Kit.Hash((int)(x * 8), (int)(y * 8), 5); float far = Kit.Exp(-Vector3.Dot(d - sun, d - sun) * 1.2f);
      var c = March(Vector3.Zero, d, a, b, steps, r, mass, 5.5f, sun, Kit.Mix(Kit.Hex(0xff9c74), Kit.Hex(0xffbb84), far) * 10.5f, p => Kit.Mix(Kit.Hex(0x7a6ca6), Kit.Hex(0x6a86c4), Kit.Sat((p.Y - low) / (high - low))) * .62f, 1.3f, (t, l) => Kit.Mix(l, back, 1 - Kit.Exp(-t / 26)));
      return back * c.W + V(c.X, c.Y, c.Z); });
    Kit.Bloom(m, .12f); Kit.Save(m, to, "sunset_sky", .43f, 1.0f, 2f); }
    static Vector3 Sky(Vector3 d, Vector3 sun) { float e = Math.Max(0, d.Y) / Kit.Sqrt(d.X * d.X + d.Z * d.Z), q = (d - sun).Length(), warm = Kit.Exp(-q * q * 1.7f); var c = Kit.Ramp(e, new[] { .10f, .24f, .42f, .66f, 1.05f }, new[] { Kit.Mix(Kit.Hex(0xe0948c), Kit.Hex(0xffc98e), warm), Kit.Mix(Kit.Hex(0xc792a4), Kit.Hex(0xf3bf9c), warm), Kit.Mix(Kit.Hex(0x908dba), Kit.Hex(0xbfa9b8), warm), Kit.Hex(0x6080bb), Kit.Hex(0x3f63a4) }); c += Kit.Hex(0xffb878) * (.4f * Kit.Exp(-q * 4.5f));
      var s = Nature.Sheet(d, new Vector2(.4f, 1f), 1.5f, 2.4f, 61.3f, 7); float k = Kit.Ease(.02f, .5f, s.X); return Kit.Mix(c, Kit.Mix(Kit.Hex(0xd79aa8), Kit.Hex(0xffd0a4), warm), k * .5f); } }

  /// Over a sea of cloud under a full moon.
  public static class Moonlit { public static void Draw(string to) {
    const float HY = 470, LENS = 1350, MX = 1286, MY = 248, MR = 41; Kit.Rnd = new Random(29); var cam = new Kit.Stage { Eye = Vector3.Zero, Lens = LENS, Horizon = HY }; var moon = cam.Ray(MX, MY); int steps = Kit.Passes < 20 ? 60 : 150, n = Kit.Passes < 20 ? 1 : 2; const float top = -.42f, floor = -2.3f; // the eye is at 0
    var m = Kit.Img.From(n, (x, y) => Night(x, y, MX, MY)); NightLake.Stars(m, 38000, 470, .42f, (x, y) => (1 - Kit.Ease(330, 40, Kit.Sqrt((x - MX) * (x - MX) + (y - MY) * (y - MY))) * .8f) * Kit.Ease(470, 330, y)); 
    m.Each((x, y, c) => { float dx = (x - MX) / MR, dy = (y - MY) / MR, r = Kit.Sqrt(dx * dx + dy * dy); if (r > 1.05f) return c; float sea = Kit.Fbm(dx * 1.15f + 3.2f, dy * 1.15f + 8.1f, 3) + .22f * (dx * -.5f - dy * .5f), pit = Kit.Fbm(dx * 6 + 9, dy * 6, 4); var tone = Kit.Mix(Kit.Hex(0xfff6e4), Kit.Hex(0xa9a9ae), Kit.Ease(-.22f, .34f, sea) * 1.0f + .15f * pit); return Kit.Mix(c, tone * (1.9f * (1 - .16f * r * r)), Kit.Ease(1 + 1.2f / MR, 1 - 1.2f / MR, r)); });
    Mass mass = (p, o) => { if (p.Y > top || p.Y < floor) return 0; float x = p.X, z = p.Z; float swell = .62f * Kit.Fbm(x * .20f + 3, z * .20f + 8, 3) + .30f * Kit.Fbm(x * .62f + 31, z * .62f, 3); float wx = Kit.N2(x * .9f, z * .9f) * .3f; float puff = 0, w = .22f, f = 1.05f; for (int k = 0; k < Math.Min(o, 5); k++) { puff += w * (1 - 2.4f * Math.Abs(Kit.N3(x * f + wx + k * 7, p.Y * f * 1.25f, z * f + k * 3))); w *= .52f; f *= 2.07f; } float crest = -1.12f + swell * 1.05f + puff * .95f; float g = (crest - p.Y) * 5.5f; return g <= 0 ? 0 : Math.Min(1, g); };
    var night = Kit.Hex(0x33507f) * .20f; m.Each((x, y, c) => { if (y < HY - 26) return c; var sum = Vector3.Zero; for (int q = 0; q < n * n; q++) { var d = cam.Ray(x + (q % n + .5f) / n - .5f, y + (q / n + .5f) / n - .5f); if (d.Y > -.0035f) { sum += c; continue; } float a = Math.Max(.05f, top / d.Y), b = Math.Min(floor / d.Y, a + 3 + a * 2.2f); if (a > 60) { sum += Far(x, y, MX); continue; }
        var got = March(Vector3.Zero, d, a, b, steps, Kit.Hash((int)x, (int)y, q + 5), mass, 7, moon, Kit.Hex(0xc4d4f4) * 3.0f, p => night * Kit.Mix(.55f, 1.5f, Kit.Ease(-1.6f, -.55f, p.Y)), .9f, (t, l) => Kit.Mix(l, Far(x, y, MX), 1 - Kit.Exp(-t / 17))); sum += V(got.X, got.Y, got.Z) + night * .6f * got.W; }
      return Kit.Mix(c, sum / (n * n), Kit.Ease(HY - 4, HY + 10, y)); });
    m.Each((x, y, c) => { float band = Kit.Exp(-Kit.Pow((y - HY - 4) / 34, 2)) * (1.15f + .5f * Kit.Fbm(x / 300, y / 22, 4)); return Kit.Mix(c, Far(x, y, MX), Math.Min(.97f, band * .85f)); }); Kit.Bloom(m, .16f); Kit.Save(m, to, "above_clouds", .60f, .92f, 2f); }
    static Vector3 Far(float x, float y, float mx) { return Kit.Mix(Kit.Hex(0x41587f) * .62f, Kit.Hex(0x8fa6cf) * .62f, Kit.Exp(-Kit.Pow((x - mx) / 620, 2))); }
    static Vector3 Night(float x, float y, float mx, float my) { float v = y / 470; var c = Kit.Ramp(v, new[] { 0f, .35f, .75f, 1f }, new[] { Kit.Hex(0x0a1330) * .7f, Kit.Hex(0x122350) * .7f, Kit.Hex(0x23427a) * .7f, Kit.Hex(0x486698) * .62f }); float d = Kit.Sqrt((x - mx) * (x - mx) + (y - my) * (y - my)); c += Kit.Hex(0x86a8e8) * (.20f * Kit.Exp(-d / 95) + .10f * Kit.Exp(-d / 330)); float wisp = Kit.Fbm(x / 420 + 4 + .4f * Kit.Fbm(x / 200, y / 60, 3), y / 46, 6); return Kit.Mix(c, Kit.Hex(0x7d95c4) * (.35f + .5f * Kit.Exp(-d / 300)), Kit.Ease(.08f, .5f, wisp) * .45f * Kit.Ease(.25f, .8f, v)); } }
}
