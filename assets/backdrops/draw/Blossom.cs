// Cherry wood and blossom: limbs that fork and thin down to twigs, and the
// flowers that grow on them in small bunches.
using System;
using System.Collections.Generic;
using System.Numerics;

public static class Blossom {
  public const int BARK = 1, PETAL = 2, STALK = 3, LEAF = 4;
  static Mesh2[] flowers; static Kit.Mesh[] buds, leaves;
  struct Mesh2 { public Kit.Mesh M; }
  static float R(double a, double b) { return Kit.R(a, b); }
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  public static Vector3 Any() { while (true) { var v = V(R(-1, 1), R(-1, 1), R(-1, 1)); float l = v.Length(); if (l < 1 && l > .1f) return v / l; } }

  /// One open flower, its face towards +Y and 1 across. `open` 0 is a cup, 1 is flat.
  static Kit.Mesh Flower(float open) {
    var m = new Kit.Mesh(PETAL); const int U = 6, S = 4; float turn = R(0, 1);
    for (int p = 0; p < 5; p++) {
      float a = (p + turn + R(-.07, .07)) * 1.2566f, lift = Kit.Mix(1.05f, .16f, open) + R(-.16, .16), wide = R(.185, .225), len = R(.48, .54), twist = R(-.22, .22), curl = R(.05, .35), ruffle = R(0, 9);
      var ou = V(Kit.Cos(a), 0, Kit.Sin(a)); var si = V(-Kit.Sin(a), 0, Kit.Cos(a)); int from = m.LP.Count; var pts = new Vector3[(U + 1) * (S + 1)];
      for (int i = 0; i <= U; i++) for (int j = 0; j <= S; j++) {
        float u = i / (float)U, v = j / (float)S * 2 - 1; float w = wide * Kit.Pow(Kit.Sin(Kit.Pow(u, .72f) * 2.72f + .10f), .75f); // narrow at the claw, widest past the middle
        float tip = u * len - (u > .8f ? (u - .8f) * 5 * (.10f * (1 - Math.Abs(v)) + .035f * v * v) : 0); // the notch
        float bend = lift + curl * u * (open > .5f ? -.5f : .45f); float up = Kit.Sin(bend) * tip + .10f * v * v * w * 4 + .018f * Kit.Sin(v * 5 + ruffle + u * 4) * u; float outw = Kit.Cos(bend) * tip;
        pts[i * (S + 1) + j] = ou * (outw + .035f) + si * (v * w) + V(0, up + twist * v * w, 0);
      }
      for (int i = 0; i <= U; i++) for (int j = 0; j <= S; j++) {
        var du = pts[Math.Min(U, i + 1) * (S + 1) + j] - pts[Math.Max(0, i - 1) * (S + 1) + j]; var dv = pts[i * (S + 1) + Math.Min(S, j + 1)] - pts[i * (S + 1) + Math.Max(0, j - 1)];
        float u = i / (float)U, v = j / (float)S * 2 - 1; float heart = Kit.Pow(1 - u, 3.2f); float vein = .5f + .5f * Kit.Sin(v * 14 + u * 2);
        var c = Kit.Mix(V(.92f, .66f, .74f), V(.80f, .30f, .42f), heart); c = Kit.Mix(c, V(.95f, .78f, .83f), .55f * Kit.Ease(.35f, .8f, u) * (1 - .35f * vein * (1 - u)));
        m.Add(pts[i * (S + 1) + j], Vector3.Normalize(Vector3.Cross(dv, du)), c, Kit.Mix(.45f, 1, Kit.Ease(0, .45f, u)));
      }
      for (int i = 0; i < U; i++) for (int j = 0; j < S; j++) { int o = from + i * (S + 1) + j; m.Quad(o, o + 1, o + S + 2, o + S + 1); }
    }
    for (int k = 0; k < 16; k++) { // stamens, fine threads with a grain of pollen
      float a = R(0, 6.283), out1 = R(.05, .19), up = R(.13, .24); var tip = V(Kit.Cos(a) * out1, up, Kit.Sin(a) * out1); var side = V(-Kit.Sin(a), 0, Kit.Cos(a)) * .006f; var n = V(0, 1, 0);
      int o = m.Add(side, n, V(.86f, .42f, .50f), .8f); m.Add(-side, n, V(.86f, .42f, .50f), .8f); m.Add(tip, n, V(.93f, .72f, .74f), 1); m.Tri(o, o + 1, o + 2);
      float g = .013f; var c = V(.86f, .60f, .22f); o = m.Add(tip + V(g, 0, 0), n, c, 1); m.Add(tip + V(-g, g * .6f, g), n, c, 1); m.Add(tip + V(-g, -g * .4f, -g), n, c, 1); m.Add(tip + V(0, g * 1.5f, 0), n, c, 1); m.Tri(o, o + 1, o + 2); m.Tri(o, o + 1, o + 3); m.Tri(o + 1, o + 2, o + 3);
    }
    for (int k = 0; k < 5; k++) { // the green-red cup under it
      float a = k * 1.2566f, b = a + 1.2566f; int o = m.Add(V(0, -.13f, 0), V(0, -1, 0), V(.30f, .13f, .10f), .5f); m.Add(V(Kit.Cos(a) * .07f, .01f, Kit.Sin(a) * .07f), V(Kit.Cos(a), -.2f, Kit.Sin(a)), V(.40f, .14f, .13f), .5f); m.Add(V(Kit.Cos(b) * .07f, .01f, Kit.Sin(b) * .07f), V(Kit.Cos(b), -.2f, Kit.Sin(b)), V(.40f, .14f, .13f), .5f); m.Tri(o, o + 1, o + 2);
    }
    return m.Done();
  }
  static Kit.Mesh Bud(float fat) {
    var m = new Kit.Mesh(PETAL); const int A = 7, B = 6;
    for (int i = 0; i <= B; i++) for (int k = 0; k < A; k++) { float t = i / (float)B, a = k * 6.2832f / A + t * 1.1f, r = fat * Kit.Pow(Kit.Sin(Kit.Pow(t, .8f) * 3.0f + .06f), .8f) * (1 + .09f * Kit.Sin(a * 3 + 1)); m.Add(V(Kit.Cos(a) * r, t * .52f - .08f, Kit.Sin(a) * r), V(Kit.Cos(a), t - .4f, Kit.Sin(a)), Kit.Mix(V(.42f, .13f, .14f), V(.88f, .40f, .53f), Kit.Ease(.15f, .42f, t)), .85f); }
    for (int i = 0; i < B; i++) for (int k = 0; k < A; k++) { int a = i * A + k, b = i * A + (k + 1) % A; m.Quad(a, b, b + A, a + A); }
    return m.Done();
  }
  static Kit.Mesh Leaf() {
    var m = new Kit.Mesh(LEAF); const int U = 7; float curl = R(.3, .9), fold = R(.35, .8);
    for (int i = 0; i <= U; i++) for (int j = -1; j <= 1; j++) { float u = i / (float)U, w = .2f * Kit.Pow(Kit.Sin(u * 3.05f + .05f), .8f) * (1 - .25f * u); m.Add(V(j * w, u * (1 - .3f * curl * u), -curl * u * u * .5f + Math.Abs(j) * w * fold), Vector3.Normalize(V(-j * fold, .25f, 1)), Kit.Mix(V(.30f, .15f, .07f), V(.33f, .24f, .08f), u + (j == 0 ? -.2f : .1f)), 1); }
    for (int i = 0; i < U; i++) for (int j = 0; j < 2; j++) { int o = i * 3 + j; m.Quad(o, o + 1, o + 4, o + 3); } return m.Done();
  }
  static void Ready() { if (flowers != null) return; flowers = new Mesh2[14]; for (int i = 0; i < 14; i++) flowers[i].M = Flower(Kit.Mix(.42f, 1.02f, i / 13f)); buds = new Kit.Mesh[4]; for (int i = 0; i < 4; i++) buds[i] = Bud(R(.12, .2)); leaves = new Kit.Mesh[5]; for (int i = 0; i < 5; i++) leaves[i] = Leaf(); }
  public static Kit.Inst Facing(Kit.Mesh m, Vector3 at, Vector3 y, float size) { var x = Vector3.Normalize(Vector3.Cross(y, Math.Abs(y.Y) > .9f ? V(1, 0, 0) : V(0, 1, 0))); var z = Vector3.Cross(x, y); float a = R(0, 6.283); var x2 = x * Kit.Cos(a) + z * Kit.Sin(a); return new Kit.Inst { M = m, At = at, X = x2 * size, Y = y * size, Z = Vector3.Cross(x2, y) * size, Tint = Vector3.One, Shadow = true }; }

