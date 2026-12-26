using System;
using System.Collections.Generic;
using System.Numerics;

/// Open sea at sundown, from the deck of a small boat.
public static class OceanSunset {
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  const float HY = 638, EYE = 3.4f, SX = 1105, SY = 584, SR = 38, LENS = 1500; static Kit.Stage cam;
  struct Wave { public float X, Z, L, A, P; } static Wave[] sea;
  /// The height of the water and its slopes. Waves shorter than `foot` metres are left out and counted in W as roughness.
  static Vector4 Sea(float x, float z, float foot) {
    float h = 0, sx = 0, sz = 0, rough = 0; foreach (var w in sea) { float see = Kit.Sat(1.5f - foot / (w.L * .42f)); float k = 6.2832f / w.L, a = w.A * k; rough += (1 - see) * a * a * .5f; if (see <= 0) continue; float p = (x * w.X + z * w.Z) * k + w.P, s = Kit.Sin(p), c = Kit.Cos(p); float crest = .5f * (1 + s); h += see * w.A * (2 * crest * crest - .75f); float g = see * a * (1 + s) * c; sx += g * w.X; sz += g * w.Z; } // sharp tops, wide hollows
    return new Vector4(sx, h, sz, rough); }
  public static void Draw(string to) {
    Kit.Rnd = new Random(77); cam = new Kit.Stage { Eye = Vector3.Zero, Lens = LENS, Horizon = HY, Near = 1 }; sea = new Wave[64]; for (int i = 0; i < sea.Length; i++) { float t = i / 63f, l = 26 * Kit.Exp(-4.1f * t) * Kit.R(.85, 1.15), a = 1.75f + Kit.Gauss() * (.22f + .42f * t); sea[i] = new Wave { X = Kit.Cos(a), Z = Kit.Sin(a), L = l, A = .0052f * Kit.Pow(l, .98f) * Kit.R(.6, 1.35) * Kit.Ease(-.06f, .16f, t), P = Kit.R(0, 6.28) }; }
    var m = Kit.Img.From(3, (x, y) => { var c = Sky(cam.Ray(x, Math.Min(y, HY))); float dx = x - SX, dy = y - SY, r = Kit.Sqrt(dx * dx + dy * dy); return Kit.Mix(c, Kit.Hex(0xffdf9e) * Kit.Mix(6.5f, 4.2f, Kit.Ease(-SR, SR, dy)), Kit.Ease(SR + 1.2f, SR - 1.2f, r)); });
    const int NX = 1000, NZ = 1500; Kit.Ground(cam.Things, 1, NX, NZ, (i, j) => { float z = 8 * Kit.Exp(j / (float)NZ * 8.3f), x = (i / (float)NX - .5f) * z * 1.5f; return V(x, Sea(x, z, z * .014f).Y - EYE, z); }, (i, j) => new Vector4(0, 0, 0, 1));
    var sun = cam.Ray(SX, SY);
    cam.Paint = delegate(ref Kit.Surf s) {
      float x = s.P.X, z = s.P.Z, d = s.D; float foot = Math.Max(d / LENS * 1.2f, d * d / (EYE * LENS) * .8f); var q = Sea(x, z, foot); float gx = q.X, gz = q.Z, rough = q.W;
      float l = .42f, a = .055f, u = x, v = z; for (int k = 0; k < 5; k++) { float see = Kit.Sat(1.5f - foot / (l * .5f)); if (see > 0) { const float e = .08f; float c0 = Kit.N2(u / l + k * 9, v / l * 1.5f); gx += see * a * (Kit.N2(u / l + e + k * 9, v / l * 1.5f) - c0) / e; gz += see * a * 1.3f * (Kit.N2(u / l + k * 9, v / l * 1.5f + e) - c0) / e; } rough += (1 - see) * a * a * .7f; l *= .5f; a *= .84f; float nu = u * .94f + v * .34f; v = v * .94f - u * .34f; u = nu; }
      int b1 = BitConverter.ToInt32(BitConverter.GetBytes(x), 0), b2 = BitConverter.ToInt32(BitConverter.GetBytes(z), 0); float g1 = Kit.Sqrt((float)(-2 * Math.Log(1 - Kit.Hash(b1, b2, 1) * .9999)) * rough), g2 = Kit.Hash(b1, b2, 2) * 6.2832f; var n = Vector3.Normalize(V(-gx, 1, -gz)); var nr = Vector3.Normalize(V(-gx - g1 * Kit.Cos(g2), 1, -gz - g1 * Kit.Sin(g2)));
      var ray = -s.V; float cv = -Vector3.Dot(ray, nr); if (cv < .02f) { nr = Vector3.Normalize(nr - ray * (.03f - cv)); cv = .03f; } var o = ray + nr * (2 * cv); if (o.Y < .01f) o.Y = .01f + Math.Abs(o.Y) * .45f; o = Vector3.Normalize(o); float f = .02f + .98f * Kit.Pow(1 - cv, 5) * .92f;
      var body = Kit.Hex(0x12323c) * .55f; float up = Kit.Sat(q.Y * 1.5f + .15f), thin = Kit.Sat(.35f + gz * 2.2f); body += Kit.Hex(0x3a7a70) * (.30f * up * thin * Kit.Exp(-d / 60)); var c = Sky(o) * f + body * (1 - f);
      // The sun itself, spread by every wave too small to be drawn.
      var half = Vector3.Normalize(sun - ray); float hx = -half.X / half.Y - gx, hz = -half.Z / half.Y - gz; float var1 = rough + .0011f; float lobe = Kit.Exp(-(hx * hx + hz * hz) / (2 * var1)) / (6.2832f * var1) / Kit.Pow(half.Y, 4); float fs = .02f + .98f * Kit.Pow(1 - Kit.Sat(Vector3.Dot(half, s.V)), 5); c += Kit.Hex(0xffc67c) * Math.Min(12, lobe * fs * .0095f / Math.Max(.02f, n.Y * Math.Max(.03f, Vector3.Dot(n, s.V))));
      float air = 1 - Kit.Exp(-d / 5200); return Kit.Mix(c, Sky(V(ray.X, .004f, ray.Z)) * .92f, air * .8f); };
    Kit.Over(m, cam.Draw()); Kit.Bloom(m, .14f); Kit.Save(m, to, "ocean_sunset", .40f, 1.06f, 2f);
  }
  static Vector3 Sky(Vector3 d) {
    float h = Kit.Sqrt(d.X * d.X + d.Z * d.Z), e = Math.Max(0, d.Y) / h, az = (float)Math.Atan2(d.X, d.Z) - .0964f, up = e - (HY - SY) / LENS; float warm = Kit.Exp(-az * az * 3.0f), q = Kit.Sqrt(az * az + up * up);
    var c = Kit.Ramp(e, new[] { 0f, .05f, .13f, .25f, .42f, .8f }, new[] { Kit.Mix(Kit.Hex(0xc27474), Kit.Hex(0xff9c62), warm), Kit.Mix(Kit.Hex(0xc27d80), Kit.Hex(0xffab78), warm), Kit.Mix(Kit.Hex(0x9f7896), Kit.Hex(0xe5a28a), warm), Kit.Mix(Kit.Hex(0x6f6a9c), Kit.Hex(0xa98aa4), warm), Kit.Hex(0x5563a0), Kit.Hex(0x34467e) });
    c += Kit.Hex(0xff9448) * (.70f * Kit.Exp(-q * 8)) + Kit.Hex(0xffcf90) * (1.0f * Kit.Exp(-q * 34));
    var hi = Kit.Mix(Kit.Hex(0xe08a84), Kit.Hex(0xffad82), Kit.Sat(warm * 1.15f - e * .6f)) * (1.05f + .5f * Kit.Exp(-q * 5)); var lo = Kit.Mix(Kit.Hex(0x585583), Kit.Hex(0x966a7c), warm * .8f);
    var s = Nature.Sheet(d, new Vector2(.1f, -1f), .46f, 2.5f, 71.7f, 7); float k = Kit.Ease(.08f, .5f, s.X) * Kit.Ease(0, .06f, e); c = Kit.Mix(c, Kit.Mix(lo, hi, Kit.Ease(-.05f, .2f, s.Y + .09f)), k * .7f);
    var r = Nature.Flock(d, new Vector2(.1f, 1f), .62f, 14.6f, .10f); k = Kit.Ease(.02f, .42f, r.X) * Kit.Ease(.03f, .12f, e); float lit = Kit.Ease(-.16f, .30f, r.Y + .10f - .16f * k); c = Kit.Mix(c, Kit.Mix(lo, hi, lit), k * .92f);
    float bar = Kit.Fbm(az * 3.4f + 4, e * 52, 5) * Kit.Exp(-Kit.Pow((e - .050f) / .030f, 2)); c = Kit.Mix(c, Kit.Mix(lo, hi, .3f), Kit.Ease(.05f, .34f, bar) * .75f); return c;
  }
}
