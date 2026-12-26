using System;
using System.Collections.Generic;
using System.Numerics;

/// Wooded ridges one behind the other, with the night's fog still lying between them.
public static class MistyPines {
  static float R(double a, double b) { return Kit.R(a, b); }
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  const float HY = 545, SX = 1210, SY = 389, SR = 38;
  struct Ridge { public float Z, Wide, High, Seed, Size, Tilt; }
  static readonly Ridge[] ridges = { // how far, how broad, how high over the valley, and which way it falls
    new Ridge { Z = 150, Wide = 62, High = 158, Seed = 3.1f, Size = 140, Tilt = -.17f }, new Ridge { Z = 470, Wide = 120, High = 128, Seed = 11.7f, Size = 330, Tilt = .16f }, new Ridge { Z = 1050, Wide = 230, High = 158, Seed = 20.4f, Size = 620, Tilt = -.10f }, new Ridge { Z = 2400, Wide = 480, High = 210, Seed = 31.9f, Size = 1300, Tilt = .05f }, new Ridge { Z = 5600, Wide = 1100, High = 420, Seed = 44.2f, Size = 2600, Tilt = .03f }, new Ridge { Z = 11500, Wide = 2200, High = 830, Seed = 52.6f, Size = 5200, Tilt = -.02f } };
  static float Land(float x, float z) { float h = -178; foreach (var r in ridges) { float w = (z - r.Z - r.Wide * .8f * Kit.N2(x / r.Size + r.Seed, 7)) / r.Wide; if (Math.Abs(w) > 3) continue; float line = .80f + .62f * Kit.Fbm(x / r.Size + r.Seed * 2, r.Seed, 5) + r.Tilt * x / (r.Z * .6f); h = Math.Max(h, -178 + r.High * line * Kit.Exp(-w * w * .8f) * (1 + .22f * Kit.Fbm(x / (r.Size * .3f), z / (r.Size * .3f) + r.Seed, 4))); } return h; }
  public static void Draw(string to) {
    Kit.Rnd = new Random(17); var cam = new Kit.Stage { Eye = Vector3.Zero, Lens = 1500, Horizon = HY, Near = 5 }; var m = Kit.Img.From(2, (x, y) => Sky(x, Math.Min(y, HY + 60), true)); var sun = cam.Ray(SX, SY);
    const int NX = 800, NZ = 1700; Kit.Ground(cam.Things, 1, NX, NZ, (i, j) => { float z = 60 * Kit.Exp(j / (float)NZ * 5.6f), x = (i / (float)NX - .5f) * z * 1.5f; return V(x, Land(x, z), z); }, (i, j) => new Vector4(0, 0, 0, 1));
    var fine = new Kit.Mesh[10][]; var some = new Kit.Mesh[12][]; var few = new Kit.Mesh[12][]; for (int i = 0; i < 12; i++) { if (i < 10) fine[i] = Trees.Spruce(1, 0, R(.85, 1.2)); some[i] = Trees.Spruce(.42f, 0, R(.85, 1.25)); few[i] = Trees.Spruce(.10f, 0, R(1, 1.35)); } int stood = 0; var taken = new HashSet<long>();
    int[] tries = { 2600, 9000, 26000, 42000 }; for (int l = 0; l < 4; l++) { var r = ridges[l]; float room = l == 0 ? 4.2f : l == 1 ? 4.2f : l == 2 ? 5.5f : 9; for (int k = 0; k < tries[l]; k++) {
        float z = r.Z + r.Wide * R(-1.75, .55), x = R(-.70, .70) * z; if (z < 62) continue; float h = Land(x, z); if (h < (l == 0 ? -160 : -178 + ridges[l].High * .55f)) continue; if (Kit.Fbm(x / (r.Size * .22f) + 40, z / (r.Size * .22f), 3) < -.22f + .10f * R(-1, 1)) continue; long key = (long)Math.Floor(x / room) * 1000003 + (long)Math.Floor(z / room) + l * 77777777L; if (!taken.Add(key)) continue;
        float tall = R(15, 27) * (R(0, 1) < .2f ? .55f : 1) * (.8f + .5f * Kit.Fbm(x / 60 + 9, z / 60, 2)) * (l == 3 ? 1.25f : 1); var kind = l == 0 ? fine : l == 1 ? some : few; Trees.Stand(cam.Things, kind[(int)R(0, kind.Length - .01)], V(x, h - .5f, z), tall, R(.85, 1.15) * (l == 3 ? 1.25f : 1), new Vector3(R(.75, 1.25))); stood++; } }
    Console.WriteLine("  {0} trees", stood); var warm = Kit.Hex(0xffd6a4) * 1.5f; var dome = Kit.Hex(0x9fb4d2) * .75f;
    cam.Paint = delegate(ref Kit.Surf s) {
      Vector3 c; var n = s.N; float open = s.X; if (s.Mat == 1) { float g = Kit.Fbm(s.P.X / 14, s.P.Z / 22, 5); c = Kit.Mix(V(.022f, .034f, .026f), V(.050f, .062f, .040f), Kit.Sat(.5f + g)); if (s.D > 1700) { float t = Kit.Fbm(s.P.X / 60, s.P.Z / 90, 5) + .7f * Kit.N3(s.P.X / 26, s.P.Y / 30, s.P.Z / 60); c *= .8f + .9f * t; } open = .8f; } else c = s.C * s.Tint;
      var ray = -s.V; float at = Kit.Pow(Math.Max(0, Vector3.Dot(ray, sun)), 14), side = Math.Max(0, Vector3.Dot(n, sun)); var r = c * (dome * (open * (.55f + .45f * n.Y)) + warm * (open * (side * .5f + .30f * at)));
      // Fog, thick low down and thinner with height, followed from the eye to here.
      const float H = 27; float y0 = 178, y1 = s.P.Y + 178, dy = y0 - y1; float sumUp = Math.Abs(dy) < .5f ? Kit.Exp(-y1 / H) : H * (Kit.Exp(-y1 / H) - Kit.Exp(-y0 / H)) / dy; float drift = Kit.Fbm(s.P.X / (s.D * .16f) + 3, s.P.Y / (s.D * .060f) + s.D * .002f, 5); float dim = s.D * (sumUp * .027f * Math.Max(.12f, 1 + 1.4f * drift) + .000165f); float a = 1 - Kit.Exp(-dim);
      var seen = cam.Seen(s.P); var far = Sky(seen.X, HY - 30, false); var cool = Kit.Hex(0xa9bad2) * .80f; var fog = Kit.Mix(cool, far, Kit.Sat(.18f + .75f * Kit.Ease(200, 7000, s.D) + .55f * at)); return Kit.Mix(r, fog, a); };
    Kit.Over(m, cam.Draw()); Kit.Bloom(m, .14f); Kit.Save(m, to, "misty_pines", .52f, 1.0f, 2f);
  }
  static Vector3 Sky(float x, float y, bool disc) {
    float e = Math.Max(0, HY - y) / 1500, dx = (x - SX) / 1500, dy = (y - SY) / 1500, q = Kit.Sqrt(dx * dx + dy * dy), warm = Kit.Exp(-dx * dx * 3.4f);
    var c = Kit.Ramp(e, new[] { 0f, .05f, .12f, .22f, .36f }, new[] { Kit.Mix(Kit.Hex(0xd3b3a8), Kit.Hex(0xffd2a0), warm), Kit.Mix(Kit.Hex(0xcbb0b0), Kit.Hex(0xfdd6ac), warm), Kit.Mix(Kit.Hex(0xb0aabb), Kit.Hex(0xead0b8), warm), Kit.Mix(Kit.Hex(0x8b9cbd), Kit.Hex(0xb4b4c0), warm), Kit.Hex(0x6883ae) }); c += Kit.Hex(0xffc98a) * (.45f * Kit.Exp(-q * 9) + .5f * Kit.Exp(-q * 30));
    var ray = Vector3.Normalize(V((x - 960) / 1500, e, 1)); var s = Nature.Sheet(ray, new Vector2(.2f, -1f), .55f, 2.3f, 83.1f, 7); float k = Kit.Ease(-.02f, .45f, s.X) * Kit.Ease(0, .07f, e); var hi = Kit.Mix(Kit.Hex(0xddc3c0), Kit.Hex(0xffe4c2), Kit.Sat(warm)); var lo = Kit.Mix(Kit.Hex(0x8d97b2), Kit.Hex(0xc4aeb0), warm * .8f); c = Kit.Mix(c, Kit.Mix(lo, hi, Kit.Ease(-.06f, .2f, s.Y + .07f)), k * .75f);
    if (disc) c = Kit.Mix(c, Kit.Hex(0xffeccc) * 3.2f, Kit.Ease(SR + 2, SR - 2, q * 1500) * .95f); return c;
  }
}
