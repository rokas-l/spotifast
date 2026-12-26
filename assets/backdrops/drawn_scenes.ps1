# Draws the Misty pines, Above the clouds and Fireflies backgrounds.
# Everything is made here from code; no other pictures are used.
#   powershell -File drawn_scenes.ps1 -Out folder [-Only misty_pines]
param([Parameter(Mandatory)][string]$Out, [string]$Only = '')
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Drawing.Imaging; using System.Drawing.Drawing2D; using System.Runtime.InteropServices;
public static class Scenes {
  const int W = 2880, H = 1620;                                    // 1.5x, scaled down at the end
  static float[] px = new float[W*H*3];
  static Random rnd = new Random(7);
  static double R(double a, double b) { return a + (b-a)*rnd.NextDouble(); }
  static double Clamp(double v) { return Math.Max(0, Math.Min(1, v)); }
  static double Ease(double a, double b, double v) { v=Clamp((v-a)/(b-a)); return v*v*(3-2*v); }
  static double Hash(int x, int y) { unchecked { uint h=(uint)(x*374761393 + y*668265263); h=(h^(h>>13))*1274126177u; return ((h^(h>>16)) & 0xffffff)/16777216.0; } }
  static double Noise(double x, double y) { int i=(int)Math.Floor(x), j=(int)Math.Floor(y); double u=x-i, v=y-j; u=u*u*(3-2*u); v=v*v*(3-2*v);
    return (Hash(i,j)*(1-u)+Hash(i+1,j)*u)*(1-v)+(Hash(i,j+1)*(1-u)+Hash(i+1,j+1)*u)*v; }
  static double Fbm(double x, double y, int n) { double s=0,a=.5; for(int k=0;k<n;k++){ s+=a*Noise(x,y); double z=x*1.62+y*1.18+17; y=y*1.62-x*1.18+9; x=z; a*=.5; } return s; }
  // Round lumps with creases between them, as clouds have.
  static double Puff(double x, double y, int n) { double s=0,a=.5; for(int k=0;k<n;k++){ s+=a*Math.Abs(2*Noise(x,y)-1); double z=x*1.62+y*1.18+31; y=y*1.62-x*1.18+5; x=z; a*=.5; } return s; }
  static double[] C(int h) { return new[]{ Math.Pow((h>>16&255)/255.0,2.2), Math.Pow((h>>8&255)/255.0,2.2), Math.Pow((h&255)/255.0,2.2) }; }
  static double[] Mix(double[] a, double[] b, double t) { t=Clamp(t); return new[]{a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t,a[2]+(b[2]-a[2])*t}; }
  static double[] Ramp(double t, params int[] c) { t=Clamp(t)*(c.Length-1); int i=Math.Min(c.Length-2,(int)t); return Mix(C(c[i]),C(c[i+1]),t-i); }
  static void Put(int x,int y,double[] c,double a) { if(x<0||y<0||x>=W||y>=H||a<=0) return; if(a>1)a=1; int i=(y*W+x)*3; for(int k=0;k<3;k++) px[i+k]+=(float)((c[k]-px[i+k])*a); }
  static void Add(int x,int y,double[] c,double a) { if(x<0||y<0||x>=W||y>=H) return; int i=(y*W+x)*3; for(int k=0;k<3;k++) px[i+k]+=(float)(c[k]*a); }

