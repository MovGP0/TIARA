#version 300 es
precision highp float;
in vec3 vNormal;
in vec4 vColor;
uniform vec3 uEmissive, uSpecular;
uniform float uShininess, uOpacity;
out vec4 outColor;
void main() {
  vec3 n = normalize(vNormal);
  if (!gl_FrontFacing) n = -n;
  vec3 key = normalize(vec3(0.35, 0.55, 0.76));
  float lambert = max(dot(n, key), 0.0);
  float fill = 0.25 * max(dot(n, normalize(vec3(-0.5, -0.3, 0.4))), 0.0);
  float spec = lambert > 0.0 ? pow(max(dot(n, normalize(key + vec3(0.0, 0.0, 1.0))), 0.0), uShininess) : 0.0;
  vec3 c = min(uEmissive + vColor.rgb * (0.22 + 0.7 * lambert + fill) + uSpecular * spec, vec3(1.0));
  float alpha = vColor.a * uOpacity;
  outColor = vec4(c * alpha, alpha);
}
