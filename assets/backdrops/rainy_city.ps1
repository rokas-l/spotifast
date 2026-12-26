# Draws the Rainy city background: a skyline across a river, in the rain.
# Everything is made here from code; no other pictures are used.
#   powershell -File rainy_city.ps1 -Out folder
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Drawing.Imaging; using System.Drawing.Drawing2D; using System.Runtime.InteropServices;
public static class City {
  const int W = 2880, H = 1620; const int Shore = 1070;      // 1.5x, scaled down at the end
  static float[] px = new float[W*H*3], light = new float[W*H*3];
  static Random rnd = new Random(41);
  static double R() { return rnd.NextDouble(); }
  static double R(double a, double b) { return a + (b-a)*R(); }
  static double Hash(int x, int y) { unchecked { uint h = (uint)(x*374761393 + y*668265263); h = (h^(h>>13))*1274126177u; return ((h^(h>>16)) & 0xffffff)/16777216.0; } }
  static double Noise(double x, double y) { int i=(int)Math.Floor(x), j=(int)Math.Floor(y); double u=x-i, v=y-j; u=u*u*(3-2*u); v=v*v*(3-2*v);
    return (Hash(i,j)*(1-u)+Hash(i+1,j)*u)*(1-v)+(Hash(i,j+1)*(1-u)+Hash(i+1,j+1)*u)*v; }
  static double Fbm(double x, double y, int n) { double s=0,a=.5; for(int k=0;k<n;k++){ s+=a*Noise(x,y); x=x*2.03+17; y=y*2.03+9; a*=.5; } return s; }
  static double[] C(int h) { return new[]{ Math.Pow((h>>16&255)/255.0,2.2), Math.Pow((h>>8&255)/255.0,2.2), Math.Pow((h&255)/255.0,2.2) }; }
  static double[] Mix(double[] a, double[] b, double t) { t=Math.Max(0,Math.Min(1,t)); return new[]{a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t,a[2]+(b[2]-a[2])*t}; }
  static void Put(int x,int y,double[] c,double a) { if(x<0||y<0||x>=W||y>=H) return; int i=(y*W+x)*3; for(int k=0;k<3;k++) px[i+k]+=(float)((c[k]-px[i+k])*a); }
  static void Glow(int x,int y,double[] c,double a) { if(x<0||y<0||x>=W||y>=H) return; int i=(y*W+x)*3; for(int k=0;k<3;k++) light[i+k]+=(float)(c[k]*a); }
  static double[] air = C(0x4b5468), low = C(0x7d6a68);
  // The colour of the misty air at a height: warm by the streets.
  static double[] Air(int y) { double t=Math.Max(0,Math.Min(1,(y-420)/650.0)); return Mix(C(0x2d3549), Mix(air,low,Math.Pow(t,2.2)*.75), t); }
  static void Rect(int x0,int y0,int x1,int y1,double[] c,double haze) { for(int y=Math.Max(0,y0);y<Math.Min(y1,Shore);y++){ var d=Mix(c,Air(y),haze); for(int x=x0;x<x1;x++) Put(x,y,d,1); } }
  static double[][] warm = { C(0xffc27a), C(0xffd49a), C(0xffb262), C(0xffe2b8), C(0xf4c795) }, cool = { C(0xcfe0ee), C(0xb9d2e6), C(0xe4ecee) };