  // A conifer: a thin trunk and boughs that droop, each its own length.
  static void Pine(double cx,double foot,double tall,double[] dark,double[] edge,double lightFrom) {
    double lean=R(-.02,.02), full=R(.19,.27), top=foot-tall;
    for(int y=(int)Math.Max(0,top);y<Math.Min(H,foot);y++) { double t=(y-top)/tall, w=.4+tall*.007*t, core=tall*full*.30*Math.Pow(t,.9)*(t>.97?.2:1); double mid=cx+lean*(foot-y); for(int x=(int)(mid-core-1);x<=mid+core+1;x++) if(Math.Abs(x-mid)<w||Hash(x*3+(int)cx,y)<.86) Put(x,y,dark,Clamp(Math.Max(w,core)-Math.Abs(x-mid)+1)); }
    int boughs=(int)(26+tall*.62); for(int k=0;k<boughs;k++) { double t=Math.Pow((k+R(0,1))/boughs,.86)*.965+.012, y0=top+t*tall, mid=cx+lean*(foot-y0), side=rnd.Next(2)*2-1, face=R(.25,1);
      double reach=(tall*full*Math.Pow(t,.80)*R(.62,1.12)+1)*(.45+.55*face), drop=reach*R(.22,.50), thick=.8+tall*.011*(.5+t); int n=(int)(reach*1.3)+2; double lit=Clamp(side*lightFrom*.5+.35)*R(.2,1)*(1.15-t*.5);
      for(int i=0;i<n;i++) { double s=i/(double)n, x=mid+side*reach*s, y=y0+drop*Math.Pow(s,1.35)-reach*.10*Math.Max(0,s-.8)*5*.6, h=thick*(1.25-s)*(1+.7*Hash(i/2+k*31,7)); 
        for(int d=(int)-h/2;d<=h*1.5;d++) Put((int)x,(int)y+d,Mix(dark,edge,lit*(d<=0?.75:.12)*(.3+.7*s)),d>h?.55:.95); } } }

  static void MistyPines() {
    double sx=W*.63, sy=H*.36;
    for(int y=0;y<H;y++) for(int x=0;x<W;x++) { double t=y/(H*.62), n=Fbm(x*.0011+Fbm(x*.0008,y*.002,3),y*.0042,6);
      var c=Ramp(t,0x5d7390,0x8d9bb0,0xcdb9b4,0xeccbab); double d=Math.Sqrt(Math.Pow((x-sx)/1150,2)+Math.Pow((y-sy)/620,2));
      c=Mix(c,C(0xffe2b4),Math.Exp(-d*d*3.2)*.75); c=Mix(c,C(0xf3dccb),Ease(.44,.74,n)*.55); double disc=Math.Sqrt((x-sx)*(x-sx)+(y-sy)*(y-sy)); c=Mix(c,C(0xfff4dc),Ease(66,54,disc)*.9); Put(x,y,c,1); }
    const int L=8;
    for(int l=0;l<L;l++) { double q=l/(double)(L-1), basis=H*(.47+.50*Math.Pow(q,1.25)), swing=H*(.20-.055*q);
      var near=Ramp(q,0xb4b0b8,0x8f9cab,0x64798a,0x40586a,0x233b48,0x0f2028); var line=new double[W];
      double tilt=(l%2==0?1:-1)*.075*H*(1-q*.3), phase=l*13.7;
      for(int x=0;x<W;x++) { double u=x/(double)W; line[x]=basis+swing*(.52-Fbm(u*(2.2+q*1.4)+phase,phase,l<3?7:5))*1.7+tilt*(u-.5)*2*(q<.95?1:.4)+(q>.7?H*.05*Math.Exp(-Math.Pow((u-.5)/.22,2)):0); }
      if(l>=2) { double tall=new[]{0,0,15,30,58,108,205,350}[l]; double step=tall*(l>5?.17:.13); for(int row=0;row<(l>5?3:4);row++) for(double x=-tall*.3;x<W+tall*.3;x+=step*R(.5,1.7)) {
          int at=(int)Math.Max(0,Math.Min(W-1,x)); if(Fbm(x*.004+l*5,row,3)<.36&&row<2) continue; double back=1-row*.12;
          var d=Mix(near,Ramp(q-.1,0xb4b0b8,0x8f9cab,0x64798a,0x40586a,0x233b48,0x0f2028),row==0?.5:.12*(3-row));
          Pine(x,line[at]+tall*(.12+row*.20),tall*R(.62,1.12)*back,d,Mix(d,C(0xc9b3a4),.26*(1-q*.72)),x<sx?1:-1); } }
      for(int x=0;x<W;x++) for(int y=(int)Math.Max(0,line[x]);y<H;y++) { double down=(y-line[x]); if(l>=2&&down<new[]{0,0,3,6,10,18,60,70}[l]) continue; double tex=Fbm(x*.02+l*7,y*.03,4)-.47; var c=near; if(l<2) c=Mix(near,C(0xe7c3a0),Clamp((Fbm(x*.012+l*9,y*.02,5)-.45)*.9)); c=new[]{c[0]*(1+tex*.5),c[1]*(1+tex*.5),c[2]*(1+tex*.5)}; Put(x,y,c,1); }
      // Fog lies in the valley in front of this ridge.
      if(l<L-1) { double next=H*(.47+.50*Math.Pow((l+1)/(double)(L-1),1.25)); var fog=Ramp(q,0xe9cdb6,0xd5c3bf,0xb7b8c1,0x9aa8b6);
        for(int x=0;x<W;x++) for(int y=(int)(line[x]-60);y<H;y++) { double lift=Fbm(x*.0016+l*21,y*.0052+l,5); double a=Ease(line[x]+10,next+H*.05,y+(lift-.5)*430)*(.90-.42*q); Put(x,y,fog,a); } } }
    Finish("misty_pines",1.0,.10);
  }

