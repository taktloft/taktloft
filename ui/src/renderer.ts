// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The score canvas (plan §11, "Rendering"): WebGL2, two instanced draw calls per column.
// Glyphs are quads textured from a multi-channel signed distance field atlas, so they stay
// sharp at any zoom and pixel density; lines, beams and rectangles are quads whose edges the
// shader smooths itself. Item data comes from the engine in the form the GPU reads; nothing
// is touched item by item here.

import { type Atlas, GLYPH_BYTES, QUAD_BYTES } from "./bridge/protocol";

/** Colour roles: crates/layout/src/display.rs `color`, plus the UI's own from 11 on. */
export const ROLE_STAFF_LINE = 1;
export const ROLE_CURSOR = 11;
export const ROLE_CURSOR_EDGE = 12;
export const ROLE_PLAYHEAD = 13;
export const ROLE_SELECTION = 14;
export const ROLE_LOOP = 15;
/** The ghost rest at the end slot (issue #333): faint ink. */
export const ROLE_GHOST = 16;
/** The pages on paper: what is around them, their sheets and the sheets' edges. */
export const ROLE_PAPER = 7;
export const ROLE_DESK = 17;
export const ROLE_PAPER_EDGE = 18;
/** Notes, stems and rests of the voices that aren't being written (#792). */
export const ROLE_OTHER_VOICE = 19;
const ROLE_COUNT = 20;

type Rgba = [number, number, number, number];

export interface Theme {
  name: "light" | "dark";
  background: Rgba;
  /** Index = colour role. */
  roles: Rgba[];
}

function hex(value: string, alpha = 1): Rgba {
  const n = parseInt(value.slice(1), 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255, alpha];
}

function theme(name: "light" | "dark", colors: Record<number, Rgba>, background: Rgba): Theme {
  const roles: Rgba[] = [];
  for (let i = 0; i < ROLE_COUNT; i++) roles.push(colors[i] ?? colors[0]);
  return { name, background, roles };
}

export const LIGHT = theme(
  "light",
  {
    0: hex("#1b1b1f"), // ink
    1: hex("#9a9aa2"), // staff line
    2: hex("#55555c"), // bar line
    3: hex("#1b1b1f"), // tab number
    4: hex("#45454c"), // tab rhythm
    5: hex("#b4472f"), // bar number
    6: hex("#1f5fae"), // section
    7: hex("#ffffff"), // background
    8: hex("#8a8a92"), // secondary
    9: hex("#d0312d"), // error
    10: hex("#7a5ab8"), // region bar line
    11: hex("#2f7cf6", 0.18), // cursor
    12: hex("#2f7cf6"), // cursor edge
    13: hex("#e0702a"), // playhead
    14: hex("#2f7cf6", 0.1), // selected bars
    15: hex("#e0702a", 0.12), // looped bars
    16: hex("#1b1b1f", 0.3), // ghost rest
    17: hex("#d9d9df"), // around the pages
    18: hex("#b9b9c2"), // edge of a page
    19: hex("#8d8d8f"), // other voices
  },
  hex("#ffffff"),
);

export const DARK = theme(
  "dark",
  {
    0: hex("#e4e4e8"),
    1: hex("#5f6068"),
    2: hex("#9a9aa2"),
    3: hex("#ececf0"),
    4: hex("#b8b8c0"),
    5: hex("#ef8f6a"),
    6: hex("#7db3ff"),
    7: hex("#1c1d21"),
    8: hex("#8e8f98"),
    9: hex("#ff6b5e"),
    10: hex("#b59cf0"),
    11: hex("#5a9bff", 0.25),
    12: hex("#7fb0ff"),
    13: hex("#ffa25c"),
    14: hex("#5b9bff", 0.14),
    15: hex("#ffa25c", 0.14),
    16: hex("#e4e4e8", 0.32),
    17: hex("#0f1013"),
    18: hex("#3a3b43"),
    19: hex("#808185"),
  },
  hex("#1c1d21"),
);

