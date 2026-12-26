// What every background is drawn with: noise, a small triangle renderer with
// soft shadows and depth of field, and the last steps from light to a JPEG.
// C# 5, so that the PowerShell every Windows has can compile it.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Numerics;
using System.Runtime.InteropServices;
using System.Threading.Tasks;

public static class Kit {
  public static int W = 1920, H = 1080, Passes = 24;
  public static readonly ParallelOptions Par = new ParallelOptions { MaxDegreeOfParallelism = 4 };

  // --- numbers ---------------------------------------------------------------
  public static Random Rnd = new Random(1);
  public static float R(double a, double b) { return (float)(a + (b - a) * Rnd.NextDouble()); }
  public static float Gauss() { return (float)(Math.Sqrt(-2 * Math.Log(1 - Rnd.NextDouble())) * Math.Cos(6.2831853 * Rnd.NextDouble())); }
  public static float Sat(float v) { return v < 0 ? 0 : v > 1 ? 1 : v; }
  public static float Mix(float a, float b, float t) { return a + (b - a) * t; }
  public static float Ease(float a, float b, float v) { v = Sat((v - a) / (b - a)); return v * v * (3 - 2 * v); }
  public static float Pow(float a, float b) { return (float)Math.Pow(a, b); }
  public static float Exp(float a) { return (float)Math.Exp(a); }
  public static float Sin(float a) { return (float)Math.Sin(a); }
  public static float Cos(float a) { return (float)Math.Cos(a); }
  public static float Sqrt(float a) { return (float)Math.Sqrt(a); }
  public static Vector3 V(float x, float y, float z) { return new Vector3(x, y, z); }
  public static Vector3 Mix(Vector3 a, Vector3 b, float t) { return a + (b - a) * t; }
  public static float Lum(Vector3 c) { return c.X * .2126f + c.Y * .7152f + c.Z * .0722f; }
  /// An sRGB colour as light.
  public static Vector3 Hex(int h) { return V(Lin(h >> 16 & 255), Lin(h >> 8 & 255), Lin(h & 255)); }
  static float Lin(int v) { double c = v / 255.0; return (float)(c <= .04045 ? c / 12.92 : Math.Pow((c + .055) / 1.055, 2.4)); }
  /// A colour ramp: pairs of a place and a colour.
  public static Vector3 Ramp(float t, float[] at, Vector3[] c) {
    if (t <= at[0]) return c[0];
    for (int i = 1; i < at.Length; i++) if (t <= at[i]) { float k = (t - at[i - 1]) / (at[i] - at[i - 1]); return Mix(c[i - 1], c[i], k * k * (3 - 2 * k) * .5f + k * .5f); }
    return c[c.Length - 1];
  }

