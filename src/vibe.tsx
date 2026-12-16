import React, { useEffect, useRef } from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";

interface VibeFramePayload {
  wave: number[];
  theme: string;
  hw_accel: boolean;
  layer: string;
  opacity: number;
  is_playing: boolean;
}

const THEME_RGB: Record<string, [number, number, number]> = {
  amber: [232, 157, 72],
  vermilion: [242, 99, 95],
  emerald: [52, 211, 153],
  cobalt: [91, 155, 255],
  violet: [180, 130, 255],
};

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  size: number;
  phase: number;
  kind: "firefly" | "ember";
  life: number;
}

function makeParticles(): Particle[] {
  const out: Particle[] = [];
  for (let i = 0; i < 24; i++) {
    out.push({
      x: Math.random(),
      y: Math.random(),
      vx: (Math.random() - 0.5) * 0.014,
      vy: (Math.random() - 0.5) * 0.010,
      size: 2.2 + Math.random() * 2.8,
      phase: Math.random() * Math.PI * 2,
      kind: "firefly",
      life: Math.random(),
    });
  }
  for (let i = 0; i < 30; i++) {
    out.push({
      x: Math.random(),
      y: 0.65 + Math.random() * 0.35,
      vx: (Math.random() - 0.5) * 0.018,
      vy: -(0.024 + Math.random() * 0.032),
      size: 1.2 + Math.random() * 1.9,
      phase: Math.random() * Math.PI * 2,
      kind: "ember",
      life: Math.random(),
    });
  }
  return out;
}

