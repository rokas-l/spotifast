using System;
using System.Collections.Generic;
using System.Numerics;

/// Looking up into cherry blossom on a clear evening.
public static class Sakura {
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  public static void Draw(string to) {
    Kit.Rnd = new Random(11); var light = Vector3.Normalize(V(-.62f, .50f, .34f)); var sun = V(1.0f, .80f, .60f) * 4.2f; var sky = V(.46f, .50f, .70f) * .92f; var low = V(.70f, .50f, .55f) * .58f;
    Kit.Shader paint = delegate(ref Kit.Surf s) { return Blossom.Paint(ref s, light, sun, sky, low); }; int keep = Kit.Passes; var back = Kit.Img.From(1, Sky);
    // Boughs far behind, no more than soft colour.
    var far = new Kit.Stage { Eye = Vector3.Zero, Lens = 2200, Sun = light, Bias = .004f, Paint = paint }; far.Shades.Add(new Kit.Shade(V(0, .2f, 4), 2.2f, 2048)); var tree = new Blossom.Tree { Detail = .5f, Flower = .042f };
    tree.Limb(V(-2.1f, .95f, 4.2f), V(1, -.10f, 0), .016f, 1.9f, 4, V(0, -.3f, 0)); tree.Limb(V(2.1f, .95f, 4.0f), V(-1, -.25f, 0), .018f, 2.2f, 4, V(0, -.3f, 0));
    Kit.Passes = Math.Max(4, keep / 5); far.Things = tree.Done(light, .09f); Soft(back, far.Draw(), 12);
    // Boughs a little way behind, their flowers still to be made out.
    var mid = new Kit.Stage { Eye = Vector3.Zero, Lens = 2200, Sun = light, Bias = .002f, Paint = paint }; mid.Shades.Add(new Kit.Shade(V(0, .2f, 2.7f), 1.6f, 3072)); tree = new Blossom.Tree { Detail = .7f, Spur = .3f };
    tree.Limb(V(1.35f, .22f, 2.7f), V(-1, .22f, 0), .014f, 1.45f, 4, V(0, -.5f, 0)); tree.Limb(V(-1.30f, .10f, 2.8f), V(1, .30f, 0), .010f, .85f, 4, V(0, -.7f, 0)); tree.Limb(V(-.15f, .85f, 2.7f), V(.35f, -1, 0), .009f, .7f, 3, V(0, -.2f, 0));
    Kit.Passes = Math.Max(6, keep / 3); mid.Things = tree.Done(light, .06f); Soft(back, mid.Draw(), 4.2f); Kit.Passes = keep;
    // The boughs in focus.
    var near = new Kit.Stage { Eye = Vector3.Zero, Lens = 2200, Sun = light, Bias = .0012f, Focus = 1.62f, Blur = .011f, SunSize = .02f, Paint = paint }; near.Shades.Add(new Kit.Shade(V(0, .1f, 1.6f), 1.0f, 4096));
    tree = new Blossom.Tree { Spur = .35f, Full = .85f };
    tree.Limb(V(1.0f, .30f, 1.74f), V(-1, .10f, -.06f), .025f, 1.62f, 4, V(-.05f, -.34f, 0));
    tree.Limb(V(-.98f, .40f, 1.66f), V(1, .06f, -.02f), .014f, .86f, 4, V(0, -.75f, 0));
    tree.Limb(V(.98f, -.02f, 1.80f), V(-1, .16f, -.04f), .010f, .62f, 4, V(0, -.8f, 0));
    tree.Limb(V(.12f, .60f, 1.62f), V(-.45f, -1, 0), .006f, .42f, 3, V(0, -.3f, 0));
    near.Things = tree.Done(light, .06f); Kit.Over(back, near.Draw()); Kit.Bloom(back, .12f);
    Kit.Save(back, to, "sakura", .262f, 1.20f, 1.8f);
  }
  static Vector3 Sky(float x, float y) {
    float v = y / 1080, u = x / 1920; var c = Kit.Ramp(v + .10f * (1 - u) * (1 - v) + .05f * Kit.Fbm(u * 2, v * 2, 2), new[] { 0f, .35f, .7f, 1f }, new[] { Kit.Hex(0x5b7fbe), Kit.Hex(0x86a0cf), Kit.Hex(0xb4b0d8), Kit.Hex(0xe8bccb) });
    float d = Kit.Fbm(u * 2.2f + 3, v * 5.5f + u * 1.2f, 5) + .5f * Kit.Fbm(u * 5 + 9, v * 13 + 2, 4); c = Kit.Mix(c, Kit.Hex(0xe8cfd6), .55f * Kit.Ease(-.05f, .5f, d)); // thin high cloud, soft as the lens leaves it
    float g = Kit.Exp(-((u + .05f) * (u + .05f) * 2.6f + (v - .20f) * (v - .20f) * 3)); return c * .95f + Kit.Hex(0xffd6b0) * (g * .42f);
  }
  /// Lays `f` over `m` as a wide-open lens would show it.
  public static void Soft(Kit.Img m, Vector4[] f, float sigma) {
    var c = new Kit.Img(m.W, m.H); var a = new Kit.Img(m.W, m.H); for (int i = 0; i < f.Length; i++) { c.P[i] = V(f[i].X, f[i].Y, f[i].Z); a.P[i] = new Vector3(f[i].W); } sigma *= m.W / 1920f; c = c.Blur(sigma); a = a.Blur(sigma); for (int i = 0; i < f.Length; i++) m.P[i] = m.P[i] * (1 - a.P[i].X) + c.P[i];
  }
}