  // --- noise -----------------------------------------------------------------
  static readonly int[] perm = MakePerm();
  static int[] MakePerm() { var r = new Random(4711); var p = new int[514]; for (int i = 0; i < 256; i++) p[i] = i; for (int i = 255; i > 0; i--) { int j = r.Next(i + 1); int t = p[i]; p[i] = p[j]; p[j] = t; } for (int i = 256; i < 514; i++) p[i] = p[i & 255]; return p; }
  public static float Hash(int x, int y, int k) { unchecked { uint h = (uint)(x * 374761393 + y * 668265263 + k * 1440662683); h = (h ^ (h >> 13)) * 1274126177u; h = (h ^ (h >> 15)) * 2246822519u; return ((h ^ (h >> 16)) & 0xffffff) / 16777216f; } }
  static float G2(int h, float x, float y) { switch (h & 7) { case 0: return x + y; case 1: return x - y; case 2: return y - x; case 3: return -x - y; case 4: return 1.414f * x; case 5: return -1.414f * x; case 6: return 1.414f * y; default: return -1.414f * y; } }
  /// Smooth noise about 0, within about -1..1.
  public static float N2(float x, float y) {
    int i = (int)Math.Floor(x), j = (int)Math.Floor(y); float u = x - i, v = y - j; i &= 255; j &= 255;
    float a = u * u * u * (u * (u * 6 - 15) + 10), b = v * v * v * (v * (v * 6 - 15) + 10);
    int A = perm[i] + j, B = perm[i + 1] + j;
    float p = G2(perm[A], u, v), q = G2(perm[B], u - 1, v), r = G2(perm[A + 1], u, v - 1), s = G2(perm[B + 1], u - 1, v - 1);
    return (p + (q - p) * a) * (1 - b) + (r + (s - r) * a) * b;
  }
  static float G3(int h, float x, float y, float z) { h &= 15; float u = h < 8 ? x : y, v = h < 4 ? y : (h == 12 || h == 14 ? x : z); return ((h & 1) == 0 ? u : -u) + ((h & 2) == 0 ? v : -v); }
  public static float N3(float x, float y, float z) {
    int i = (int)Math.Floor(x), j = (int)Math.Floor(y), k = (int)Math.Floor(z); float u = x - i, v = y - j, w = z - k; i &= 255; j &= 255; k &= 255;
    float a = u * u * u * (u * (u * 6 - 15) + 10), b = v * v * v * (v * (v * 6 - 15) + 10), c = w * w * w * (w * (w * 6 - 15) + 10);
    int A = perm[i] + j, AA = perm[A] + k, AB = perm[A + 1] + k, B = perm[i + 1] + j, BA = perm[B] + k, BB = perm[B + 1] + k;
    float p = Mix(Mix(G3(perm[AA], u, v, w), G3(perm[BA], u - 1, v, w), a), Mix(G3(perm[AB], u, v - 1, w), G3(perm[BB], u - 1, v - 1, w), a), b);
    float q = Mix(Mix(G3(perm[AA + 1], u, v, w - 1), G3(perm[BA + 1], u - 1, v, w - 1), a), Mix(G3(perm[AB + 1], u, v - 1, w - 1), G3(perm[BB + 1], u - 1, v - 1, w - 1), a), b);
    return p + (q - p) * c;
  }
  public static float Fbm(float x, float y, int n) { float s = 0, a = .5f; for (int k = 0; k < n; k++) { s += a * N2(x, y); float z = x * 1.62f + y * 1.18f + 17.3f; y = y * 1.62f - x * 1.18f + 9.1f; x = z; a *= .5f; } return s; }
  public static float Fbm3(float x, float y, float z, int n) { float s = 0, a = .5f; for (int k = 0; k < n; k++) { s += a * N3(x, y, z); float q = x * 1.62f + y * 1.18f + 17.3f; y = y * 1.62f - x * 1.18f + 9.1f; x = q; z = z * 2.01f + 5.7f; a *= .5f; } return s; }
  /// Sharp crests, 0..1.
  public static float Ridge(float x, float y, int n) { float s = 0, a = .5f, w = 1; for (int k = 0; k < n; k++) { float v = 1 - Math.Abs(N2(x, y)) * 1.5f; v = v < 0 ? 0 : v * v; s += a * v * w; w = Sat(v * 1.6f); float z = x * 1.62f + y * 1.18f + 17.3f; y = y * 1.62f - x * 1.18f + 9.1f; x = z; a *= .5f; } return s; }

