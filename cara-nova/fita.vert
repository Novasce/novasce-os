#version 440
// Um feixe da frequência como fita: x corre na horizontal, s atravessa a fita. Mesma conta do motor do manual (12/2026).
layout(location=0) in vec4 qt_Vertex; layout(location=1) in vec2 qt_MultiTexCoord0;
layout(location=0) out float vX; layout(location=1) out float vS; layout(location=2) out float vZ;
layout(std140,binding=0) uniform buf{ mat4 qt_Matrix; float qt_Opacity; float t; float larg; float alt; vec4 forma; vec4 lugar; vec4 kk; vec4 vv; vec4 pp; vec4 qq; vec4 cor; };
const float T=6.2831853;
void main(){ float esc=1000./alt, x=qt_MultiTexCoord0.x*larg*esc, s=qt_MultiTexCoord0.y*2.-1., th=T*t/240., n=x/1920.;
 float m=dot(pp.xyz,sin(T*kk.xyz*n-vv.xyz*th+qq.xyz+s*vec3(.34,.5,.7))), giro=T*.62*n-3.*th+forma.w*2.1, l=sin(T*.41*n-2.*th+forma.w); l=.42+.58*l*l;
 float mae=lugar.w*(forma.x+forma.y*lugar.z*(.8+.2*sin(2.*th+forma.w*3.))*m), y=mae+lugar.w*forma.z*l*(s*cos(giro)+.34*sin(giro)*(2.*s*s-1.));
 float R=lugar.y*1000.*1.22; y=lugar.x*1000.+y/sqrt(1.+y*y/(R*R)); vX=x; vS=s; vZ=s*sin(giro);
 gl_Position=qt_Matrix*vec4(qt_MultiTexCoord0.x*larg,y/esc,0.,1.); }