/** Whether an item (of voice `a_voice`, 0: none) belongs to a voice that isn't being written,
 * on the staves being written on: the instances from `u_written.x` up to `u_written.y`. */
const OTHER_VOICE = `
layout(location = 4) in uint a_voice;
uniform uint u_voice;                    // the voice being written, 0: all look the same
uniform highp ivec2 u_written;
bool otherVoice() {
  return u_voice != 0u && a_voice != 0u && a_voice != u_voice &&
    gl_InstanceID >= u_written.x && gl_InstanceID < u_written.y;
}`;

const GLYPH_VS = `#version 300 es
layout(location = 0) in vec2 a_corner;
layout(location = 1) in vec3 a_item;     // x, y, size
layout(location = 2) in uint a_glyph;
layout(location = 3) in uint a_color;
uniform vec2 u_origin;     // device pixels of the column's (0, 0)
uniform float u_scale;     // device pixels per staff space
uniform vec2 u_viewport;
uniform vec2 u_atlasSize;
uniform float u_range;
uniform highp sampler2D u_table;
uniform vec4 u_palette[${ROLE_COUNT}];
out vec2 v_uv;
out vec4 v_color;
out float v_pxRange;
uniform bool u_others;                   // draw only the other voices, or only the rest
${OTHER_VOICE}
void main() {
  bool other = otherVoice();
  if (other != u_others) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    return;
  }
  vec4 cell = texelFetch(u_table, ivec2(int(a_glyph) * 2, 0), 0);
  vec4 plane = texelFetch(u_table, ivec2(int(a_glyph) * 2 + 1, 0), 0);
  float size = a_item.z;
  // Corner (0, 0) is the top left; the plane's y points up.
  vec2 sp = vec2(a_item.x + mix(plane.x, plane.z, a_corner.x) * size,
                 a_item.y - mix(plane.w, plane.y, a_corner.y) * size);
  vec2 px = u_origin + sp * u_scale;
  gl_Position = vec4(px.x / u_viewport.x * 2.0 - 1.0, 1.0 - px.y / u_viewport.y * 2.0, 0.0, 1.0);
  v_uv = (cell.xy + a_corner * cell.zw) / u_atlasSize;
  float quadPx = (plane.z - plane.x) * size * u_scale;
  v_pxRange = max(u_range * quadPx / max(cell.z, 1.0), 1.0);
  v_color = u_palette[other ? ${ROLE_OTHER_VOICE}u : a_color];
}`;

const GLYPH_FS = `#version 300 es
precision highp float;
in vec2 v_uv;
in vec4 v_color;
in float v_pxRange;
uniform sampler2D u_atlas;
out vec4 o_color;
float median(float r, float g, float b) { return max(min(r, g), min(max(r, g), b)); }
void main() {
  vec3 s = texture(u_atlas, v_uv).rgb;
  float distance = median(s.r, s.g, s.b) - 0.5;
  float alpha = clamp(distance * v_pxRange + 0.5, 0.0, 1.0) * v_color.a;
  if (alpha <= 0.0) discard;
  o_color = vec4(v_color.rgb * alpha, alpha);
}`;