  // --- pictures of light -----------------------------------------------------
  public sealed class Img {
    public readonly int W, H; public readonly Vector3[] P;
    public Img(int w, int h) { W = w; H = h; P = new Vector3[w * h]; }
    public Vector3 At(float x, float y) {
      x = Math.Max(0, Math.Min(W - 1.001f, x)); y = Math.Max(0, Math.Min(H - 1.001f, y));
      int i = (int)x, j = (int)y; float u = x - i, v = y - j; int o = j * W + i; int r = i + 1 < W ? 1 : 0, d = j + 1 < H ? W : 0;
      return (P[o] * (1 - u) + P[o + r] * u) * (1 - v) + (P[o + d] * (1 - u) + P[o + d + r] * u) * v;
    }
    /// Each pixel from `n` x `n` places within it; x and y are in a 1920 x 1080 picture.
    public static Img From(int n, Func<float, float, Vector3> f) {
      var m = new Img(Kit.W, Kit.H); float k = 1920f / Kit.W;
      Parallel.For(0, m.H, Par, y => { for (int x = 0; x < m.W; x++) { var s = Vector3.Zero; for (int j = 0; j < n; j++) for (int i = 0; i < n; i++) s += f((x + (i + .5f) / n) * k, (y + (j + .5f) / n) * k); m.P[y * m.W + x] = s / (n * n); } });
      return m;
    }
    public void Each(Func<float, float, Vector3, Vector3> f) { float k = 1920f / W; Parallel.For(0, H, Par, y => { for (int x = 0; x < W; x++) P[y * W + x] = f((x + .5f) * k, (y + .5f) * k, P[y * W + x]); }); }
    public Img Blur(float sigma) { // three box passes each way are as good as a bell curve
      var a = new Img(W, H); Array.Copy(P, a.P, P.Length); var b = new Img(W, H); int r = Math.Max(1, (int)Math.Round((Math.Sqrt(4 * sigma * sigma + 1) - 1) / 2));
      for (int pass = 0; pass < 3; pass++) {
        Parallel.For(0, H, Par, y => { int o = y * W; var s = a.P[o] * (r + 1); for (int i = 1; i <= r; i++) s += a.P[o + Math.Min(W - 1, i)]; for (int x = 0; x < W; x++) { b.P[o + x] = s / (2 * r + 1); s += a.P[o + Math.Min(W - 1, x + r + 1)] - a.P[o + Math.Max(0, x - r)]; } });
        Parallel.For(0, W, Par, x => { var s = b.P[x] * (r + 1); for (int i = 1; i <= r; i++) s += b.P[Math.Min(H - 1, i) * W + x]; for (int y = 0; y < H; y++) { a.P[y * W + x] = s / (2 * r + 1); s += b.P[Math.Min(H - 1, y + r + 1) * W + x] - b.P[Math.Max(0, y - r) * W + x]; } });
      }
      return a;
    }
  }

