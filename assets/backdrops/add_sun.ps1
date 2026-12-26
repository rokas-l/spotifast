# Paints the low sun into Palm beach and Ocean sunset, above its reflection.
# Run it once on pictures that have none:
#   powershell -File add_sun.ps1 -From folder -Out folder
param([Parameter(Mandatory)][string]$From, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Drawing.Imaging; using System.Drawing.Drawing2D; using System.Runtime.InteropServices;
public static class Sun {
  static double Lin(double v) { return Math.Pow(v/255,2.2); }
  static double Ease(double a,double b,double v) { v=Math.Max(0,Math.Min(1,(v-a)/(b-a))); return v*v*(3-2*v); }
  // cx, sea: where the reflection meets the horizon; up: the sun's middle above it.
  public static void Add(string from,string big,string small,double cx,double sea,double up,double r) {
    using(var src=new Bitmap(from)) using(var b=new Bitmap(src.Width,src.Height,PixelFormat.Format24bppRgb)) {
      using(var g=Graphics.FromImage(b)) g.DrawImage(src,new Rectangle(0,0,b.Width,b.Height));
      var d=b.LockBits(new Rectangle(0,0,b.Width,b.Height),ImageLockMode.ReadWrite,PixelFormat.Format24bppRgb); var p=new byte[d.Stride*b.Height]; Marshal.Copy(d.Scan0,p,0,p.Length);
      double cy=sea-up; double[] disc={Lin(255),Lin(240),Lin(206)}, halo={Lin(255),Lin(196),Lin(128)}; var rnd=new Random(3);
      for(int y=0;y<b.Height;y++) for(int x=0;x<b.Width;x++) { int i=y*d.Stride+x*3; double[] c={Lin(p[i+2]),Lin(p[i+1]),Lin(p[i])}; double lum=c[0]*.3+c[1]*.6+c[2]*.1;
        double dx=x-cx, dy=y-cy, q=Math.Sqrt(dx*dx+dy*dy), sky=Ease(sea+1,sea-1,y);
        double open=Ease(.06,.20,lum);                               // dark palms stay in front of the light
        double glow=.62*Math.Exp(-q/(r*1.5))+.26*Math.Exp(-q/(r*5.5)); glow*=sky*open+(1-sky)*.35*Math.Exp(-Math.Pow(dx/(r*5),2));
        for(int k=0;k<3;k++) c[k]=1-(1-c[k])*(1-Math.Min(.95,halo[k]*glow));
        double flat=1-.05*Ease(-r,r,dy), a=Ease(r+1.3,r-1.3,q)*sky*open; for(int k=0;k<3;k++) c[k]+=(disc[k]*(k==0?1:flat)-c[k])*a;
        double n=(rnd.NextDouble()-.5)*2.2; for(int k=0;k<3;k++) p[i+2-k]=(byte)Math.Max(0,Math.Min(255,Math.Pow(c[k],1/2.2)*255+n+.5)); }
      Marshal.Copy(p,0,d.Scan0,p.Length); b.UnlockBits(d); Save(b,b.Width,b.Height,big,90); Save(b,320,180,small,86); } }
  static void Save(Bitmap full,int w,int h,string path,long q) { using(var b=new Bitmap(w,h,PixelFormat.Format24bppRgb)) { using(var g=Graphics.FromImage(b)) { g.InterpolationMode=InterpolationMode.HighQualityBicubic; g.PixelOffsetMode=PixelOffsetMode.HighQuality; g.DrawImage(full,new Rectangle(0,0,w,h)); }
    foreach(var c in ImageCodecInfo.GetImageEncoders()) if(c.MimeType=="image/jpeg") { var e=new EncoderParameters(1); e.Param[0]=new EncoderParameter(System.Drawing.Imaging.Encoder.Quality,q); b.Save(path,c,e); } } }
}
'@
$null = New-Item -ItemType Directory -Force (Join-Path $Out 'thumbs')
$From = (Resolve-Path $From).Path; $Out = (Resolve-Path $Out).Path
[Sun]::Add("$From\palm_beach.jpg", "$Out\palm_beach.jpg", "$Out\thumbs\palm_beach.jpg", 814, 706, 50, 36)
[Sun]::Add("$From\ocean_sunset.jpg", "$Out\ocean_sunset.jpg", "$Out\thumbs\ocean_sunset.jpg", 1105, 638, 54, 38)