const QUAD_VS = `#version 300 es
layout(location = 0) in vec2 a_corner;
layout(location = 1) in vec4 a_points;   // x1, y1, x2, y2
layout(location = 2) in float a_thickness;
layout(location = 3) in uvec2 a_style;   // colour role, kind
uniform vec2 u_origin;
uniform float u_scale;
uniform vec2 u_viewport;
uniform vec4 u_palette[${ROLE_COUNT}];
out float v_distance;
out float v_half;
out vec4 v_color;
${OTHER_VOICE}
void main() {
  vec2 p1 = u_origin + a_points.xy * u_scale;
  vec2 p2 = u_origin + a_points.zw * u_scale;
  float thickness = a_thickness * u_scale;
  // The page colour behind a fret number stays.
  bool grey = a_style.x != ${ROLE_PAPER}u && otherVoice();
  vec4 color = u_palette[grey ? ${ROLE_OTHER_VOICE}u : a_style.x];
  vec2 px;
  if (a_style.y == 2u) {
    // Rectangle: no smoothing, it is drawn in the page colour or as a highlight.
    px = mix(p1, p2, a_corner);
    v_distance = 0.0;
    v_half = 1e6;
  } else {
    // Lines thinner than a pixel are drawn one pixel wide and fainter.
    float drawn = max(thickness, 1.0);
    color.a *= min(thickness, 1.0);
    vec2 across;
    if (a_style.y == 1u) {
      across = vec2(0.0, 1.0);           // beam: thickness measured vertically
    } else {
      vec2 along = p2 - p1;
      along = length(along) > 0.0 ? normalize(along) : vec2(1.0, 0.0);
      across = vec2(-along.y, along.x);
    }
    float half_ = drawn * 0.5 + 1.0;      // one pixel more on each side for smoothing
    float t = mix(-half_, half_, a_corner.y);
    px = mix(p1, p2, a_corner.x) + across * t;
    v_distance = t;
    v_half = drawn * 0.5;
  }
  gl_Position = vec4(px.x / u_viewport.x * 2.0 - 1.0, 1.0 - px.y / u_viewport.y * 2.0, 0.0, 1.0);
  v_color = color;
}`;

const QUAD_FS = `#version 300 es
precision highp float;
in float v_distance;
in float v_half;
in vec4 v_color;
out vec4 o_color;
void main() {
  float alpha = clamp(v_half + 0.5 - abs(v_distance), 0.0, 1.0) * v_color.a;
  if (alpha <= 0.0) discard;
  o_color = vec4(v_color.rgb * alpha, alpha);
}`;

interface ColumnBuffers {
  glyphVao: WebGLVertexArrayObject;
  glyphBuffer: WebGLBuffer;
  glyphCount: number;
  quadVao: WebGLVertexArrayObject;
  quadBuffer: WebGLBuffer;
  quadCount: number;
  /** Per drawn staff (+ 1): first item of its band. Empty: one band. */
  glyphBands: Uint32Array;
  quadBands: Uint32Array;
}

interface Program<U extends string> {
  program: WebGLProgram;
  uniforms: Record<U, WebGLUniformLocation | null>;
}
type QuadUniform = "u_origin" | "u_scale" | "u_viewport" | "u_palette" | "u_voice" | "u_written";
type GlyphUniform = QuadUniform | "u_atlasSize" | "u_range" | "u_table" | "u_atlas" | "u_others";

/** The voice being written (from 1 on) and the drawn staves (first, last) it is written on. */
export interface Writing {
  voice: number;
  staves: [number, number];
}

export interface Camera {
  /** Device pixels per staff space. */
  scale: number;
  /** World position (staff spaces) at the canvas' top left corner. */
  x: number;
  y: number;
  width: number; // device pixels
  height: number;
}

/** A list of quads made by the UI itself: staff lines, the cursor. */
export class QuadBatch {
  private data = new ArrayBuffer(0);
  private view = new DataView(this.data);
  count = 0;
  private capacity = 0;

  clear(): void {
    this.count = 0;
  }

  /** Kind 0 = line, 2 = rectangle. */
  push(x1: number, y1: number, x2: number, y2: number, thickness: number, role: number, kind = 0): void {
    if (this.count === this.capacity) {
      const capacity = Math.max(64, this.capacity * 2);
      const data = new ArrayBuffer(capacity * QUAD_BYTES);
      new Uint8Array(data).set(new Uint8Array(this.data));
      this.data = data;
      this.view = new DataView(data);
      this.capacity = capacity;
    }
    const o = this.count * QUAD_BYTES;
    const v = this.view;
    v.setFloat32(o, x1, true);
    v.setFloat32(o + 4, y1, true);
    v.setFloat32(o + 8, x2, true);
    v.setFloat32(o + 12, y2, true);
    v.setFloat32(o + 16, thickness, true);
    v.setUint8(o + 20, role);
    v.setUint8(o + 21, kind);
    this.count++;
  }

  bytes(): Uint8Array {
    return new Uint8Array(this.data, 0, this.count * QUAD_BYTES);
  }
}