  // --- shapes ----------------------------------------------------------------
  public sealed class Mesh {
    public int Mat; public List<Vector3> LP = new List<Vector3>(), LN = new List<Vector3>(); public List<Vector4> LC = new List<Vector4>(); public List<int> LI = new List<int>();
    public Vector3[] P, N; public Vector4[] C; public int[] I; public Vector3 Mid; public float Size;
    public Mesh(int mat) { Mat = mat; }
    public int Add(Vector3 p, Vector3 n, Vector3 c, float x) { LP.Add(p); LN.Add(n); LC.Add(new Vector4(c, x)); return LP.Count - 1; }
    public void Tri(int a, int b, int c) { LI.Add(a); LI.Add(b); LI.Add(c); }
    public void Quad(int a, int b, int c, int d) { Tri(a, b, c); Tri(a, c, d); }
    public Mesh Done() {
      P = LP.ToArray(); N = LN.ToArray(); C = LC.ToArray(); I = LI.ToArray(); LP = LN = null; LC = null; LI = null;
      var lo = new Vector3(1e9f); var hi = -lo; foreach (var p in P) { lo = Vector3.Min(lo, p); hi = Vector3.Max(hi, p); } Mid = (lo + hi) / 2;
      foreach (var p in P) Size = Math.Max(Size, (p - Mid).Length()); return this;
    }
    /// A round limb along `path`; `bark` gives the colour at a place along and around it.
    public void Tube(IList<Vector3> path, IList<float> radius, int sides, Func<float, float, Vector4> bark, float rough) {
      int from = LP.Count, n = path.Count; var side = V(1, 0, 0);
      for (int i = 0; i < n; i++) {
        var along = Vector3.Normalize(path[Math.Min(n - 1, i + 1)] - path[Math.Max(0, i - 1)]);
        side -= along * Vector3.Dot(side, along); if (side.LengthSquared() < 1e-4f) side = Vector3.Cross(along, V(.3f, .2f, 1)); side = Vector3.Normalize(side); var other = Vector3.Cross(along, side);
        for (int k = 0; k < sides; k++) {
          float a = 6.2831853f * k / sides; var o = side * Cos(a) + other * Sin(a); float r = radius[i] * (1 + rough * N3(k * 1.7f + 3, i * .9f, from * .01f));
          var c = bark(i / (n - 1f), k / (float)sides); Add(path[i] + o * r, o, V(c.X, c.Y, c.Z), c.W);
        }
      }
      for (int i = 0; i + 1 < n; i++) for (int k = 0; k < sides; k++) { int a = from + i * sides + k, b = from + i * sides + (k + 1) % sides; Quad(a, b, b + sides, a + sides); }
    }
  }
  /// A shape standing in the scene. X, Y and Z are where its own axes point, with its size in them.
  public struct Inst {
    public Mesh M; public Vector3 At, X, Y, Z, Tint; public bool Shadow;
    public Inst(Mesh m, Vector3 at, float size, float yaw) { M = m; At = at; float c = Cos(yaw) * size, s = Sin(yaw) * size; X = new Vector3(c, 0, s); Y = new Vector3(0, size, 0); Z = new Vector3(-s, 0, c); Tint = Vector3.One; Shadow = true; }
    public Vector3 Point(Vector3 p) { return At + X * p.X + Y * p.Y + Z * p.Z; }
    public Vector3 Dir(Vector3 p) { return X * p.X + Y * p.Y + Z * p.Z; }
  }
  /// The heights of a stretch of ground, as many small shapes, so far ones are skipped quickly.
  public static void Ground(List<Inst> into, int mat, int nx, int nz, Func<int, int, Vector3> at, Func<int, int, Vector4> colour) {
    var p = new Vector3[(nx + 1) * (nz + 1)]; Parallel.For(0, nz + 1, Par, j => { for (int i = 0; i <= nx; i++) p[j * (nx + 1) + i] = at(i, j); });
    var nn = new Vector3[p.Length]; Parallel.For(0, nz + 1, Par, j => { for (int i = 0; i <= nx; i++) { var a = p[j * (nx + 1) + Math.Min(nx, i + 1)] - p[j * (nx + 1) + Math.Max(0, i - 1)]; var b = p[Math.Min(nz, j + 1) * (nx + 1) + i] - p[Math.Max(0, j - 1) * (nx + 1) + i]; var n = Vector3.Normalize(Vector3.Cross(b, a)); nn[j * (nx + 1) + i] = n.Y < 0 ? -n : n; } });
    const int T = 48;
    for (int tz = 0; tz < nz; tz += T) for (int tx = 0; tx < nx; tx += T) {
      var m = new Mesh(mat); int w = Math.Min(T, nx - tx), d = Math.Min(T, nz - tz);
      for (int j = 0; j <= d; j++) for (int i = 0; i <= w; i++) { int o = (tz + j) * (nx + 1) + tx + i; var c = colour(tx + i, tz + j); m.Add(p[o], nn[o], V(c.X, c.Y, c.Z), c.W); }
      for (int j = 0; j < d; j++) for (int i = 0; i < w; i++) { int a = j * (w + 1) + i; m.Quad(a, a + 1, a + w + 2, a + w + 1); }
      into.Add(new Inst(m.Done(), Vector3.Zero, 1, 0));
    }
  }

  // --- the camera and the light ----------------------------------------------
  /// What one pixel sees.
  public struct Surf { public Vector3 P, N, C, V, Tint; public float X, Lit, D; public int Mat; public bool Back; }
  public delegate Vector3 Shader(ref Surf s);
  struct View { public bool Flat; public Vector3 Eye, Rt, Up, Fw; public float F, Cx, Cy, Sx, Sy, Near; public int W, H;
    public Vector3 Place(Vector3 p) { p -= Eye; float x = Vector3.Dot(p, Rt), y = Vector3.Dot(p, Up), z = Vector3.Dot(p, Fw); if (Flat) return new Vector3(Cx + F * x, Cy - F * y, -z); if (z < Near) return new Vector3(0, 0, -1); float w = 1 / z; return new Vector3(Cx + F * (x * w) + Sx, Cy - F * (y * w) + Sy, w); } }
  sealed class Buf { public int W, H; public float[] Z; public int[] Who, Tri; public Buf(int w, int h, bool ids) { W = w; H = h; Z = new float[w * h]; if (ids) { Who = new int[w * h]; Tri = new int[w * h]; } } }
  /// A square of the scene that casts shadows: its middle and how far it reaches.
  public struct Shade { public Vector3 Mid; public float Reach; public int Size; public Shade(Vector3 m, float r, int s) { Mid = m; Reach = r; Size = s; } }

