// Mountains worn by their own rivers, water that mirrors what stands over it,
// and thin cloud lit from one side.
using System;
using System.Collections.Generic;
using System.Numerics;
using System.Threading.Tasks;

/// Ground lifted up and cut down by running water until it has ridges and
/// valleys, over a square `Side` km wide with `N` cells a side.
public sealed class Terrain {
  public int N; public float Side; public float[] H;
  static readonly int[] DX = { 1, 1, 0, -1, -1, -1, 0, 1 }, DY = { 0, 1, 1, 1, 0, -1, -1, -1 };
  /// `lift` says how fast each place (0..1, 0..1) rises, `steep` the slope rock can hold there.
  public static Terrain Carve(int n, float side, Func<float, float, float> lift, Func<float, float, float> steep, float wear, float time) {
    var t = new Terrain { N = n >> 2, Side = side }; t.H = new float[t.N * t.N]; for (int i = 0; i < t.H.Length; i++) t.H[i] = .01f * Kit.Hash(i % t.N, i / t.N, 5);
    t.Wear(lift, steep, wear, time, 90); t.Finer(); t.Wear(lift, steep, wear, time * .35f, 34); t.Finer(); t.Wear(lift, steep, wear, time * .10f, 10); return t;
  }
  void Finer() { int n = N * 2; var h = new float[n * n]; Parallel.For(0, n, Kit.Par, y => { for (int x = 0; x < n; x++) h[y * n + x] = Cubic(x * .5f, y * .5f) + .004f * Side / 10 * (Kit.Hash(x, y, 9) - .5f); }); N = n; H = h; }
  void Wear(Func<float, float, float> lift, Func<float, float, float> steep, float wear, float time, int steps) {
    int n = N, all = n * n; float dx = Side / n, dt = time / steps; var up = new float[all]; var tal = new float[all]; Parallel.For(0, n, Kit.Par, y => { for (int x = 0; x < n; x++) { up[y * n + x] = lift(x / (float)n, y / (float)n); tal[y * n + x] = steep(x / (float)n, y / (float)n); } });
    var order = new int[all]; var to = new int[all]; var far = new float[all]; var area = new float[all]; var lake = new float[all]; var seen = new bool[all]; var heap = new int[all + 1]; var key = new float[all + 1];
    for (int s = 0; s < steps; s++) {
      // Water runs out over the edges: visit the ground from there upwards, filling hollows as they are met.
      Array.Clear(seen, 0, all); int size = 0, count = 0; Action<int, float> push = (c, h) => { int i = size++; while (i > 0) { int p = (i - 1) >> 1; if (key[p] <= h) break; key[i] = key[p]; heap[i] = heap[p]; i = p; } key[i] = h; heap[i] = c; };
      for (int i = 0; i < n; i++) foreach (int c in new[] { i, (n - 1) * n + i, i * n, i * n + n - 1 }) if (!seen[c]) { seen[c] = true; lake[c] = H[c]; to[c] = c; push(c, H[c]); }
      while (size > 0) {
        int c = heap[0]; float lh = key[--size]; int cc = heap[size]; int i = 0; while (true) { int k = i * 2 + 1; if (k >= size) break; if (k + 1 < size && key[k + 1] < key[k]) k++; if (key[k] >= lh) break; key[i] = key[k]; heap[i] = heap[k]; i = k; } key[i] = lh; heap[i] = cc; order[count++] = c;
        int cx = c % n, cy = c / n; for (int d = 0; d < 8; d++) { int x = cx + DX[d], y = cy + DY[d]; if (x < 0 || y < 0 || x >= n || y >= n) continue; int o = y * n + x; if (seen[o]) continue; seen[o] = true; lake[o] = Math.Max(H[o], lake[c] + 1e-6f); to[o] = c; push(o, lake[o]); }
      }
      for (int i = 0; i < all; i++) {
        area[i] = dx * dx; far[i] = dx; if (to[i] == i) continue; int cx = i % n, cy = i / n; float best = -1; for (int d = 0; d < 8; d++) { int x = cx + DX[d], y = cy + DY[d]; if (x < 0 || y < 0 || x >= n || y >= n) continue; int o = y * n + x; float len = (d & 1) == 1 ? dx * 1.4142f : dx, g = (lake[i] - lake[o]) / len; if (g > best) { best = g; to[i] = o; far[i] = len; } }
      }
      for (int k = all - 1; k >= 0; k--) { int i = order[k]; if (to[i] != i) area[to[i]] += area[i]; }
      for (int k = 0; k < all; k++) { int i = order[k], r = to[i]; if (r == i) { H[i] = 0; continue; } float f = wear * dt * (float)Math.Sqrt(area[i]) / far[i]; H[i] = Math.Min((H[i] + dt * up[i] + f * H[r]) / (1 + f), H[r] + tal[i] * far[i]); if (H[i] < H[r]) H[i] = H[r]; }
    }
  }
  float Get(int x, int y) { return H[Math.Max(0, Math.Min(N - 1, y)) * N + Math.Max(0, Math.Min(N - 1, x))]; }
  static float Cub(float a, float b, float c, float d, float t) { return b + .5f * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * (b - c) + d - a))); }
  float Cubic(float x, float y) { int i = (int)Math.Floor(x), j = (int)Math.Floor(y); float u = x - i, v = y - j; return Cub(Row(i, j - 1, u), Row(i, j, u), Row(i, j + 1, u), Row(i, j + 2, u), v); }
  float Row(int i, int j, float u) { return Cub(Get(i - 1, j), Get(i, j), Get(i + 1, j), Get(i + 2, j), u); }
  /// Height in km at a place, 0..1 each way.
  public float At(float x, float y) { return Cubic(x * N - .5f, y * N - .5f); }
}

