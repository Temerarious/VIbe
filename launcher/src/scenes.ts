// The realistic scenes behind the launcher's pages (palette.ts `background`
// from 10 on): each is a small program the graphics card draws, so they move
// smoothly and the launcher still ships no pictures. Drawn at a reduced size
// into a canvas of its own, which background.ts then puts behind the page.

/** The first `background` number that is one of these. */
export const FIRST_LIVE_SCENE = 10

const HEAD = `
precision highp float;
uniform vec2 R;
uniform float T;
uniform vec3 A;
uniform float K;
#define TAU 6.2831853
float h1(float n) { return fract(sin(n * 127.1) * 43758.5453); }
float h2(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
vec2 h22(vec2 p) { float n = h2(p); return vec2(n, h2(p + n + 17.3)); }
float ns(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(h2(i), h2(i + vec2(1, 0)), f.x), mix(h2(i + vec2(0, 1)), h2(i + vec2(1, 1)), f.x), f.y);
}
const mat2 M2 = mat2(1.6, 1.2, -1.2, 1.6);
float fbm(vec2 p) { float a = 0.5, s = 0.0; for (int i = 0; i < 5; i++) { s += a * ns(p); p = M2 * p; a *= 0.5; } return s; }
float fb3(vec2 p) { float a = 0.5, s = 0.0; for (int i = 0; i < 3; i++) { s += a * ns(p); p = M2 * p; a *= 0.5; } return s / 0.875; }
float ss(float a, float b, float x) { return smoothstep(a, b, x); }
float starsAt(vec2 p, float n, float cut) {
  vec2 i = floor(p * n), f = fract(p * n) - 0.5;
  vec2 r = h22(i);
  float on = step(cut, h2(i + 3.7));
  float tw = 0.6 + 0.4 * sin(T * (0.6 + r.x * 2.0) + r.y * 40.0);
  return on * tw * ss(0.12 * (0.4 + r.y), 0.0, length(f - (r - 0.5) * 0.7));
}
`

const TAIL = `
void main() {
  vec2 uv = gl_FragCoord.xy / R;
  vec2 p = (gl_FragCoord.xy - 0.5 * R) / R.y;
  vec3 c = max(scene(uv, p), 0.0);
  float l = dot(c, vec3(0.299, 0.587, 0.114));
  c = mix(c, A * l * 1.9, K);
  c = c / (1.0 + 0.45 * c);
  c += (h2(gl_FragCoord.xy + fract(T)) - 0.5) / 255.0;
  gl_FragColor = vec4(c, 1.0);
}
`