  public sealed class Stage {
    public List<Inst> Things = new List<Inst>();
    public Vector3 Eye = V(0, 1.7f, 0); public float Turn = 0, Horizon = 540, Lens = 1500; // focal length in the 1920-wide picture's pixels
    public float Focus = 0, Blur = 0; // distance in focus, and the lens's radius
    public Vector3 Sun = Vector3.Normalize(V(-1, .5f, 1)); public float SunSize = .01f; public List<Shade> Shades = new List<Shade>(); public float Bias = .02f;
    public Shader Paint; public float Near = .05f;
    public Vector3 Fw { get { return V(Sin(Turn), 0, Cos(Turn)); } }
    public Vector3 Rt { get { return V(Cos(Turn), 0, -Sin(Turn)); } }
    /// The way a place in the 1920 x 1080 picture looks.
    public Vector3 Ray(float x, float y) { return Vector3.Normalize(Fw + Rt * ((x - 960) / Lens) + V(0, (Horizon - y) / Lens, 0)); }
    public Vector2 Seen(Vector3 p) { p -= Eye; float z = Vector3.Dot(p, Fw); return new Vector2(960 + Lens * Vector3.Dot(p, Rt) / z, Horizon - Lens * p.Y / z); }

    static bool Reach(ref View v, ref Inst t, out float top, out float bottom) {
      var c = v.Place(t.Point(t.M.Mid)); float r = t.M.Size * Math.Max(t.X.Length(), Math.Max(t.Y.Length(), t.Z.Length())); top = 0; bottom = v.H;
      if (v.Flat) { r *= v.F; top = c.Y - r; bottom = c.Y + r; return bottom >= 0 && top <= v.H && c.X + r >= 0 && c.X - r <= v.W; }
      float z = Vector3.Dot(t.Point(t.M.Mid) - v.Eye, v.Fw); if (z + r < v.Near) return false; if (z - r < v.Near * 2 || z < r * 1.5f) return true;
      r = 1.4f * v.F * r / (z - r); top = c.Y - r; bottom = c.Y + r; return bottom >= 0 && top <= v.H && c.X + r >= 0 && c.X - r <= v.W;
    }
    static void Raster(Buf b, View v, Inst[] ts, bool shadow) {
      for (int i = 0; i < b.Z.Length; i++) b.Z[i] = v.Flat ? -1e30f : 0; if (b.Who != null) for (int i = 0; i < b.Who.Length; i++) b.Who[i] = -1;
      const int BANDS = 12; int W = b.W;
      Parallel.For(0, BANDS, Par, band => {
        int y0 = b.H * band / BANDS, y1 = b.H * (band + 1) / BANDS; var s = new Vector3[4096]; float[] Z = b.Z;
        for (int q = 0; q < ts.Length; q++) {
          if (shadow && !ts[q].Shadow) continue; float top, bottom; if (!Reach(ref v, ref ts[q], out top, out bottom) || bottom < y0 || top > y1) continue;
          var t = ts[q]; var m = t.M; if (s.Length < m.P.Length) s = new Vector3[m.P.Length]; for (int i = 0; i < m.P.Length; i++) s[i] = v.Place(t.Point(m.P[i]));
          var I = m.I;
          for (int k = 0; k < I.Length; k += 3) {
            var a = s[I[k]]; var d = s[I[k + 1]]; var c = s[I[k + 2]]; if (!v.Flat && (a.Z <= 0 || d.Z <= 0 || c.Z <= 0)) continue;
            float lx = Math.Min(a.X, Math.Min(d.X, c.X)), hx = Math.Max(a.X, Math.Max(d.X, c.X)), ly = Math.Min(a.Y, Math.Min(d.Y, c.Y)), hy = Math.Max(a.Y, Math.Max(d.Y, c.Y));
            if (hy < y0 || ly > y1 || hx < 0 || lx > W) continue;
            int px0 = Math.Max(0, (int)Math.Ceiling(lx - .5f)), px1 = Math.Min(W - 1, (int)Math.Floor(hx - .5f)), py0 = Math.Max(y0, (int)Math.Ceiling(ly - .5f)), py1 = Math.Min(y1 - 1, (int)Math.Floor(hy - .5f));
            if (px0 > px1 || py0 > py1) continue;
            float area = (d.X - a.X) * (c.Y - a.Y) - (d.Y - a.Y) * (c.X - a.X); if (area == 0) continue; float inv = 1 / area;
            float ux = (c.Y - a.Y) * inv, uy = -(c.X - a.X) * inv, vx = -(d.Y - a.Y) * inv, vy = (d.X - a.X) * inv; // barycentric steps of d and c
            for (int y = py0; y <= py1; y++) {
              float fx = px0 + .5f - a.X, fy = y + .5f - a.Y; float u = fx * ux + fy * uy, w = fx * vx + fy * vy; int o = y * W + px0;
              for (int x = px0; x <= px1; x++, o++, u += ux, w += vx) {
                if (u < 0 || w < 0 || u + w > 1) continue; float z = a.Z + (d.Z - a.Z) * u + (c.Z - a.Z) * w;
                if (z > Z[o]) { Z[o] = z; if (b.Who != null) { b.Who[o] = q; b.Tri[o] = k; } }
              }
            }
          }
        }
      });
    }
    /// The things over nothing: their light, and in W how much of the pixel they cover.
    public Vector4[] Draw() {
      var ts = Things.ToArray(); int W = Kit.W, H = Kit.H; var acc = new Vector4[W * H]; var buf = new Buf(W, H, true); float k = W / 1920f;
      var maps = new Buf[Shades.Count]; var views = new View[Shades.Count];
      for (int pass = 0; pass < Passes; pass++) {
        float jx = (float)((.5 + pass * .7548776662) % 1), jy = (float)((.5 + pass * .5698402910) % 1); double la = pass * 2.399963, lr = Math.Sqrt((pass + .5) / Passes);
        float ox = (float)(Math.Cos(la) * lr) * Blur, oy = (float)(Math.Sin(la) * lr) * Blur;
        var v = new View { Rt = Rt, Up = V(0, 1, 0), Fw = Fw, F = Lens * k, Cx = 960 * k, Cy = Horizon * k, Near = Near, W = W, H = H }; v.Eye = Eye + Rt * ox + V(0, oy, 0);
        v.Sx = jx - .5f; v.Sy = jy - .5f; if (Focus > 0) { v.Sx += v.F * ox / Focus; v.Sy -= v.F * oy / Focus; }
        Raster(buf, v, ts, false);
        var sx = Vector3.Normalize(Vector3.Cross(Sun, Math.Abs(Sun.Y) > .95f ? V(1, 0, 0) : V(0, 1, 0))); var sy = Vector3.Cross(sx, Sun); double sa = pass * 2.399963 + 1.3, sr = Math.Sqrt(((pass * 7) % Passes + .5) / Passes) * SunSize;
        var sun = Vector3.Normalize(Sun + sx * (float)(Math.Cos(sa) * sr) + sy * (float)(Math.Sin(sa) * sr)); sx = Vector3.Normalize(sx - sun * Vector3.Dot(sx, sun)); sy = Vector3.Cross(sx, sun);
        for (int i = 0; i < maps.Length; i++) {
          var h = Shades[i]; if (maps[i] == null) maps[i] = new Buf(h.Size, h.Size, false);
          views[i] = new View { Flat = true, Eye = h.Mid, Rt = sx, Up = sy, Fw = -sun, F = h.Size / (2 * h.Reach), Cx = h.Size / 2f + jy, Cy = h.Size / 2f + jx, W = h.Size, H = h.Size }; Raster(maps[i], views[i], ts, true);
        }
        Parallel.For(0, H, Par, y => {
          for (int x = 0; x < W; x++) {
            int o = y * W + x, q = buf.Who[o]; if (q < 0) continue; var t = ts[q]; var m = t.M; int tr = buf.Tri[o]; int i0 = m.I[tr], i1 = m.I[tr + 1], i2 = m.I[tr + 2];
            var a = v.Place(t.Point(m.P[i0])); var d = v.Place(t.Point(m.P[i1])); var c = v.Place(t.Point(m.P[i2])); float inv = 1 / ((d.X - a.X) * (c.Y - a.Y) - (d.Y - a.Y) * (c.X - a.X));
            float fx = x + .5f - a.X, fy = y + .5f - a.Y; float u = (fx * (c.Y - a.Y) - fy * (c.X - a.X)) * inv, w = (fy * (d.X - a.X) - fx * (d.Y - a.Y)) * inv; float g = (1 - u - w) * a.Z; u *= d.Z; w *= c.Z; float all = 1 / (g + u + w); g *= all; u *= all; w *= all;
            var s = new Surf(); s.P = t.Point(m.P[i0] * g + m.P[i1] * u + m.P[i2] * w); s.N = Vector3.Normalize(t.Dir(m.N[i0] * g + m.N[i1] * u + m.N[i2] * w)); var col = m.C[i0] * g + m.C[i1] * u + m.C[i2] * w; s.C = V(col.X, col.Y, col.Z); s.X = col.W; s.Tint = t.Tint; s.Mat = m.Mat;
            s.V = v.Eye - s.P; s.D = s.V.Length(); s.V /= s.D; if (Vector3.Dot(s.N, s.V) < 0) { s.N = -s.N; s.Back = true; }
            s.Lit = 1; for (int i = 0; i < maps.Length; i++) { var sp = views[i].Place(s.P + s.N * Bias); if (sp.X < 1 || sp.Y < 1 || sp.X > maps[i].W - 2 || sp.Y > maps[i].H - 2) continue; int X = (int)(sp.X - .5f), Y = (int)(sp.Y - .5f); float U = sp.X - .5f - X, VV = sp.Y - .5f - Y; int O = Y * maps[i].W + X; var Z = maps[i].Z; float z = sp.Z + Bias; s.Lit = ((z >= Z[O] ? 1 - U : 0) + (z >= Z[O + 1] ? U : 0)) * (1 - VV) + ((z >= Z[O + maps[i].W] ? 1 - U : 0) + (z >= Z[O + maps[i].W + 1] ? U : 0)) * VV; break; }
            var r = Paint(ref s); r = Vector3.Min(Vector3.Max(r, Vector3.Zero), new Vector3(60)); acc[o] += new Vector4(r, 1);
          }
        });
      }
      for (int i = 0; i < acc.Length; i++) acc[i] /= Passes; return acc;
    }
  }
  public static void Over(Img back, Vector4[] front) { for (int i = 0; i < front.Length; i++) { var f = front[i]; back.P[i] = back.P[i] * (1 - f.W) + V(f.X, f.Y, f.Z); } }

