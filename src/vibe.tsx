import React, { useEffect, useRef } from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";

interface VibeFramePayload {
  wave: number[];
  theme: string;
  hw_accel: boolean;
  layer: string;
  opacity: number;
  time_base_ms: number;
  bloom_intensity: number;
  max_fps: number;
  vsync: boolean;
  is_playing: boolean;
  scope_color: string | null;
  scope_color_mode: string;
  scope_gradient: string[];
  scope_rainbow: boolean;
  scope_punch: number;
  scope_boost: number;
  scope_thickness: number;
  scope_size: number;
  scope_crop: number;
  scope_x_offset: number;
  scope_y_offset: number;
  particle_color_1: string;
  particle_color_2: string;
  particle_speed: number;
  particle_direction: number | null;
  mouse_control: boolean;
  cursor_x: number | null;
  cursor_y: number | null;
  screen_shake: boolean;
  shake_x: number;
  shake_y: number;
  reactive: boolean;
  audio_energy: number;
  kick_energy: number;
}

const THEME_RGB: Record<string, [number, number, number]> = {
  amber: [232, 157, 72],
  vermilion: [242, 99, 95],
  emerald: [52, 211, 153],
  cobalt: [91, 155, 255],
  violet: [180, 130, 255],
};

function parseHexRgb(hex: string | null | undefined, fallback: [number, number, number]): [number, number, number] {
  if (!hex) return fallback;
  const clean = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return fallback;
  const n = parseInt(clean, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function hslToRgbNorm(h: number, s: number, l: number): [number, number, number] {
  const hue = ((h % 1) + 1) % 1;
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((hue * 6) % 2) - 1));
  const m = l - c * 0.5;
  let r = 0;
  let g = 0;
  let b = 0;
  const sector = Math.floor(hue * 6);
  if (sector === 0) {
    r = c; g = x; b = 0;
  } else if (sector === 1) {
    r = x; g = c; b = 0;
  } else if (sector === 2) {
    r = 0; g = c; b = x;
  } else if (sector === 3) {
    r = 0; g = x; b = c;
  } else if (sector === 4) {
    r = x; g = 0; b = c;
  } else {
    r = c; g = 0; b = x;
  }
  return [r + m, g + m, b + m];
}

function makeScopeColorSampler(
  state: VibeFramePayload,
  themeRgb: [number, number, number],
  nowSec: number
): (u: number) => [number, number, number] {
  if (state.scope_rainbow) {
    return (u: number) => hslToRgbNorm(u * 0.85 - nowSec * 0.14, 0.9, 0.62);
  }
  if (state.scope_color_mode === "gradient" && state.scope_gradient.length >= 2) {
    const stops = state.scope_gradient
      .slice(0, 4)
      .map((hex) => {
        const [r, g, b] = parseHexRgb(hex, themeRgb);
        return [r / 255, g / 255, b / 255] as [number, number, number];
      });
    const maxSeg = stops.length - 1;
    return (u: number) => {
      const clamped = Math.max(0, Math.min(1, u));
      const scaled = clamped * maxSeg;
      const idx = Math.min(maxSeg - 1, Math.floor(scaled));
      const t = scaled - idx;
      const a = stops[idx];
      const b = stops[idx + 1];
      return [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
      ];
    };
  }
  const [sr, sg, sb] = parseHexRgb(state.scope_color, themeRgb);
  const nr = sr / 255;
  const ng = sg / 255;
  const nb = sb / 255;
  return () => [nr, ng, nb];
}

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  pushVx: number;
  pushVy: number;
  size: number;
  phase: number;
  group: 1 | 2;
  driftUp: boolean;
  life: number;
}

function makeParticles(): Particle[] {
  const out: Particle[] = [];
  for (let i = 0; i < 42; i++) {
    out.push({
      x: Math.random(),
      y: Math.random(),
      vx: (Math.random() - 0.5) * 0.022,
      vy: (Math.random() - 0.5) * 0.018 - 0.008,
      pushVx: 0,
      pushVy: 0,
      size: 1.8 + Math.random() * 2.6,
      phase: Math.random() * Math.PI * 2,
      group: 1,
      driftUp: i % 2 === 0,
      life: Math.random(),
    });
  }
  for (let i = 0; i < 42; i++) {
    out.push({
      x: Math.random(),
      y: Math.random(),
      vx: (Math.random() - 0.5) * 0.02,
      vy: (Math.random() - 0.5) * 0.016,
      pushVx: 0,
      pushVy: 0,
      size: 1.9 + Math.random() * 2.7,
      phase: Math.random() * Math.PI * 2,
      group: 2,
      driftUp: false,
      life: Math.random(),
    });
  }
  return out;
}

const RAW_POINTS = 128;
const CURVE_SUBDIV = 4;
const CURVE_POINTS = (RAW_POINTS - 1) * CURVE_SUBDIV + 1;
const FLOATS_PER_VERTEX = 7;
const VERTEX_STRIDE_BYTES = FLOATS_PER_VERTEX * 4;