/** Glyphs drawn on top, like the overlay's quads (the ghost rest at the end slot). */
export class GlyphBatch {
  private data = new ArrayBuffer(0);
  private view = new DataView(this.data);
  count = 0;
  private capacity = 0;

  clear(): void {
    this.count = 0;
  }

  /** A glyph of the atlas with its origin at (x, y), `size` staff spaces per em. */
  push(x: number, y: number, size: number, glyph: number, role: number): void {
    if (this.count === this.capacity) {
      const capacity = Math.max(8, this.capacity * 2);
      const data = new ArrayBuffer(capacity * GLYPH_BYTES);
      new Uint8Array(data).set(new Uint8Array(this.data));
      this.data = data;
      this.view = new DataView(data);
      this.capacity = capacity;
    }
    const o = this.count * GLYPH_BYTES;
    const v = this.view;
    v.setFloat32(o, x, true);
    v.setFloat32(o + 4, y, true);
    v.setFloat32(o + 8, size, true);
    v.setUint16(o + 12, glyph, true);
    v.setUint8(o + 14, role);
    v.setUint8(o + 15, 0);
    this.count++;
  }

  bytes(): Uint8Array {
    return new Uint8Array(this.data, 0, this.count * GLYPH_BYTES);
  }
}

/** Columns kept on the GPU while their song is in the back (`GlRenderer.takeColumns`). */
export type ParkedColumns = ReadonlyMap<number, ColumnBuffers>;

/** What the score view needs from a renderer: `GlRenderer`, or `NoRenderer` without WebGL2. */
export type Renderer = Pick<
  GlRenderer,
  "theme" | "info" | "setAtlas" | "setColumn" | "clearColumns" | "dropColumn" | "takeColumns" | "restoreColumns" | "freeColumns" | "hasColumn" | "draw"
>;

/** Draws nothing: stands in for `GlRenderer` when there is no WebGL2, so the score view and
 * everything around it keep working while the score area says why it is empty. */
export class NoRenderer implements Renderer {
  theme: Theme = LIGHT;
  readonly info = "none (no WebGL2)";
  private readonly columns = new Set<number>();
  setAtlas(): void {}
  setColumn(index: number): void {
    this.columns.add(index);
  }
  clearColumns(): void {
    this.columns.clear();
  }
  dropColumn(index: number): void {
    this.columns.delete(index);
  }
  takeColumns(): ParkedColumns {
    const taken: ParkedColumns = new Map([...this.columns].map((index) => [index, null as unknown as ColumnBuffers]));
    this.columns.clear();
    return taken;
  }
  restoreColumns(columns: ParkedColumns): void {
    this.columns.clear();
    for (const index of columns.keys()) this.columns.add(index);
  }
  freeColumns(): void {}
  hasColumn(index: number): boolean {
    return this.columns.has(index);
  }
  draw(): void {}
}

/** Draws the score with WebGL2; the constructor throws without it. */
export class GlRenderer {
  private readonly gl: WebGL2RenderingContext;
  private readonly glyphProgram: Program<GlyphUniform>;
  private readonly quadProgram: Program<QuadUniform>;
  private readonly corners: WebGLBuffer;
  private atlasTexture: WebGLTexture | null = null;
  private tableTexture: WebGLTexture | null = null;
  private atlas: Atlas | null = null;
  private readonly columns = new Map<number, ColumnBuffers>();
  private readonly overlay: ColumnBuffers;
  theme: Theme = LIGHT;
  readonly info: string;