  // --- from light to a picture -----------------------------------------------
  /// A little glow about what is bright, as a lens and the eye give it.
  public static void Bloom(Img m, float amount) {
    int w = m.W / 4, h = m.H / 4; var s = new Img(w, h); Parallel.For(0, h, Par, y => { for (int x = 0; x < w; x++) { var a = Vector3.Zero; for (int j = 0; j < 4; j++) for (int i = 0; i < 4; i++) a += Vector3.Min(m.P[(y * 4 + j) * m.W + x * 4 + i], new Vector3(12)); s.P[y * w + x] = a / 16; } });
    float k = m.W / 1920f; var b1 = s.Blur(3 * k); var b2 = s.Blur(12 * k); var b3 = s.Blur(45 * k);
    Parallel.For(0, m.H, Par, y => { for (int x = 0; x < m.W; x++) { float u = (x + .5f) / 4 - .5f, v = (y + .5f) / 4 - .5f; var g = b1.At(u, v) * .45f + b2.At(u, v) * .33f + b3.At(u, v) * .22f; int o = y * m.W + x; m.P[o] = m.P[o] * (1 - amount) + g * amount; } });
  }
  static float Film(float x) { x = Math.Max(0, x); return x * (2.43f * x + .10f) / (x * (2.26f * x + .59f) + .14f); } // soft shoulder and toe
  static float Enc(float c) { return c <= .0031308f ? c * 12.92f : 1.055f * Pow(c, 1 / 2.4f) - .055f; }
  /// Tone, a breath of grain against banding, and the JPEG with its thumbnail.
  public static void Save(Img m, string folder, string name, float exposure, float saturation, float grain) {
    var bytes = new byte[m.W * m.H * 3]; double total = 0;
    for (int y = 0; y < m.H; y++) for (int x = 0; x < m.W; x++) {
      var c = m.P[y * m.W + x] * exposure; float l = Lum(c); c = Vector3.Max(Vector3.Zero, new Vector3(l) + (c - new Vector3(l)) * saturation);
      var t = V(Film(c.X), Film(c.Y), Film(c.Z)); float e0 = Enc(Sat(t.X)), e1 = Enc(Sat(t.Y)), e2 = Enc(Sat(t.Z));
      float n = (Hash(x, y, 1) + Hash(x, y, 2) - 1) * grain; int o = (y * m.W + x) * 3;
      bytes[o + 2] = B(e0, n + (Hash(x, y, 3) - .5f) * .6f); bytes[o + 1] = B(e1, n + (Hash(x, y, 4) - .5f) * .6f); bytes[o] = B(e2, n + (Hash(x, y, 5) - .5f) * .6f); total += e0 * .3 + e1 * .59 + e2 * .11;
    }
    using (var bmp = new Bitmap(m.W, m.H, PixelFormat.Format24bppRgb)) {
      var d = bmp.LockBits(new Rectangle(0, 0, m.W, m.H), ImageLockMode.WriteOnly, bmp.PixelFormat); for (int y = 0; y < m.H; y++) Marshal.Copy(bytes, y * m.W * 3, d.Scan0 + y * d.Stride, m.W * 3); bmp.UnlockBits(d);
      string file = Path.Combine(folder, name + ".jpg"); int q = 95; byte[] jpg; do { jpg = Jpeg(bmp, q); q--; } while (jpg.Length > 330000 && q > 60); File.WriteAllBytes(file, jpg);
      Console.WriteLine("{0}: {1} KB at quality {2}, mean {3:0.000}", name, jpg.Length / 1000, q + 1, total / (m.W * m.H));
      Directory.CreateDirectory(Path.Combine(folder, "thumbs"));
      using (var small = new Bitmap(320, 180, PixelFormat.Format24bppRgb)) { using (var g = Graphics.FromImage(small)) using (var at = new ImageAttributes()) { at.SetWrapMode(WrapMode.TileFlipXY); g.InterpolationMode = InterpolationMode.HighQualityBicubic; g.PixelOffsetMode = PixelOffsetMode.HighQuality; g.DrawImage(bmp, new Rectangle(0, 0, 320, 180), 0, 0, m.W, m.H, GraphicsUnit.Pixel, at); } File.WriteAllBytes(Path.Combine(folder, "thumbs", name + ".jpg"), Jpeg(small, 88)); }
    }
  }
  static byte B(float e, float n) { float v = e * 255 + n + .5f; return (byte)(v < 0 ? 0 : v > 255 ? 255 : v); }
  static byte[] Jpeg(Bitmap b, int q) { var e = new EncoderParameters(1); e.Param[0] = new EncoderParameter(System.Drawing.Imaging.Encoder.Quality, (long)q); using (var s = new MemoryStream()) { b.Save(s, Array.Find(ImageCodecInfo.GetImageEncoders(), c => c.MimeType == "image/jpeg"), e); return s.ToArray(); } }
}