/** One for each theme, in the order of their `background` numbers. */
const SCENES: string[] = [
  // 10 Moonlit Sea: a plane of waves that mirrors a cloudy sky and its moon.
  `
vec3 sky(vec3 d) {
  float y = max(d.y, 0.0);
  vec3 c = mix(vec3(0.075, 0.12, 0.19), vec3(0.008, 0.014, 0.04), pow(y, 0.45));
  vec3 m = normalize(vec3(0.42, 0.33, 1.0));
  float a = max(dot(d, m), 0.0);
  vec2 q = d.xz / (y + 0.16);
  float cl = ss(0.42, 0.85, fbm(q * 0.9 + vec2(T * 0.012, 0.0)));
  c += starsAt(d.xy / max(d.z, 0.1), 46.0, 0.86) * (1.0 - cl) * ss(0.02, 0.25, y);
  c = mix(c, vec3(0.05, 0.07, 0.11) + vec3(0.42, 0.5, 0.62) * pow(a, 22.0), cl * 0.75);
  float disk = ss(0.99905, 0.99935, a);
  float mark = 0.75 + 0.35 * fb3((d.xy / d.z) * 46.0);
  c += vec3(1.0, 0.96, 0.86) * disk * mark * (1.0 - cl * 0.6);
  c += vec3(0.55, 0.65, 0.85) * (pow(a, 420.0) * 0.5 + pow(a, 26.0) * 0.16);
  return c;
}
float wave(vec2 q) {
  float s = 0.0, a = 0.5;
  for (int i = 0; i < 5; i++) {
    s += a * abs(1.0 - 2.0 * ns(q + vec2(T * 0.42, T * 0.27)));
    q = M2 * q * 0.92; a *= 0.47;
  }
  return s;
}
vec3 scene(vec2 uv, vec2 p) {
  vec3 d = normalize(vec3(p.x, p.y + 0.02, 1.15));
  if (d.y > -0.002) return sky(d);
  float t = 1.6 / -d.y;
  vec2 q = d.xz * t * 0.55;
  float e = 0.02 + t * 0.004;
  float h = wave(q);
  float k = 0.34 / (1.0 + t * 0.05);
  vec3 n = normalize(vec3(-(wave(q + vec2(e, 0)) - h) / e * k, 1.0, -(wave(q + vec2(0, e)) - h) / e * k));
  vec3 r = reflect(d, n); r.y = abs(r.y);
  float f = 0.03 + 0.97 * pow(1.0 - max(dot(-d, n), 0.0), 5.0);
  vec3 c = mix(vec3(0.004, 0.018, 0.032) + vec3(0.0, 0.03, 0.04) * h, sky(r), f);
  vec3 m = normalize(vec3(0.42, 0.33, 1.0));
  c += vec3(1.0, 0.94, 0.8) * pow(max(dot(r, m), 0.0), 260.0) * 1.3;
  return mix(c, vec3(0.06, 0.1, 0.16), 1.0 - exp(-t * 0.012));
}`,
  // 11 Storm Front: rolling thunderheads, lit from inside by lightning.
  `
float cloud(vec2 q) { vec2 w = vec2(fbm(q + T * 0.02), fbm(q + 7.3)); return fbm(q + w * 1.3 + vec2(T * 0.035, 0.0)); }
vec3 scene(vec2 uv, vec2 p) {
  vec2 q = vec2(p.x, p.y * 1.6) * (1.9 - uv.y * 0.6) + 3.0;
  float d = cloud(q), s = cloud(q + vec2(0.05, 0.12));
  float lit = clamp((d - s) * 3.2 + 0.42, 0.0, 1.0);
  vec3 c = mix(vec3(0.035, 0.046, 0.068), vec3(0.4, 0.47, 0.58), lit * ss(0.2, 0.72, d));
  c = mix(c, vec3(0.42, 0.43, 0.38), ss(0.34, 0.04, uv.y) * 0.45);
  float slot = floor(T / 4.5), f = fract(T / 4.5) * 4.5, r = h1(slot);
  float flash = step(0.35, r) * (exp(-f * 9.0) + 0.7 * exp(-abs(f - 0.22) * 16.0));
  float x = (h1(slot + 9.0) - 0.5) * 1.4;
  c += vec3(0.6, 0.7, 1.0) * flash * d * d * 2.6 * exp(-2.4 * length(p - vec2(x, 0.22)));
  float bx = x + (fb3(vec2(p.y * 5.0, slot)) - 0.5) * 0.34 + (ns(vec2(p.y * 26.0, slot * 3.0)) - 0.5) * 0.05;
  float bolt = 0.0016 / (abs(p.x - bx) + 0.0012) * ss(0.26, 0.16, p.y) * ss(-0.42, -0.3, p.y);
  c += vec3(0.75, 0.82, 1.0) * bolt * flash * step(0.55, r);
  c = mix(c, vec3(0.015, 0.02, 0.026), ss(0.012, -0.004, uv.y - 0.1 - 0.03 * fbm(vec2(p.x * 5.0, 1.0))));
  vec2 g = vec2(p.x * 60.0 + p.y * 9.0, p.y * 2.2 + T * 3.4);
  float rain = step(0.93, h2(floor(vec2(g.x, 0.0)) + floor(g.y + h1(floor(g.x)) * 9.0) * 0.71));
  return c + rain * 0.035 * ss(0.5, 0.0, abs(fract(g.x) - 0.5));
}`,
  // 12 Hearth Fire: tall flames over glowing logs, sparks going up.
  `
vec3 heat(float t) { return vec3(1.5, 0.52, 0.1) * vec3(ss(0.0, 0.5, t), ss(0.18, 0.95, t) * 1.5, ss(0.6, 1.3, t) * 3.6); }
vec3 scene(vec2 uv, vec2 p) {
  float y = uv.y;
  vec2 q = vec2(p.x * 2.6, y * 1.7 - T * 0.85);
  float w = fbm(q * 1.3 + 4.0);
  float n = fbm(q + vec2((w - 0.5) * 1.5, -T * 0.35));
  float hearth = 0.42 + 0.3 * exp(-p.x * p.x * 3.0) + 0.16 * fb3(vec2(p.x * 3.0, T * 0.5));
  float f = clamp((n * 1.75 - y / hearth * 0.92) * 1.5, 0.0, 1.3) * ss(0.0, 0.09, y);
  vec3 c = vec3(0.028, 0.012, 0.007) + vec3(0.36, 0.11, 0.025) * exp(-y * 3.0) * (0.75 + 0.25 * ns(vec2(T * 3.0, 1.0)));
  c += heat(f) * f;
  for (int i = 0; i < 16; i++) {
    float k = float(i), u = fract(h1(k) + T * (0.05 + 0.07 * h1(k + 5.0)));
    vec2 e = vec2((h1(k + 2.0) - 0.5) * 1.5 + 0.07 * sin(T * 1.3 + k * 2.0 + u * 7.0), u - 0.44);
    c += vec3(1.0, 0.45, 0.12) * 0.0000022 / (pow(length(p - e), 2.0) + 0.0000035) * (1.0 - u);
  }
  float log1 = 0.075 + 0.03 * sin(p.x * 3.0 + 1.0) + 0.016 * fbm(vec2(p.x * 14.0, 2.0));
  float in1 = ss(0.004, -0.004, y - log1);
  float ember = pow(ns(vec2(p.x * 34.0, y * 60.0) + vec2(0.0, T * 0.05)), 3.0) * (0.6 + 0.4 * sin(T * 1.7 + p.x * 9.0));
  return mix(c, vec3(0.02, 0.01, 0.008) + vec3(1.0, 0.2, 0.03) * ember * ss(0.0, log1, y), in1);
}`,
  // 13 Nebula: glowing gas with dark lanes, and stars at three depths.
  `
vec3 scene(vec2 uv, vec2 p) {
  float a = T * 0.004; p = mat2(cos(a), -sin(a), sin(a), cos(a)) * p;
  vec2 q = p * 1.7 + vec2(T * 0.006, 2.0);
  vec2 w = vec2(fbm(q + 1.7), fbm(q + 9.2 - T * 0.01));
  float g = fbm(q + w * 1.9), h = fbm(q * 1.9 + w * 1.2 + 4.0);
  float band = exp(-pow((p.y + p.x * 0.35 - 0.02) * 2.0, 2.0));
  vec3 c = vec3(0.006, 0.006, 0.018);
  c += vec3(0.72, 0.13, 0.32) * pow(g, 2.4) * 2.0 * band;
  c += vec3(0.1, 0.3, 0.78) * pow(h, 2.6) * 1.8 * (0.35 + band * 0.7);
  c += vec3(1.0, 0.68, 0.42) * pow(max(g * h * 1.9 - 0.28, 0.0), 1.6) * 2.4 * band;
  c *= 1.0 - 0.82 * ss(0.5, 0.78, fbm(q * 2.3 + w * 2.4 + 12.0)) * band;
  c += vec3(0.85, 0.9, 1.0) * (starsAt(p, 60.0, 0.86) * 0.55 + starsAt(p + 4.0, 28.0, 0.9));
  vec2 s = p - vec2(0.36, 0.17);
  float l = length(s);
  c += vec3(0.8, 0.88, 1.0) * (0.0009 / (l * l + 0.0007) + 0.0009 / (abs(s.x) + 0.004) * exp(-abs(s.y) * 200.0) * 0.0 + 0.00006 / ((abs(s.x) + 0.002) * (abs(s.y) + 0.002)) * exp(-l * 16.0) * 0.12);
  return c;
}`,
  // 14 Rainy Window: city lights out of focus behind running drops.
  `
vec3 city(vec2 p) {
  vec3 c = mix(vec3(0.15, 0.085, 0.1), vec3(0.025, 0.035, 0.085), ss(-0.4, 0.4, p.y));
  c += vec3(0.3, 0.15, 0.08) * exp(-pow((p.y + 0.1) * 5.0, 2.0)) * 0.5;
  for (int i = 0; i < 34; i++) {
    float k = float(i);
    vec2 o = vec2((h1(k) - 0.5) * 2.1, (h1(k + 40.0) - 0.58) * 0.8);
    float r = 0.04 + 0.075 * h1(k + 80.0);
    float b = ss(r, r * 0.86, length(p - o)) * (0.55 + 0.45 * sin(T * (0.2 + h1(k + 3.0) * 0.5) + k));
    float t = h1(k + 120.0);
    vec3 col = t < 0.4 ? vec3(1.0, 0.55, 0.2) : t < 0.62 ? vec3(1.0, 0.16, 0.14) : t < 0.85 ? vec3(0.3, 0.62, 1.0) : vec3(0.95, 0.9, 0.75);
    c += col * b * 0.42 * (0.8 + 0.4 * ss(r * 0.7, r, length(p - o)));
  }
  return c;
}
vec3 drops(vec2 p, float n) {
  vec2 a = vec2(6.0, 1.0);
  vec2 q = p * n; q.y += T * 0.2;
  vec2 g = a * 2.0, id = floor(q * g);
  q.y += h1(id.x); id = floor(q * g);
  vec3 r = vec3(h22(id + 0.5), h2(id * 1.7 + 3.0));
  vec2 st = fract(q * g) - vec2(0.5, 0.0);
  float x = (r.x - 0.5) * 0.8;
  float wy = p.y * 20.0 * n; x += sin(wy + sin(wy)) * (0.5 - abs(x)) * (r.z - 0.5);
  x *= 0.7;
  float ti = fract(T * 0.28 + r.z);
  float y = (ss(0.0, 0.85, ti) * ss(1.0, 0.85, ti) - 0.5) * 0.9 + 0.5;
  vec2 d = (st - vec2(x, y)) * a.yx;
  float main = ss(0.38, 0.0, length(d));
  float tr = sqrt(ss(1.0, y, st.y));
  float cd = abs(st.x - x);
  float trail = ss(0.23 * tr, 0.15 * tr * tr, cd) * ss(-0.02, 0.02, st.y - y) * tr;
  float yy = fract(p.y * 10.0 * n) + (st.y - 0.5);
  float bead = ss(0.3, 0.0, length(st - vec2(x, yy)));
  return vec3(main + bead * trail * tr * ss(-0.02, 0.02, st.y - y), trail, 0.0);
}
float still(vec2 p) {
  p *= 38.0; vec2 id = floor(p), f = fract(p) - 0.5; vec2 r = h22(id);
  float fade = fract(T * 0.12 + h2(id + 5.0));
  return ss(0.3, 0.0, length(f - (r - 0.5) * 0.7)) * fract(r.x * 10.0) * ss(0.0, 0.03, fade) * ss(1.0, 0.03, fade);
}
float wet(vec2 p) { return ss(0.3, 1.0, still(p) * 1.4 + drops(p, 1.1).x + drops(p + 3.1, 1.9).x); }
vec3 scene(vec2 uv, vec2 p) {
  float m = wet(p); vec2 e = vec2(0.0016, 0.0);
  vec2 n = vec2(wet(p + e) - m, wet(p + e.yx) - m);
  float tr = max(drops(p, 1.1).y, drops(p + 3.1, 1.9).y);
  vec3 c = city(p + n * 0.55) * (1.0 + tr * 0.35);
  c = mix(c, vec3(0.08, 0.09, 0.11), 0.24 * (1.0 - m) * (1.0 - tr));
  return c + m * max(n.y * 0.9 - n.x * 0.5, 0.0) * 0.8;
}`,
  // 15 Lava Flow: a dark crust drifting apart over melt.
  `
vec3 vor(vec2 q) {
  vec2 i = floor(q), f = fract(q); float a = 8.0, b = 8.0, id = 0.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec2 g = vec2(float(x), float(y)), o = h22(i + g);
    o = 0.5 + 0.38 * sin(T * 0.12 + TAU * o);
    float d = length(g + o - f);
    if (d < a) { b = a; a = d; id = h2(i + g); } else if (d < b) b = d;
  }
  return vec3(b - a, a, id);
}
vec3 scene(vec2 uv, vec2 p) {
  vec2 q = vec2(p.x, p.y * 1.35) * (3.1 - uv.y * -1.6) + vec2(T * 0.035, T * 0.012);
  q += (vec2(fbm(q * 1.6), fbm(q * 1.6 + 5.0)) - 0.5) * 0.75;
  vec3 v = vor(q), v2 = vor(q * 2.7 + 4.0);
  float crack = exp(-v.x * 11.0) + 0.35 * exp(-v2.x * 17.0) * ss(0.4, 0.75, fbm(q * 0.8 + 3.0));
  float pulse = 0.65 + 0.55 * fbm(q * 1.1 - T * 0.12);
  float r = fbm(q * 7.0), r2 = fbm(q * 7.0 + vec2(0.12, 0.16));
  vec3 rock = vec3(0.05, 0.04, 0.04) * (0.5 + v.z * 0.5) * (1.0 + (r - r2) * 7.0);
  float h = crack * pulse;
  vec3 c = rock + vec3(1.25, 0.24, 0.03) * h * h * 1.5 + vec3(1.0, 0.72, 0.2) * pow(h, 6.0) * 0.8;
  return c + vec3(0.32, 0.05, 0.01) * exp(-v.x * 3.0) * pulse * 0.45;
}`,
  // 16 Golden Dunes: ridges in low sun, sand blowing off their crests.
  `
float ridge(float x, float k) { return 0.11 * sin(x * (1.3 + k * 0.37) + k * 2.4) + 0.05 * sin(x * 2.9 + k * 5.1) + 0.012 * sin(x * 9.0 + k); }
vec3 scene(vec2 uv, vec2 p) {
  vec2 s = vec2(0.34, 0.13);
  float l = length(p - s);
  vec3 c = mix(vec3(0.98, 0.5, 0.18), vec3(0.16, 0.12, 0.26), ss(-0.02, 0.5, p.y));
  c = mix(c, vec3(0.9, 0.42, 0.24), 0.35 * ss(0.5, 0.75, fbm(vec2(p.x * 1.4 + T * 0.006, p.y * 7.0))));
  c += vec3(1.0, 0.74, 0.4) * (ss(0.052, 0.047, l) * 1.4 + 0.02 / (l * l + 0.03));
  c *= 0.62;
  for (int i = 0; i < 5; i++) {
    float k = float(i), z = k / 4.0, x = p.x * (2.3 - z * 1.3) + k * 3.7;
    float h = ridge(x, k) * (0.45 + z * 0.75) + 0.05 - z * 0.36;
    float dx = (ridge(x + 0.01, k) - ridge(x, k)) / 0.01;
    float below = h - p.y;
    float side = ss(-0.03, 0.06, dx * 0.55 + (fb3(vec2(x * 3.0, below * 9.0 + k)) - 0.5) * 0.12 - below * 0.45 + 0.06);
    float rip = 0.5 + 0.5 * sin((below * 130.0 / (0.4 + below * 2.2)) + x * 9.0 + 5.0 * fb3(vec2(x * 5.0, below * 7.0)));
    vec3 lit = mix(vec3(0.94, 0.5, 0.2), vec3(0.72, 0.35, 0.12), z), dark = mix(vec3(0.38, 0.2, 0.2), vec3(0.075, 0.035, 0.05), z);
    vec3 d = mix(lit * (0.68 + 0.14 * rip), dark, side) * 0.62;
    float dust = exp(-abs(below + 0.012) * 58.0) * ss(0.45, 0.85, fb3(vec2(x * 4.0 - T * 0.9, p.y * 24.0 + k)));
    c = mix(c, d, ss(-0.0016, 0.0016, below));
    c += vec3(0.8, 0.5, 0.28) * dust * 0.22;
  }
  return c;
}`,
  // 17 Liquid Chrome: a slow metal surface that mirrors a studio.
  `
float hgt(vec2 q) {
  for (int i = 1; i < 6; i++) { float k = float(i); q += vec2(0.62 / k * sin(k * q.y * 1.5 + T * 0.16 + 0.3 * k), 0.62 / k * cos(k * q.x * 1.3 + T * 0.13 + 0.5 * k)); }
  return 0.5 + 0.5 * sin(q.x * 1.2 + q.y);
}
vec3 scene(vec2 uv, vec2 p) {
  vec2 q = p * 2.1, e = vec2(0.012, 0.0);
  float h = hgt(q);
  vec3 n = normalize(vec3(h - hgt(q + e), h - hgt(q + e.yx), 0.021));
  vec3 r = reflect(vec3(0.0, 0.0, -1.0), n);
  float y = r.y * 0.6 + r.x * 0.35;
  vec3 c = mix(vec3(0.02, 0.022, 0.03), vec3(0.3, 0.33, 0.39), ss(-0.55, 0.65, y));
  c += vec3(0.85, 0.9, 1.0) * ss(0.055, 0.0, abs(y - 0.4)) * 0.7;
  c += vec3(0.55, 0.62, 0.75) * ss(0.025, 0.0, abs(y + 0.2)) * 0.45;
  c = mix(c, vec3(0.015, 0.016, 0.022), ss(0.1, 0.0, abs(y - 0.18)) * 0.85);
  return c * (0.55 + 0.45 * n.z) + vec3(0.7, 0.8, 1.0) * pow(max(dot(n, normalize(vec3(0.35, 0.5, 0.8))), 0.0), 60.0) * 0.35;
}`,
  // 18 Firefly Meadow: grass moving in the night wind, and lights in it.
  `
vec3 scene(vec2 uv, vec2 p) {
  vec3 c = mix(vec3(0.12, 0.23, 0.21), vec3(0.014, 0.034, 0.085), ss(0.3, 0.95, uv.y));
  c += vec3(0.8, 0.9, 1.0) * starsAt(p, 42.0, 0.86) * ss(0.5, 0.8, uv.y) * 0.7;
  c += vec3(0.24, 0.32, 0.3) * 0.05 / (length(p - vec2(-0.5, 0.22)) + 0.12);
  for (int i = 0; i < 3; i++) {
    float k = float(i), x = p.x * (4.0 - k) + k * 9.0;
    float t = 0.52 - k * 0.055 + 0.13 * fbm(vec2(x * 1.4, k)) + 0.035 * ns(vec2(x * 13.0, k));
    c = mix(c, mix(vec3(0.07, 0.135, 0.13), vec3(0.018, 0.042, 0.038), k / 2.0), ss(0.004, -0.004, uv.y - t));
  }
  c += vec3(0.12, 0.18, 0.15) * exp(-pow((uv.y - 0.36) * 9.0, 2.0)) * fbm(vec2(p.x * 1.6 + T * 0.03, 3.0)) * 0.6;
  for (int i = 0; i < 6; i++) {
    float z = float(i) / 5.0, n = 52.0 - z * 34.0;
    float wind = (fb3(vec2(p.x * 1.2 - T * 0.32, z * 3.0)) - 0.5) * 0.17;
    float base = 0.3 - z * 0.37, tall = 0.13 + z * 0.24, up = clamp((uv.y - base) / tall, 0.0, 1.0);
    float x = p.x + wind * up * up;
    for (int j = 0; j < 2; j++) {
      float o = float(j) * 0.5, id = floor(x * n + o), f = fract(x * n + o) - 0.5, r = h1(id + z * 91.0 + o * 7.0);
      float top = base + tall * (0.45 + 0.55 * r), u = clamp((uv.y - base) / (top - base), 0.0, 1.0);
      float lean = (r - 0.5) * 0.8 * u * u, w = 0.24 * (1.0 - u * u);
      float b = ss(w, w * 0.55, abs(f - lean)) * step(uv.y, top);
      vec3 g = mix(vec3(0.085, 0.17, 0.115), vec3(0.012, 0.036, 0.02), z) * (0.45 + 1.15 * u);
      c = mix(c, g, b);
    }
    c = mix(c, mix(vec3(0.03, 0.06, 0.05), vec3(0.004, 0.01, 0.007), z), ss(0.02, -0.02, uv.y - base));
  }
  for (int i = 0; i < 18; i++) {
    float k = float(i), s = 0.12 + 0.12 * h1(k);
    vec2 f = vec2((h1(k + 1.0) - 0.5) * 1.8 + 0.12 * sin(T * s + k * 3.0), -0.26 + 0.4 * h1(k + 2.0) + 0.06 * sin(T * s * 1.7 + k));
    float l = length(p - f), on = pow(0.5 + 0.5 * sin(T * (0.6 + h1(k + 3.0)) + k * 5.0), 2.0);
    c += vec3(0.85, 1.0, 0.32) * on * (0.000016 / (l * l + 0.000012) + 0.0009 / (l * l + 0.004));
  }
  return c;
}`,
  // 19 Coral Reef: light through the surface, playing on the sand.
  `
float caus(vec2 q) {
  q = mod(q * TAU, TAU) - 250.0; vec2 i = q; float c = 1.0, t = T * 0.45 + 23.0;
  for (int n = 0; n < 5; n++) { float k = t * (1.0 - 3.5 / float(n + 1)); i = q + vec2(cos(k - i.x) + sin(k + i.y), sin(k - i.y) + cos(k + i.x)); c += 1.0 / length(vec2(q.x / (sin(i.x + k) / 0.005), q.y / (cos(i.y + k) / 0.005))); }
  return pow(abs(1.17 - pow(c / 5.0, 1.4)), 8.0);
}
vec3 scene(vec2 uv, vec2 p) {
  vec3 c = mix(vec3(0.008, 0.075, 0.13), vec3(0.05, 0.36, 0.46), pow(uv.y, 1.5));
  float ang = (p.x + 0.12) / (0.95 - p.y);
  float ray = fb3(vec2(ang * 7.0, T * 0.14)) * fb3(vec2(ang * 15.0 + 4.0, T * 0.1));
  c += vec3(0.35, 0.75, 0.75) * ray * uv.y * 0.75;
  float bed = 0.3 + 0.035 * sin(p.x * 3.0 + 1.0) + 0.02 * fbm(vec2(p.x * 6.0, 1.0));
  float d = bed - uv.y;
  if (d > 0.0) {
    float z = 0.26 / (d + 0.1);
    vec2 g = vec2(p.x * z, z);
    vec3 sand = vec3(0.16, 0.24, 0.23) * (0.75 + 0.4 * fbm(g * 9.0)) + vec3(0.5, 0.75, 0.65) * min(caus(g * 0.42), 1.3) * 0.4;
    c = mix(vec3(0.018, 0.14, 0.2), sand, ss(0.0, 0.26, d));
  }
  for (int i = 0; i < 3; i++) {
    float k = float(i), x = p.x * (3.4 - k) + k * 5.7;
    float t = 0.13 + (0.2 - k * 0.055) * pow(fbm(vec2(x * 1.7, k * 3.0)), 1.5) * 2.0 + 0.035 * abs(sin(x * 8.0 + 3.0 * ns(vec2(x * 3.0, k)))) + 0.05 * ns(vec2(x * 11.0, uv.y * 24.0));
    float in1 = ss(0.004, -0.004, uv.y - t + k * 0.05);
    vec3 cc = mix(vec3(0.05, 0.17, 0.21), mix(vec3(0.42, 0.11, 0.16), vec3(0.4, 0.2, 0.07), ns(vec2(x * 1.2, 7.0))), 0.25 + k * 0.28);
    c = mix(c, cc * (0.35 + 0.8 * ns(vec2(x * 16.0, uv.y * 34.0))) * (0.45 + uv.y * 2.4), in1);
  }
  for (int i = 0; i < 12; i++) {
    float k = float(i), v = 0.02 + 0.022 * h1(k + 6.0), dir = k < 6.0 ? 1.0 : -1.0;
    vec2 f = vec2(mod(h1(k) * 2.4 + T * v * dir, 2.4) - 1.2, 0.02 + 0.32 * h1(k + 9.0) + 0.012 * sin(T * 0.7 + k));
    vec2 q = (p - f) * vec2(dir, 1.0) / (0.014 + 0.012 * h1(k + 2.0));
    q.y += 0.12 * sin(T * 5.0 + k + q.x * 2.0) * ss(0.4, -1.4, q.x);
    float body = ss(1.0, 0.85, length(q * vec2(0.85, 2.1)));
    float tail = ss(0.12, 0.0, abs(q.y) - (-q.x - 0.85) * 0.75) * step(-1.75, q.x) * step(q.x, -0.85);
    c = mix(c, mix(vec3(0.95, 0.6, 0.16), vec3(0.3, 0.62, 0.8), step(0.5, h1(k + 4.0))) * (0.45 + 0.35 * q.y + 0.2), max(body, tail) * 0.85);
  }
  return c * 0.85 + 0.05 * starsAt(p + vec2(T * 0.004, -T * 0.008), 26.0, 0.75);
}`,
  // 20 Crystal Cave: facets of amethyst with light moving inside.
  `
vec4 vor(vec2 q) {
  vec2 i = floor(q), f = fract(q); float a = 8.0, b = 8.0; vec2 id = vec2(0.0);
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec2 g = vec2(float(x), float(y)); float d = dot(abs(g + h22(i + g) - f), vec2(0.72, 1.0));
    if (d < a) { b = a; a = d; id = i + g; } else if (d < b) b = d;
  }
  return vec4(b - a, a, id);
}
vec3 scene(vec2 uv, vec2 p) {
  vec3 c = vec3(0.012, 0.006, 0.026);
  for (int l = 0; l < 3; l++) {
    float k = float(l), s = 2.3 + k * 1.7; float a = 0.35 - k * 0.5;
    vec2 q = mat2(cos(a), -sin(a), sin(a), cos(a)) * p * s * vec2(1.0, 0.5) + k * 11.0;
    vec4 v = vor(q); vec2 r = h22(v.zw + k);
    vec3 n = normalize(vec3(r - 0.5, 0.42));
    vec3 li = normalize(vec3(sin(T * 0.16) * 0.8, 0.45 + 0.35 * cos(T * 0.12), 0.7));
    float spec = pow(max(dot(n, li), 0.0), 18.0), dif = max(dot(n, li), 0.0);
    float glow = pow(0.5 + 0.5 * sin(T * 0.35 + r.x * TAU), 3.0);
    vec3 tint = mix(vec3(0.38, 0.13, 0.72), vec3(0.82, 0.32, 0.86), r.y);
    float depth = 0.5 + 0.5 * fb3(q * 2.2 + r * 9.0);
    vec3 g = tint * (0.07 + 0.34 * dif * dif * depth) + vec3(0.95, 0.85, 1.0) * spec * 0.42 + tint * glow * (1.0 - v.y) * 0.16;
    g += vec3(0.8, 0.62, 1.0) * exp(-v.x * 44.0) * (0.14 + 0.34 * dif);
    c = l == 0 ? g * 0.62 : mix(c, g, step(0.55, fb3(v.zw * 0.31 + k * 5.0)) * 0.8);
  }
  return c * (0.45 + 0.75 * ss(0.95, 0.15, length(p - vec2(0.25 * sin(T * 0.07), 0.05))));
}`,
  // 21 Black Marble: polished stone with veins of gold.
  `
vec3 scene(vec2 uv, vec2 p) {
  vec2 q = p * 1.5 + vec2(T * 0.006, 4.0);
  vec2 w = vec2(fbm(q * 1.2), fbm(q * 1.2 + 5.2));
  vec2 z = q + w * 1.5;
  float v = 1.0 - abs(2.0 * fbm(z * 1.15) - 1.0), v2 = 1.0 - abs(2.0 * fbm(z * 2.6 + 8.0) - 1.0);
  float vein = ss(0.955, 0.998, v), fine = ss(0.965, 0.998, v2) * 0.5, grey = pow(v, 7.0);
  vec3 c = vec3(0.012, 0.012, 0.015) + vec3(0.055, 0.057, 0.066) * grey + 0.022 * fbm(z * 5.0);
  float grain = 0.6 + 0.8 * ns(z * 42.0);
  float sweep = exp(-pow((p.x * 0.8 + p.y * 0.5 - sin(T * 0.13) * 0.85) * 2.6, 2.0));
  c += mix(vec3(0.42, 0.27, 0.08), vec3(1.0, 0.8, 0.42), sweep) * (vein + fine) * grain * (0.42 + 0.95 * sweep);
  c += vec3(0.3, 0.32, 0.36) * sweep * 0.055;
  float win = ss(0.02, 0.0, abs(fract((p.x + p.y * 0.35 + w.x * 0.05) * 1.1 + 0.2) - 0.5) - 0.11);
  return c + win * 0.013;
}`,
  // 22 Copper Circuit: signals running over a dark board.
  `
vec3 scene(vec2 uv, vec2 p) {
  vec2 q = p * mat2(0.985, -0.17, 0.17, 0.985);
  vec3 c = vec3(0.012, 0.058, 0.05) * (0.8 + 0.4 * ns(q * 90.0));
  for (int l = 0; l < 2; l++) {
    float k = float(l), n = 11.0 + k * 9.0;
    vec2 g = q * n + k * 5.0, id = floor(g), f = fract(g) - 0.5;
    float t = h2(id + k * 31.0), on = step(0.2, h2(id * 1.3 + 7.0));
    if (t > 0.5) f.x = -f.x;
    vec2 a = f - 0.5 * sign(f.x + f.y + 0.0001);
    float d = abs(abs(a.x) + abs(a.y) - 0.5) * 0.7071;
    float w = 0.05, line = ss(w, w * 0.6, d) * on;
    float edge = ss(w, w * 0.2, d) - ss(w * 0.55, 0.0, d);
    float along = (id.x + id.y * 1.7) * 0.13 + (a.x - a.y) * 0.13;
    float pulse = pow(fract(along * 0.6 - T * (0.16 + 0.06 * k) + h2(floor(id / 5.0)) * 3.0), 16.0);
    vec3 cu = vec3(0.8, 0.4, 0.18) * (0.42 + 0.4 * edge) * (0.7 + 0.5 * sin(p.x * 2.0 + p.y * 3.0 + T * 0.12));
    float dim = 1.0 - k * 0.45;
    c = mix(c, cu * dim, line * 0.92);
    c += vec3(1.0, 0.62, 0.26) * pulse * on * (line * 1.7 + 0.012 / (d + 0.03) * 0.8) * dim;
    float pad = length(f), has = step(0.86, h2(id + 77.0));
    c = mix(c, vec3(0.7, 0.42, 0.2) * (0.55 + f.y), ss(0.24, 0.21, pad) * has * dim);
    c = mix(c, vec3(0.004, 0.01, 0.01), ss(0.11, 0.09, pad) * has);
  }
  vec2 s = abs(q - vec2(0.42, 0.12)) - vec2(0.17, 0.13);
  float chip = max(s.x, s.y);
  c = mix(c, vec3(0.022, 0.024, 0.027) + 0.02 * ss(-0.012, 0.0, chip) + 0.012 * fbm(q * 40.0), ss(0.002, -0.002, chip));
  float pins = step(0.5, fract((s.x > s.y ? q.y : q.x) * 38.0)) * ss(0.026, 0.024, chip) * step(0.0, chip) * step(min(s.x, s.y), -0.006);
  c = mix(c, vec3(0.5, 0.46, 0.4) * 0.6, pins);
  return c * (1.1 - 0.5 * length(p));
}`,
  // 23 Ink Smoke: two inks folding into each other in still water.
  `
vec3 scene(vec2 uv, vec2 p) {
  vec2 q = p * 1.35 + 3.0; float t = T * 0.035;
  vec2 a = vec2(fbm(q + t), fbm(q + vec2(5.2, 1.3) - t));
  vec2 b = vec2(fbm(q + 2.6 * a + vec2(1.7, 9.2) + t * 1.4), fbm(q + 2.6 * a + vec2(8.3, 2.8) - t));
  float f = fbm(q + 2.7 * b), g = fbm(q + 2.7 * b + vec2(0.05, 0.07));
  float lit = clamp(0.5 + (f - g) * 6.0, 0.0, 1.6);
  float d = ss(0.28, 0.82, f);
  vec3 ink = mix(vec3(0.02, 0.4, 0.46), vec3(0.72, 0.07, 0.38), ss(0.32, 0.68, b.x));
  ink = mix(ink, vec3(0.95, 0.5, 0.24), ss(0.52, 0.8, a.y) * 0.6);
  return vec3(0.01, 0.012, 0.022) + ink * d * (0.32 + 0.75 * lit) + vec3(0.7, 0.8, 0.95) * pow(d, 5.0) * 0.16 * lit;
}`,
  // 24 Above the Clouds: a sea of cloud with the sun going down in it.
  `
vec3 scene(vec2 uv, vec2 p) {
  vec2 s = vec2(-0.28, 0.115);
  float l = length((p - s) * vec2(0.85, 1.0));
  vec3 c = mix(vec3(1.0, 0.47, 0.24), vec3(0.09, 0.11, 0.3), ss(0.0, 0.52, p.y));
  c = mix(c, vec3(0.75, 0.24, 0.32), ss(0.28, 0.1, abs(p.y - 0.22)) * 0.45);
  float ci = ss(0.48, 0.82, fbm(vec2(p.x * 1.3 + T * 0.006, p.y * 6.0) + 2.0));
  c = mix(c, vec3(1.0, 0.56, 0.42), ci * 0.42 * ss(0.05, 0.3, p.y));
  c += vec3(1.0, 0.76, 0.42) * (ss(0.05, 0.044, l) + 0.018 / (l * l + 0.03));
  c *= 0.58;
  for (int i = 0; i < 8; i++) {
    float z = float(i) / 7.0, sc = mix(5.5, 1.15, sqrt(z));
    vec2 q = vec2(p.x * sc + T * (0.012 + 0.03 * z) + z * 17.0, z * 9.0);
    float base = 0.085 - 0.56 * pow(z, 1.35);
    float n = fbm(q) + 0.18 * abs(2.0 * ns(q * 5.0 + vec2(0.0, p.y * sc * 3.0)) - 1.0);
    float h = base + (n - 0.42) * mix(0.05, 0.33, z), d = h - p.y;
    float body = fbm(vec2(p.x * sc * 1.6, p.y * sc * 2.6) + vec2(T * 0.02, 0.0) + z * 23.0);
    float rim = exp(-max(d, 0.0) * mix(42.0, 13.0, z));
    float sun = exp(-abs(p.x - s.x) * 1.6);
    vec3 shade = mix(vec3(0.42, 0.2, 0.29), vec3(0.085, 0.07, 0.17), ss(0.0, 0.9, z));
    vec3 g = shade * (0.55 + 0.75 * body) + vec3(1.0, 0.53, 0.29) * rim * (0.16 + 0.5 * sun) * (0.35 + body) * mix(1.0, 0.5, z);
    c = mix(c, g, ss(0.0, mix(0.006, 0.035, z), d));
  }
  return c;
}`,
]