function smoothAndSubdivideWave(
  rawSmooth: Float32Array,
  tempBuf: Float32Array,
  filteredBuf: Float32Array,
  outX: Float32Array,
  outY: Float32Array,
  punch: number,
  size: number,
  crop: number,
  xOffset: number,
  yOffset: number
): void {
  const safePunch = Math.max(0.5, Math.min(3.0, punch || 1.0));
  const safeSize = Math.max(0.25, Math.min(1.75, size || 1.0));
  const safeCrop = Math.max(0.0, Math.min(0.8, crop || 0.0));
  const safeXOff = Math.max(-0.5, Math.min(0.5, xOffset || 0.0));
  const safeYOff = Math.max(-0.5, Math.min(0.5, yOffset || 0.0));
  const drive = 1.18 / Math.sqrt(safePunch);
  const halfSpan = Math.max(0.05, (1.0 - safeCrop) * safeSize);

  // Pass 1: 3-tap binomial spatial filter on clamped endpoints
  for (let i = 0; i < RAW_POINTS; i++) {
    const prev = rawSmooth[i > 0 ? i - 1 : 0];
    const curr = rawSmooth[i];
    const next = rawSmooth[i + 1 < RAW_POINTS ? i + 1 : RAW_POINTS - 1];
    tempBuf[i] = prev * 0.22 + curr * 0.56 + next * 0.22;
  }
  // Pass 2 + soft-knee peak compression scaled by Punch (punch=1.0 matches v1.2.2)
  for (let i = 0; i < RAW_POINTS; i++) {
    const prev = tempBuf[i > 0 ? i - 1 : 0];
    const curr = tempBuf[i];
    const next = tempBuf[i + 1 < RAW_POINTS ? i + 1 : RAW_POINTS - 1];
    const s = prev * 0.22 + curr * 0.56 + next * 0.22;
    filteredBuf[i] = (Math.tanh(s * drive) / drive) * safePunch;
  }

  let outIdx = 0;
  const maxSeg = RAW_POINTS - 1;
  for (let i = 0; i < maxSeg; i++) {
    const p0 = filteredBuf[i > 0 ? i - 1 : 0];
    const p1 = filteredBuf[i];
    const p2 = filteredBuf[i + 1];
    const p3 = filteredBuf[i + 2 < RAW_POINTS ? i + 2 : maxSeg];
    const subCount = i === maxSeg - 1 ? CURVE_SUBDIV + 1 : CURVE_SUBDIV;
    for (let s = 0; s < subCount; s++) {
      const t = s / CURVE_SUBDIV;
      const t2 = t * t;
      const t3 = t2 * t;
      const amp =
        0.5 *
        (2 * p1 +
          (-p0 + p2) * t +
          (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 +
          (-p0 + 3 * p1 - 3 * p2 + p3) * t3);
      const u = outIdx / (CURVE_POINTS - 1);
      outX[outIdx] = (-1.0 + u * 2.0) * halfSpan + safeXOff * 2.0;
      const edgeShape = Math.pow(Math.sin(u * Math.PI), 0.45);
      outY[outIdx] = amp * 0.28 * safeSize * (0.25 + 0.75 * edgeShape) + safeYOff * 2.0;
      outIdx++;
    }
  }
}

function buildRibbonStrip(
  outVerts: Float32Array,
  xs: Float32Array,
  ys: Float32Array,
  count: number,
  aspect: number,
  halfWidthNdc: number,
  colorAt: (u: number) => [number, number, number],
  peakLift: number,
  baseAlpha: number
): void {
  let out = 0;
  for (let i = 0; i < count; i++) {
    const iPrev = i > 0 ? i - 1 : 0;
    const iNext = i + 1 < count ? i + 1 : count - 1;
    const dxIso = Math.max(1e-5, (xs[iNext] - xs[iPrev]) * aspect);
    const dyIso = ys[iNext] - ys[iPrev];
    const slope = dyIso / dxIso;
    const halfY = halfWidthNdc * Math.min(2.6, Math.hypot(1.0, slope));
    const u = i / (count - 1);
    const edgeFade = Math.pow(Math.sin(u * Math.PI), 0.35);
    const a = baseAlpha * (0.28 + 0.72 * edgeFade);
    const [br, bg, bb] = colorAt(u);
    const r = Math.min(1.0, br + (1.0 - br) * peakLift);
    const g = Math.min(1.0, bg + (1.0 - bg) * peakLift);
    const b = Math.min(1.0, bb + (1.0 - bb) * peakLift);

    outVerts[out++] = xs[i];
    outVerts[out++] = ys[i] + halfY;
    outVerts[out++] = r;
    outVerts[out++] = g;
    outVerts[out++] = b;
    outVerts[out++] = a;
    outVerts[out++] = 1.0;

    outVerts[out++] = xs[i];
    outVerts[out++] = ys[i] - halfY;
    outVerts[out++] = r;
    outVerts[out++] = g;
    outVerts[out++] = b;
    outVerts[out++] = a;
    outVerts[out++] = -1.0;
  }
}

interface FboTarget {
  fbo: WebGLFramebuffer;
  tex: WebGLTexture;
  w: number;
  h: number;
}

function createFboTarget(
  gl: WebGL2RenderingContext,
  w: number,
  h: number,
  useFloat: boolean
): FboTarget | null {
  const safeW = Math.max(2, Math.floor(w));
  const safeH = Math.max(2, Math.floor(h));
  const tex = gl.createTexture();
  const fbo = gl.createFramebuffer();
  if (!tex || !fbo) {
    if (tex) gl.deleteTexture(tex);
    if (fbo) gl.deleteFramebuffer(fbo);
    return null;
  }
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  if (useFloat) {
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, safeW, safeH, 0, gl.RGBA, gl.HALF_FLOAT, null);
  } else {
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, safeW, safeH, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
  }
  gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
  const status = gl.checkFramebufferStatus(gl.FRAMEBUFFER);
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  gl.bindTexture(gl.TEXTURE_2D, null);
  if (status !== gl.FRAMEBUFFER_COMPLETE) {
    gl.deleteTexture(tex);
    gl.deleteFramebuffer(fbo);
    return null;
  }
  return { fbo, tex, w: safeW, h: safeH };
}

function destroyFboTarget(gl: WebGL2RenderingContext, target: FboTarget | null): void {
  if (!target) return;
  gl.deleteFramebuffer(target.fbo);
  gl.deleteTexture(target.tex);
}

function compileProgram(
  gl: WebGL2RenderingContext,
  vsSrc: string,
  fsSrc: string
): WebGLProgram | null {
  const compile = (type: number, src: string) => {
    const s = gl.createShader(type);
    if (!s) return null;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
      gl.deleteShader(s);
      return null;
    }
    return s;
  };
  const vs = compile(gl.VERTEX_SHADER, vsSrc);
  const fs = compile(gl.FRAGMENT_SHADER, fsSrc);
  if (!vs || !fs) {
    if (vs) gl.deleteShader(vs);
    if (fs) gl.deleteShader(fs);
    return null;
  }
  const prog = gl.createProgram();
  if (!prog) {
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    return null;
  }
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  gl.deleteShader(vs);
  gl.deleteShader(fs);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    gl.deleteProgram(prog);
    return null;
  }
  return prog;
}

