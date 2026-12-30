#version 440
layout(location=0) in float vX; layout(location=1) in float vS; layout(location=2) in float vZ; layout(location=0) out vec4 o;
layout(std140,binding=0) uniform buf{ mat4 qt_Matrix; float qt_Opacity; float t; float larg; float alt; vec4 forma; vec4 lugar; vec4 kk; vec4 vv; vec4 pp; vec4 qq; vec4 cor; };
void main(){ float a=(vS*.5+.5)*kk.w, px=alt/1000., d=max(fwidth(a),1e-4), perto=.5+.5*vZ, tam=mix(1.15,1.9,perto)*px;
 float tinta=mix(.3,.86,perto)*(1.-.35*smoothstep(.75,1.,abs(vS)));
 float fio=floor(a), lx=vX/4.+fract(fio*.6180339887)+t*.9*cor.w, dy=abs(fract(a)-.5)/d, dx=abs(fract(lx)-.5)*4.*px;
 float ponto=clamp(tam*.5+.5-dy,0.,1.)*clamp(tam*.5+.5-dx,0.,1.)*min(1.,tam)*tinta;
 float denso=1.-pow(1.-tinta*min(1.,tam/(4.*px)),d*max(1.,tam)); // fios colados: a tinta soma
 float c=mix(ponto,denso,smoothstep(.6,1.3,d))*qt_Opacity; o=vec4(cor.rgb*c,c); }
