// Trees grown one by one, so that no two in a wood are alike.
using System;
using System.Collections.Generic;
using System.Numerics;

public static class Trees {
  public const int NEEDLES = 20, TRUNK = 21, SNOW = 22, LEAVES = 23;
  static float R(double a, double b) { return Kit.R(a, b); }
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  /// A spruce 1 tall. `fine` 1 is for one that fills the picture, .2 for a far one. `snow` 0..1 lies on its boughs.
  public static Kit.Mesh[] Spruce(float fine, float snow, float slim) {
    var m = new Kit.Mesh(NEEDLES); var white = new Kit.Mesh(SNOW); var wood = new Kit.Mesh(TRUNK); var path = new List<Vector3>(); var rad = new List<float>(); float lx = R(-.02, .02), lz = R(-.02, .02), th = R(.010, .014);
    for (int i = 0; i <= 14; i++) { float t = i / 14f; path.Add(V(lx * t * t, t * .985f, lz * t * t)); rad.Add(th * (1 - t) + .0006f); } wood.Tube(path, rad, fine > .5f ? 9 : 4, (t, a) => new Vector4(.055f, .040f, .032f, 1), .2f);
    int rows = (int)Kit.Mix(26, 62, fine); float bare = R(.03, .12), bend = R(0, 6.28); float bulge = R(.72, .95), full = R(.155, .20) * slim; var gap = R(0, 100);
    for (int r = 0; r < rows; r++) {
      float t = (r + R(0, .8)) / rows; float y = bare + (1 - bare) * Kit.Pow(t, .92f) * .985f; float left = 1 - y; float len0 = full * Kit.Pow(left, bulge) * (1 + .28f * Kit.N2(gap, y * 9)) * Kit.Ease(-.05f, .12f, y - bare + .03f) + .006f; int n = (int)R(4.5, 7.5); if (fine < .4f) n = 5;
      for (int b = 0; b < n; b++) {
        if (R(0, 1) < .07f) continue; float a = b * 6.2832f / n + r * 2.4f + R(-.4, .4); float len = len0 * R(.62, 1.18) * (1 + .13f * Kit.Cos(a - bend)); var o = V(Kit.Cos(a), 0, Kit.Sin(a)); var si = V(-o.Z, 0, o.X); float rise = Kit.Mix(-.38f, .75f, Kit.Pow(y, 1.6f)) + R(-.15, .15), sag = Kit.Mix(.55f, .10f, y);
        var root = V(lx * y * y, y, lz * y * y); Func<float, Vector3> on = s => root + o * (len * s) + V(0, len * (rise * s - sag * s * s + .30f * sag * s * s * s * 1.6f), 0);
        int tw = Math.Max(3, (int)(len / full * Kit.Mix(6, 19, fine)) + 2); float tint = R(.75, 1.2);
        for (int k = 0; k <= tw; k++) {
          float s = (k + R(0, .6)) / (tw + .6f); s = .06f + .94f * s; var p = on(s); var dir = Vector3.Normalize(on(Math.Min(1, s + .08f)) - on(s - .06f)); int sides = k == tw ? 1 : 2;
          for (int q = 0; q < sides; q++) {
            float side = sides == 1 ? 0 : q * 2 - 1; float tl = len * Kit.Mix(.46f, .20f, s) * R(.7, 1.3) + .004f; float w = Kit.Mix(.0052f, .0026f, fine) * R(.8, 1.4) * (1 + .6f * left); var d = Vector3.Normalize(dir * R(.55, .95) + si * (side * R(.6, 1)) + V(0, R(-.42, -.05), 0)); var ac = Vector3.Normalize(Vector3.Cross(d, V(0, 1, 0))) * w; var tip = p + d * tl + V(0, -tl * .22f, 0); var mid = p + d * (tl * .45f) + V(0, tl * .02f, 0);
            float deep = Kit.Ease(.05f, .9f, s); float ao = Kit.Mix(.16f, 1, deep) * Kit.Mix(.62f, 1, y); var nn = Vector3.Normalize(o * .75f + V(0, .62f, 0) + d * .35f); var c = Kit.Mix(V(.020f, .036f, .024f), V(.050f, .076f, .040f), deep * R(.5, 1)) * tint;
            int i0 = m.Add(p, nn, c * .7f, ao * .7f); m.Add(mid - ac, nn, c, ao); m.Add(mid + ac, nn, c, ao); m.Add(tip, nn, c * 1.35f, ao); m.Tri(i0, i0 + 1, i0 + 2); m.Tri(i0 + 1, i0 + 3, i0 + 2);
            if (fine > .5f) { var dn = V(0, -w * 3.2f, 0); int j0 = m.Add(p, nn, c * .55f, ao * .6f); m.Add(mid + dn, nn, c * .7f, ao * .7f); m.Add(tip, nn, c, ao * .9f); m.Tri(j0, j0 + 1, j0 + 2); }
            if (snow > 0 && Kit.N2(p.X * 26 + gap, p.Y * 40 + p.Z * 26) * .8f + deep * .55f + .15f < snow) { var up = V(0, w * .9f, 0); var sn = Vector3.Normalize(V(0, 1, 0) + o * .35f + ac * (60 * side)); int s0 = white.Add(p + up, sn, V(.86f, .88f, .92f), ao); white.Add(mid - ac * 1.25f + up * .6f, sn, V(.86f, .88f, .92f), ao); white.Add(mid + ac * 1.25f + up * .6f, sn, V(.86f, .88f, .92f), ao); white.Add(tip + up * .3f, sn, V(.86f, .88f, .92f), ao); white.Tri(s0, s0 + 1, s0 + 2); white.Tri(s0 + 1, s0 + 3, s0 + 2); }
          }
        }
      }
    }
    var all = new List<Kit.Mesh> { m.Done(), wood.Done() }; if (white.LP.Count > 0) all.Add(white.Done()); return all.ToArray();
  }
  public static void Stand(List<Kit.Inst> into, Kit.Mesh[] tree, Vector3 at, float tall, float wide, Vector3 tint) { float yaw = R(0, 6.283); foreach (var m in tree) { var i = new Kit.Inst(m, at, tall, yaw); i.X *= wide; i.Z *= wide; i.Tint = tint; into.Add(i); } }
}