const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const VibeCanvas: React.FC = () => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const params = new URLSearchParams(window.location.search);
    const previewTheme = params.get("previewTheme") ?? "amber";
    const previewLayer = params.get("layer") ?? "top";
    const previewBloom = Number(params.get("bloom") ?? "0.65");
    const previewMaxFps = Number(params.get("fps") ?? "60");
    const previewPunch = Number(params.get("punch") ?? "1.0");
    const previewThickness = Number(params.get("thickness") ?? "1.0");
    const previewSize = Number(params.get("size") ?? "1.0");
    const previewCrop = Number(params.get("crop") ?? "0.0");
    const previewXOff = Number(params.get("xoff") ?? "0.0");
    const previewYOff = Number(params.get("yoff") ?? "0.0");
    const useWebGl = params.get("hw") !== "0";

    let state: VibeFramePayload = {
      wave: new Array(128).fill(0),
      theme: previewTheme,
      hw_accel: useWebGl,
      layer: previewLayer,
      opacity: 0.68,
      time_base_ms: 60,
      bloom_intensity: Number.isFinite(previewBloom) ? previewBloom : 0.65,
      max_fps: Number.isFinite(previewMaxFps) ? previewMaxFps : 60,
      vsync: params.get("vsync") === "1",
      is_playing: true,
      scope_color: null,
      scope_color_mode: params.get("gradient") === "1" ? "gradient" : "solid",
      scope_gradient: ["#34D399", "#5B9BFF", "#B482FF"],
      scope_rainbow: params.get("rainbow") === "1",
      scope_punch: Number.isFinite(previewPunch) ? previewPunch : 1.0,
      scope_boost: 0.0,
      scope_thickness: Number.isFinite(previewThickness) ? previewThickness : 1.0,
      scope_size: Number.isFinite(previewSize) ? previewSize : 1.0,
      scope_crop: Number.isFinite(previewCrop) ? previewCrop : 0.0,
      scope_x_offset: Number.isFinite(previewXOff) ? previewXOff : 0.0,
      scope_y_offset: Number.isFinite(previewYOff) ? previewYOff : 0.0,
      particle_color_1: "#FF943E",
      particle_color_2: "#5B9BFF",
      particle_speed: 1.0,
      particle_direction: null,
      mouse_control: params.get("mouse") === "1",
      cursor_x: null,
      cursor_y: null,
      screen_shake: params.get("shake") === "1",
      shake_x: 0,
      shake_y: 0,
      reactive: params.get("reactive") === "1",
      audio_energy: 0.0,
      kick_energy: 0.0,
    };

    const particles = makeParticles();
    const smoothWave = new Float32Array(RAW_POINTS);
    const tempWave = new Float32Array(RAW_POINTS);
    const filteredWave = new Float32Array(RAW_POINTS);
    const curveX = new Float32Array(CURVE_POINTS);
    const curveY = new Float32Array(CURVE_POINTS);
    const ribbonVerts = new Float32Array(CURVE_POINTS * 2 * FLOATS_PER_VERTEX);
    const ptVerts = new Float32Array(particles.length * FLOATS_PER_VERTEX);
    let alive = true;
    let hasLoadedFrame = !isTauri();
    let lastTime = performance.now();
    let lastPoll = 0;
    let pollInFlight = false;
    let pollStartedAt = 0;
    let lastDraw = 0;
    let smoothEnergy = 0;
    let smoothKick = 0;
    let smoothPeak = 0;
    let idleTimer: number | null = null;
    let wasScreensaver = false;
    let prevCursorX: number | null = null;
    let prevCursorY: number | null = null;
    let localMouseX: number | null = null;
    let localMouseY: number | null = null;

    const setCursorHidden = (hide: boolean) => {
      const val = hide ? "none" : "default";
      document.documentElement.style.cursor = val;
      canvas.style.cursor = val;
    };

    const clearIdleTimer = () => {
      if (idleTimer !== null) {
        window.clearTimeout(idleTimer);
        idleTimer = null;
      }
      setCursorHidden(false);
    };

    const armIdleTimer = () => {
      clearIdleTimer();
      if (state.layer === "screensaver") {
        idleTimer = window.setTimeout(() => {
          if (alive && state.layer === "screensaver") {
            setCursorHidden(true);
          }
        }, 2500);
      }
    };

    const onMouseMove = (e: MouseEvent) => {
      const rect = canvas.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        localMouseX = (e.clientX - rect.left) / rect.width;
        localMouseY = (e.clientY - rect.top) / rect.height;
      }
      armIdleTimer();
    };
    const onMouseEnter = () => armIdleTimer();
    const onMouseLeave = () => {
      localMouseX = null;
      localMouseY = null;
      clearIdleTimer();
    };
    const triggerScreensaverExit = () => {
      if (state.layer !== "screensaver") return;
      clearIdleTimer();
      if (isTauri()) {
        void invoke("exit_screensaver").catch(() => {});
      }
    };
    const onMouseDown = (e: MouseEvent) => {
      if (state.layer === "screensaver" && (e.button === 0 || e.button === 1 || e.button === 2)) {
        e.preventDefault();
        triggerScreensaverExit();
      }
    };
    const onContextMenu = (e: MouseEvent) => {
      if (state.layer === "screensaver") {
        e.preventDefault();
        triggerScreensaverExit();
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (
        state.layer === "screensaver" &&
        (e.key === "Escape" || e.key === " " || e.key === "Enter" || e.key === "Backspace")
      ) {
        e.preventDefault();
        triggerScreensaverExit();
      }
    };

    canvas.addEventListener("mousemove", onMouseMove);
    canvas.addEventListener("mouseenter", onMouseEnter);
    canvas.addEventListener("mouseleave", onMouseLeave);
    canvas.addEventListener("mousedown", onMouseDown);
    canvas.addEventListener("contextmenu", onContextMenu);
    window.addEventListener("keydown", onKeyDown);

    let gl: WebGL2RenderingContext | null = null;
    if (useWebGl) {
      gl = canvas.getContext("webgl2", {
        alpha: true,
        antialias: true,
        powerPreference: "high-performance",
        premultipliedAlpha: true,
      });
    }

    let glProg: WebGLProgram | null = null;
    let kawaseDownProg: WebGLProgram | null = null;
    let kawaseUpProg: WebGLProgram | null = null;
    let compositeProg: WebGLProgram | null = null;
    let quadBuf: WebGLBuffer | null = null;
    let ptEmitBuf: WebGLBuffer | null = null;
    let ptCoreBuf: WebGLBuffer | null = null;
    let scopeEmitBuf: WebGLBuffer | null = null;
    let coreBuf: WebGLBuffer | null = null;
    let sceneFbo: FboTarget | null = null;
    let downFbo: FboTarget | null = null;
    let upFbo: FboTarget | null = null;
    let fboWidth = 0;
    let fboHeight = 0;
    let useFloatFbo = false;

    let posLoc = -1;
    let colLoc = -1;
    let edgeLoc = -1;
    let ptSizeLoc: WebGLUniformLocation | null = null;
    let isPointLoc: WebGLUniformLocation | null = null;
    let sharpPassLoc: WebGLUniformLocation | null = null;

    let downPosLoc = -1;
    let downTexLoc: WebGLUniformLocation | null = null;
    let downTexelLoc: WebGLUniformLocation | null = null;
    let downOffsetLoc: WebGLUniformLocation | null = null;

    let upPosLoc = -1;
    let upTexLoc: WebGLUniformLocation | null = null;
    let upTexelLoc: WebGLUniformLocation | null = null;
    let upOffsetLoc: WebGLUniformLocation | null = null;

    let compPosLoc = -1;
    let compTexLoc: WebGLUniformLocation | null = null;
    let compGainLoc: WebGLUniformLocation | null = null;

    if (gl) {
      const floatExt = gl.getExtension("EXT_color_buffer_float");
      useFloatFbo = Boolean(floatExt);

      const mainVs = `#version 300 es
        in vec2 a_pos;
        in vec4 a_col;
        in float a_edge;
        uniform float u_ptSize;
        out vec4 v_col;
        out float v_edge;
        void main() {
          gl_Position = vec4(a_pos, 0.0, 1.0);
          gl_PointSize = u_ptSize;
          v_col = a_col;
          v_edge = a_edge;
        }`;
      const mainFs = `#version 300 es
        precision mediump float;
        in vec4 v_col;
        in float v_edge;
        uniform int u_isPoint;
        uniform int u_sharpPass;
        out vec4 outColor;
        void main() {
          if (u_isPoint == 1) {
            vec2 d = gl_PointCoord - vec2(0.5);
            float dist = length(d) * 2.0;
            if (dist > 1.0) discard;
            float mask = u_sharpPass == 1
              ? (1.0 - smoothstep(0.72, 1.0, dist))
              : exp(-dist * dist * 2.2) * smoothstep(1.0, 0.65, dist);
            float alpha = v_col.a * mask;
            outColor = clamp(vec4(v_col.rgb * alpha, alpha), 0.0, 1.0);
          } else {
            float d = abs(v_edge);
            float feather = u_sharpPass == 1
              ? smoothstep(1.0, 0.42, d)
              : exp(-d * d * 2.6) * smoothstep(1.0, 0.72, d);
            float alpha = v_col.a * feather;
            outColor = clamp(vec4(v_col.rgb * alpha, alpha), 0.0, 1.0);
          }
        }`;

      const quadVs = `#version 300 es
        in vec2 a_pos;
        out vec2 v_uv;
        void main() {
          v_uv = a_pos * 0.5 + 0.5;
          gl_Position = vec4(a_pos, 0.0, 1.0);
        }`;

      const downFs = `#version 300 es
        precision mediump float;
        in vec2 v_uv;
        uniform sampler2D u_tex;
        uniform vec2 u_texelSize;
        uniform float u_offset;
        out vec4 outColor;
        void main() {
          vec2 hp = u_texelSize * u_offset;
          vec4 sum = texture(u_tex, v_uv) * 4.0;
          sum += texture(u_tex, v_uv + vec2(-hp.x, -hp.y));
          sum += texture(u_tex, v_uv + vec2( hp.x, -hp.y));
          sum += texture(u_tex, v_uv + vec2(-hp.x,  hp.y));
          sum += texture(u_tex, v_uv + vec2( hp.x,  hp.y));
          outColor = sum * 0.125;
        }`;

      const upFs = `#version 300 es
        precision mediump float;
        in vec2 v_uv;
        uniform sampler2D u_tex;
        uniform vec2 u_texelSize;
        uniform float u_offset;
        out vec4 outColor;
        void main() {
          vec2 hp = u_texelSize * u_offset;
          vec4 sum = vec4(0.0);
          sum += texture(u_tex, v_uv + vec2(-hp.x * 2.0, 0.0));
          sum += texture(u_tex, v_uv + vec2(-hp.x,  hp.y)) * 2.0;
          sum += texture(u_tex, v_uv + vec2(0.0,  hp.y * 2.0));
          sum += texture(u_tex, v_uv + vec2( hp.x,  hp.y)) * 2.0;
          sum += texture(u_tex, v_uv + vec2( hp.x * 2.0, 0.0));
          sum += texture(u_tex, v_uv + vec2( hp.x, -hp.y)) * 2.0;
          sum += texture(u_tex, v_uv + vec2(0.0, -hp.y * 2.0));
          sum += texture(u_tex, v_uv + vec2(-hp.x, -hp.y)) * 2.0;
          outColor = sum / 12.0;
        }`;

      const compFs = `#version 300 es
        precision mediump float;
        in vec2 v_uv;
        uniform sampler2D u_tex;
        uniform float u_gain;
        out vec4 outColor;
        void main() {
          vec4 s = texture(u_tex, v_uv);
          vec3 rgb = s.rgb * u_gain;
          float a = max(s.a * u_gain, max(rgb.r, max(rgb.g, rgb.b)));
          outColor = clamp(vec4(rgb, a), 0.0, 1.0);
        }`;

      glProg = compileProgram(gl, mainVs, mainFs);
      kawaseDownProg = compileProgram(gl, quadVs, downFs);
      kawaseUpProg = compileProgram(gl, quadVs, upFs);
      compositeProg = compileProgram(gl, quadVs, compFs);

      if (glProg) {
        const allocDyn = (byteSize: number) => {
          const b = gl!.createBuffer()!;
          gl!.bindBuffer(gl!.ARRAY_BUFFER, b);
          gl!.bufferData(gl!.ARRAY_BUFFER, byteSize, gl!.DYNAMIC_DRAW);
          return b;
        };
        ptEmitBuf = allocDyn(ptVerts.byteLength);
        ptCoreBuf = allocDyn(ptVerts.byteLength);
        scopeEmitBuf = allocDyn(ribbonVerts.byteLength);
        coreBuf = allocDyn(ribbonVerts.byteLength);

        posLoc = gl.getAttribLocation(glProg, "a_pos");
        colLoc = gl.getAttribLocation(glProg, "a_col");
        edgeLoc = gl.getAttribLocation(glProg, "a_edge");
        ptSizeLoc = gl.getUniformLocation(glProg, "u_ptSize");
        isPointLoc = gl.getUniformLocation(glProg, "u_isPoint");
        sharpPassLoc = gl.getUniformLocation(glProg, "u_sharpPass");

        quadBuf = gl.createBuffer();
        gl.bindBuffer(gl.ARRAY_BUFFER, quadBuf);
        gl.bufferData(
          gl.ARRAY_BUFFER,
          new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
          gl.STATIC_DRAW
        );

        if (kawaseDownProg) {
          downPosLoc = gl.getAttribLocation(kawaseDownProg, "a_pos");
          downTexLoc = gl.getUniformLocation(kawaseDownProg, "u_tex");
          downTexelLoc = gl.getUniformLocation(kawaseDownProg, "u_texelSize");
          downOffsetLoc = gl.getUniformLocation(kawaseDownProg, "u_offset");
        }
        if (kawaseUpProg) {
          upPosLoc = gl.getAttribLocation(kawaseUpProg, "a_pos");
          upTexLoc = gl.getUniformLocation(kawaseUpProg, "u_tex");
          upTexelLoc = gl.getUniformLocation(kawaseUpProg, "u_texelSize");
          upOffsetLoc = gl.getUniformLocation(kawaseUpProg, "u_offset");
        }
        if (compositeProg) {
          compPosLoc = gl.getAttribLocation(compositeProg, "a_pos");
          compTexLoc = gl.getUniformLocation(compositeProg, "u_tex");
          compGainLoc = gl.getUniformLocation(compositeProg, "u_gain");
        }
      } else {
        gl = null;
      }
    }

    const ensureFbos = (cw: number, ch: number) => {
      if (!gl || !kawaseDownProg || !kawaseUpProg || !compositeProg) return false;
      if (sceneFbo && downFbo && upFbo && fboWidth === cw && fboHeight === ch) {
        return true;
      }
      destroyFboTarget(gl, sceneFbo);
      destroyFboTarget(gl, downFbo);
      destroyFboTarget(gl, upFbo);
      sceneFbo = createFboTarget(gl, cw * 0.5, ch * 0.5, useFloatFbo);
      downFbo = createFboTarget(gl, cw * 0.25, ch * 0.25, useFloatFbo);
      upFbo = createFboTarget(gl, cw * 0.5, ch * 0.5, useFloatFbo);
      fboWidth = cw;
      fboHeight = ch;
      if (!sceneFbo || !downFbo || !upFbo) {
        // Fallback to RGBA8 once if half-float rendering failed on this driver
        if (useFloatFbo) {
          useFloatFbo = false;
          destroyFboTarget(gl, sceneFbo);
          destroyFboTarget(gl, downFbo);
          destroyFboTarget(gl, upFbo);
          sceneFbo = createFboTarget(gl, cw * 0.5, ch * 0.5, false);
          downFbo = createFboTarget(gl, cw * 0.25, ch * 0.25, false);
          upFbo = createFboTarget(gl, cw * 0.5, ch * 0.5, false);
        }
      }
      return Boolean(sceneFbo && downFbo && upFbo);
    };

    const ctx2d = gl ? null : canvas.getContext("2d");

    const tick = (now: number) => {
      if (!alive) return;

      const capFps = state.max_fps > 0 ? state.max_fps : 0;
      const minIntervalMs = capFps > 0 ? 1000 / capFps : 1000 / 240;
      if (now - lastDraw < minIntervalMs - 1.2) {
        requestAnimationFrame(tick);
        return;
      }
      lastDraw = now;

      const dt = Math.min(0.05, Math.max(0.001, (now - lastTime) / 1000));
      lastTime = now;

      // Unlock stale IPC poll after 500 ms so focus transitions never stall oscilloscope updates
      if (pollInFlight && now - pollStartedAt > 500) {
        pollInFlight = false;
      }

      if (now - lastPoll > 6.5) {
        lastPoll = now;
        if (isTauri()) {
          if (!pollInFlight) {
            pollInFlight = true;
            pollStartedAt = now;
            void invoke<VibeFramePayload>("get_vibe_frame")
              .then((next) => {
                if (!alive) return;
                state = next;
                hasLoadedFrame = true;
                if (state.layer === "screensaver" && !wasScreensaver) {
                  wasScreensaver = true;
                  armIdleTimer();
                } else if (state.layer !== "screensaver" && wasScreensaver) {
                  wasScreensaver = false;
                  clearIdleTimer();
                }
              })
              .catch(() => {})
              .finally(() => {
                pollInFlight = false;
              });
          }
        } else {
          const t = now * 0.003;
          state.wave = Array.from({ length: 128 }, (_, i) =>
            Math.sin(t + i * 0.14) * 0.28 + Math.sin(t * 2.3 + i * 0.07) * 0.14
          );
          state.audio_energy = 0.4 + 0.3 * Math.sin(t * 1.4);
          state.kick_energy = Math.max(0, Math.sin(t * 2.8)) ** 4;
          if (state.screen_shake) {
            const thump = Math.max(0, Math.sin(t * 2.8)) ** 6;
            state.shake_x = Math.sin(t * 19.0) * thump * 10.0;
            state.shake_y = Math.cos(t * 23.0) * thump * 12.0;
          } else {
            state.shake_x = 0;
            state.shake_y = 0;
          }
          state.cursor_x = localMouseX;
          state.cursor_y = localMouseY;
        }
      }

      if (!hasLoadedFrame) {
        requestAnimationFrame(tick);
        return;
      }

      const dpr = window.devicePixelRatio || 1;
      const w = canvas.clientWidth;
      const h = canvas.clientHeight;
      if (w <= 0 || h <= 0) {
        requestAnimationFrame(tick);
        return;
      }
      if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
        canvas.width = Math.floor(w * dpr);
        canvas.height = Math.floor(h * dpr);
      }

      const aspect = w / Math.max(1, h);
      const nowSec = now * 0.001;
      const shakePxX = state.screen_shake ? (state.shake_x || 0) * 0.65 : 0;
      const shakePxY = state.screen_shake ? (state.shake_y || 0) * 0.65 : 0;
      const shakeNdcX = (shakePxX / Math.max(1, w)) * 2.0;
      const shakeNdcY = -(shakePxY / Math.max(1, h)) * 2.0;

      const waveAlpha = 1.0 - Math.exp(-dt * 22.0);
      for (let i = 0; i < RAW_POINTS; i++) {
        const target = state.is_playing ? (state.wave[i] ?? 0) : 0;
        smoothWave[i] += (target - smoothWave[i]) * waveAlpha;
      }
      smoothAndSubdivideWave(
        smoothWave,
        tempWave,
        filteredWave,
        curveX,
        curveY,
        state.scope_punch,
        state.scope_size,
        state.scope_crop,
        state.scope_x_offset + shakeNdcX * 0.5,
        state.scope_y_offset + shakeNdcY * 0.5
      );

      const speedMult = Math.max(0.3, Math.min(10.0, state.particle_speed || 1.0));
      const targetEnergy = state.is_playing ? state.audio_energy : 0;
      const targetKick = state.is_playing ? state.kick_energy : 0;
      const targetPeak = state.is_playing ? Math.max(targetEnergy, targetKick * 1.15) : 0;
      const energyAlpha = 1.0 - Math.exp(-dt * 13.5);
      const kickAlpha = 1.0 - Math.exp(-dt * 19.5);
      const peakAlpha =
        targetPeak > smoothPeak ? 1.0 - Math.exp(-dt * 45.0) : 1.0 - Math.exp(-dt * 10.5);
      smoothEnergy += (targetEnergy - smoothEnergy) * energyAlpha;
      smoothKick += (targetKick - smoothKick) * kickAlpha;
      smoothPeak += (targetPeak - smoothPeak) * peakAlpha;

      const reactSpeed = state.reactive ? 0.85 + smoothEnergy * 1.9 + smoothKick * 2.4 : 1.0;
      const reactGlow = state.reactive ? 0.76 + smoothPeak * 0.52 + smoothKick * 0.58 : 1.0;
      const baseBloom = Math.max(0.0, Math.min(1.5, state.bloom_intensity ?? 0.65));
      const effectiveBloom =
        baseBloom * (state.reactive ? 0.72 + smoothPeak * 0.95 + smoothKick * 0.65 : 1.0);
      const effectiveSpeed = speedMult * reactSpeed;

      const hasFixedDir =
        typeof state.particle_direction === "number" && Number.isFinite(state.particle_direction);
      const dirRad = hasFixedDir ? ((state.particle_direction as number) * Math.PI) / 180 : 0;
      const dirX = Math.sin(dirRad);
      const dirY = -Math.cos(dirRad);

      const activeCursorX = state.mouse_control ? (state.cursor_x ?? localMouseX) : null;
      const activeCursorY = state.mouse_control ? (state.cursor_y ?? localMouseY) : null;
      let cursorDx = 0;
      let cursorDy = 0;
      if (activeCursorX !== null && activeCursorY !== null) {
        if (prevCursorX !== null && prevCursorY !== null) {
          cursorDx = Math.max(-0.08, Math.min(0.08, activeCursorX - prevCursorX));
          cursorDy = Math.max(-0.08, Math.min(0.08, activeCursorY - prevCursorY));
        }
        prevCursorX = activeCursorX;
        prevCursorY = activeCursorY;
      } else {
        prevCursorX = null;
        prevCursorY = null;
      }

      const pushDecay = Math.exp(-dt * 4.5);
      const repelRadius = 0.17;

      for (const p of particles) {
        p.phase += dt * (p.group === 2 ? 1.5 : 2.6) * effectiveSpeed;
        if (hasFixedDir) {
          const flow = 0.03 * (0.7 + 0.3 * (p.size / 4.5));
          const sway = Math.sin(p.phase * 0.6) * 0.005;
          p.x += (dirX * flow - dirY * sway) * dt * effectiveSpeed;
          p.y += (dirY * flow + dirX * sway) * dt * effectiveSpeed;
        } else {
          const dx = p.vx + Math.sin(p.phase * 0.7) * 0.009;
          const dy = (p.driftUp ? -Math.abs(p.vy) - 0.01 : p.vy) + Math.cos(p.phase * 0.6) * 0.008;
          p.x += dx * dt * effectiveSpeed;
          p.y += dy * dt * effectiveSpeed;

          if (state.reactive && smoothKick > 0.25) {
            const ox = p.x - 0.5;
            const oy = p.y - 0.5;
            const dist = Math.hypot(ox, oy) || 0.01;
            p.x += (ox / dist) * smoothKick * 0.018 * dt * speedMult;
            p.y += (oy / dist) * smoothKick * 0.018 * dt * speedMult;
          }
        }

        if (activeCursorX !== null && activeCursorY !== null) {
          const rx = (p.x - activeCursorX) * aspect;
          const ry = p.y - activeCursorY;
          const dist = Math.hypot(rx, ry);
          if (dist < repelRadius) {
            const falloff = (1.0 - dist / repelRadius) ** 2;
            const inv = dist > 0.002 ? 1.0 / dist : 0.0;
            const nx = dist > 0.002 ? rx * inv : Math.cos(p.phase);
            const ny = dist > 0.002 ? ry * inv : Math.sin(p.phase);
            p.pushVx += (nx / aspect) * falloff * 2.1 * dt + cursorDx * falloff * 3.8;
            p.pushVy += ny * falloff * 2.1 * dt + cursorDy * falloff * 3.8;
          }
        }

        p.x += p.pushVx * dt;
        p.y += p.pushVy * dt;
        p.pushVx *= pushDecay;
        p.pushVy *= pushDecay;

        if (p.x < -0.02) p.x = 1.02;
        if (p.x > 1.02) p.x = -0.02;
        if (p.y < -0.02) p.y = 1.02;
        if (p.y > 1.02) p.y = -0.02;
      }

      const themeRgb = THEME_RGB[state.theme] ?? THEME_RGB.amber;
      const scopeColorAt = makeScopeColorSampler(state, themeRgb, nowSec);
      const [p1r, p1g, p1b] = parseHexRgb(state.particle_color_1, [255, 148, 62]);
      const [p2r, p2g, p2b] = parseHexRgb(state.particle_color_2, [91, 155, 255]);
      const op = Math.max(0.15, Math.min(1.0, state.opacity));
      const scopeThickness = Math.max(0.4, Math.min(3.0, state.scope_thickness || 1.0));
      const isScreensaver = state.layer === "screensaver";

      if (gl && glProg && ptEmitBuf && ptCoreBuf && scopeEmitBuf && coreBuf) {
        const pxToNdc = 2.0 / Math.max(1, h);
        const ribbonVertCount = CURVE_POINTS * 2;
        const ptScale = state.reactive ? 1.0 + smoothKick * 0.65 + smoothEnergy * 0.25 : 1.0;
        const peakLift = state.reactive ? Math.min(0.28, smoothPeak * 0.22 * effectiveBloom) : 0;

        const drawFromVbo = (
          buf: WebGLBuffer,
          data: Float32Array,
          drawMode: number,
          vertCount: number
        ) => {
          gl!.bindBuffer(gl!.ARRAY_BUFFER, buf);
          gl!.bufferSubData(gl!.ARRAY_BUFFER, 0, data);
          gl!.vertexAttribPointer(posLoc, 2, gl!.FLOAT, false, VERTEX_STRIDE_BYTES, 0);
          gl!.vertexAttribPointer(colLoc, 4, gl!.FLOAT, false, VERTEX_STRIDE_BYTES, 8);
          if (edgeLoc >= 0) {
            gl!.vertexAttribPointer(edgeLoc, 1, gl!.FLOAT, false, VERTEX_STRIDE_BYTES, 24);
          }
          gl!.drawArrays(drawMode, 0, vertCount);
        };

        const fillParticles = (alphaScale: number) => {
          let out = 0;
          for (const p of particles) {
            ptVerts[out++] = p.x * 2 - 1 + shakeNdcX * 0.85;
            ptVerts[out++] = 1 - p.y * 2 + shakeNdcY * 0.85;
            const pulse = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(p.phase));
            const alpha = Math.min(1.0, op * pulse * reactGlow * alphaScale);
            if (p.group === 1) {
              ptVerts[out++] = p1r / 255;
              ptVerts[out++] = p1g / 255;
              ptVerts[out++] = p1b / 255;
            } else {
              ptVerts[out++] = p2r / 255;
              ptVerts[out++] = p2g / 255;
              ptVerts[out++] = p2b / 255;
            }
            ptVerts[out++] = alpha;
            ptVerts[out++] = 0.0;
          }
        };

        const bloomReady =
          effectiveBloom > 0.01 &&
          quadBuf !== null &&
          kawaseDownProg !== null &&
          kawaseUpProg !== null &&
          compositeProg !== null &&
          ensureFbos(canvas.width, canvas.height);

        // Pass 1: Dual-Kawase bloom source -> downsample -> upsample
        if (bloomReady && sceneFbo && downFbo && upFbo && quadBuf && kawaseDownProg && kawaseUpProg) {
          gl.bindFramebuffer(gl.FRAMEBUFFER, sceneFbo.fbo);
          gl.viewport(0, 0, sceneFbo.w, sceneFbo.h);
          gl.clearColor(0, 0, 0, 0);
          gl.clear(gl.COLOR_BUFFER_BIT);
          gl.enable(gl.BLEND);
          gl.blendFuncSeparate(gl.ONE, gl.ONE, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

          gl.useProgram(glProg);
          gl.enableVertexAttribArray(posLoc);
          gl.enableVertexAttribArray(colLoc);
          if (edgeLoc >= 0) gl.enableVertexAttribArray(edgeLoc);

          gl.uniform1i(isPointLoc, 1);
          gl.uniform1i(sharpPassLoc, 0);
          fillParticles(Math.min(0.85, 0.52 * effectiveBloom));
          gl.uniform1f(ptSizeLoc, 11.5 * dpr * ptScale * (1.2 + effectiveBloom * 0.55));
          drawFromVbo(ptEmitBuf, ptVerts, gl.POINTS, particles.length);

          gl.uniform1i(isPointLoc, 0);
          gl.uniform1i(sharpPassLoc, 0);
          buildRibbonStrip(
            ribbonVerts,
            curveX,
            curveY,
            CURVE_POINTS,
            aspect,
            (5.5 * Math.max(0.85, 0.65 + 0.35 * scopeThickness) + 4.5 * effectiveBloom) * pxToNdc,
            scopeColorAt,
            0,
            Math.min(0.95, op * (0.48 + 0.25 * effectiveBloom))
          );
          drawFromVbo(scopeEmitBuf, ribbonVerts, gl.TRIANGLE_STRIP, ribbonVertCount);

          // Downsample sceneFbo -> downFbo
          gl.disable(gl.BLEND);
          if (edgeLoc >= 0) gl.disableVertexAttribArray(edgeLoc);
          gl.disableVertexAttribArray(colLoc);

          gl.bindFramebuffer(gl.FRAMEBUFFER, downFbo.fbo);
          gl.viewport(0, 0, downFbo.w, downFbo.h);
          gl.useProgram(kawaseDownProg);
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, sceneFbo.tex);
          gl.uniform1i(downTexLoc, 0);
          gl.uniform2f(downTexelLoc, 1.0 / sceneFbo.w, 1.0 / sceneFbo.h);
          gl.uniform1f(downOffsetLoc, 1.0);
          gl.bindBuffer(gl.ARRAY_BUFFER, quadBuf);
          gl.enableVertexAttribArray(downPosLoc);
          gl.vertexAttribPointer(downPosLoc, 2, gl.FLOAT, false, 0, 0);
          gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

          // Upsample downFbo -> upFbo
          gl.bindFramebuffer(gl.FRAMEBUFFER, upFbo.fbo);
          gl.viewport(0, 0, upFbo.w, upFbo.h);
          gl.useProgram(kawaseUpProg);
          gl.bindTexture(gl.TEXTURE_2D, downFbo.tex);
          gl.uniform1i(upTexLoc, 0);
          gl.uniform2f(upTexelLoc, 1.0 / downFbo.w, 1.0 / downFbo.h);
          gl.uniform1f(upOffsetLoc, 1.5);
          gl.enableVertexAttribArray(upPosLoc);
          gl.vertexAttribPointer(upPosLoc, 2, gl.FLOAT, false, 0, 0);
          gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        }

        // Pass 2: Main canvas composite (bloom behind razor-sharp unblurred cores)
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.viewport(0, 0, canvas.width, canvas.height);
        gl.clearColor(0, 0, 0, isScreensaver ? 1 : 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.enable(gl.BLEND);

        if (bloomReady && upFbo && quadBuf && compositeProg) {
          gl.blendFuncSeparate(gl.ONE, gl.ONE, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
          gl.useProgram(compositeProg);
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, upFbo.tex);
          gl.uniform1i(compTexLoc, 0);
          gl.uniform1f(compGainLoc, Math.min(1.65, effectiveBloom * 0.95));
          gl.bindBuffer(gl.ARRAY_BUFFER, quadBuf);
          gl.enableVertexAttribArray(compPosLoc);
          gl.vertexAttribPointer(compPosLoc, 2, gl.FLOAT, false, 0, 0);
          gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        }

        // Razor-sharp unblurred core particles + oscilloscope ON TOP
        gl.useProgram(glProg);
        gl.enableVertexAttribArray(posLoc);
        gl.enableVertexAttribArray(colLoc);
        if (edgeLoc >= 0) gl.enableVertexAttribArray(edgeLoc);
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

        gl.uniform1i(isPointLoc, 1);
        gl.uniform1i(sharpPassLoc, 1);
        fillParticles(0.88);
        gl.uniform1f(ptSizeLoc, 7.6 * dpr * ptScale);
        drawFromVbo(ptCoreBuf, ptVerts, gl.POINTS, particles.length);

        gl.uniform1i(isPointLoc, 0);
        gl.uniform1i(sharpPassLoc, 1);
        buildRibbonStrip(
          ribbonVerts,
          curveX,
          curveY,
          CURVE_POINTS,
          aspect,
          2.15 * scopeThickness * pxToNdc,
          scopeColorAt,
          peakLift,
          op * 0.96
        );
        drawFromVbo(coreBuf, ribbonVerts, gl.TRIANGLE_STRIP, ribbonVertCount);
      } else if (ctx2d) {
        ctx2d.save();
        ctx2d.scale(dpr, dpr);
        if (isScreensaver) {
          ctx2d.fillStyle = "#000000";
          ctx2d.fillRect(0, 0, w, h);
        } else {
          ctx2d.clearRect(0, 0, w, h);
        }

        const radiusScale = state.reactive ? 1.0 + smoothKick * 0.55 + smoothEnergy * 0.2 : 1.0;
        for (const p of particles) {
          const px = p.x * w + shakePxX * 0.85;
          const py = p.y * h + shakePxY * 0.85;
          const pulse = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(p.phase));
          const alpha = Math.min(1.0, op * 0.8 * pulse * reactGlow);
          const [pr, pg, pb] = p.group === 1 ? [p1r, p1g, p1b] : [p2r, p2g, p2b];
          const rCore = p.size * radiusScale;

          if (effectiveBloom > 0.01) {
            const halo = ctx2d.createRadialGradient(px, py, rCore * 0.8, px, py, rCore * (2.0 + effectiveBloom));
            halo.addColorStop(0, `rgba(${pr}, ${pg}, ${pb}, ${Math.min(0.45, alpha * 0.3 * effectiveBloom)})`);
            halo.addColorStop(1, `rgba(${pr}, ${pg}, ${pb}, 0)`);
            ctx2d.fillStyle = halo;
            ctx2d.beginPath();
            ctx2d.arc(px, py, rCore * (2.0 + effectiveBloom), 0, Math.PI * 2);
            ctx2d.fill();
          }

          ctx2d.fillStyle = `rgba(${pr}, ${pg}, ${pb}, ${alpha})`;
          ctx2d.beginPath();
          ctx2d.arc(px, py, rCore, 0, Math.PI * 2);
          ctx2d.fill();
        }

        const xStart = (curveX[0] + 1.0) * 0.5 * w;
        const xEnd = (curveX[CURVE_POINTS - 1] + 1.0) * 0.5 * w;
        let scopeStroke: string | CanvasGradient;
        if (state.scope_rainbow || (state.scope_color_mode === "gradient" && state.scope_gradient.length >= 2)) {
          const grad = ctx2d.createLinearGradient(xStart, 0, xEnd, 0);
          const stops = 10;
          for (let s = 0; s <= stops; s++) {
            const u = s / stops;
            const [rr, gg, bb] = scopeColorAt(u);
            grad.addColorStop(
              u,
              `rgba(${Math.round(rr * 255)}, ${Math.round(gg * 255)}, ${Math.round(bb * 255)}, ${op * 0.94})`
            );
          }
          scopeStroke = grad;
        } else {
          const [rr, gg, bb] = scopeColorAt(0);
          scopeStroke = `rgba(${Math.round(rr * 255)}, ${Math.round(gg * 255)}, ${Math.round(bb * 255)}, ${op * 0.94})`;
        }

        ctx2d.lineJoin = "round";
        ctx2d.lineCap = "round";
        ctx2d.beginPath();
        for (let i = 0; i < CURVE_POINTS; i++) {
          const x = (curveX[i] + 1.0) * 0.5 * w;
          const y = (1.0 - curveY[i]) * 0.5 * h;
          if (i === 0) ctx2d.moveTo(x, y);
          else ctx2d.lineTo(x, y);
        }
        if (effectiveBloom > 0.01) {
          ctx2d.save();
          ctx2d.globalAlpha = Math.min(0.45, 0.25 * effectiveBloom);
          ctx2d.strokeStyle = scopeStroke;
          ctx2d.lineWidth = (6.0 + 7.0 * effectiveBloom) * Math.max(0.85, scopeThickness);
          ctx2d.stroke();
          ctx2d.restore();
        }
        ctx2d.strokeStyle = scopeStroke;
        ctx2d.lineWidth = 2.2 * scopeThickness;
        ctx2d.stroke();
        ctx2d.restore();
      }

      requestAnimationFrame(tick);
    };

    const id = requestAnimationFrame(tick);
    return () => {
      alive = false;
      clearIdleTimer();
      cancelAnimationFrame(id);
      canvas.removeEventListener("mousemove", onMouseMove);
      canvas.removeEventListener("mouseenter", onMouseEnter);
      canvas.removeEventListener("mouseleave", onMouseLeave);
      canvas.removeEventListener("mousedown", onMouseDown);
      canvas.removeEventListener("contextmenu", onContextMenu);
      window.removeEventListener("keydown", onKeyDown);
      if (gl) {
        destroyFboTarget(gl, sceneFbo);
        destroyFboTarget(gl, downFbo);
        destroyFboTarget(gl, upFbo);
        if (quadBuf) gl.deleteBuffer(quadBuf);
        if (ptEmitBuf) gl.deleteBuffer(ptEmitBuf);
        if (ptCoreBuf) gl.deleteBuffer(ptCoreBuf);
        if (scopeEmitBuf) gl.deleteBuffer(scopeEmitBuf);
        if (coreBuf) gl.deleteBuffer(coreBuf);
        if (glProg) gl.deleteProgram(glProg);
        if (kawaseDownProg) gl.deleteProgram(kawaseDownProg);
        if (kawaseUpProg) gl.deleteProgram(kawaseUpProg);
        if (compositeProg) gl.deleteProgram(compositeProg);
      }
    };
  }, []);

  return <canvas ref={canvasRef} aria-label="Vibe Mode oscilloscope and ambient particles" />;
};

ReactDOM.createRoot(document.getElementById("vibe-root") as HTMLElement).render(
  <React.StrictMode>
    <VibeCanvas />
  </React.StrictMode>
);