function buildRibbonStrip(
  xs: Float32Array,
  ys: Float32Array,
  count: number,
  halfWidthNdc: number,
  r: number,
  g: number,
  b: number,
  baseAlpha: number
): Float32Array {
  // 2 vertices per point x 6 floats (x, y, r, g, b, a)
  const verts = new Float32Array(count * 2 * 6);
  let out = 0;
  for (let i = 0; i < count; i++) {
    const iPrev = i > 0 ? i - 1 : 0;
    const iNext = i + 1 < count ? i + 1 : count - 1;
    let dx = xs[iNext] - xs[iPrev];
    let dy = ys[iNext] - ys[iPrev];
    const len = Math.hypot(dx, dy) || 1;
    dx /= len;
    dy /= len;
    const nx = -dy * halfWidthNdc;
    const ny = dx * halfWidthNdc;
    const edgeFade = Math.sin((i / (count - 1)) * Math.PI);
    const a = baseAlpha * (0.20 + 0.80 * edgeFade);

    verts[out++] = xs[i] + nx;
    verts[out++] = ys[i] + ny;
    verts[out++] = r;
    verts[out++] = g;
    verts[out++] = b;
    verts[out++] = a;

    verts[out++] = xs[i] - nx;
    verts[out++] = ys[i] - ny;
    verts[out++] = r;
    verts[out++] = g;
    verts[out++] = b;
    verts[out++] = a;
  }
  return verts;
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
    const useWebGl = params.get("hw") !== "0";

    let state: VibeFramePayload = {
      wave: new Array(128).fill(0),
      theme: previewTheme,
      hw_accel: useWebGl,
      layer: "top",
      opacity: 0.68,
      is_playing: true,
    };

    const particles = makeParticles();
    const smoothWave = new Float32Array(128);
    const waveX = new Float32Array(128);
    const waveY = new Float32Array(128);
    let alive = true;
    let lastTime = performance.now();
    let lastPoll = 0;
    let lastDraw2d = 0;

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
    let glBuf: WebGLBuffer | null = null;
    let posLoc = -1;
    let colLoc = -1;
    let ptSizeLoc: WebGLUniformLocation | null = null;
    let isPointLoc: WebGLUniformLocation | null = null;

    if (gl) {
      const vsSrc = `#version 300 es
        in vec2 a_pos;
        in vec4 a_col;
        uniform float u_ptSize;
        out vec4 v_col;
        void main() {
          gl_Position = vec4(a_pos, 0.0, 1.0);
          gl_PointSize = u_ptSize;
          v_col = a_col;
        }`;
      const fsSrc = `#version 300 es
        precision mediump float;
        in vec4 v_col;
        uniform int u_isPoint;
        out vec4 outColor;
        void main() {
          if (u_isPoint == 1) {
            vec2 d = gl_PointCoord - vec2(0.5);
            float dist = length(d) * 2.0;
            float glow = exp(-dist * dist * 2.8);
            if (dist > 1.0) discard;
            outColor = vec4(v_col.rgb * v_col.a * glow, v_col.a * glow);
          } else {
            outColor = vec4(v_col.rgb * v_col.a, v_col.a);
          }
        }`;
      const compile = (type: number, src: string) => {
        const s = gl!.createShader(type)!;
        gl!.shaderSource(s, src);
        gl!.compileShader(s);
        return s;
      };
      const prog = gl.createProgram()!;
      gl.attachShader(prog, compile(gl.VERTEX_SHADER, vsSrc));
      gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, fsSrc));
      gl.linkProgram(prog);
      glProg = prog;
      glBuf = gl.createBuffer();
      posLoc = gl.getAttribLocation(prog, "a_pos");
      colLoc = gl.getAttribLocation(prog, "a_col");
      ptSizeLoc = gl.getUniformLocation(prog, "u_ptSize");
      isPointLoc = gl.getUniformLocation(prog, "u_isPoint");
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    }

    const ctx2d = gl ? null : canvas.getContext("2d");

    const tick = (now: number) => {
      if (!alive) return;

      // Cap CPU-rendered 2D fallback to ~30fps to preserve GPU/CPU headroom during heavy games.
      if (!gl && now - lastDraw2d < 32) {
        requestAnimationFrame(tick);
        return;
      }
      lastDraw2d = now;

      const dt = Math.min(0.05, (now - lastTime) / 1000);
      lastTime = now;

      if (now - lastPoll > 22) {
        lastPoll = now;
        if (isTauri()) {
          void invoke<VibeFramePayload>("get_vibe_frame").then((next) => {
            if (alive) state = next;
          });
        } else {
          const t = now * 0.003;
          state.wave = Array.from({ length: 128 }, (_, i) =>
            Math.sin(t + i * 0.14) * 0.28 + Math.sin(t * 2.3 + i * 0.07) * 0.14
          );
        }
      }

      const dpr = window.devicePixelRatio || 1;
      const w = canvas.clientWidth;
      const h = canvas.clientHeight;
      if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
        canvas.width = Math.floor(w * dpr);
        canvas.height = Math.floor(h * dpr);
      }

      for (let i = 0; i < 128; i++) {
        const target = state.is_playing ? (state.wave[i] ?? 0) : 0;
        smoothWave[i] = smoothWave[i] * 0.62 + target * 0.38;
      }

      for (const p of particles) {
        p.phase += dt * (p.kind === "firefly" ? 1.4 : 3.2);
        if (p.kind === "firefly") {
          p.x += (p.vx + Math.sin(p.phase * 0.6) * 0.006) * dt;
          p.y += (p.vy + Math.cos(p.phase * 0.5) * 0.005) * dt;
          if (p.x < -0.02) p.x = 1.02;
          if (p.x > 1.02) p.x = -0.02;
          if (p.y < -0.02) p.y = 1.02;
          if (p.y > 1.02) p.y = -0.02;
        } else {
          p.x += (p.vx + Math.sin(p.phase) * 0.012) * dt;
          p.y += p.vy * dt;
          p.life += dt * 0.16;
          if (p.y < 0.05 || p.life >= 1.0) {
            p.x = Math.random();
            p.y = 0.88 + Math.random() * 0.14;
            p.life = 0.0;
          }
        }
      }

      const [r, g, b] = THEME_RGB[state.theme] ?? THEME_RGB.amber;
      const nr = r / 255;
      const ng = g / 255;
      const nb = b / 255;
      const op = Math.max(0.15, Math.min(1.0, state.opacity));

      if (gl && glProg && glBuf) {
        gl.viewport(0, 0, canvas.width, canvas.height);
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.useProgram(glProg);
        gl.bindBuffer(gl.ARRAY_BUFFER, glBuf);

        for (let i = 0; i < 128; i++) {
          const u = i / 127;
          waveX[i] = -0.52 + u * 1.04;
          waveY[i] = smoothWave[i] * 0.28 * Math.sin(u * Math.PI);
        }

        // Convert pixel thickness to NDC so the ribbon renders identically across DPIs and Direct3D11 ANGLE.
        const pxToNdc = 2.0 / Math.max(1, h);
        gl.uniform1i(isPointLoc, 0);
        gl.enableVertexAttribArray(posLoc);
        gl.enableVertexAttribArray(colLoc);

        // Pass 1: Soft phosphor outer glow ribbon (12px total width)
        const glowStrip = buildRibbonStrip(waveX, waveY, 128, 6.0 * pxToNdc, nr, ng, nb, op * 0.18);
        gl.bufferData(gl.ARRAY_BUFFER, glowStrip, gl.DYNAMIC_DRAW);
        gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 24, 0);
        gl.vertexAttribPointer(colLoc, 4, gl.FLOAT, false, 24, 8);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 256);

        // Pass 2: Crisp core waveform ribbon (3px total width)
        const coreStrip = buildRibbonStrip(waveX, waveY, 128, 1.5 * pxToNdc, nr, ng, nb, op * 0.92);
        gl.bufferData(gl.ARRAY_BUFFER, coreStrip, gl.DYNAMIC_DRAW);
        gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 24, 0);
        gl.vertexAttribPointer(colLoc, 4, gl.FLOAT, false, 24, 8);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 256);

        // Pass 3: Fireflies & rising warm embers
        gl.uniform1i(isPointLoc, 1);
        const ptVerts = new Float32Array(particles.length * 6);
        let pOut = 0;
        for (const p of particles) {
          const xNdc = p.x * 2 - 1;
          const yNdc = 1 - p.y * 2;
          ptVerts[pOut++] = xNdc;
          ptVerts[pOut++] = yNdc;
          if (p.kind === "firefly") {
            const pulse = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(p.phase));
            ptVerts[pOut++] = nr;
            ptVerts[pOut++] = ng;
            ptVerts[pOut++] = nb;
            ptVerts[pOut++] = op * 0.65 * pulse;
          } else {
            const fade = Math.sin(p.life * Math.PI);
            ptVerts[pOut++] = 1.0;
            ptVerts[pOut++] = 0.58;
            ptVerts[pOut++] = 0.24;
            ptVerts[pOut++] = op * 0.72 * fade;
          }
        }
        gl.uniform1f(ptSizeLoc, 15.0 * dpr);
        gl.bufferData(gl.ARRAY_BUFFER, ptVerts, gl.DYNAMIC_DRAW);
        gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 24, 0);
        gl.vertexAttribPointer(colLoc, 4, gl.FLOAT, false, 24, 8);
        gl.drawArrays(gl.POINTS, 0, particles.length);
      } else if (ctx2d) {
        ctx2d.save();
        ctx2d.scale(dpr, dpr);
        ctx2d.clearRect(0, 0, w, h);

        const startX = w * 0.24;
        const spanW = w * 0.52;
        const midY = h * 0.5;
        ctx2d.beginPath();
        for (let i = 0; i < 128; i++) {
          const u = i / 127;
          const x = startX + u * spanW;
          const edge = Math.sin(u * Math.PI);
          const y = midY - smoothWave[i] * (h * 0.14) * edge;
          if (i === 0) ctx2d.moveTo(x, y);
          else ctx2d.lineTo(x, y);
        }
        ctx2d.strokeStyle = `rgba(${r}, ${g}, ${b}, ${op * 0.85})`;
        ctx2d.lineWidth = 2.4;
        ctx2d.stroke();

        for (const p of particles) {
          const px = p.x * w;
          const py = p.y * h;
          if (p.kind === "firefly") {
            const pulse = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(p.phase));
            ctx2d.fillStyle = `rgba(${r}, ${g}, ${b}, ${op * 0.55 * pulse})`;
            ctx2d.beginPath();
            ctx2d.arc(px, py, p.size, 0, Math.PI * 2);
            ctx2d.fill();
          } else {
            const fade = Math.sin(p.life * Math.PI);
            ctx2d.fillStyle = `rgba(255, 148, 62, ${op * 0.65 * fade})`;
            ctx2d.beginPath();
            ctx2d.arc(px, py, p.size, 0, Math.PI * 2);
            ctx2d.fill();
          }
        }
        ctx2d.restore();
      }

      requestAnimationFrame(tick);
    };

    const id = requestAnimationFrame(tick);
    return () => {
      alive = false;
      cancelAnimationFrame(id);
    };
  }, []);

  return <canvas ref={canvasRef} aria-label="Vibe Mode oscilloscope and ambient particles" />;
};

ReactDOM.createRoot(document.getElementById("vibe-root") as HTMLElement).render(
  <React.StrictMode>
    <VibeCanvas />
  </React.StrictMode>
);