public static class Nature {
  static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  /// A sheet of cloud high above: how thick it is along `ray`, and in Y how lit its edge towards the light is.
  public static Vector2 Sheet(Vector3 ray, Vector2 to, float scale, float stretch, float seed, int fine) {
    float t = scale / (Math.Max(0, ray.Y) + .055f); float x = ray.X * t + seed, z = ray.Z * t; float c = Kit.Cos(.35f), s = Kit.Sin(.35f); float a = x * c + z * s, b = (z * c - x * s) * stretch;
    float wx = Kit.Fbm(a * .7f + 3, b * .7f, 4), wz = Kit.Fbm(a * .7f + 41, b * .7f + 9, 4); a += wx * .62f; b += wz * .62f; float fx = Kit.Fbm(a * 5 + 7, b * 5, 4), fz = Kit.Fbm(a * 5 + 23, b * 5 + 3, 4); a += fx * .10f; b += fz * .10f; int n = fine; float d = Kit.Fbm(a, b, n), e = Kit.Fbm(a + to.X * .22f, b + to.Y * .22f, Math.Max(2, n - 2)); float thread = Kit.Fbm(a * 3.1f + b * .6f, b * 7f + wx * 5, 4); d += thread * .22f * Kit.Ease(-.25f, .15f, d); return new Vector2(d, d - e);
  }
  /// A sheet of small round clouds in rows, thin and thick: how dense along `ray`, and in Y how lit the side towards the light is.
  public static Vector2 Flock(Vector3 ray, Vector2 to, float scale, float seed, float gaps) {
    float t = scale / (Math.Max(0, ray.Y) + .075f), x = ray.X * t + seed, z = ray.Z * t; float wx = Kit.Fbm(x * .55f + 7, z * .55f, 4), wz = Kit.Fbm(x * .55f + 31, z * .55f + 5, 4); x += wx * .34f; z += wz * .34f;
    Func<float, float, int, float> thick = (a, b, n) => { float s = 0, w = .5f, q = a * 3.6f + b * 1.0f, r = b * 5.6f - a * 1.5f; for (int k = 0; k < n; k++) { s += w * (1 - 2.1f * Math.Abs(Kit.N2(q, r))); float m = q * 1.62f + r * 1.18f + 5.1f; r = r * 1.62f - q * 1.18f + 2.7f; q = m; w *= .5f; } return s; };
    float broad = Kit.Fbm(x * .42f + 11, z * .60f + 3, 4) * 1.5f - gaps; float d = thick(x, z, 6), e = thick(x + to.X * .06f, z + to.Y * .06f, 4); return new Vector2(d * .62f + broad - .18f, d - e);
  }
  /// Still or rippled water from `shore` down, mirroring the picture above it.
  /// `eye` is the eye's height over it in metres; `ripple(x, z, far)` gives the slopes of its face and in Z how rough it is below what can be seen.
  public static void Water(Kit.Img m, Kit.Stage cam, float shore, float eye, int samples, Func<float, float, float, Vector3> ripple, Vector3 deep, Func<Vector3, Vector3> beyond) {
    float k = 1920f / Kit.W; var src = new Kit.Img(m.W, m.H); Array.Copy(m.P, src.P, m.P.Length); int y0 = (int)(shore / k);
    Parallel.For(y0, m.H, Kit.Par, y => { for (int x = 0; x < m.W; x++) {
      var sum = Vector3.Zero; float cover = Kit.Sat((y + 1) - shore / k);
      for (int q = 0; q < samples; q++) {
        float px = (x + Kit.Hash(x, y, q * 4)) * k, py = Math.Max(cam.Horizon + .15f, (y + (q + Kit.Hash(x, y, q * 4 + 1)) / samples) * k); var d = cam.Ray(px, py); float t = eye / -d.Y; var p = d * t;
        var r = ripple(p.X + cam.Eye.X, p.Z, t); float g1 = (float)Math.Sqrt(-2 * Math.Log(1 - Kit.Hash(x, y, q * 4 + 2) * .9999)), g2 = Kit.Hash(x, y, q * 4 + 3) * 6.2832f; var n = Vector3.Normalize(V(-r.X - r.Z * g1 * Kit.Cos(g2), 1, -r.Y - r.Z * g1 * Kit.Sin(g2)));
        float c = -Vector3.Dot(d, n); if (c < .01f) { n = Vector3.Normalize(n + d * (c - .02f) * -1f); c = .02f; } var o = d + n * (2 * c); if (o.Y < .002f) o.Y = .002f + Math.Abs(o.Y) * .3f; float f = .02f + .98f * Kit.Pow(1 - c, 5);
        float oz = Vector3.Dot(o, cam.Fw), ox = Vector3.Dot(o, cam.Rt); float sy = shore - cam.Lens * o.Y / Math.Max(.05f, oz), sx = 960 + cam.Lens * ox / Math.Max(.05f, oz);
        var mirror = sy < 0 && beyond != null ? beyond(Vector3.Normalize(o)) : src.At(sx / k - .5f, Math.Min(shore - 1.5f, sy) / k - .5f); sum += mirror * f + deep * (1 - f);
      }
      int i = y * m.W + x; m.P[i] = Kit.Mix(m.P[i], sum / samples, cover);
    } });
  }
  /// Slopes of small waves, coarse to fine; those too small to see far off become roughness.
  public static Vector3 Waves(float x, float z, float far, float eye, float lens, float longest, float steep, int n, float along) {
    float foot = Math.Max(.0005f, far / lens) , deepFoot = far * far / (eye * lens); float sx = 0, sz = 0, rough = 0, l = longest, a = steep; float q = far * .0f;
    for (int i = 0; i < n; i++) { float see = Kit.Sat(1.4f - deepFoot / (l * .45f)); if (see > 0) { float u = (x + q) / (l * along) + i * 13.7f, v = z / l + i * 7.1f; const float e = .06f; float c = Kit.N2(u, v); sx += see * a * (Kit.N2(u + e, v) - c) / e / along; sz += see * a * (Kit.N2(u, v + e) - c) / e; } rough += (1 - see) * a * a * .8f; l *= .52f; a *= .86f; float xx = x * .94f + z * .34f; z = z * .94f - x * .34f; x = xx; }
    return new Vector3(sx, sz, Kit.Sqrt(rough));
  }
}