  static void Building(int x0,int w,int top,double haze,int cw,int ch,double lit,double shine) {
    var wall = Mix(C(0x1b2130), C(new[]{0x2c2a31,0x232c3a,0x332c2e,0x1f2a33}[rnd.Next(4)]), R());
    int kind = rnd.Next(4), x1=x0+w;
    // Stepped tops, and what stands on roofs.
    int steps = haze>.3 && w>90 ? rnd.Next(3) : rnd.Next(2), sx=x0, ex=x1, y=top;
    for(int s=steps;s>0;s--) { int cut=(int)(w*.13*s), hgt=(int)(R(.6,1.4)*ch*3); Rect(x0+cut,y,x1-cut,y+hgt+1,Mix(wall,C(0x3a4254),.15),haze); Windows(x0+cut,x1-cut,y+ch,y+hgt,cw,ch,haze,lit,shine,kind); y+=hgt; }
    int peak=top;
    if(R()<.5) { int tw=(int)R(10,24), th=(int)R(14,30), tx=(int)R(x0+w*.3,x1-w*.3); Rect(tx,peak-th,tx+tw,peak,wall,haze); for(int k=0;k<tw/2;k++) Rect(tx+k,peak-th-k/2-1,tx+tw-k,peak-th,wall,haze); }
    else Rect((int)(x0+w*.35),peak-(int)R(8,20),(int)(x0+w*.65),peak,wall,haze);
    if(R()<.28) { int ax=(int)(x0+w*R(.4,.6)), ah=(int)R(40,120); for(int k=0;k<ah;k++) for(int d=0;d<(k>ah*.6?3:2);d++) Put(ax+d,peak-ah+k,Mix(wall,Air(peak),haze),.85); for(int a=-2;a<=2;a++) for(int b=-2;b<=2;b++) { Put(ax+a,peak-ah+b,C(0xff5a48),.8*(1-haze)); Glow(ax+a,peak-ah+b,C(0xff3a28),.8*(1-haze)); } }
    for(int yy=Math.Max(0,y);yy<Shore;yy++) for(int xx=x0;xx<x1;xx++) {
      double side=(xx-x0)/(double)w, n=Fbm(xx*.02+x0,yy*.008,3)-.45;
      var c=Mix(wall,C(0x090c14),.15+.35*side); for(int k=0;k<3;k++) c[k]=Math.Max(0,c[k]*(1+n*.9));
      if(xx-x0<2) c=Mix(c,air,.4);                                  // wet edge
      Put(xx,yy,Mix(c,Air(yy),haze+.10*(yy-y)/(double)(Shore-y+1)),1); }
    if(kind==1) for(int xx=x0+cw/2;xx<x1;xx+=cw*3) Rect(xx,y,xx+2,Shore,Mix(wall,C(0x000000),.35),haze);
    Windows(x0,x1,y+ch,Shore-ch,cw,ch,haze,lit,shine,kind);
  }
  static void Windows(int x0,int x1,int y0,int y1,int cw,int ch,double haze,double lit,double shine,int kind) {
    int cols=(x1-x0-cw/2)/cw, off=(x1-x0-cols*cw)/2, id=rnd.Next(9999); double tone=R();
    for(int r=0;y0+r*ch<y1;r++) { double floor=Hash(id,r); bool office=floor>.90; double level=lit*(.35+1.5*Noise(r*.35+id,3.3));
      for(int c=0;c<cols;c++) {
        double h=Hash(id+c*7,r*13+5), h2=Hash(id+c*3,r*29+1), h3=Hash(c+id,r+77);
        int wx=x0+off+c*cw+Math.Max(1,cw/5), wy=y0+r*ch, ww=Math.Max(2,cw-2*Math.Max(1,cw/5)), wh=Math.Max(3,(int)(ch*(kind==2?.72:.56)));
        bool on = office ? h<.8 : h<level*(.5+Noise(c*.5+id,r*.4));
        var glass=Mix(C(0x0c111c),C(0x46546c),.25+.4*h2*Math.Max(0,1-r/40.0));
        for(int y=0;y<wh;y++) for(int x=0;x<ww;x++) {
          if(!on) { Put(wx+x,wy+y,Mix(glass,Air(wy+y),haze),.8); continue; }
          var col = office||tone>.82 ? cool[(int)(h2*2.99)] : warm[(int)(h2*4.99)];
          double b=(.30+.70*h3)*(.72+.28*(1-y/(double)wh));
          if(h>.0 && h2>.55 && y<wh*(h3*.75)) b*=.45;               // blinds
          if(ww>6 && x==ww/2) b*=.35;                                // frame
          if(ww>5 && h3>.45 && (x<ww*.22||x>ww*.8)) b*=.55;          // curtains
          double a=b*shine*(1-haze*.75); Put(wx+x,wy+y,Mix(Air(wy+y),col,Math.Min(1,a*1.15)),1); Glow(wx+x,wy+y,col,a*.55);
        } } } }