  static void AboveClouds() {
    double mx=W*.67, my=H*.23; const int N=1536; var h=new float[N*N];
    for(int j=0;j<N;j++) for(int i=0;i<N;i++) { double x=i/64.0, y=j/64.0, wx=Fbm(x*.5,y*.5,3)*1.2; double big=Fbm(x*.22+3,y*.22+8,3), p=1-Puff(x*.62+wx,y*.62+wx*.7,6)*1.25; h[j*N+i]=(float)(Ease(.28,.72,big)*.95+p*.62); }
    for(int y=0;y<H;y++) for(int x=0;x<W;x++) { double t=y/(H*.52); var c=Ramp(t,0x070d1f,0x0e1a36,0x1c3157,0x42567c); double dx=x-mx, dy=y-my, d=Math.Sqrt(dx*dx+dy*dy);
      c=Mix(c,C(0x6f97e0),Math.Exp(-d/300)*.46); double wisp=Fbm(x*.0012+4,y*.009,6); c=Mix(c,C(0x6d82a8),Ease(.50,.78,wisp)*.30*Ease(.2,.9,t)); Put(x,y,c,1); }
    for(int k=0;k<2600;k++) { int x=(int)R(2,W-2), y=(int)(Math.Pow(R(0,1),1.3)*H*.50); double b=Math.Pow(R(0,1),11)*1.7+.09; b*=1-Ease(.25,.5,y/(double)H)*.8; var s=Mix(C(0xbfd3ff),C(0xffe6c8),R(0,1)); Add(x,y,s,b); if(b>.35) for(int a=-1;a<=1;a++) for(int e=-1;e<=1;e++) Add(x+a,y+e,s,b*.32); }
    int r=62; for(int y=(int)my-r-2;y<=my+r+2;y++) for(int x=(int)mx-r-2;x<=mx+r+2;x++) { double d=Math.Sqrt((x-mx)*(x-mx)+(y-my)*(y-my)); double sea=Fbm(x*.022,y*.022,4); Put(x,y,Mix(C(0xf6f1e4),C(0xc6c8d2),Ease(.36,.68,sea)*.62),Ease(r+1,r-1,d)); }
    // A sea of cloud, seen from just above it: near to far, one column at a time.
    double eye=3.05, horizon=H*.445, scale=H*.62;
    for(int x=0;x<W;x++) { int floor=H; double across=(x-W*.5)/(H*.85), z=1.35;
      while(z<62&&floor>0) { double wx=across*z*22+700, wz=z*22; double here=At(h,N,wx,wz); int y=(int)(horizon+(eye-here*1.15)/z*scale);
        if(y<floor) { double e=1.6+z*.12, gx=(At(h,N,wx+e*4,wz)-At(h,N,wx-e*4,wz))/(e*.36), gz=(At(h,N,wx,wz+e*4)-At(h,N,wx,wz-e*4))/(e*.36);
          double toMoon=(mx-W*.5)/(H*.85)*.55, len=Math.Sqrt(gx*gx+gz*gz+1); double lam=Clamp((-gx*(toMoon+.12)*.8-gz*.72+.42)/len), hollow=Ease(.35,1.25,here);
          double glint=Math.Exp(-Math.Pow((x-mx)/(560.0),2)); var c=Mix(C(0x0d1730),C(0x263a60),hollow); c=Mix(c,C(0x9fb4d8),lam*(.42+.42*hollow)); c=Mix(c,C(0xe6ecf6),Math.Pow(lam,2.4)*hollow*(.20+.50*glint));
          double far=1-Math.Exp(-z/21); c=Mix(c,Mix(C(0x42567c),C(0x9db0d0),glint*.55),far*.96);
          for(int yy=Math.Max(0,y);yy<floor;yy++) Put(x,yy,c,1); floor=y; }
        z*=1.0032; } }
    Soften((int)(horizon-40),H,2);
    for(int y=0;y<H;y++) for(int x=0;x<W;x++) { double band=Math.Exp(-Math.Pow((y-horizon-6)/52,2)); Put(x,y,Mix(C(0x4a5f87),C(0xa3b5d3),Math.Exp(-Math.Pow((x-mx)/760,2))),band*.62); double m=Fbm(x*.0013+50,y*.005,5); Put(x,y,C(0x6f86b0),Ease(.50,.80,m)*.34*Ease(horizon-60,horizon+240,y)); }
    Finish("above_clouds",1.05,.0);
  }
  static double At(float[] h,int N,double x,double y) { x*=2.0; y*=2.0; int i=(int)Math.Floor(x), j=(int)Math.Floor(y); double u=x-i, v=y-j; 
    return (P(h,N,i,j)*(1-u)+P(h,N,i+1,j)*u)*(1-v)+(P(h,N,i,j+1)*(1-u)+P(h,N,i+1,j+1)*u)*v; }
  static double P(float[] h,int N,int i,int j) { i=Fold(i,N); j=Fold(j,N); return h[j*N+i]; }
  static int Fold(int i,int N) { i=Math.Abs(i)%(2*N); return i<N?i:2*N-1-i; }      // mirrored, so it never seams