interface Live {
  canvas: HTMLCanvasElement
  gl: WebGLRenderingContext
  programs: Map<number, WebGLProgram | null>
}

let live: Live | null | undefined

function compile(gl: WebGLRenderingContext, kind: number, source: string): WebGLShader | null {
  const shader = gl.createShader(kind)
  if (!shader) return null
  gl.shaderSource(shader, source)
  gl.compileShader(shader)
  if (gl.getShaderParameter(shader, gl.COMPILE_STATUS)) return shader
  if (!gl.isContextLost()) console.warn('background scene:', gl.getShaderInfoLog(shader))
  return null
}

function start(): Live | null {
  const canvas = document.createElement('canvas')
  const gl = canvas.getContext('webgl', { alpha: false, antialias: false, depth: false, powerPreference: 'low-power' })
  if (!gl) return null
  // The driver took the card away (a new driver, a crash): begin anew.
  canvas.addEventListener('webglcontextlost', () => { live = undefined }, { once: true })
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
  gl.enableVertexAttribArray(0)
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
  return { canvas, gl, programs: new Map() }
}

function program(state: Live, index: number): WebGLProgram | null {
  const known = state.programs.get(index)
  if (known !== undefined) return known
  const { gl } = state
  const source = SCENES[index]
  const vertex = compile(gl, gl.VERTEX_SHADER, 'attribute vec2 v; void main() { gl_Position = vec4(v, 0.0, 1.0); }')
  const fragment = source ? compile(gl, gl.FRAGMENT_SHADER, HEAD + source + TAIL) : null
  let made: WebGLProgram | null = null
  if (vertex && fragment) {
    made = gl.createProgram()
    if (made) {
      gl.attachShader(made, vertex)
      gl.attachShader(made, fragment)
      gl.bindAttribLocation(made, 0, 'v')
      gl.linkProgram(made)
      if (!gl.getProgramParameter(made, gl.LINK_STATUS)) made = null
    }
  }
  state.programs.set(index, made)
  return made
}

