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
  particle_rainbow: boolean;
  vibe_shifted_colors: boolean;
  use_desktop_audio: boolean;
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
  pull_active: boolean;
  push_active: boolean;
  magnetize_active: boolean;
  explode_seq: number;
  strike_seq: number;
  mood: string;
  key_root: string;
  mode: string;
  track_number: number;
  chord_tension: number;
  flow_progress: number;
  phase: string;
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
  nowSec: number,
  vibeScopeA: [number, number, number],
  vibeScopeB: [number, number, number]
): (u: number) => [number, number, number] {
  if (state.scope_rainbow) {
    return (u: number) => hslToRgbNorm(u * 0.85 - nowSec * 0.14, 0.9, 0.62);
  }
  if (state.vibe_shifted_colors) {
    return (u: number) => {
      const t = Math.max(0, Math.min(1, u));
      return [
        vibeScopeA[0] + (vibeScopeB[0] - vibeScopeA[0]) * t,
        vibeScopeA[1] + (vibeScopeB[1] - vibeScopeA[1]) * t,
        vibeScopeA[2] + (vibeScopeB[2] - vibeScopeA[2]) * t,
      ];
    };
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

const KEY_HUE_OFFSET: Record<string, number> = {
  C: 0, "C#": 0.03, Db: 0.03, D: 0.05, "D#": 0.07, Eb: 0.07,
  E: 0.09, F: -0.02, "F#": -0.04, Gb: -0.04, G: -0.06, "G#": -0.08,
  Ab: -0.08, A: -0.05, "A#": -0.03, Bb: -0.03, B: 0.02,
};

const MOOD_BASE_HUES: Record<string, [number, number]> = {
  jazzy: [0.08, 0.56],
  chill: [0.54, 0.44],
  sleepy: [0.72, 0.60],
  dreamy: [0.80, 0.56],
  nostalgic: [0.06, 0.94],
  rainy: [0.58, 0.66],
  focus: [0.46, 0.58],
};

function computeVibeTargetPalette(
  state: VibeFramePayload,
  nowSec: number,
  smoothEnergy: number,
  smoothKick: number
): {
  scopeA: [number, number, number];
  scopeB: [number, number, number];
  part1: [number, number, number];
  part2: [number, number, number];
} {
  if (state.use_desktop_audio) {
    const baseHue = (nowSec * 0.035 + smoothEnergy * 0.28 + smoothKick * 0.14) % 1;
    const lum = 0.58 + Math.min(0.14, smoothKick * 0.12);
    return {
      scopeA: hslToRgbNorm(baseHue, 0.78, lum),
      scopeB: hslToRgbNorm(baseHue + 0.16, 0.82, lum),
      part1: hslToRgbNorm(baseHue + 0.04, 0.84, 0.64),
      part2: hslToRgbNorm(baseHue + 0.48, 0.76, 0.62),
    };
  }
  const [hA, hB] = MOOD_BASE_HUES[state.mood.toLowerCase()] ?? MOOD_BASE_HUES.jazzy;
  const keyOff = KEY_HUE_OFFSET[state.key_root] ?? 0;
  const trackOff = ((state.track_number * 0.13) % 0.14) - 0.07;
  const flowDrift = Math.sin(state.flow_progress * Math.PI * 2) * 0.035;
  const tensionShift = (state.chord_tension - 0.4) * 0.06;
  const modeShift = state.mode.toLowerCase() === "minor" ? -0.025 : 0.02;
  const hue1 = (hA + keyOff + trackOff + flowDrift + tensionShift + modeShift + 2) % 1;
  const hue2 = (hB + keyOff * 0.7 - trackOff * 0.5 + flowDrift * 0.8 + 2) % 1;
  const sat = 0.72 + state.chord_tension * 0.18;
  return {
    scopeA: hslToRgbNorm(hue1, sat, 0.62),
    scopeB: hslToRgbNorm(hue2, sat, 0.62),
    part1: hslToRgbNorm(hue1 + 0.03, Math.min(0.92, sat + 0.06), 0.64),
    part2: hslToRgbNorm(hue2 - 0.02, Math.min(0.9, sat), 0.62),
  };
}

interface Particle {
  x: number;
  y: number;
  prevX: number;
  prevY: number;
  vx: number;
  vy: number;
  pushVx: number;
  pushVy: number;
  size: number;
  phase: number;
  hue: number;
  group: 1 | 2;
  driftUp: boolean;
  life: number;
  isBurst: boolean;
  age: number;
  maxLife: number;
  sparkBoost: number;
}

interface StrikeSeg {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  width: number;
}

interface StrikeBolt {
  segments: StrikeSeg[];
  age: number;
  maxLife: number;
  targetX: number;
  targetY: number;
}

const MAX_PARTICLES = 224;
const MAX_STRIKE_SEGS = 192;

function makeParticles(): Particle[] {
  const out: Particle[] = [];
  for (let i = 0; i < 42; i++) {
    const x = Math.random();
    const y = Math.random();
    out.push({
      x,
      y,
      prevX: x,
      prevY: y,
      vx: (Math.random() - 0.5) * 0.022,
      vy: (Math.random() - 0.5) * 0.018 - 0.008,
      pushVx: 0,
      pushVy: 0,
      size: 1.8 + Math.random() * 2.6,
      phase: Math.random() * Math.PI * 2,
      hue: Math.random(),
      group: 1,
      driftUp: i % 2 === 0,
      life: Math.random(),
      isBurst: false,
      age: 0,
      maxLife: 0,
      sparkBoost: 0,
    });
  }
  for (let i = 0; i < 42; i++) {
    const x = Math.random();
    const y = Math.random();
    out.push({
      x,
      y,
      prevX: x,
      prevY: y,
      vx: (Math.random() - 0.5) * 0.02,
      vy: (Math.random() - 0.5) * 0.016,
      pushVx: 0,
      pushVy: 0,
      size: 1.9 + Math.random() * 2.7,
      phase: Math.random() * Math.PI * 2,
      hue: Math.random(),
      group: 2,
      driftUp: false,
      life: Math.random(),
      isBurst: false,
      age: 0,
      maxLife: 0,
      sparkBoost: 0,
    });
  }
  return out;
}

function buildStrikeBolt(cx: number, cy: number): StrikeBolt {
  const startX = Math.max(0.05, Math.min(0.95, cx + (Math.random() - 0.5) * 0.22));
  const startY = 0.0;
  const pts: [number, number][] = [[startX, startY]];
  const mainSteps = 18;
  for (let i = 1; i < mainSteps; i++) {
    const t = i / mainSteps;
    const jitter = (1 - Math.abs(t - 0.5) * 1.15) * 0.095;
    pts.push([
      startX + (cx - startX) * t + (Math.random() - 0.5) * jitter,
      startY + (cy - startY) * t + (Math.random() - 0.5) * 0.022,
    ]);
  }
  pts.push([cx, cy]);

  const segments: StrikeSeg[] = [];
  for (let i = 0; i < pts.length - 1; i++) {
    segments.push({
      x1: pts[i][0],
      y1: pts[i][1],
      x2: pts[i + 1][0],
      y2: pts[i + 1][1],
      width: 5.2,
    });
  }

  // 5 primary branching forks + 3 secondary micro-forks off the main bolt
  for (let f = 0; f < 5; f++) {
    const forkIdx = 2 + f * 3;
    if (forkIdx >= pts.length - 1) continue;
    let fx = pts[forkIdx][0];
    let fy = pts[forkIdx][1];
    const dir = f % 2 === 0 ? -1 : 1;
    const branchSteps = 5;
    for (let s = 0; s < branchSteps; s++) {
      const nx = fx + dir * (0.024 + Math.random() * 0.044);
      const ny = fy + 0.038 + Math.random() * 0.052;
      segments.push({ x1: fx, y1: fy, x2: nx, y2: ny, width: Math.max(0.8, 2.7 - s * 0.42) });
      if (f < 3 && s === 2) {
        let sx = nx;
        let sy = ny;
        const sdir = -dir;
        for (let ms = 0; ms < 3; ms++) {
          const mx = sx + sdir * (0.015 + Math.random() * 0.026);
          const my = sy + 0.024 + Math.random() * 0.032;
          segments.push({ x1: sx, y1: sy, x2: mx, y2: my, width: Math.max(0.55, 1.3 - ms * 0.25) });
          sx = mx;
          sy = my;
        }
      }
      fx = nx;
      fy = ny;
    }
  }

  return { segments, age: 0, maxLife: 0.42, targetX: cx, targetY: cy };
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
      particle_rainbow: params.get("particleRainbow") === "1",
      vibe_shifted_colors: params.get("vibeShifted") === "1",
      use_desktop_audio: false,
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
      pull_active: false,
      push_active: false,
      magnetize_active: false,
      explode_seq: 0,
      strike_seq: 0,
      mood: "jazzy",
      key_root: "D",
      mode: "minor",
      track_number: 1,
      chord_tension: 0.4,
      flow_progress: 0.25,
      phase: "Groove",
    };

    const demoStrike = params.get("demoStrike") === "1";
    const demoExplode = params.get("demoExplode") === "1";

    const particles = makeParticles();
    const bolts: StrikeBolt[] = [];
    const smoothWave = new Float32Array(RAW_POINTS);
    const tempWave = new Float32Array(RAW_POINTS);
    const filteredWave = new Float32Array(RAW_POINTS);
    const curveX = new Float32Array(CURVE_POINTS);
    const curveY = new Float32Array(CURVE_POINTS);
    const ribbonVerts = new Float32Array(CURVE_POINTS * 2 * FLOATS_PER_VERTEX);
    const ptVerts = new Float32Array(MAX_PARTICLES * FLOATS_PER_VERTEX);
    const boltVerts = new Float32Array(MAX_STRIKE_SEGS * 6 * FLOATS_PER_VERTEX);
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
    let lastExplodeSeq = 0;
    let lastStrikeSeq = 0;
    let localShakeX = 0;
    let localShakeY = 0;
    let localShakeVx = 0;
    let localShakeVy = 0;
    let localBurstEnergy = 0;
    let localBurstPhase = 0;
    let lastDemoStrikeAt = 0;
    let lastDemoExplodeAt = 0;
    let strikeFlash = 0;
    let strikeFlashAge = 1.0;
    let strikeImpactX = 0.5;
    let strikeImpactY = 0.5;
    let strikeImpactFlash = 0;
    let explodeFlash = 0;
    let explodeFlashX = 0.5;
    let explodeFlashY = 0.5;

    // Smoothed Vibe-Shifted Colors palette
    const liveScopeA: [number, number, number] = [232 / 255, 157 / 255, 72 / 255];
    const liveScopeB: [number, number, number] = [242 / 255, 99 / 255, 95 / 255];
    const livePart1: [number, number, number] = [255 / 255, 148 / 255, 62 / 255];
    const livePart2: [number, number, number] = [91 / 255, 155 / 255, 255 / 255];

    const spawnBurstParticles = (
      cx: number,
      cy: number,
      count: number,
      speedMin: number,
      speedMax: number,
      maxLife: number,
      group: 1 | 2
    ) => {
      for (let i = 0; i < count; i++) {
        if (particles.length >= MAX_PARTICLES) {
          const rm = particles.findIndex((p) => p.isBurst);
          if (rm >= 0) particles.splice(rm, 1);
          else break;
        }
        const ang = Math.random() * Math.PI * 2;
        const spd = speedMin + Math.random() * (speedMax - speedMin);
        particles.push({
          x: cx,
          y: cy,
          prevX: cx,
          prevY: cy,
          vx: Math.cos(ang) * spd * 0.14,
          vy: Math.sin(ang) * spd * 0.14,
          pushVx: Math.cos(ang) * spd,
          pushVy: Math.sin(ang) * spd,
          size: 2.2 + Math.random() * 2.8,
          phase: Math.random() * Math.PI * 2,
          hue: Math.random(),
          group,
          driftUp: false,
          life: 1,
          isBurst: true,
          age: 0,
          maxLife: maxLife * (0.75 + Math.random() * 0.5),
          sparkBoost: 1.0,
        });
      }
    };

    const triggerExplodeAt = (cx: number, cy: number, aspect: number) => {
      const ang = Math.random() * Math.PI * 2;
      localShakeVx += Math.cos(ang) * 2200;
      localShakeVy += Math.sin(ang) * 2200 + 380;
      localBurstEnergy = Math.max(localBurstEnergy, 1.0);
      explodeFlash = 1.0;
      explodeFlashX = cx;
      explodeFlashY = cy;
      spawnBurstParticles(cx, cy, 36, 0.42, 1.35, 1.1, 1);
      for (const p of particles) {
        if (p.isBurst) continue;
        const rx = (p.x - cx) * aspect;
        const ry = p.y - cy;
        const d = Math.hypot(rx, ry);
        if (d < 0.46) {
          const inv = d > 0.002 ? 1 / d : 0;
          const force = (1 - d / 0.46) * 1.9;
          p.pushVx += (d > 0.002 ? (rx * inv) / aspect : Math.cos(p.phase)) * force;
          p.pushVy += (d > 0.002 ? ry * inv : Math.sin(p.phase)) * force;
          p.sparkBoost = Math.max(p.sparkBoost, 1.0);
        }
      }
    };

    const triggerStrikeAt = (cx: number, cy: number, aspect: number) => {
      bolts.push(buildStrikeBolt(cx, cy));
      if (bolts.length > 4) bolts.shift();
      // White screen flash with double-flicker pop; never spawns new particles.
      strikeFlash = 0.85;
      strikeFlashAge = 0.0;
      strikeImpactX = cx;
      strikeImpactY = cy;
      strikeImpactFlash = 1.0;
      const ang = Math.random() * Math.PI * 2;
      localShakeVx += Math.cos(ang) * 1650;
      localShakeVy += Math.sin(ang) * 1850;
      localBurstEnergy = Math.max(localBurstEnergy, 0.85);
      for (const p of particles) {
        if (p.isBurst) continue;
        const rx = (p.x - cx) * aspect;
        const ry = p.y - cy;
        const d = Math.hypot(rx, ry);
        const bxDist = Math.abs(p.x - cx) * aspect;
        if (d < 0.48 || (p.y <= cy + 0.06 && bxDist < 0.18)) {
          const inv = d > 0.002 ? 1 / d : 0;
          const f = d < 0.48 ? (1 - d / 0.48) * 2.4 : 1.35;
          p.pushVx += (d > 0.002 ? (rx * inv) / aspect : (p.x < cx ? -1 : 1) / aspect) * f;
          p.pushVy += (d > 0.002 ? ry * inv : -0.35) * f;
          p.sparkBoost = 1.0;
        }
      }
    };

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
    let flashProg: WebGLProgram | null = null;
    let quadBuf: WebGLBuffer | null = null;
    let ptEmitBuf: WebGLBuffer | null = null;
    let ptCoreBuf: WebGLBuffer | null = null;
    let scopeEmitBuf: WebGLBuffer | null = null;
    let coreBuf: WebGLBuffer | null = null;
    let boltBuf: WebGLBuffer | null = null;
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

    let flashPosLoc = -1;
    let flashColorLoc: WebGLUniformLocation | null = null;
    let flashCenterLoc: WebGLUniformLocation | null = null;
    let flashRadiusLoc: WebGLUniformLocation | null = null;
    let flashAspectLoc: WebGLUniformLocation | null = null;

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

      const flashFs = `#version 300 es
        precision mediump float;
        in vec2 v_uv;
        uniform vec4 u_color;
        uniform vec2 u_center;
        uniform float u_radius;
        uniform float u_aspect;
        out vec4 outColor;
        void main() {
          float mask = 1.0;
          if (u_radius > 0.0) {
            vec2 d = (v_uv - u_center) * vec2(u_aspect, 1.0);
            float dist = length(d) / u_radius;
            mask = clamp(1.0 - dist, 0.0, 1.0);
            mask = mask * mask;
          }
          float a = u_color.a * mask;
          outColor = clamp(vec4(u_color.rgb * a, a), 0.0, 1.0);
        }`;

      glProg = compileProgram(gl, mainVs, mainFs);
      kawaseDownProg = compileProgram(gl, quadVs, downFs);
      kawaseUpProg = compileProgram(gl, quadVs, upFs);
      compositeProg = compileProgram(gl, quadVs, compFs);
      flashProg = compileProgram(gl, quadVs, flashFs);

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
        boltBuf = allocDyn(boltVerts.byteLength);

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
        if (flashProg) {
          flashPosLoc = gl.getAttribLocation(flashProg, "a_pos");
          flashColorLoc = gl.getUniformLocation(flashProg, "u_color");
          flashCenterLoc = gl.getUniformLocation(flashProg, "u_center");
          flashRadiusLoc = gl.getUniformLocation(flashProg, "u_radius");
          flashAspectLoc = gl.getUniformLocation(flashProg, "u_aspect");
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

      // Local damped spring + multi-oscillation aftershocks for Explode/Strike overlay shake.
      if (localBurstEnergy > 0.01) {
        localBurstPhase += dt * 52.0;
        const oscX = Math.sin(localBurstPhase) * 0.9 + Math.cos(localBurstPhase * 1.73) * 0.6;
        const oscY = Math.cos(localBurstPhase * 1.41) * 0.95 + Math.sin(localBurstPhase * 2.13) * 0.55;
        localShakeVx += oscX * localBurstEnergy * 1900.0 * dt;
        localShakeVy += oscY * localBurstEnergy * 1900.0 * dt;
        localBurstEnergy *= Math.exp(-dt * 5.2);
        if (localBurstEnergy < 0.01) localBurstEnergy = 0;
      }
      const lsStiff = 165.0;
      const lsDamp = 15.0;
      localShakeVx += (-lsStiff * localShakeX - lsDamp * localShakeVx) * dt;
      localShakeVy += (-lsStiff * localShakeY - lsDamp * localShakeVy) * dt;
      localShakeX += localShakeVx * dt;
      localShakeY += localShakeVy * dt;
      if (
        localBurstEnergy === 0 &&
        Math.hypot(localShakeX, localShakeY) < 0.05 &&
        Math.hypot(localShakeVx, localShakeVy) < 0.4
      ) {
        localShakeX = 0;
        localShakeY = 0;
        localShakeVx = 0;
        localShakeVy = 0;
      }

      const shakePxX = (state.screen_shake ? (state.shake_x || 0) * 0.65 : 0) + localShakeX;
      const shakePxY = (state.screen_shake ? (state.shake_y || 0) * 0.65 : 0) + localShakeY;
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
      const toyCursorX = state.cursor_x ?? localMouseX ?? 0.5;
      const toyCursorY = state.cursor_y ?? localMouseY ?? 0.5;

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

      if (state.explode_seq !== lastExplodeSeq) {
        lastExplodeSeq = state.explode_seq;
        triggerExplodeAt(toyCursorX, toyCursorY, aspect);
      }
      if (state.strike_seq !== lastStrikeSeq) {
        lastStrikeSeq = state.strike_seq;
        triggerStrikeAt(toyCursorX, toyCursorY, aspect);
      }
      if (!isTauri() && demoStrike && now - lastDemoStrikeAt > 900) {
        lastDemoStrikeAt = now;
        triggerStrikeAt(0.58, 0.54, aspect);
      }
      if (!isTauri() && demoExplode && now - lastDemoExplodeAt > 1100) {
        lastDemoExplodeAt = now;
        triggerExplodeAt(0.42, 0.48, aspect);
      }

      // Advance active lightning bolts & flashes
      for (let i = bolts.length - 1; i >= 0; i--) {
        bolts[i].age += dt;
        if (bolts[i].age >= bolts[i].maxLife) {
          bolts.splice(i, 1);
        }
      }
      strikeFlashAge += dt;
      if (strikeFlashAge > 0.06 && strikeFlashAge < 0.095) {
        strikeFlash = Math.max(strikeFlash, 0.56);
      }
      strikeFlash = Math.max(0, strikeFlash * Math.exp(-dt * 9.8) - (strikeFlashAge > 0.28 ? dt * 4.0 : 0));
      strikeImpactFlash = Math.max(0, strikeImpactFlash * Math.exp(-dt * 6.5));
      explodeFlash = Math.max(0, explodeFlash * Math.exp(-dt * 7.2));

      const pushDecay = Math.exp(-dt * 4.0);
      const burstDrag = Math.exp(-dt * 1.9);
      const sparkDecay = Math.exp(-dt * 3.8);
      const repelRadius = 0.21;
      const pullRadius = 0.62;
      const pushToyRadius = 0.56;
      const magRadius = 0.56;
      const magOrbitR = 0.095;
      const magMinR = 0.055;

      for (let i = particles.length - 1; i >= 0; i--) {
        const p = particles[i];
        p.prevX = p.x;
        p.prevY = p.y;
        p.phase += dt * (p.group === 2 ? 1.5 : 2.6) * effectiveSpeed;
        p.sparkBoost *= sparkDecay;

        if (p.isBurst) {
          p.age += dt;
          if (p.age >= p.maxLife) {
            particles.splice(i, 1);
            continue;
          }
          p.x += p.pushVx * dt;
          p.y += p.pushVy * dt;
          p.pushVx *= burstDrag;
          p.pushVy *= burstDrag;
        } else {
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

          // Particle Toy: Pull (held, wide window)
          if (state.pull_active) {
            const rx = (toyCursorX - p.x) * aspect;
            const ry = toyCursorY - p.y;
            const dist = Math.hypot(rx, ry);
            if (dist < pullRadius && dist > 0.003) {
              const nx = rx / dist;
              const ny = ry / dist;
              const falloff = 1.0 - dist / pullRadius;
              const strength = 6.8 * falloff + 1.8;
              // Gentle swirl around cursor + smooth core capture damping
              p.pushVx += ((nx * strength - ny * 0.75) / aspect) * dt;
              p.pushVy += (ny * strength + nx * 0.75) * dt;
              if (dist < 0.045) {
                p.pushVx *= Math.exp(-dt * 8.0);
                p.pushVy *= Math.exp(-dt * 8.0);
              }
            }
          }

          // Particle Toy: Push (held, wide window)
          if (state.push_active) {
            const rx = (p.x - toyCursorX) * aspect;
            const ry = p.y - toyCursorY;
            const dist = Math.hypot(rx, ry);
            if (dist < pushToyRadius) {
              const falloff = (1.0 - dist / pushToyRadius) ** 1.15;
              const inv = dist > 0.002 ? 1.0 / dist : 0.0;
              const nx = dist > 0.002 ? rx * inv : Math.cos(p.phase);
              const ny = dist > 0.002 ? ry * inv : Math.sin(p.phase);
              const blast = 11.5 * falloff + 1.4;
              p.pushVx += (nx / aspect) * blast * dt;
              p.pushVy += ny * blast * dt;
              p.sparkBoost = Math.max(p.sparkBoost, falloff * 0.75);
            }
          }

          // Particle Toy: Magnetize (held orbital ring, never touches cursor)
          if (state.magnetize_active) {
            const rx = (p.x - toyCursorX) * aspect;
            const ry = p.y - toyCursorY;
            const dist = Math.hypot(rx, ry);
            if (dist < magRadius) {
              const inv = dist > 0.002 ? 1.0 / dist : 0.0;
              const nx = dist > 0.002 ? rx * inv : Math.cos(p.phase);
              const ny = dist > 0.002 ? ry * inv : Math.sin(p.phase);
              const radialErr = magOrbitR - dist;
              const radialPull = radialErr * 10.5;
              const tx = -ny;
              const ty = nx;
              const tangentSpeed = 3.0;
              p.pushVx += ((nx * radialPull + tx * tangentSpeed) / aspect) * dt;
              p.pushVy += (ny * radialPull + ty * tangentSpeed) * dt;
              p.pushVx *= Math.exp(-dt * 2.2);
              p.pushVy *= Math.exp(-dt * 2.2);
              // Hard inner exclusion radius so particles never touch the cursor
              if (dist < magMinR) {
                p.x = toyCursorX + (nx * magMinR) / aspect;
                p.y = toyCursorY + ny * magMinR;
              }
            }
          }

          p.x += p.pushVx * dt;
          p.y += p.pushVy * dt;
          p.pushVx *= pushDecay;
          p.pushVy *= pushDecay;

          if (p.x < -0.02) { p.x = 1.02; p.prevX = p.x; }
          if (p.x > 1.02) { p.x = -0.02; p.prevX = p.x; }
          if (p.y < -0.02) { p.y = 1.02; p.prevY = p.y; }
          if (p.y > 1.02) { p.y = -0.02; p.prevY = p.y; }
        }

        // Advance per-particle hue faster with instantaneous speed
        const instSpeed = Math.hypot((p.x - p.prevX) * aspect, p.y - p.prevY) / Math.max(0.001, dt);
        p.hue = (p.hue + dt * (0.045 + instSpeed * 1.15)) % 1.0;
      }

      // Burst-to-ambient momentum transfer for Explode particles
      for (const b of particles) {
        if (!b.isBurst) continue;
        for (const a of particles) {
          if (a.isBurst) continue;
          const rx = (a.x - b.x) * aspect;
          const ry = a.y - b.y;
          const d = Math.hypot(rx, ry);
          if (d < 0.065 && d > 0.001) {
            const f = (1.0 - d / 0.065) * 1.6 * dt * 20.0;
            a.pushVx += (rx / d / aspect) * f * 0.4 + b.pushVx * 0.14 * dt * 10.0;
            a.pushVy += (ry / d) * f * 0.4 + b.pushVy * 0.14 * dt * 10.0;
            a.sparkBoost = Math.max(a.sparkBoost, 0.9);
          }
        }
      }

      // Update smoothed Vibe-Shifted Colors palette (~2-3s track crossfade)
      if (state.vibe_shifted_colors) {
        const target = computeVibeTargetPalette(state, nowSec, smoothEnergy, smoothKick);
        const lerpC = 1.0 - Math.exp(-dt * 1.1);
        for (let k = 0; k < 3; k++) {
          liveScopeA[k] += (target.scopeA[k] - liveScopeA[k]) * lerpC;
          liveScopeB[k] += (target.scopeB[k] - liveScopeB[k]) * lerpC;
          livePart1[k] += (target.part1[k] - livePart1[k]) * lerpC;
          livePart2[k] += (target.part2[k] - livePart2[k]) * lerpC;
        }
      }

      const themeRgb = THEME_RGB[state.theme] ?? THEME_RGB.amber;
      const scopeColorAt = makeScopeColorSampler(state, themeRgb, nowSec, liveScopeA, liveScopeB);
      const [p1r, p1g, p1b] = parseHexRgb(state.particle_color_1, [255, 148, 62]);
      const [p2r, p2g, p2b] = parseHexRgb(state.particle_color_2, [91, 155, 255]);
      const op = Math.max(0.15, Math.min(1.0, state.opacity));
      const scopeThickness = Math.max(0.4, Math.min(3.0, state.scope_thickness || 1.0));
      const isScreensaver = state.layer === "screensaver";

      // Build lightning bolt triangle list into boltVerts (NDC)
      let boltVertCount = 0;
      const fillBoltVerts = (widthScale: number, alphaScale: number, whiteLift: number) => {
        boltVertCount = 0;
        const pxToNdcLocal = 2.0 / Math.max(1, h);
        for (const bolt of bolts) {
          const lifeT = Math.max(0, 1 - bolt.age / bolt.maxLife);
          const flicker = 0.72 + 0.28 * Math.sin(nowSec * 90.0 + bolt.targetX * 20);
          const a = Math.min(1.0, lifeT * lifeT * flicker * alphaScale);
          const r = 0.55 + 0.45 * whiteLift;
          const g = 0.85 + 0.15 * whiteLift;
          const b = 1.0;
          for (const seg of bolt.segments) {
            if (boltVertCount + 6 > MAX_STRIKE_SEGS * 6) break;
            const x1 = seg.x1 * 2 - 1 + shakeNdcX * 0.8;
            const y1 = 1 - seg.y1 * 2 + shakeNdcY * 0.8;
            const x2 = seg.x2 * 2 - 1 + shakeNdcX * 0.8;
            const y2 = 1 - seg.y2 * 2 + shakeNdcY * 0.8;
            const dx = (x2 - x1) * aspect;
            const dy = y2 - y1;
            const len = Math.hypot(dx, dy) || 1e-5;
            const halfW = seg.width * widthScale * pxToNdcLocal;
            const nx = (-dy / len) * halfW / aspect;
            const ny = (dx / len) * halfW;

            let o = boltVertCount * FLOATS_PER_VERTEX;
            const emit = (vx: number, vy: number, edge: number) => {
              boltVerts[o++] = vx;
              boltVerts[o++] = vy;
              boltVerts[o++] = r;
              boltVerts[o++] = g;
              boltVerts[o++] = b;
              boltVerts[o++] = a;
              boltVerts[o++] = edge;
            };
            emit(x1 + nx, y1 + ny, 1.0);
            emit(x1 - nx, y1 - ny, -1.0);
            emit(x2 + nx, y2 + ny, 1.0);
            emit(x1 - nx, y1 - ny, -1.0);
            emit(x2 - nx, y2 - ny, -1.0);
            emit(x2 + nx, y2 + ny, 1.0);
            boltVertCount += 6;
          }
        }
      };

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
          gl!.bufferSubData(gl!.ARRAY_BUFFER, 0, data.subarray(0, vertCount * FLOATS_PER_VERTEX));
          gl!.vertexAttribPointer(posLoc, 2, gl!.FLOAT, false, VERTEX_STRIDE_BYTES, 0);
          gl!.vertexAttribPointer(colLoc, 4, gl!.FLOAT, false, VERTEX_STRIDE_BYTES, 8);
          if (edgeLoc >= 0) {
            gl!.vertexAttribPointer(edgeLoc, 1, gl!.FLOAT, false, VERTEX_STRIDE_BYTES, 24);
          }
          gl!.drawArrays(drawMode, 0, vertCount);
        };

        const fillParticles = (alphaScale: number) => {
          let out = 0;
          const count = Math.min(particles.length, MAX_PARTICLES);
          for (let i = 0; i < count; i++) {
            const p = particles[i];
            ptVerts[out++] = p.x * 2 - 1 + shakeNdcX * 0.85;
            ptVerts[out++] = 1 - p.y * 2 + shakeNdcY * 0.85;
            const lifeFade = p.isBurst ? Math.max(0, 1 - p.age / p.maxLife) : 1.0;
            const pulse = p.isBurst ? 1.0 : 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(p.phase));
            const boost = 1.0 + p.sparkBoost * 0.6;
            const alpha = Math.min(1.0, op * pulse * reactGlow * alphaScale * lifeFade * boost);
            let cr: number;
            let cg: number;
            let cb: number;
            if (state.particle_rainbow) {
              [cr, cg, cb] = hslToRgbNorm(p.hue, 0.92, 0.62);
            } else if (state.vibe_shifted_colors) {
              const src = p.group === 1 ? livePart1 : livePart2;
              cr = src[0]; cg = src[1]; cb = src[2];
            } else if (p.group === 1) {
              cr = p1r / 255; cg = p1g / 255; cb = p1b / 255;
            } else {
              cr = p2r / 255; cg = p2g / 255; cb = p2b / 255;
            }
            if (p.sparkBoost > 0.05) {
              const wl = Math.min(0.8, p.sparkBoost * 0.7);
              cr = cr + (1 - cr) * wl;
              cg = cg + (1 - cg) * wl;
              cb = cb + (1 - cb) * wl;
            }
            ptVerts[out++] = cr;
            ptVerts[out++] = cg;
            ptVerts[out++] = cb;
            ptVerts[out++] = alpha;
            ptVerts[out++] = 0.0;
          }
          return count;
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
          const ptCount = fillParticles(Math.min(0.85, 0.52 * effectiveBloom));
          gl.uniform1f(ptSizeLoc, 11.5 * dpr * ptScale * (1.2 + effectiveBloom * 0.55));
          drawFromVbo(ptEmitBuf, ptVerts, gl.POINTS, ptCount);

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

          if (boltBuf && bolts.length > 0) {
            fillBoltVerts(5.2, 1.0, 0.35);
            if (boltVertCount > 0) {
              drawFromVbo(boltBuf, boltVerts, gl.TRIANGLES, boltVertCount);
            }
          }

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

        // Razor-sharp unblurred core particles + oscilloscope + lightning ON TOP
        gl.useProgram(glProg);
        gl.enableVertexAttribArray(posLoc);
        gl.enableVertexAttribArray(colLoc);
        if (edgeLoc >= 0) gl.enableVertexAttribArray(edgeLoc);
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

        gl.uniform1i(isPointLoc, 1);
        gl.uniform1i(sharpPassLoc, 1);
        const ptCountCore = fillParticles(0.88);
        gl.uniform1f(ptSizeLoc, 7.6 * dpr * ptScale);
        drawFromVbo(ptCoreBuf, ptVerts, gl.POINTS, ptCountCore);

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

        if (boltBuf && bolts.length > 0) {
          fillBoltVerts(1.65, 1.0, 0.98);
          if (boltVertCount > 0) {
            drawFromVbo(boltBuf, boltVerts, gl.TRIANGLES, boltVertCount);
          }
        }

        // WebGL2 full-screen lightning flash + radial impact/explosion flashes
        if (flashProg && quadBuf && (strikeFlash > 0.01 || strikeImpactFlash > 0.01 || explodeFlash > 0.01)) {
          if (edgeLoc >= 0) gl.disableVertexAttribArray(edgeLoc);
          gl.disableVertexAttribArray(colLoc);
          gl.useProgram(flashProg);
          gl.bindBuffer(gl.ARRAY_BUFFER, quadBuf);
          gl.enableVertexAttribArray(flashPosLoc);
          gl.vertexAttribPointer(flashPosLoc, 2, gl.FLOAT, false, 0, 0);
          gl.blendFuncSeparate(gl.ONE, gl.ONE, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
          gl.uniform1f(flashAspectLoc, aspect);

          if (explodeFlash > 0.01) {
            gl.uniform2f(flashCenterLoc, explodeFlashX, 1.0 - explodeFlashY);
            gl.uniform1f(flashRadiusLoc, 0.34);
            gl.uniform4f(flashColorLoc, 1.0, 0.72, 0.38, explodeFlash * 0.78);
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
          }
          if (strikeImpactFlash > 0.01) {
            gl.uniform2f(flashCenterLoc, strikeImpactX, 1.0 - strikeImpactY);
            gl.uniform1f(flashRadiusLoc, 0.24);
            gl.uniform4f(flashColorLoc, 0.85, 0.95, 1.0, strikeImpactFlash * 0.92);
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
          }
          if (strikeFlash > 0.01) {
            gl.uniform2f(flashCenterLoc, 0.5, 0.5);
            gl.uniform1f(flashRadiusLoc, 0.0);
            gl.uniform4f(flashColorLoc, 0.96, 0.98, 1.0, strikeFlash * 0.62);
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
          }
        }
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
          const lifeFade = p.isBurst ? Math.max(0, 1 - p.age / p.maxLife) : 1.0;
          const pulse = p.isBurst ? 1.0 : 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(p.phase));
          const alpha = Math.min(1.0, op * 0.8 * pulse * reactGlow * lifeFade * (1 + p.sparkBoost * 0.5));
          let pr: number;
          let pg: number;
          let pb: number;
          if (state.particle_rainbow) {
            const [hr, hg, hb] = hslToRgbNorm(p.hue, 0.92, 0.62);
            pr = Math.round(hr * 255); pg = Math.round(hg * 255); pb = Math.round(hb * 255);
          } else if (state.vibe_shifted_colors) {
            const src = p.group === 1 ? livePart1 : livePart2;
            pr = Math.round(src[0] * 255); pg = Math.round(src[1] * 255); pb = Math.round(src[2] * 255);
          } else {
            [pr, pg, pb] = p.group === 1 ? [p1r, p1g, p1b] : [p2r, p2g, p2b];
          }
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
        if (
          state.scope_rainbow ||
          state.vibe_shifted_colors ||
          (state.scope_color_mode === "gradient" && state.scope_gradient.length >= 2)
        ) {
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

        // Lightning Strike fallback (2D Canvas)
        for (const bolt of bolts) {
          const lifeT = Math.max(0, 1 - bolt.age / bolt.maxLife);
          for (const seg of bolt.segments) {
            ctx2d.beginPath();
            ctx2d.moveTo(seg.x1 * w + shakePxX * 0.8, seg.y1 * h + shakePxY * 0.8);
            ctx2d.lineTo(seg.x2 * w + shakePxX * 0.8, seg.y2 * h + shakePxY * 0.8);
            ctx2d.strokeStyle = `rgba(140, 215, 255, ${lifeT * 0.62})`;
            ctx2d.lineWidth = seg.width * 5.2;
            ctx2d.stroke();
            ctx2d.strokeStyle = `rgba(245, 252, 255, ${lifeT * 0.98})`;
            ctx2d.lineWidth = seg.width * 1.65;
            ctx2d.stroke();
          }
        }
        if (explodeFlash > 0.01) {
          const ex = explodeFlashX * w;
          const ey = explodeFlashY * h;
          const rad = Math.max(w, h) * 0.28;
          const g = ctx2d.createRadialGradient(ex, ey, 0, ex, ey, rad);
          g.addColorStop(0, `rgba(255, 195, 110, ${explodeFlash * 0.72})`);
          g.addColorStop(1, "rgba(255, 148, 62, 0)");
          ctx2d.fillStyle = g;
          ctx2d.fillRect(ex - rad, ey - rad, rad * 2, rad * 2);
        }
        if (strikeImpactFlash > 0.01) {
          const sx = strikeImpactX * w;
          const sy = strikeImpactY * h;
          const rad = Math.max(w, h) * 0.18;
          const g = ctx2d.createRadialGradient(sx, sy, 0, sx, sy, rad);
          g.addColorStop(0, `rgba(235, 248, 255, ${strikeImpactFlash * 0.9})`);
          g.addColorStop(1, "rgba(140, 215, 255, 0)");
          ctx2d.fillStyle = g;
          ctx2d.fillRect(sx - rad, sy - rad, rad * 2, rad * 2);
        }
        if (strikeFlash > 0.01) {
          ctx2d.fillStyle = `rgba(245, 250, 255, ${strikeFlash * 0.62})`;
          ctx2d.fillRect(0, 0, w, h);
        }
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
        if (boltBuf) gl.deleteBuffer(boltBuf);
        if (glProg) gl.deleteProgram(glProg);
        if (kawaseDownProg) gl.deleteProgram(kawaseDownProg);
        if (kawaseUpProg) gl.deleteProgram(kawaseUpProg);
        if (compositeProg) gl.deleteProgram(compositeProg);
        if (flashProg) gl.deleteProgram(flashProg);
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
