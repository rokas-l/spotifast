using System;
using System.Collections.Generic;
using System.Numerics;

/// A mountain lake just after sunset, from under a cherry tree on the shore.
public static class SakuraDusk {
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  const float HY = 749.2f; static Kit.Stage cam;
  public static void Draw(string to) {
    Kit.Rnd = new Random(5); var glow = Vector3.Normalize(V(.30f, .07f, 1)); cam = new Kit.Stage { Eye = Vector3.Zero, Lens = 1500, Horizon = HY };
    var m = Kit.Img.From(2, (x, y) => Sky(cam.Ray(x, Math.Min(y, HY))));
    // The far shore, a range 6 to 16 km off.
    var land = Terrain.Carve(768, 14, (u, v) => Kit.Ease(.02f, .30f, v) * (.55f + .75f * Kit.Ease(-.25f, .4f, Kit.Fbm(u * 3.1f + 2, v * 3.1f, 3))) * (.55f + .8f * Kit.Ease(.62f, .15f, Math.Abs(u - .27f) * 1.6f)), (u, v) => .62f + .5f * Kit.Fbm(u * 6, v * 6 + 5, 3), 7.5f, 2.6f);
    var hills = new Kit.Stage { Eye = Vector3.Zero, Lens = 1500, Horizon = HY, Near = 100, Sun = glow };
    Func<int, int, Vector3> at = (i, j) => { float u = i / 760f, v = j / 700f; float h = land.At(u, v) * 1000; h += 60 * Kit.Ridge(u * 40, v * 40, 4) * Kit.Ease(20, 300, h); return V((u - .5f) * 14000 * (1 + v * .5f), h * 1.12f - 3 + (h < 1 ? -6 : 0), 5200 + v * 10500); };
    Kit.Ground(hills.Things, 1, 760, 700, at, (i, j) => new Vector4(land.At(i / 760f, j / 700f) * 1000, 0, 0, 1));
    Kit.Ground(hills.Things, 2, 760, 500, (i, j) => { var p = at(760 - i, j); return V(-p.X * 2.1f + 900, p.Y * 1.95f, p.Z * 1.1f + 14000); }, (i, j) => new Vector4(land.At(1 - i / 760f, j / 700f) * 1000, 0, 0, 1));
    hills.Paint = delegate(ref Kit.Surf s) {
      float h = s.C.X; var n = Vector3.Normalize(s.N + V(Kit.N3(s.P.X / 60, s.P.Y / 60, s.P.Z / 60), 0, Kit.N3(s.P.X / 60 + 9, s.P.Y / 60, s.P.Z / 60)) * .35f); float wood = Kit.Fbm(s.P.X / 210, s.P.Z / 210, 4);
      var c = Kit.Mix(Kit.Hex(0x232f38), Kit.Hex(0x43464f), Kit.Ease(500, 900, h + wood * 500 - n.Y * 200)); c = Kit.Mix(c, Kit.Hex(0xb9bccb), Kit.Ease(1080, 1420, h + wood * 700 + (n.Y - .75f) * 700) * Kit.Ease(.55f, .8f, n.Y));
      var l = Kit.Hex(0x7a80b4) * (.35f + .5f * n.Y) + Kit.Hex(0xff9a80) * (.9f * Math.Max(0, .25f + Vector3.Dot(n, V(.75f, .35f, .35f)))); var lit = c * l;
      var ray = -s.V; var air = Kit.Mix(Sky(V(ray.X, .012f, ray.Z)), Kit.Hex(0x5f6cab) * .74f, .80f); float a = 1 - Kit.Exp(-s.D / 12500 * (.55f + .85f * Kit.Exp(-Math.Max(0, s.P.Y) / 330))); return Kit.Mix(lit, air, a);
    };
    int keep = Kit.Passes; Kit.Passes = Math.Max(4, keep / 3); Kit.Over(m, hills.Draw()); Kit.Passes = keep;
    // Low mist along the far shore, then the lake.
    m.Each((x, y, c) => { float b = Kit.Exp(-Kit.Pow((y - 742) / 11, 2)) * Kit.Ease(-.30f, .35f, Kit.Fbm(x / 210, y / 26, 4)); return y > HY + 1 ? c : Kit.Mix(c, Kit.Hex(0xa98fb0) * .66f, .5f * b); });
    Nature.Water(m, cam, HY + .5f, 1.9f, 20, (x, z, far) => { float calm = .30f + .85f * Kit.Ease(-.18f, .32f, Kit.Fbm(x / 26, z / 60, 3)); var w = Nature.Waves(x, z, far, 1.9f, 1500, 2.1f, .0125f, 6, 1.7f); return w * calm; }, Kit.Hex(0x16203a) * .7f, Sky);
    // The tree stands out of sight to the right, and its boughs reach over the water.
    var light = Vector3.Normalize(V(-.42f, .62f, -.55f)); var sun = Kit.Hex(0xb9acdc) * .82f; var tree = new Blossom.Tree { Flower = .036f, Drop = .35f, Spur = .35f, Full = .9f, To = V(-.25f, .1f, -1) };
    tree.Limb(V(1.62f, .30f, 2.30f), V(-1, .52f, -.10f), .030f, 1.45f, 4, V(-.05f, -.85f, 0));
    tree.Limb(V(1.66f, .72f, 2.42f), V(-1, .30f, 0), .026f, 1.50f, 4, V(0, -.42f, 0));
    tree.Limb(V(1.60f, -.02f, 2.24f), V(-1, .42f, -.10f), .017f, .92f, 4, V(0, -.95f, 0));
    tree.Limb(V(1.35f, 1.30f, 2.36f), V(-.75f, -.55f, 0), .013f, .85f, 4, V(0, -.25f, 0));
    var near = new Kit.Stage { Eye = Vector3.Zero, Lens = 1500, Horizon = HY, Sun = light, SunSize = .10f, Bias = .0015f, Focus = 2.0f, Blur = .004f }; near.Shades.Add(new Kit.Shade(V(.8f, .5f, 2.1f), 1.3f, 4096)); near.Things = tree.Done(light, .06f);
    near.Paint = delegate(ref Kit.Surf s) {
      var c = Blossom.Paint(ref s, light, sun, Kit.Hex(0x9a96cc) * .50f, Kit.Hex(0xd0a0b0) * .30f); float back = Math.Max(0, -Vector3.Dot(s.N, glow)); var b = s.Mat == Blossom.BARK ? V(.01f, .008f, .007f) : s.C * s.Tint * V(1, .78f, .82f); // the afterglow shining through
      return c + b * Kit.Hex(0xffbfa6) * (.72f * back * s.X + .5f * Kit.Pow(1 - Math.Abs(Vector3.Dot(s.N, s.V)), 4)); };
    Kit.Over(m, near.Draw()); Kit.Bloom(m, .10f); Kit.Save(m, to, "sakura_dusk", .50f, .93f, 2.4f);
  }
  static Vector3 Sky(Vector3 d) {
    float e = Math.Max(0, d.Y) / Kit.Sqrt(d.X * d.X + d.Z * d.Z), az = (float)Math.Atan2(d.X, d.Z) - .29f; float warm = Kit.Exp(-az * az * 2.6f);
    var c = Kit.Ramp(e, new[] { 0f, .05f, .13f, .25f, .42f, .8f }, new[] { Kit.Mix(Kit.Hex(0xb77c92), Kit.Hex(0xffb27a), warm), Kit.Mix(Kit.Hex(0xb27a9a), Kit.Hex(0xf3a083), warm), Kit.Mix(Kit.Hex(0x8b6f9f), Kit.Hex(0xc98a98), warm), Kit.Mix(Kit.Hex(0x626096), Kit.Hex(0x8672a0), warm), Kit.Hex(0x4a5189), Kit.Hex(0x2e3a6c) });
    c += Kit.Hex(0xffc080) * (.45f * Kit.Exp(-az * az * 9 - e * 17));
    var s = Nature.Sheet(d, new Vector2(.5f, -1f), .52f, 2.3f, 12.4f, 7); float k = Kit.Ease(.02f, .42f, s.X) * Kit.Ease(.0f, .06f, e); var lit = Kit.Mix(Kit.Hex(0xc27a98), Kit.Hex(0xffae86), Kit.Sat(warm * 1.1f - e * .7f)); var dark = Kit.Mix(Kit.Hex(0x544f86), Kit.Hex(0x94688c), warm * .6f);
    c = Kit.Mix(c, Kit.Mix(dark, lit, Kit.Ease(-.05f, .20f, s.Y + .08f - .14f * k)) * 1.02f, k * .85f); return c;
  }
}