  static void Tree(double cx,double foot,double tall,double[] dark,double[] edge) {
    double wide=tall*R(.42,.60); int id=rnd.Next(9999); double lx=cx, ly=foot-tall*.60;
    for(int y=(int)(foot-tall*.5);y<foot;y++) { double w=tall*(.012+.010*Math.Pow(Clamp((y-foot+tall*.2)/(tall*.2)),3)); for(int d=(int)-w;d<=w;d++) Put((int)(cx+d+Math.Sin(y*.03+id)*tall*.008),y,dark,1); }
    double rx=wide*.92, ry=tall*.42;                                  // the crown: one shape with a broken edge
    for(int y=(int)(ly-ry*1.25);y<ly+ry*1.2;y++) for(int x=(int)(lx-rx*1.25);x<lx+rx*1.25;x++) { double u=(x-lx)/rx, v=(y-ly)/ry; if(v>0) v*=1.25; double d=Math.Sqrt(u*u+v*v);
      double big=Fbm(x/tall*7+id,y/tall*7,3), leaf=Fbm(x*.16+id,y*.16,3), solid=1.02-d+(big-.47)*1.05+(leaf-.47)*.62*Ease(1.2,.8,d)+(d>1.12?-.3:0); double a=Ease(-.015,.045,solid); if(a<=0) continue;
      double top=Clamp((Fbm(x/tall*7+id,y/tall*7+.42,3)-big)*2.6+.16-v*.28), rim=Ease(.30,.0,solid); Put(x,y,Mix(dark,edge,Clamp(top*(.35+leaf)+rim*.26)*.85),a); } }
  static void Blade(double x,double y,double tall,double bend,double thick,double[] low,double[] tip) {
    int n=(int)(tall*1.15); for(int k=0;k<n;k++) { double t=k/(double)n, w=thick*(1-t*.92), cx=x+bend*t*t, cy=y-tall*t*(1-.10*Math.Abs(bend)/tall*t); var c=Mix(low,tip,t*t); int a=(int)Math.Floor(cx-w), b=(int)Math.Ceiling(cx+w); for(int i=a;i<=b;i++) Put(i,(int)cy,c,Math.Min(1,Math.Min(i-(cx-w)+.6,cx+w-i+.6))); } }

