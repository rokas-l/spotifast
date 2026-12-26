// Coconut palms, frond by frond, and the low growth about their feet.
using System;
using System.Collections.Generic;
using System.Numerics;

public static class Palms {
  public const int LEAF = 30, WOOD = 31, HUSK = 32;
  static float R(double a, double b) { return Kit.R(a, b); }
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  /// A palm whose foot is at the origin and whose crown ends up at `top`. `sweep` is how far its stem sags before it turns up. `reach` is a frond's length.
  public static Kit.Mesh[] Palm(Vector3 top, Vector3 sweep, float thick, float reach, int fronds) {
    var wood = new Kit.Mesh(WOOD); var leaf = new Kit.Mesh(LEAF); var path = new List<Vector3>(); var rad = new List<float>(); float tall = top.Length(); int n = 110; float a0 = R(0, 9), b0 = R(0, 9);
    for (int i = 0; i <= n; i++) { float t = i / (float)n; var p = top * t + sweep * (4 * t * (1 - t) * (1 - .45f * t)) + V(Kit.Sin(t * 5 + a0), 0, Kit.Sin(t * 4 + b0)) * (.05f * t * (1 - t) * 4); path.Add(p); float ring = 1 + .035f * Kit.Pow(Math.Abs(Kit.Sin(t * tall * 11 + Kit.N2(a0, t * 40))), 3); rad.Add((thick * (1 - .38f * t) + thick * .95f * Kit.Exp(-t * tall / .34f)) * ring); }
    wood.Tube(path, rad, 16, (t, a) => new Vector4(t * tall, a, 0, Kit.Mix(1, .45f, Kit.Ease(.93f, 1, t))), .05f);
    var crown = path[n]; var axis = Vector3.Normalize(path[n] - path[n - 6]);
    for (int k = 0; k < 9; k++) { float a = R(0, 6.28); var o = crown + V(Kit.Cos(a), 0, Kit.Sin(a)) * R(.12, .24) + V(0, R(-.42, -.12), 0); float r = R(.085, .12); var q = new List<Vector3>(); var w = new List<float>(); for (int i = 0; i <= 6; i++) { float t = i / 6f; q.Add(o + V(0, r * 2.3f * (t - .5f), 0)); w.Add(r * Kit.Sqrt(Math.Max(.01f, 1 - (2 * t - 1) * (2 * t - 1)))); } var husk = Kit.Mix(V(.10f, .075f, .03f), V(.07f, .085f, .03f), R(0, 1)); wood.Tube(q, w, 9, (t, b) => new Vector4(-1, husk.X, husk.Y, .7f), 0); }
    for (int f = 0; f < fronds; f++) {
      float age = (f + R(0, .7)) / fronds, az = f * 2.39996f + R(-.25, .25); bool dead = age > .93f; // the youngest stand up, the oldest hang down along the stem
      Frond(leaf, wood, crown + axis * Kit.Mix(.20f, -.10f, age), az, Kit.Mix(1.32f, -.55f, Kit.Pow(age, .92f)) + R(-.10, .10), reach * Kit.Mix(.72f, 1.04f, Kit.Ease(0, .3f, age)) * R(.88, 1.08), age, dead);
    }
    return new[] { leaf.Done(), wood.Done() };
  }
  /// One frond: a midrib that bends under its own weight, with some ninety narrow leaflets a side.
  public static void Frond(Kit.Mesh leaf, Kit.Mesh wood, Vector3 at, float az, float lift, float len, float age, bool dead) {
    var o = V(Kit.Cos(az), 0, Kit.Sin(az)); var d = o * Kit.Cos(lift) + V(0, Kit.Sin(lift), 0); var side = V(-o.Z, 0, o.X); const int N = 44; float step = len / N, weight = R(.34, .62) * (1 + .5f * age), roll = R(-.5, .5), wind = R(-.10, .16); var rib = new Vector3[N + 1]; var way = new Vector3[N + 1]; var rad = new List<float>(); var p = at;
    for (int i = 0; i <= N; i++) { float t = i / (float)N; rib[i] = p; way[i] = d; rad.Add(Kit.Mix(.040f, .005f, Kit.Pow(t, .7f))); p += d * step; d = Vector3.Normalize(d + (V(0, -1, 0) * (weight * (.25f + 1.5f * t)) + V(wind, 0, 0)) * step / len * 3.0f); }
    var tone = dead ? V(.105f, .070f, .036f) : Kit.Mix(V(.060f, .100f, .026f), V(.030f, .062f, .020f), Kit.Ease(0, .5f, age)) * R(.85, 1.15); if (!dead && R(0, 1) < .16f) tone = Kit.Mix(tone, V(.13f, .11f, .035f), .55f);
    var stalk = dead ? tone : V(.12f, .12f, .045f); wood.Tube(rib, rad, 5, (t, a) => new Vector4(-1, stalk.X, stalk.Y, .8f), 0);
    int pairs = (int)(len * 24); float shag = dead ? 1.6f : 1 + .7f * age; float gone = R(0, 90);
    for (int k = 0; k < pairs; k++) for (int q = -1; q <= 1; q += 2) {
      float t = .10f + .895f * (k + R(-.35, .35)) / pairs; if (Kit.N2(gone + q * 7, t * 16) > .43f || R(0, 1) < .02f) continue; float g = t * N; int i = Math.Max(0, Math.Min(N - 1, (int)g)); var root = Vector3.Lerp(rib[i], rib[i + 1], g - i); var along = way[i]; float tw = roll * t; var up = Vector3.Normalize(Vector3.Cross(side, along)); if (up.Y < 0) up = -up; var s1 = side * Kit.Cos(tw) + up * Kit.Sin(tw); up = Vector3.Normalize(Vector3.Cross(s1, along)); if (Vector3.Dot(up, V(0, 1, 0)) < 0) up = -up;
      float l = len * .235f * Kit.Pow(Kit.Sin(3.05f * Kit.Pow(t, .72f) + .06f), .62f) * R(.86, 1.12) + .03f; float fwd = Kit.Mix(.45f, 1.25f, t) + R(-.10, .10); float vee = Kit.Mix(.55f, .02f, Kit.Ease(0, .45f, age)) + R(-.10, .10); var dir = Vector3.Normalize(s1 * (q * Kit.Cos(fwd)) + along * Kit.Sin(fwd) + up * vee); float drop = R(.16, .42) * shag; var flat = Vector3.Normalize(along - dir * Vector3.Dot(along, dir)); var nn = Vector3.Normalize(Vector3.Cross(dir, flat)); if (nn.Y < 0) nn = -nn;
      float wide = .0165f * R(.8, 1.2) * (len / 3.6f) * Kit.Ease(1.02f, .75f, t); float ao = Kit.Mix(.45f, 1, Kit.Ease(.08f, .55f, t)); var c = tone * R(.82, 1.18); var dry = Kit.Mix(c, V(.16f, .11f, .05f), dead ? .3f : .35f * R(0, 1)); const int S = 5; int from = leaf.LP.Count;
      for (int j = 0; j <= S; j++) { float u = j / (float)S; var x = root + dir * (l * u) + V(0, -drop * l * u * u, 0); float w = wide * (u < .25f ? .55f + 1.8f * u : 1 - .97f * Kit.Pow((u - .25f) / .75f, 1.7f)); var turn = Vector3.Normalize(nn + dir * (drop * u)); var cc = Kit.Mix(c, dry, u * u); leaf.Add(x - flat * w, turn, cc, ao); leaf.Add(x + flat * w, turn, cc, ao); if (j < S) leaf.Quad(from + j * 2, from + j * 2 + 1, from + j * 2 + 3, from + j * 2 + 2); }
    }
  }
  /// A tussock of shore grass about 1 tall.
  public static Kit.Mesh Tuft(int blades) {
    var m = new Kit.Mesh(LEAF); for (int b = 0; b < blades; b++) {
      float a = R(0, 6.283), out1 = R(.05, .75), h = R(.45, 1) * (1 - .25f * out1); var o = V(Kit.Cos(a), 0, Kit.Sin(a)); var foot = V(Kit.Cos(a * 3) * R(0, .18), 0, Kit.Sin(a * 3) * R(0, .18)); var si = V(-o.Z, 0, o.X) * .011f; var c = Kit.Mix(V(.050f, .072f, .024f), V(.12f, .105f, .045f), R(0, 1) * R(0, 1)); int from = m.LP.Count; const int S = 5;
      for (int i = 0; i <= S; i++) { float t = i / (float)S; var p = foot + o * (out1 * t * t) + V(0, h * t * (1 - .32f * out1 * t), 0); var n = Vector3.Normalize(V(0, .4f, 0) + o * -.3f + V(0, 0, -.6f)); float w = 1 - .95f * t * t; m.Add(p - si * w, n, c * (.6f + .5f * t), .25f + .75f * t); m.Add(p + si * w, n, c * (.6f + .5f * t), .25f + .75f * t); if (i < S) m.Quad(from + i * 2, from + i * 2 + 1, from + i * 2 + 3, from + i * 2 + 2); }
    } return m.Done();
  }
  /// A low bush with broad leaves, about 1 across.
  public static Kit.Mesh Bush(int leaves) {
    var m = new Kit.Mesh(LEAF); float s1 = R(0, 99); for (int k = 0; k < leaves; k++) {
      var d = Blossom.Any(); d.Y = Math.Abs(d.Y); float lump = .72f + .55f * Kit.N3(d.X * 2.3f + s1, d.Y * 2.3f, d.Z * 2.3f); float r = .5f * lump * Kit.Pow(R(.25, 1), .35f); var p = V(d.X * r, d.Y * r * .86f, d.Z * r); var y = Vector3.Normalize(d + Blossom.Any() * .75f); var x = Vector3.Normalize(Vector3.Cross(y, Blossom.Any())); float l = R(.05, .085), w = l * R(.30, .42); var n = Vector3.Normalize(Vector3.Cross(x, y)); if (Vector3.Dot(n, d) < 0) n = -n; n = Vector3.Normalize(n + d * .5f);
      var c = V(.036f, .062f, .022f) * R(.7, 1.4); float ao = Kit.Mix(.25f, 1, Kit.Ease(.25f, .52f, r)) * (.45f + .55f * Kit.Ease(0, .25f, p.Y)); int a = m.Add(p, n, c * .8f, ao); m.Add(p + y * (l * .4f) - x * w, n, c, ao); m.Add(p + y * (l * .4f) + x * w, n, c, ao); m.Add(p + y * (l * .8f) - x * (w * .7f) - n * (l * .1f), n, c, ao); m.Add(p + y * (l * .8f) + x * (w * .7f) - n * (l * .1f), n, c, ao); m.Add(p + y * l * 1.1f - n * (l * .25f), n, c * 1.15f, ao); m.Tri(a, a + 1, a + 2); m.Quad(a + 1, a + 2, a + 4, a + 3); m.Tri(a + 3, a + 4, a + 5);
    } return m.Done();
  }
  /// Light on them: `sun` from `to`, and the sky's own light from all round.
  public static Vector3 Paint(ref Kit.Surf s, Vector3 to, Vector3 sun, Vector3 sky) {
    float d = Vector3.Dot(s.N, to), rim = Kit.Pow(1 - Math.Abs(Vector3.Dot(s.N, s.V)), 4);
    if (s.Mat == LEAF) { var c = s.C * s.Tint; return c * (sun * (Math.Max(0, d) * s.Lit) + sky * ((.62f + .38f * s.N.Y) * s.X)) + V(c.X * 2.1f, c.Y * 1.9f, c.Z * .6f) * sun * (Math.Max(0, -d) * s.Lit * (.35f + .65f * s.X)) + (sky * .05f + sun * (.018f * s.Lit)) * (rim * s.X); }
    Vector3 b; var n = s.N; if (s.C.X < 0) b = V(s.C.Y, s.C.Z, s.C.Z * .45f); else {
      float up = s.C.X; float g = Kit.Fbm3(s.P.X * 9, s.P.Y * 30, s.P.Z * 9, 4), ring = Kit.Pow(Math.Abs(Kit.Sin(up * 11 + g * .9f)), 6), crack = Kit.Ease(.05f, .35f, Kit.N3(s.P.X * 34, s.P.Y * 5, s.P.Z * 34));
      b = Kit.Mix(V(.105f, .085f, .068f), V(.20f, .168f, .135f), Kit.Sat(.5f + g)) * (1 - .55f * ring) * (1 - .4f * crack); n = Vector3.Normalize(n + V(0, -.5f * (ring - .3f), 0) + V(Kit.N3(s.P.X * 40, s.P.Y * 12, s.P.Z * 40), 0, 0) * .5f); d = Vector3.Dot(n, to); }
    return b * (sun * (Math.Max(0, d) * s.Lit) + sky * ((.58f + .42f * n.Y) * s.X)) + sun * (rim * .05f * s.Lit) + sky * (rim * .03f);
  }
}