  static void Blur(float[] p,int r) { var t=new float[Math.Max(W,H)*3];
    for(int pass=0;pass<2;pass++) { for(int y=0;y<H;y++) Line(p,y*W*3,3,W,r,t); for(int x=0;x<W;x++) Line(p,x*3,W*3,H,r,t); } }
  static void Line(float[] p,int at,int step,int n,int r,float[] t) { for(int k=0;k<3;k++) { double s=0; for(int i=-r;i<=r;i++) s+=p[at+Math.Max(0,Math.Min(n-1,i))*step+k];
      for(int i=0;i<n;i++) { t[i]=(float)(s/(2*r+1)); s+=p[at+Math.Min(n-1,i+r+1)*step+k]-p[at+Math.Max(0,i-r)*step+k]; } for(int i=0;i<n;i++) p[at+i*step+k]=t[i]; } }

  public static void Draw(string big,string small) {
    for(int y=0;y<H;y++) for(int x=0;x<W;x++) {                      // low cloud, lit from below
      double n=Fbm(x*.0016+Fbm(x*.001,y*.003,3)*1.4,y*.0046,6), t=Math.Min(1,y/(double)Shore);
      var c=Mix(C(0x1a2131),C(0x434b60),Math.Pow(t,1.3)); c=Mix(c,C(0x565c70),Math.Max(0,n-.38)*1.15*(1-.4*t)); c=Mix(c,C(0x86706e),Math.Pow(t,3)*.45); Put(x,y,c,1); }
    // Far to near. The towers gather right of the middle, clear of the lists.
    double[] haze={.84,.66,.44,.20,.04}; int[] cw={6,8,10,13,17}, ch={9,11,14,18,24};
    for(int l=0;l<5;l++) { int x=-(int)R(0,60); while(x<W) { int w=(int)R(new[]{44,60,84,110,150}[l],new[]{100,140,180,230,300}[l]);
        double u=(x+w/2.0)/W, core=Math.Exp(-Math.Pow((u-.66)/.20,2))+.55*Math.Exp(-Math.Pow((u-.24)/.13,2));
        double tall=new[]{250,270,230,170,95}[l]*(.6+.7*R())+core*new[]{470,400,300,150,30}[l]*R(.45,1.1);
        Building(x,w,Shore-(int)tall,haze[l],cw[l],ch[l],new[]{.38,.36,.34,.32,.34}[l],new[]{.75,.8,.85,.9,.95}[l]); x+=w+(int)(R()<.25?R(4,30):0); }
      for(int y=300;y<Shore;y++) for(int xx=0;xx<W;xx++) {           // mist between the rows
        double m=Fbm(xx*.0022+l*9,y*.006+l*5,4), a=Math.Max(0,m-.36)*1.0*Math.Pow(Math.Max(0,(y-300)/770.0),1.2)*(1-l*.19); Put(xx,y,Air(y),Math.Min(.6,a)); } }
    // The embankment: a stone wall, trees and lamps along it.
    for(int i=0;i<90;i++) { double cx=R(0,W), s=R(16,34), cy=Shore-14-s*.75; for(int k=0;k<420;k++) { double a=R(0,6.283), q=Math.Sqrt(R())*s; int bx=(int)(cx+Math.Cos(a)*q*1.15), by=(int)(cy+Math.Sin(a)*q*.8); for(int d=0;d<4;d++) for(int e=0;e<3;e++) Put(bx+d,by+e,Mix(C(0x0d1517),C(0x2b3530),R()*.6),.75); } }
    for(int y=Shore-16;y<Shore;y++) for(int x=0;x<W;x++) Put(x,y,Mix(C(0x14171d),C(0x3a3a3f),(y==Shore-16?1:.25)*(.6+.4*Fbm(x*.05,y*.2,2))),1);
    for(int x=38;x<W;x+=(int)R(96,190)) { int lx=x, ly=Shore-62; for(int y=ly;y<Shore-14;y++) for(int d=0;d<2;d++) Put(lx+d,y,C(0x0c0e12),1); for(int a=-4;a<=4;a++) for(int b=-4;b<=4;b++) if(a*a+b*b<18) { Put(lx+a,ly+b,C(0xffe3b4),1); Glow(lx+a,ly+b,C(0xffb865),5.5); } }
    var near=(float[])light.Clone(); Blur(near,5); var wide=(float[])light.Clone(); Blur(wide,38);
    for(int i=0;i<px.Length;i++) px[i]+=near[i]*.38f+wide[i]*.62f;
    // The river: the far bank upside down, broken up by ripples that grow nearer.
    var src=(float[])px.Clone();
    for(int y=Shore;y<H;y++) { double d=(y-Shore)/(double)(H-Shore), z=1/(d+.045); int smear=(int)(5+d*70);
      for(int x=0;x<W;x++) { double wx=(x-W/2)*z*.020, wy=z*13;
        double r1=Fbm(wx*.55+4,wy*2.1,4)-.47, r2=Noise(wx*2.6,wy*7.5)-.5, slope=r1*1.5+r2*.5;
        double[] s=new double[3]; for(int k=0;k<7;k++) { int sx=(int)(x+slope*(6+d*70)+(Hash(x,y*7+k)-.5)*(2+d*7)), sy=(int)(Shore-18-(y-Shore)*1.35-slope*(16+d*250)-(k-3)*smear/3.0);
          sx=Math.Max(0,Math.Min(W-1,sx)); sy=Math.Max(0,Math.Min(Shore-1,sy)); int i=(sy*W+sx)*3; for(int q=0;q<3;q++) s[q]+=src[i+q]/7; }
        double shade=.92-.20*d+slope*.60; var c=new[]{s[0]*shade,s[1]*shade*1.02,s[2]*shade*1.08}; c=Mix(c,C(0x141b28),.08+.26*d); if(d<.02) c=Mix(c,C(0x0b0e14),.55*(1-d/.02)); Put(x,y,c,1); } }
    // Rain in the distance: soft sheets, leaning a little.
    for(int y=0;y<H;y++) for(int x=0;x<W;x++) { double u=x+y*.10, s=Noise(u*.35,y*.012+Math.Floor(u*.35)*3.7)-.5, sheet=Fbm(u*.0035,y*.0012,3); Put(x,y,C(0x9aa5ba),Math.Max(0,.018+s*.040*sheet*1.6)); }
    using(var full=new Bitmap(W,H,PixelFormat.Format24bppRgb)) { var bd=full.LockBits(new Rectangle(0,0,W,H),ImageLockMode.WriteOnly,PixelFormat.Format24bppRgb); var row=new byte[bd.Stride];
      for(int y=0;y<H;y++) { for(int x=0;x<W;x++) { double g=(Hash(x*3+1,y*5+2)-.5)*.016; for(int k=0;k<3;k++) { double v=px[(y*W+x)*3+k]*1.15; v=v/(1+v*.28); v=Math.Pow(Math.Max(0,v),1/2.2)+g; row[x*3+2-k]=(byte)(Math.Max(0,Math.Min(1,v))*255+.5); } } Marshal.Copy(row,0,IntPtr.Add(bd.Scan0,y*bd.Stride),row.Length); } full.UnlockBits(bd);
      Save(full,1920,1080,big,84); Save(full,320,180,small,86); } }
  static void Save(Bitmap full,int w,int h,string path,long q) { using(var b=new Bitmap(w,h,PixelFormat.Format24bppRgb)) { using(var g=Graphics.FromImage(b)) { g.InterpolationMode=InterpolationMode.HighQualityBicubic; g.PixelOffsetMode=PixelOffsetMode.HighQuality; g.DrawImage(full,new Rectangle(0,0,w,h),0,0,W,H,GraphicsUnit.Pixel); }
    foreach(var c in ImageCodecInfo.GetImageEncoders()) if(c.MimeType=="image/jpeg") { var p=new EncoderParameters(1); p.Param[0]=new EncoderParameter(System.Drawing.Imaging.Encoder.Quality,q); b.Save(path,c,p); } } }
}
'@
$null = New-Item -ItemType Directory -Force (Join-Path $Out 'thumbs')
$Out = (Resolve-Path $Out).Path
[City]::Draw((Join-Path $Out 'rainy_city.jpg'), (Join-Path $Out 'thumbs\rainy_city.jpg'))