/**
 * Draws the scene `background` for a window of `w` by `h` at the time `t`.
 * `tint` colours it like the accent, 0 (as it is) to 1. Null where the PC
 * has no WebGL: the caller draws something plain.
 */
export function drawLiveScene(background: number, w: number, h: number, t: number, accent: [number, number, number], tint: number): HTMLCanvasElement | null {
  if (live === undefined) live = start()
  if (!live) return null
  const made = program(live, background - FIRST_LIVE_SCENE)
  if (!made) return null
  const { canvas, gl } = live
  // No more than about 1280 by 720 points: enough for something behind glass.
  const scale = Math.min(1, Math.sqrt((1280 * 720) / Math.max(w * h, 1)))
  const [cw, ch] = [Math.max(1, Math.round(w * scale)), Math.max(1, Math.round(h * scale))]
  if (canvas.width !== cw || canvas.height !== ch) {
    canvas.width = cw
    canvas.height = ch
  }
  gl.viewport(0, 0, cw, ch)
  gl.useProgram(made)
  gl.uniform2f(gl.getUniformLocation(made, 'R'), cw, ch)
  gl.uniform1f(gl.getUniformLocation(made, 'T'), t)
  gl.uniform3f(gl.getUniformLocation(made, 'A'), accent[0] / 255, accent[1] / 255, accent[2] / 255)
  gl.uniform1f(gl.getUniformLocation(made, 'K'), tint)
  gl.drawArrays(gl.TRIANGLES, 0, 3)
  return canvas
}

export const LIVE_SCENES = SCENES.length
