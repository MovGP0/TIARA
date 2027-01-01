#version 300 es
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec4 aColor;
uniform mat3 uView;
uniform vec2 uScale;
out vec3 vNormal;
out vec4 vColor;
void main() {
  vec3 p = uView * aPos;
  vNormal = uView * aNormal;
  vColor = aColor;
  gl_Position = vec4(p.xy * uScale, -p.z * 0.99, 1.0);
}