  static double Rise(double x) { double u=x/W; return H*(.050*Math.Exp(-Math.Pow((u-.86)/.24,2))+.034*Math.Exp(-Math.Pow((u-.02)/.20,2))+.010*(Fbm(u*5,8,3)-.45)); }
  static void Meadow() {
    double hor=H*.50;
    for(int y=0;y<H;y++) for(int x=0;x<W;x++) { double t=y/hor, u=(x/(double)W-.36), n=Fbm(x*.0010+Fbm(x*.0009,y*.003,3)*1.3+8,y*.0050,6);
      var c=Ramp(t,0x16223f,0x23385a,0x3f5b74,0x8a8a82,0xe0a86c); c=Mix(c,C(0xf6c078),Math.Exp(-Math.Pow(u/.26,2)-Math.Pow((t-1.0)/.34,2))*.62); c=Mix(c,Ramp(t,0x2b3a5c,0x5c6480,0xc98d78),Ease(.47,.72,n)*.55*Ease(.1,.6,t)); Put(x,y,c,1); }
    for(int k=0;k<420;k++) { int x=(int)R(2,W-2), y=(int)(R(0,1)*R(0,1)*hor*.7); Add(x,y,C(0xdfe8ff),Math.Pow(R(0,1),5)*.9*(1-y/(hor*.75))); }
    for(int l=0;l<3;l++) { double q=l/2.0; var c=Ramp(q,0x6f7674,0x475a58,0x263a37); for(int x=0;x<W;x++) { double e=hor+H*(-.035+.030*l)-H*.085*(Fbm(x*.0013+l*11,l*3,5)-.42)*(1-q*.4); for(int y=(int)e;y<H;y++) Put(x,y,Mix(c,C(0xc59a70),(1-q)*.30),1); }
      Fog(hor-H*.02+l*H*.03,H*.045,Mix(C(0xe3b182),C(0x8fa09a),q),.42,l); }
    // The far edge of the meadow, with trees standing on it.
    double ground=hor+H*.085;
    for(int k=0;k<54;k++) { double u=k/53.0, x=u*W+R(-30,30), gap=Math.Exp(-Math.Pow((u-.38)/.16,2)), tall=(R(90,200)*(1-gap*.80)+R(0,190)*(u>.74||u<.09?1:0))*(.55+.9*Fbm(u*9,3,2)); Tree(x,ground+R(0,16)-Rise(x)+6,tall,C(0x15241f),Mix(C(0x2c4032),C(0xc09258),gap*.6)); }
    Fog(ground-4,H*.030,C(0xb3a183),.46,5);
    for(int x=0;x<W;x++) for(int y=(int)(ground-Rise(x));y<H;y++) { double d=Clamp((y-ground+Rise(x))/(H-ground+Rise(x))); var c=Ramp(d,0x5d6b49,0x3a5338,0x1f3728,0x10221b); double n=Fbm(x*.004/(d+.12),y*.03/(d+.12),4); c=Mix(c,C(0x9a8a56),Clamp((n-.42)*1.5)*(1-d)*.55); Put(x,y,c,Ease(0,.02,d)); }
    // Grass, small and pale far off, long and dark close by.
    for(int row=0;row<150;row++) { double d=Math.Pow(row/149.0,1.7), y=ground+8+d*(H-ground)*1.16, tall=7+d*190; int n=(int)(W/(1.6+d*7.5));
      for(int k=0;k<n;k++) { double x=R(-20,W+20), clump=Fbm(x*.006/(d+.2)+row*.07,row*.11,3); double t=tall*R(.45,1.15)*(.55+clump); double lit=Clamp(1-d*1.05)*Math.Exp(-Math.Pow((x/W-.36)/.42,2));
        var low=Ramp(d,0x46573c,0x20382a,0x0d1d18,0x081310); var tip=Mix(Ramp(d,0x7f8a58,0x557048,0x2f5039,0x1b352a),C(0xf0bd6c),lit*.72*R(.2,1)); Blade(x,y-Rise(x)*(1-d)*(1-d),t,R(-.42,.55)*t,.55+d*2.3*R(.6,1.2),low,tip); }
      if(row%3==0&&d<.8) for(int k=0;k<(int)(26*(1-d*.6));k++) { double x=R(0,W); if(Fbm(x*.003+4,row*.05,3)<.47) continue; double s=1.1+d*7, top=y-Rise(x)*(1-d)*(1-d)-tall*R(.85,1.2); var c=Mix(new[]{C(0xf2e6d2),C(0xd9a7c4),C(0xe9cf7f)}[rnd.Next(3)],C(0x2c4034),.12+d*.42); Blade(x,y-Rise(x)*(1-d)*(1-d),y-Rise(x)*(1-d)*(1-d)-top,R(-6,6),.5+d*1.2,C(0x18281f),C(0x3c5640));
          for(int p=0;p<7;p++) { double a=p*.8976+x; for(int m=0;m<=s*2;m++) { double r=m*.5; for(int e=-(int)(s*.3);e<=(int)(s*.3);e++) Put((int)(x+Math.Cos(a)*r-Math.Sin(a)*e*.8),(int)(top+Math.Sin(a)*r*.62+Math.Cos(a)*e*.5),c,.8); } } for(int a=-(int)(s*.3);a<=s*.3;a++) for(int b=-(int)(s*.3);b<=s*.3;b++) Put((int)x+a,(int)top+b,C(0xc9963f),.8*(1-d*.5)); }
      if(row==40||row==62) Fog(y,H*.022,C(0x8f9a80),.20,row); }
    Finish("fireflies",1.05,.0);
  }
  static void Fog(double at,double deep,double[] c,double most,int seed) { for(int y=(int)Math.Max(0,at-deep*4);y<Math.Min(H,at+deep*4);y++) for(int x=0;x<W;x++) { double n=Fbm(x*.0018+seed*7,y*.010+seed,4); Put(x,y,c,Math.Exp(-Math.Pow((y-at+(n-.5)*deep*2.4)/deep,2))*most*(.45+n*1.1)); } }

