using System;
using System.Collections.Generic;
using System.Numerics;

/// First sun on a snow peak, over a spruce valley still in shade.
public static class SnowyMountains {
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  static readonly Vector3 light = Vector3.Normalize(V(-.80f, .36f, -.42f));
  static float Valley(float x, float z) { float a = Math.Abs(x + 14 * Kit.Sin(z / 90) + 20) / (55 + z * .17f); float side = a * a / (1 + a * .55f); return -46 - z * .010f + 26 * side + 13 * Kit.Fbm(x / 160, z / 160, 4) + 2.2f * Kit.Fbm(x / 22, z / 22, 3); }
  public static void Draw(string to) {
    Kit.Rnd = new Random(23); var cam = new Kit.Stage { Eye = Vector3.Zero, Lens = 2050, Horizon = 800, Sun = light, SunSize = .006f, Near = 8, Bias = .8f }; var m = Kit.Img.From(1, (x, y) => Sky(cam.Ray(x, y)));
    var land = Terrain.Carve(1536, 13, (u, v) => {
      float w = Kit.Fbm(u * 3.3f + 4, v * 3.3f, 4); float d1 = Kit.Sqrt((u - .53f) * (u - .53f) * 1.5f + (v - .46f) * (v - .46f)), d2 = Kit.Sqrt((u - .80f) * (u - .80f) + (v - .55f) * (v - .55f)), d3 = Kit.Sqrt((u - .20f) * (u - .20f) + (v - .66f) * (v - .66f));
      return .08f + 1.75f * Kit.Exp(-d1 * d1 * 22) + .95f * Kit.Exp(-d2 * d2 * 26) + .85f * Kit.Exp(-d3 * d3 * 26) + .5f * w * Kit.Ease(.05f, .3f, v); }, (u, v) => 1.02f + .85f * Kit.Fbm(u * 9 + 1, v * 9, 4), 3.4f, 1.9f);
    float top = 0; foreach (float h in land.H) top = Math.Max(top, h); float tall = 3150 / top;
    Func<float, float, float> rise = (u, v) => { float h = land.At(u, v) * tall; float amt = Kit.Ease(150, 900, h); return h + amt * (95 * (Kit.Ridge(u * 48, v * 48, 5) - .35f) + 16 * Kit.Fbm(u * 420, v * 420, 3)); };
    const int NX = 1700, NZ = 1500; Kit.Ground(cam.Things, 1, NX, NZ, (i, j) => { float u = i / (float)NX, v = j / (float)NZ * .85f; return V((u - .5f) * 13000 + 250, rise(u, v) - 330, 3900 + v * 13000); }, (i, j) => new Vector4(land.At(i / (float)NX, j / (float)NZ * .85f) * tall, 0, 0, 1));
    // The valley: ground that gets coarser with distance, and its trees.
    const int GX = 700, GZ = 900; Kit.Ground(cam.Things, 2, GX, GZ, (i, j) => { float z = 26 * Kit.Exp(j / (float)GZ * 5.15f), x = (i / (float)GX - .5f) * z * 1.25f; return V(x, Valley(x, z) - 120 * Kit.Ease(3000, 4400, z), z); }, (i, j) => new Vector4(0, 0, 0, 1));
    var fine = new Kit.Mesh[10][]; for (int i = 0; i < 10; i++) fine[i] = Trees.Spruce(1, .44f, R(.85, 1.2)); var some = new Kit.Mesh[12][]; for (int i = 0; i < 12; i++) some[i] = Trees.Spruce(.45f, .34f, R(.9, 1.25)); var few = new Kit.Mesh[12][]; for (int i = 0; i < 12; i++) few[i] = Trees.Spruce(.12f, .30f, R(1, 1.4));
    int stood = 0; for (int k = 0; k < 60000; k++) {
      float z = 60 * Kit.Exp(R(0, 1) * 4.1f), x = R(-.62, .62) * z; float away = Math.Abs(x + 14 * Kit.Sin(z / 90) + 20) / (26 + z * .075f); float wood = Kit.Ease(.8f, 1.7f, away + .9f * Kit.Fbm(x / 70 + 5, z / 70, 3)); float want = wood * (.55f + .6f * Kit.Fbm(x / 120, z / 120 + 7, 3)) * Kit.Ease(0, 1, z * z * .0000022f * 26 + .010f * z / 60); if (R(0, 1) > want * .55f) continue;
      float h = R(9, 24) * (1 - .35f * R(0, 1) * R(0, 1)) * Kit.Mix(.6f, 1, wood); if (R(0, 1) < .16f) h *= .45f; var kind = z < 330 ? fine : z < 1000 ? some : few; Trees.Stand(cam.Things, kind[(int)R(0, kind.Length - .01)], V(x, Valley(x, z) - .3f - 120 * Kit.Ease(3000, 4400, z), z), h, R(.85, 1.15), new Vector3(R(.8, 1.2))); stood++;
    }
    Console.WriteLine("  {0} trees", stood);
    cam.Shades.Add(new Kit.Shade(V(0, -20, 300), 420, 4096)); cam.Shades.Add(new Kit.Shade(V(200, 800, 9000), 8200, 4096));
    var sun = Kit.Hex(0xffc9a0) * 3.0f; var dome = Kit.Hex(0x86a6e0) * .62f;
    cam.Paint = delegate(ref Kit.Surf s) {
      Vector3 c; float lit = s.Lit, open = 1; var n = s.N;
      if (s.Mat == 1) {
        float q = 1 / 38f; var b = V(Kit.Fbm3(s.P.X * q, s.P.Y * q, s.P.Z * q, 4), Kit.Fbm3(s.P.X * q + 31, s.P.Y * q, s.P.Z * q, 4) * .5f, Kit.Fbm3(s.P.X * q, s.P.Y * q + 57, s.P.Z * q, 4)); float up = n.Y; var rock = Vector3.Normalize(n + b * 1.1f); var snow = Vector3.Normalize(n + b * .22f);
        float bed = Kit.Fbm(s.P.Y / 34 + 2 * Kit.Fbm(s.P.X / 420, s.P.Z / 420, 3), s.P.X / 900, 4), rough = Kit.Fbm3(s.P.X / 95, s.P.Y / 60, s.P.Z / 95, 5); float h = s.P.Y + 330;
        float gully = Kit.Fbm3(s.P.X / 26, s.P.Y / 330, s.P.Z / 26, 6), broad = Kit.Fbm(s.P.X / 520 + 3, s.P.Z / 520, 3); float hold = up + rough * .10f + .26f * gully + .26f * broad + (h - 1300) * .00002f, white = Kit.Ease(.41f, .47f, hold); white = Math.Max(white, .62f * Kit.Ease(.02f, .16f, bed + .5f * rough) * Kit.Ease(.16f, .40f, hold)); var stone = Kit.Mix(V(.055f, .056f, .064f), V(.150f, .142f, .142f), Kit.Sat(.5f + bed * .55f + rough * .9f)); var ice = V(.83f, .86f, .91f);
        n = Vector3.Normalize(Vector3.Lerp(rock, snow, white)); c = Kit.Mix(stone, ice, white); float line = 760 + 340 * Kit.Fbm(s.P.X / 700, s.P.Z / 700, 4); float trees = Kit.Ease(line + 60, line - 90, h + 130 * Kit.Fbm(s.P.X / 60, s.P.Z / 60, 3)) * (.55f + .45f * Kit.Ease(-.35f, .1f, Kit.Fbm(s.P.X / 190, s.P.Z / 190, 4) + .1f)); float speck = Kit.Ease(-.05f, .25f, Kit.N3(s.P.X / 5, s.P.Y / 14, s.P.Z / 12) * .6f + .6f * Kit.N3(s.P.X / 40, s.P.Y / 90, s.P.Z / 60)); c = Kit.Mix(c, V(.034f, .046f, .048f) + V(.075f, .085f, .105f) * speck, trees * .9f); open = .75f + .25f * up;
      } else if (s.Mat == 2) {
        var b = V(Kit.Fbm(s.P.X / 5, s.P.Z / 5, 4), 0, Kit.Fbm(s.P.X / 5 + 31, s.P.Z / 5, 4)); n = Vector3.Normalize(n + b * .16f); c = V(.84f, .87f, .92f); open = .95f;
      } else { c = s.C * (s.Mat == Trees.SNOW ? Vector3.One : s.Tint); open = s.X; if (s.Mat == Trees.SNOW) n = Vector3.Normalize(n); }
      float d = Math.Max(0, Vector3.Dot(n, light)); if (s.Mat == Trees.NEEDLES) d = .25f + .75f * d; var r = c * (sun * (d * lit) + dome * (open * (.62f + .38f * n.Y))); if (s.Mat == 1 || s.Mat == 2) r += c * Kit.Hex(0xb8a8b8) * (.10f * open);
      float low = Kit.Exp(-Math.Max(0, s.P.Y + 60) / 420), a = 1 - Kit.Exp(-s.D * (1 / 30000f + low / 9500f)); var ray = -s.V; float toward = Kit.Pow(Math.Max(0, Vector3.Dot(ray, V(-.9f, .1f, .42f))), 3); return Kit.Mix(r, Kit.Mix(Kit.Hex(0x93acd6), Kit.Hex(0xe8c8b8), .25f + .6f * toward) * .80f, a);
    };
    Kit.Over(m, cam.Draw()); Kit.Bloom(m, .07f); Kit.Save(m, to, "snowy_mountains", .36f, 1.05f, 2f);
  }
  static float R(double a, double b) { return Kit.R(a, b); }
  static Vector3 Sky(Vector3 d) {
    float e = Math.Max(0, d.Y); float side = Kit.Ease(.35f, -.5f, d.X); var c = Kit.Ramp(e, new[] { 0f, .10f, .24f, .42f }, new[] { Kit.Mix(Kit.Hex(0xb9c0d8), Kit.Hex(0xf0cdb8), side), Kit.Mix(Kit.Hex(0x92aad2), Kit.Hex(0xd6bfc6), side), Kit.Hex(0x7592c0), Kit.Hex(0x4c6ea4) });
    var s = Nature.Sheet(d, new Vector2(-1, -.3f), .9f, 2.6f, 31.2f, 7); float k = Kit.Ease(.05f, .5f, s.X); return Kit.Mix(c, Kit.Mix(Kit.Hex(0xa9b4d2), Kit.Hex(0xffe0cc), Kit.Ease(-.1f, .2f, s.Y + .06f)), k * .7f);
  }
}