  public sealed class Tree {
    public List<Kit.Inst> Things = new List<Kit.Inst>(); public Kit.Mesh Wood = new Kit.Mesh(BARK), Stalks = new Kit.Mesh(STALK); public List<int> Flowers = new List<int>();
    public float Flower = .035f, Full = 1, Drop = .25f, Detail = 1, Spur = 0; public Vector3 To = V(0, .15f, -1); // which way flowers like to look
    /// A limb from `at` towards `dir`, `r` thick where it starts and never cut: it thins into a twig at `len`. Side limbs start inside it and turn away slowly, so a fork has a crotch.
    public void Limb(Vector3 at, Vector3 dir, float r, float len, int depth, Vector3 pull) {
      Ready(); int n = Math.Max(6, (int)(len / (.012f / Detail))); float step = len / n; var path = new List<Vector3>(); var rad = new List<float>(); var p = at; var d = Vector3.Normalize(dir); float seed = R(0, 200), next = len * R(.10, .22), thin = .0009f; float flowerNext = R(0, .02); int side = 1; var kids = new List<Action>();
      for (int i = 0; i <= n; i++) {
        float t = i / (float)n; float rr = thin + (r - thin) * Kit.Pow(1 - t, .85f); path.Add(p); rad.Add(rr); float s = i * step; rr *= 1 + .40f * Kit.Exp(-s / (r * 2.2f)); rad[i] = rr; float slim = Kit.Ease(.010f, .003f, rr);
        if (depth > 0 && s >= next && t < .93f) {
          float a = R(.45, .95); var across = Vector3.Normalize(Vector3.Cross(d, Any())); across = Vector3.Normalize(across + V(0, side * .35f, 0) * 1f); across = Vector3.Normalize(across - d * Vector3.Dot(across, d)); side = -side;
          var kd = Vector3.Normalize(d * Kit.Cos(a) + across * Kit.Sin(a)); float kr = Math.Max(.0011f, rr * R(.42, .68)), kl = Math.Max(.05f, (len - s) * R(.45, .8)); var kp = p; var base1 = d; kids.Add(delegate { Limb(kp, Vector3.Normalize(base1 * .55f + kd), kr, kl, depth - 1, pull); });
          next = s + Math.Max(.03f, len * R(.09, .2));
        }
        if (s >= flowerNext && (slim > .15f || (Spur > 0 && s > len * .06f))) { if (R(0, 1) < (slim > .15f ? Full : Spur)) Bunch(p, d, rr); flowerNext = s + R(.012, .03) / Math.Max(.3f, slim); }
        float wob = 4.5f / (1 + r * 60); d += V(Kit.N2(seed, s * 7) + .5f * Kit.N2(seed + 9, s * 23), Kit.N2(seed + 31, s * 7) + .5f * Kit.N2(seed + 40, s * 23), Kit.N2(seed + 60, s * 7) * Kit.Ease(.02f, .002f, r)) * (wob * step); d += pull * (step * (.5f + t)); d = Vector3.Normalize(d); p += d * step;
      }
      float total = len; Wood.Tube(path, rad, r > .02f ? 22 : r > .006f ? 12 : 6, (t, a) => new Vector4(t * total, r, 0, 1), r > .006f ? .22f : .08f);
      Bunch(path[n] - d * (Flower * .35f), d, .001f, .35f); // close on the tip, so that no flower seems to float beside it
      foreach (var k in kids) k();
    }
    void Bunch(Vector3 p, Vector3 d, float r, float reach = 1) {
      var o = Any(); o = Vector3.Normalize(o - d * Vector3.Dot(o, d) * .7f + To * .25f); int n = 2 + (int)R(0, 4);
      for (int k = 0; k < n; k++) {
        var q = Vector3.Normalize(o + Any() * .75f + V(0, -Drop, 0)); float l = Flower * R(.5, 1.05) * reach; var mid = p + q * (l * .55f); var tip = p + Vector3.Normalize(q + V(0, -Drop * .8f, 0)) * l; float g = Flower * .018f;
        Stalks.Tube(new[] { p, mid, tip }, new[] { g, g * .85f, g }, 4, (t, a) => new Vector4(.33f, .24f, .12f, 1), 0);
        var face = Vector3.Normalize(Vector3.Normalize(tip - mid) + To * R(.1, .9) + Any() * .35f); bool bud = R(0, 1) < .13f; var inst = Facing(bud ? buds[(int)R(0, 3.99)] : flowers[(int)R(0, 13.99)].M, tip + face * (Flower * .11f), face, Flower * (bud ? .62f : R(.82, 1.12)));
        float pale = R(-1, 1); inst.Tint = V(1 + .03f * pale, 1 + .11f * pale, 1 + .08f * pale); Things.Add(inst); Flowers.Add(Things.Count - 1);
      }
      if (R(0, 1) < .10f) Things.Add(Facing(leaves[(int)R(0, 4.99)], p, Vector3.Normalize(o + Any() * .5f), Flower * R(.6, 1.1)));
    }
    /// Closes the wood, and darkens flowers that sit deep among others.
    public List<Kit.Inst> Done(Vector3 light, float reach) {
      if (Wood.LP.Count > 0) Things.Add(new Kit.Inst(Wood.Done(), Vector3.Zero, 1, 0)); if (Stalks.LP.Count > 0) Things.Add(new Kit.Inst(Stalks.Done(), Vector3.Zero, 1, 0));
      var cells = new Dictionary<long, List<Vector3>>(); Func<Vector3, long> key = v => ((long)Math.Floor(v.X / reach) & 0xfffff) << 40 | ((long)Math.Floor(v.Y / reach) & 0xfffff) << 20 | ((long)Math.Floor(v.Z / reach) & 0xfffff);
      foreach (int i in Flowers) { List<Vector3> l; long k = key(Things[i].At); if (!cells.TryGetValue(k, out l)) cells[k] = l = new List<Vector3>(); l.Add(Things[i].At); }
      var way = Vector3.Normalize(light + V(0, .8f, 0) + To * .5f);
      foreach (int i in Flowers) {
        var t = Things[i]; float over = 0; for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) for (int z = -1; z <= 1; z++) { List<Vector3> l; if (!cells.TryGetValue(key(t.At + V(x, y, z) * reach), out l)) continue; foreach (var o in l) { var dd = o - t.At; float len = dd.Length(); if (len < reach && len > 1e-5f) over += Math.Max(0, Vector3.Dot(dd, way) / len + .15f) * (1 - len / reach); } }
        float ao = Kit.Exp(-over * .10f); t.Tint *= V(.30f + .70f * ao, .22f + .78f * ao, .26f + .74f * ao); Things[i] = t;
      }
      return Things;
    }
  }
  /// Light on wood and petals. `sun` and `sky` are the two lights, `low` what comes up from below.
  public static Vector3 Paint(ref Kit.Surf s, Vector3 to, Vector3 sun, Vector3 sky, Vector3 low) {
    if (s.Mat == BARK) {
      float along = s.C.X; float r = s.C.Y; var q = s.N * 2.2f; float ring = Kit.N3(q.X + 5, q.Z + q.Y, along * 95), crack = Kit.Fbm3(s.P.X * 160, s.P.Y * 160, s.P.Z * 160, 4), blot = Kit.Fbm3(s.P.X * 26, s.P.Y * 26, s.P.Z * 26, 3);
      var n = Vector3.Normalize(s.N + V(Kit.N3(s.P.X * 210, s.P.Y * 210, s.P.Z * 210), Kit.N3(s.P.X * 210 + 40, s.P.Y * 210, s.P.Z * 210), Kit.N3(s.P.X * 210, s.P.Y * 210 + 40, s.P.Z * 210)) * .75f);
      var c = Kit.Mix(V(.060f, .040f, .036f), V(.150f, .112f, .098f), Kit.Sat(.45f + blot * 1.1f + crack * .8f)); c = Kit.Mix(c, V(.25f, .185f, .155f), Kit.Ease(.28f, .5f, ring) * .6f); c = Kit.Mix(c, V(.11f, .12f, .075f), Kit.Ease(.12f, .5f, blot + n.Y * .15f) * .5f);
      float f = Math.Max(0, Vector3.Dot(n, to)) * s.Lit; float rim = Kit.Pow(1 - Math.Max(0, Vector3.Dot(s.N, s.V)), 3); return c * (sun * f + sky * (.55f + .45f * n.Y) + low * (.5f - .5f * n.Y)) + sky * (rim * .05f);
    }
    { float d = Vector3.Dot(s.N, to); float front = Math.Max(0, d), back = Math.Max(0, -d); var c = s.C * s.Tint; float ao = s.X; var thin = s.Mat == PETAL ? V(1, .74f, .78f) : V(1, .9f, .4f); float through = s.Mat == STALK ? .1f : .75f;
      return c * (sun * ((front * .85f + .10f) * s.Lit * ao) + (sky * (.62f + .38f * s.N.Y) + low * (.45f - .4f * s.N.Y)) * ao) + c * thin * sun * (back * through * (.25f + .75f * s.Lit) * ao); }
  }
}