  static void Soften(int y0,int y1,int r) { for(int pass=0;pass<2;pass++) { var s=(float[])px.Clone(); for(int y=Math.Max(r,y0);y<Math.Min(H-r,y1);y++) for(int x=r;x<W-r;x++) for(int k=0;k<3;k++) { float t=0; int i=(y*W+x)*3+k; for(int d=-r;d<=r;d++) t+=pass==0?s[i+d*3]:s[i+d*W*3]; px[i]=t/(2*r+1); } } }
  static string big,small;
  static void Finish(string name,double gain,double lift) {
    using(var full=new Bitmap(W,H,PixelFormat.Format24bppRgb)) { var bd=full.LockBits(new Rectangle(0,0,W,H),ImageLockMode.WriteOnly,PixelFormat.Format24bppRgb); var row=new byte[bd.Stride];
      for(int y=0;y<H;y++) { for(int x=0;x<W;x++) { double g=(Hash(x*3+1,y*5+2)-.5)*.014, edge=1-.16*Math.Pow(Math.Abs(x/(double)W-.5)*2,3); for(int k=0;k<3;k++) { double v=Math.Max(0,px[(y*W+x)*3+k])*gain*edge; v=v*(1+v*.10)/(1+v*.22); row[x*3+2-k]=(byte)(Clamp(Math.Pow(v,1/2.2)+g)*255+.5); } } Marshal.Copy(row,0,IntPtr.Add(bd.Scan0,y*bd.Stride),row.Length); } full.UnlockBits(bd);
      Save(full,1920,1080,big,84); Save(full,320,180,small,86); } }
  static void Save(Bitmap full,int w,int h,string path,long q) { using(var b=new Bitmap(w,h,PixelFormat.Format24bppRgb)) { using(var g=Graphics.FromImage(b)) { g.InterpolationMode=InterpolationMode.HighQualityBicubic; g.PixelOffsetMode=PixelOffsetMode.HighQuality; g.DrawImage(full,new Rectangle(0,0,w,h),0,0,W,H,GraphicsUnit.Pixel); }
    foreach(var c in ImageCodecInfo.GetImageEncoders()) if(c.MimeType=="image/jpeg") { var p=new EncoderParameters(1); p.Param[0]=new EncoderParameter(System.Drawing.Imaging.Encoder.Quality,q); b.Save(path,c,p); } } }
  public static void Draw(string name,string bigPath,string smallPath) { big=bigPath; small=smallPath; if(name=="misty_pines") MistyPines(); else if(name=="above_clouds") AboveClouds(); else Meadow(); }
}
'@
$null = New-Item -ItemType Directory -Force (Join-Path $Out 'thumbs')
$Out = (Resolve-Path $Out).Path
foreach ($name in 'misty_pines', 'above_clouds', 'fireflies') {
  if ($Only -and $Only -ne $name) { continue }
  [Scenes]::Draw($name, (Join-Path $Out "$name.jpg"), (Join-Path $Out "thumbs\$name.jpg"))
}
