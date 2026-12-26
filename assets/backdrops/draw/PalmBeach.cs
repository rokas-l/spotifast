using System;
using System.Collections.Generic;
using System.Numerics;

/// Palms on a small cove, with the sun about to touch the sea.
public static class PalmBeach {
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  const float HY = 706, EYE = 2.15f, SX = 814, SY = 656, SR = 36; static Kit.Stage cam;
  /// How far off the water's edge is at x, and how high the sand lies over the sea.
  static float Shore(float x) { float s = Math.Max(0, Math.Abs(x + 1.0f) - 5.2f); return 20.5f + .9f * Kit.Sin(x * .33f + .6f) + 1.1f * Kit.N2(x * .16f, 3) + .30f * Kit.N2(x * .9f, 8) + 17 * (1 - Kit.Exp(-s * s * .030f)); }
  static float Sand(float x, float z) {
    float in1 = Shore(x) - z; float h = in1 < 0 ? in1 * .09f : .060f * in1 * Kit.Ease(-2, 9, in1) + .010f * in1; h = h < 0 ? h : 1.15f * (1 - Kit.Exp(-h / 1.05f)) + .06f * Kit.N2(x * .3f, z * .3f) * Kit.Ease(2, 7, in1); float bank = Kit.Ease(4.6f, 11.5f, Math.Abs(x + 1.0f)) * Kit.Ease(.4f, 6, in1); h += bank * (.75f + .35f * Kit.Fbm(x * .22f, z * .22f, 3));
    return h + Kit.Ease(.3f, 2.5f, in1) * (.030f * Kit.Fbm(x * .55f, z * .55f, 3) + .009f * Kit.Fbm(x * 5, z * 5, 3)); }
  public static void Draw(string to) {
    Kit.Rnd = new Random(41); cam = new Kit.Stage { Eye = Vector3.Zero, Lens = 1500, Horizon = HY, Near = 1 }; var real = cam.Ray(SX, SY); var m = Kit.Img.From(3, (x, y) => Sky(x, Math.Min(y, HY), true));
    // Two headlands far down the coast.
    for (int k = 0; k < 2; k++) { int kk = k; m.Each((x, y, c) => { if (y > HY + 1) return c; float e = Head(x, kk), a = Kit.Sat(y - (HY - e) + .5f); if (e < .5f || a <= 0) return c; var air = Kit.Mix(Sky(x, HY - 6, false), Kit.Hex(0x7a6a8c) * .8f, kk == 0 ? .42f : .72f); float wood = .5f + .7f * Kit.Fbm(x / 60 + 3 + (HY - y) / 50, (HY - y) / 34, 5); return Kit.Mix(c, Kit.Mix(air, air * .80f, Kit.Sat(wood)), a); }); }
    Nature.Water(m, cam, HY + .5f, EYE, 110, (x, z, far) => { var w = Nature.Waves(x, z, far, EYE, 1500, 3.0f, .105f, 7, 2.2f); float swell = Kit.Cos(z * .85f + 1.6f * Kit.N2(x * .05f, z * .05f) * 3) * .05f * Kit.Ease(110, 25, far); return new Vector3(w.X, w.Y + swell, Kit.Sqrt(w.Z * w.Z + .0040f * Kit.Ease(8, 30, far))); }, Kit.Hex(0x2b4a55) * .42f, d => Sky(960 + 1500 * d.X / Math.Max(.05f, d.Z), HY - 1500 * d.Y / Math.Max(.05f, d.Z), false));
    m.Each((x, y, c) => Foam(x, y, c + Glitter(x, y)));
    // The sand, and what grows on it.
    var light = Vector3.Normalize(V(real.X, .105f, real.Z)); cam.Sun = light; cam.SunSize = .012f; cam.Bias = .035f;
    const int NX = 900, NZ = 620; Func<int, int, Vector3> at = (i, j) => { float z = 3.6f * Kit.Exp(j / (float)NZ * 2.42f), x = (i / (float)NX - .5f) * z * 1.5f; return V(x, Sand(x, z) - EYE, z); }; Kit.Ground(cam.Things, 1, NX, NZ, at, (i, j) => new Vector4(0, 0, 0, 1));
    Plant(-6.2f, 17.5f, V(1.6f, 7.7f, -.6f), V(-.9f, 0, 0), .17f, 3.7f, 30); Plant(-8.9f, 21.0f, V(-1.0f, 9.9f, .4f), V(.7f, 0, 0), .18f, 3.9f, 32); Plant(-9.0f, 15.8f, V(-.7f, 5.4f, .3f), V(.45f, 0, 0), .16f, 3.3f, 27); Plant(-12.6f, 25, V(1.0f, 7.4f, 0), V(-.6f, 0, 0), .17f, 3.6f, 28);
    Plant(7.3f, 18.2f, V(-2.0f, 8.3f, -.4f), V(1.0f, 0, 0), .175f, 3.8f, 31); Plant(9.7f, 20.5f, V(1.0f, 6.0f, .5f), V(-.5f, 0, 0), .165f, 3.5f, 28); Plant(12.3f, 25, V(-.6f, 9.9f, 0), V(.8f, 0, 0), .18f, 3.8f, 30);
    var tufts = new Kit.Mesh[7]; for (int i = 0; i < 7; i++) tufts[i] = Palms.Tuft(130); var bushes = new Kit.Mesh[6]; for (int i = 0; i < 6; i++) bushes[i] = Palms.Bush(1500);
    for (int k = 0; k < 9000; k++) { float x = Kit.R(-19, 19), z = Kit.R(7, 33); float side = Math.Abs(x + 1.0f), in1 = Shore(x) - z; float want = Kit.Ease(5.6f, 11, side + 2.4f * Kit.Fbm(x * .35f, z * .35f, 3)) * Kit.Ease(1.2f, 4, in1); if (Kit.R(0, 1) > want * .55f) continue; bool bush = Kit.R(0, 1) < .20f * Kit.Ease(8, 12, side); var p = V(x, Sand(x, z) - EYE - (bush ? .12f : .03f), z); float size = bush ? Kit.R(.8, 2.1) : Kit.R(.28, .68); var it = new Kit.Inst((bush ? bushes : tufts)[(int)Kit.R(0, bush ? 5.99 : 6.99)], p, size, Kit.R(0, 6.28)); if (bush) it.Y *= .72f; it.Tint = V(1, 1, 1) * Kit.R(.75, 1.25); cam.Things.Add(it); }
    cam.Shades.Add(new Kit.Shade(V(0, -.5f, 17), 21, 4096)); var sun = Kit.Hex(0xffb468) * 7.5f; var sky = Kit.Hex(0xb9a6bd) * .62f;
    cam.Paint = delegate(ref Kit.Surf s) {
      if (s.Mat != 1) { var r = Palms.Paint(ref s, light, sun, sky); float a = 1 - Kit.Exp(-s.D / 420); return Kit.Mix(r, Kit.Hex(0xe8b090) * .8f, a); }
      float x = s.P.X, z = s.P.Z, in2 = Shore(x) - z, near = Kit.Ease(26, 7, s.D); var n = s.N + V(Kit.Fbm(x * 7, z * 11, 4), 0, Kit.Fbm(x * 7 + 30, z * 11, 4)) * (.08f + .10f * near) + V(Kit.N2(x * 60, z * 60), 0, Kit.N2(x * 60 + 9, z * 60)) * (.08f * near); n = Vector3.Normalize(n);
      float wash = 2.2f + .8f * Kit.N2(x * .35f, 5) + .35f * Kit.N2(x * 1.3f, 9), wet = Kit.Ease(wash, wash - 1.5f, in2), damp = Kit.Ease(wash + 1.6f, wash - .4f, in2); var grain = Kit.Fbm(x * 30, z * 30, 3); var c = Kit.Mix(V(.47f, .395f, .325f), V(.38f, .31f, .25f), Kit.Sat(.5f + Kit.Fbm(x * 1.1f, z * 1.1f, 4))) * (1 + .22f * grain); if (Kit.Hash((int)(x * 45 + 9000), (int)(z * 45), 3) > .988f) c *= 1.25f + .5f * grain; c = Kit.Mix(c, c * .50f, Math.Max(wet, damp * .7f));
      float d = Math.Max(0, Vector3.Dot(n, light)); var o = c * (sun * (d * s.Lit * .85f) + sky * (.72f + .28f * n.Y));
      if (wet > 0) { var nn = Vector3.Normalize(Vector3.Lerp(V(0, 1, 0), n, .22f)); var ray = -s.V; var g = ray - nn * (2 * Vector3.Dot(ray, nn)); g.Y = Math.Abs(g.Y) + .004f; float f = .03f + .97f * Kit.Pow(1 - Math.Max(0, Vector3.Dot(s.V, nn)), 5); o = Kit.Mix(o, Sky(960 + 1500 * g.X / g.Z, HY - 1500 * g.Y / g.Z, false), Kit.Sat(f * .95f) * wet * .72f); }
      float edge = Kit.Exp(-Kit.Pow((in2 - wash) / .05f, 2)) * Kit.Ease(-.1f, .3f, Kit.N2(x * 2.2f, z * 2)); return o + sky * (edge * .25f); };
    Kit.Over(m, cam.Draw()); Kit.Bloom(m, .13f); Kit.Save(m, to, "palm_beach", .40f, 1.08f, 2f);
  }
  static void Plant(float x, float z, Vector3 top, Vector3 sweep, float thick, float reach, int fronds) { foreach (var m in Palms.Palm(top, sweep, thick, reach, fronds)) cam.Things.Add(new Kit.Inst(m, V(x, Sand(x, z) - EYE - .06f, z), 1, 0)); }
  static float Head(float x, int k) { float e = k == 0 ? 30 * Kit.Ease(1010, 1260, x) * Kit.Ease(1720, 1480, x) : 46 * Kit.Ease(1330, 1700, x); return e * (.75f + .9f * Kit.Fbm(x / 210 + k * 9, 4, 5)); }
  static Vector3 Sky(float x, float y, bool disc) {
    float e = Math.Max(0, HY - y) / 1500, dx = (x - SX) / 1500, q = Kit.Sqrt(dx * dx + (y - SY) * (y - SY) / 2250000f); float warm = Kit.Exp(-dx * dx * 3.2f);
    var c = Kit.Ramp(e, new[] { 0f, .05f, .13f, .25f, .42f, .7f }, new[] { Kit.Mix(Kit.Hex(0xe59a7c), Kit.Hex(0xffc27a), warm), Kit.Mix(Kit.Hex(0xe6a08a), Kit.Hex(0xffc78c), warm), Kit.Mix(Kit.Hex(0xcf9ca0), Kit.Hex(0xf3bd98), warm), Kit.Mix(Kit.Hex(0xa292b4), Kit.Hex(0xc9a9b0), warm), Kit.Hex(0x7f8cbc), Kit.Hex(0x5672b0) });
    var ray = Vector3.Normalize(V((x - 960) / 1500, e, 1)); var s = Nature.Sheet(ray, new Vector2(-.2f, -1f), .50f, 2.6f, 47.3f, 7); float k = Kit.Ease(.03f, .46f, s.X) * Kit.Ease(0, .05f, e); float lit = Kit.Ease(-.06f, .20f, s.Y + .07f - .12f * k); var hi = Kit.Mix(Kit.Hex(0xe9a08e), Kit.Hex(0xffcf98), Kit.Sat(warm * 1.1f - e * .5f)) * 1.10f; var lo = Kit.Mix(Kit.Hex(0x8a7499), Kit.Hex(0xb58a90), warm * .7f); c = Kit.Mix(c, Kit.Mix(lo, hi, lit), k * .82f);
    // A low bank far out, thin bars lit along the top.
    float bar = Kit.Fbm(x / 420 + 7, y / 30, 5) * Kit.Exp(-Kit.Pow((e - .062f) / .035f, 2)); c = Kit.Mix(c, Kit.Mix(lo, hi, .25f), Kit.Ease(.06f, .34f, bar) * .6f);
    c += Kit.Hex(0xffb35a) * (.85f * Kit.Exp(-q * 11)) + Kit.Hex(0xffd9a0) * (1.1f * Kit.Exp(-q * 42)); float r = q * 1500; if (disc || r < SR + 1) { float a = Kit.Ease(SR + 1.2f, SR - 1.2f, r); c = Kit.Mix(c, Kit.Hex(0xffe2a8) * (disc ? 7f : 3.5f), a); } return c;
  }
  /// The sun broken up on the wave tops, from the horizon to the shore.
  static Vector3 Glitter(float x, float y) {
    float down = y - HY; if (down < .5f) return Vector3.Zero; float z = EYE * 1500 / down, wx = (x - SX) / 1500 * z, wide = 24 + down * .16f, dx = (x - SX) / wide; float across = Kit.Exp(-dx * dx); if (across < .01f) return Vector3.Zero;
    float row = down < 24 ? down * .55f : 13.2f + 26 * Kit.Pow((down - 24) / 150, .62f); float n = .62f * Kit.N2((x - SX) / (7 + down * .16f) + row * .7f, row) + .38f * Kit.N2((x - SX) / (3 + down * .05f), row * 2.3f + 40); float far = Kit.Exp(-down / 26); return Kit.Hex(0xffd08a) * (across * (.55f * far + 2.6f * Kit.Ease(.10f - .25f * across * (.4f + far), .50f, n)));
  }
  /// The last small waves: a line of broken water at the edge, and lace left on the shallows.
  static Vector3 Foam(float x, float y, Vector3 c) {
    if (y < HY + 20) return c; float z = EYE * 1500 / (y - HY), wx = (x - 960) / 1500 * z, out1 = z - Shore(wx); if (out1 < -.8f || out1 > 11) return c; float a = 0;
    float shallow = Kit.Ease(9, 0, out1); c = Kit.Mix(c, c * V(.92f, 1.02f, 1.0f) + Kit.Hex(0x7fa39a) * .05f, shallow);
    for (int k = 0; k < 3; k++) { float line = (k == 0 ? .25f : k == 1 ? 2.9f : 6.6f) + .5f * Kit.N2(wx * .22f + k * 9, 2) + .16f * Kit.N2(wx * 1.4f, k * 5), t = out1 - line, here = Kit.Ease(-.35f, .15f, Kit.N2(wx * .13f + k * 13, k * 3.3f) + (k == 0 ? .5f : .05f)); float lace = Kit.Ease(-.1f, .22f, .32f - Math.Abs(Kit.N2(wx * 3.2f + Kit.N2(wx, z) * 1.5f, z * 5.5f)) * 1.3f); float body = t < 0 ? Kit.Exp(t * 9) : Kit.Exp(-t * 1.9f) * lace; a = Math.Max(a, here * body * (k == 0 ? .85f : .55f) * Kit.Ease(34, 21, z)); if (k > 0) c *= 1 - .30f * here * Kit.Ease(34, 21, z) * Kit.Exp(-Kit.Pow((t - .28f) / .30f, 2)) * Kit.Ease(0, .1f, t); }
    return Kit.Mix(c, Kit.Hex(0xf4d9cc) * .95f, Kit.Sat(a));
  }
}