  constructor(readonly canvas: HTMLCanvasElement) {
    const gl = canvas.getContext("webgl2", {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      premultipliedAlpha: true,
      preserveDrawingBuffer: false,
      // Not `desynchronized`: with it the display can show the buffer while it is cleared
      // between frames, and the score flashed white while it played (#516).
    });
    if (!gl) throw new Error("WebGL2 is not available");
    this.gl = gl;
    const debug = gl.getExtension("WEBGL_debug_renderer_info");
    this.info = String(debug ? gl.getParameter(debug.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER));
    this.glyphProgram = this.program(GLYPH_VS, GLYPH_FS, [
      "u_origin", "u_scale", "u_viewport", "u_atlasSize", "u_range", "u_table", "u_atlas", "u_palette",
      "u_voice", "u_written", "u_others",
    ]);
    this.quadProgram = this.program(QUAD_VS, QUAD_FS, [
      "u_origin", "u_scale", "u_viewport", "u_palette", "u_voice", "u_written",
    ]);
    this.corners = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.corners);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
    this.overlay = this.makeBuffers();
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  private program<U extends string>(vs: string, fs: string, uniforms: U[]): Program<U> {
    const gl = this.gl;
    const compile = (type: number, source: string) => {
      const shader = gl.createShader(type)!;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
        throw new Error(`shader: ${gl.getShaderInfoLog(shader)}`);
      }
      return shader;
    };
    const program = gl.createProgram()!;
    gl.attachShader(program, compile(gl.VERTEX_SHADER, vs));
    gl.attachShader(program, compile(gl.FRAGMENT_SHADER, fs));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error(`program: ${gl.getProgramInfoLog(program)}`);
    }
    const locations = {} as Program<U>["uniforms"];
    for (const name of uniforms) locations[name] = gl.getUniformLocation(program, name);
    return { program, uniforms: locations };
  }

  setAtlas(atlas: Atlas): void {
    const gl = this.gl;
    this.atlas = atlas;
    this.atlasTexture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.atlasTexture);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB8, atlas.width, atlas.height, 0, gl.RGB, gl.UNSIGNED_BYTE, atlas.pixels);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    this.tableTexture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.tableTexture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, atlas.glyphCount * 2, 1, 0, gl.RGBA, gl.FLOAT, atlas.table);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  }

  private makeBuffers(): ColumnBuffers {
    const gl = this.gl;
    const glyphBuffer = gl.createBuffer()!;
    const glyphVao = gl.createVertexArray()!;
    gl.bindVertexArray(glyphVao);
    this.bindCorners();
    for (let a = 1; a <= 4; a++) {
      gl.enableVertexAttribArray(a);
      gl.vertexAttribDivisor(a, 1);
    }
    this.pointGlyphs(glyphBuffer, 0);

    const quadBuffer = gl.createBuffer()!;
    const quadVao = gl.createVertexArray()!;
    gl.bindVertexArray(quadVao);
    this.bindCorners();
    for (let a = 1; a <= 4; a++) {
      gl.enableVertexAttribArray(a);
      gl.vertexAttribDivisor(a, 1);
    }
    this.pointQuads(quadBuffer, 0);
    gl.bindVertexArray(null);
    const none = new Uint32Array(0);
    return { glyphVao, glyphBuffer, glyphCount: 0, quadVao, quadBuffer, quadCount: 0, glyphBands: none, quadBands: none };
  }

  /**
   * Points the bound vertex array's instance attributes at glyph `first` of `buffer`.
   * WebGL2 has no base instance, so drawing a band means moving the pointers.
   */
  private pointGlyphs(buffer: WebGLBuffer, first: number): void {
    const gl = this.gl;
    const base = first * GLYPH_BYTES;
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, GLYPH_BYTES, base);
    gl.vertexAttribIPointer(2, 1, gl.UNSIGNED_SHORT, GLYPH_BYTES, base + 12);
    gl.vertexAttribIPointer(3, 1, gl.UNSIGNED_BYTE, GLYPH_BYTES, base + 14);
    gl.vertexAttribIPointer(4, 1, gl.UNSIGNED_BYTE, GLYPH_BYTES, base + 15);
  }

  private pointQuads(buffer: WebGLBuffer, first: number): void {
    const gl = this.gl;
    const base = first * QUAD_BYTES;
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.vertexAttribPointer(1, 4, gl.FLOAT, false, QUAD_BYTES, base);
    gl.vertexAttribPointer(2, 1, gl.FLOAT, false, QUAD_BYTES, base + 16);
    gl.vertexAttribIPointer(3, 2, gl.UNSIGNED_BYTE, QUAD_BYTES, base + 20);
    gl.vertexAttribIPointer(4, 1, gl.UNSIGNED_BYTE, QUAD_BYTES, base + 22);
  }

  private bindCorners(): void {
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.corners);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  }

  /** Uploads a column's items, replacing what it had. */
  setColumn(
    index: number,
    glyphs: Uint8Array,
    glyphCount: number,
    quads: Uint8Array,
    quadCount: number,
    glyphBands: Uint32Array,
    quadBands: Uint32Array,
  ): void {
    const gl = this.gl;
    let buffers = this.columns.get(index);
    if (!buffers) {
      buffers = this.makeBuffers();
      this.columns.set(index, buffers);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, buffers.glyphBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, glyphs, gl.STATIC_DRAW);
    buffers.glyphCount = glyphCount;
    gl.bindBuffer(gl.ARRAY_BUFFER, buffers.quadBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, quads, gl.STATIC_DRAW);
    buffers.quadCount = quadCount;
    buffers.glyphBands = glyphBands;
    buffers.quadBands = quadBands;
  }

  clearColumns(): void {
    this.freeColumns(this.columns);
    this.columns.clear();
  }

  /** Forgets one column, if it is here. */
  dropColumn(index: number): void {
    const buffers = this.columns.get(index);
    if (!buffers) return;
    this.columns.delete(index);
    this.freeColumns(new Map([[index, buffers]]));
  }

  /** Hands over the columns uploaded so far (they stay on the GPU) and starts with none: a
   * song going to the back keeps them for when it comes to the front again. */
  takeColumns(): ParkedColumns {
    const taken = new Map(this.columns);
    this.columns.clear();
    return taken;
  }

  /** Takes back columns handed over by `takeColumns`, in place of the current ones. */
  restoreColumns(columns: ParkedColumns): void {
    this.clearColumns();
    for (const [index, buffers] of columns) this.columns.set(index, buffers);
  }

  /** Frees columns handed over by `takeColumns` that won't come back. */
  freeColumns(columns: ParkedColumns): void {
    const gl = this.gl;
    for (const buffers of columns.values()) {
      gl.deleteBuffer(buffers.glyphBuffer);
      gl.deleteBuffer(buffers.quadBuffer);
      gl.deleteVertexArray(buffers.glyphVao);
      gl.deleteVertexArray(buffers.quadVao);
    }
  }

  hasColumn(index: number): boolean {
    return this.columns.has(index);
  }

  /**
   * Draws a frame: the background quads (staff lines), then for every visible column the
   * quads and glyphs of the staves `bands` (first, last), then the overlay (cursor).
   * `columns` are (index, world x of its left edge, world y of its top). `writing`: the
   * other voices on its staves are grey.
   */
  draw(
    camera: Camera,
    background: QuadBatch,
    columns: [number, number, number][],
    bands: [number, number],
    overlay: QuadBatch,
    overlayGlyphs?: GlyphBatch,
    writing: Writing | null = null,
  ): void {
    const range = (starts: Uint32Array, count: number): [number, number] => {
      if (starts.length === 0) return [0, count];
      const first = Math.max(0, Math.min(bands[0], starts.length - 1));
      const last = Math.max(0, Math.min(bands[1] + 1, starts.length - 1));
      return [starts[first], starts[last]];
    };
    const gl = this.gl;
    /** The items of the staves being written on, counted from the first one drawn. */
    const written = (starts: Uint32Array, first: number, end: number): [number, number] => {
      if (!writing || starts.length === 0) return [0, 0];
      const at = (k: number) => Math.min(Math.max(starts[Math.min(k, starts.length - 1)] ?? first, first), end) - first;
      return [at(writing.staves[0]), at(writing.staves[1] + 1)];
    };
    const palette = new Float32Array(this.theme.roles.flat());
    gl.viewport(0, 0, camera.width, camera.height);
    const [r, g, b] = this.theme.background;
    gl.clearColor(r, g, b, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);

    const origin = (worldX: number, worldY = 0): [number, number] => [
      (worldX - camera.x) * camera.scale,
      (worldY - camera.y) * camera.scale,
    ];

    // Quads: background, then each column.
    const q = this.quadProgram;
    gl.useProgram(q.program);
    gl.uniform1f(q.uniforms.u_scale, camera.scale);
    gl.uniform2f(q.uniforms.u_viewport, camera.width, camera.height);
    gl.uniform4fv(q.uniforms.u_palette, palette);
    gl.uniform1ui(q.uniforms.u_voice, 0);
    this.drawBatch(background, origin(0), q);
    gl.uniform1ui(q.uniforms.u_voice, writing?.voice ?? 0);
    for (const [index, x, y] of columns) {
      const buffers = this.columns.get(index);
      if (!buffers) continue;
      const [first, end] = range(buffers.quadBands, buffers.quadCount);
      if (end <= first) continue;
      gl.uniform2f(q.uniforms.u_origin, ...origin(x, y));
      gl.uniform2i(q.uniforms.u_written, ...written(buffers.quadBands, first, end));
      gl.bindVertexArray(buffers.quadVao);
      this.pointQuads(buffers.quadBuffer, first);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, end - first);
    }

    // Glyphs.
    if (this.atlas) {
      const p = this.glyphProgram;
      gl.useProgram(p.program);
      gl.uniform1f(p.uniforms.u_scale, camera.scale);
      gl.uniform2f(p.uniforms.u_viewport, camera.width, camera.height);
      gl.uniform2f(p.uniforms.u_atlasSize, this.atlas.width, this.atlas.height);
      gl.uniform1f(p.uniforms.u_range, this.atlas.range);
      gl.uniform4fv(p.uniforms.u_palette, palette);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.atlasTexture);
      gl.uniform1i(p.uniforms.u_atlas, 0);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, this.tableTexture);
      gl.uniform1i(p.uniforms.u_table, 1);
      gl.uniform1ui(p.uniforms.u_voice, writing?.voice ?? 0);
      gl.uniform1i(p.uniforms.u_others, 0);
      for (const [index, x, y] of columns) {
        const buffers = this.columns.get(index);
        if (!buffers) continue;
        const [first, end] = range(buffers.glyphBands, buffers.glyphCount);
        if (end <= first) continue;
        gl.uniform2f(p.uniforms.u_origin, ...origin(x, y));
        gl.bindVertexArray(buffers.glyphVao);
        this.pointGlyphs(buffers.glyphBuffer, first);
        const [from, to] = written(buffers.glyphBands, first, end);
        gl.uniform2i(p.uniforms.u_written, from, to);
        if (to > from) {
          // The other voices first: where two notes share a place, the one being written shows.
          gl.uniform1i(p.uniforms.u_others, 1);
          gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, to);
          gl.uniform1i(p.uniforms.u_others, 0);
        }
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, end - first);
      }
    }

    // The overlay on top.
    gl.useProgram(q.program);
    gl.uniform1ui(q.uniforms.u_voice, 0);
    this.drawBatch(overlay, origin(0), q);
    if (this.atlas && overlayGlyphs && overlayGlyphs.count > 0) {
      // The glyph program's uniforms and textures are still set from the columns.
      const p = this.glyphProgram;
      gl.useProgram(p.program);
      gl.uniform1ui(p.uniforms.u_voice, 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.overlay.glyphBuffer);
      gl.bufferData(gl.ARRAY_BUFFER, overlayGlyphs.bytes(), gl.DYNAMIC_DRAW);
      gl.uniform2f(p.uniforms.u_origin, ...origin(0));
      gl.bindVertexArray(this.overlay.glyphVao);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, overlayGlyphs.count);
    }
    gl.bindVertexArray(null);
  }

  private drawBatch(batch: QuadBatch, origin: [number, number], q: Program<QuadUniform>): void {
    if (batch.count === 0) return;
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.overlay.quadBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, batch.bytes(), gl.DYNAMIC_DRAW);
    gl.uniform2f(q.uniforms.u_origin, ...origin);
    gl.bindVertexArray(this.overlay.quadVao);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, batch.count);
  }
}
