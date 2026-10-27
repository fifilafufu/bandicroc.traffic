// A lean deck.gl layer for the road surfaces built in Rust. It uploads the prepared triangles
// once and draws them with a tiny shader, instead of letting a generic layer expand every vertex
// into many attributes (which would cost ~100 MB for a city on a school laptop).
//
// Every vertex can be pushed outward by a number of pixels:
// - the kerb pass draws the whole level pushed out (along "outward") by the kerb width in the
//   kerb colour, and the surface pass draws on top (both from the same GPU buffers), so only the
//   outer outline of each level stays visible;
// - at city scale every vertex is also pushed out (along "lineOutward") by its class's line width,
//   which turns the real-size roads into the simple line style; it fades to zero as you zoom in.
// Colour: at city scale the class colour, zoomed in one asphalt colour for every road
// (`classMix` blends between them).
//
// Bridges and flyovers (levels above ground) first cast a soft drop shadow on whatever is below:
// the level grown and shifted towards the lower right in a few translucent passes. Each pass
// writes the depth buffer at its own depth and draws only where that pass has not drawn yet, so
// overlapping road pieces never darken the shadow twice. Every vertex has a "lift" (0…1): where a
// bridge leaves a lower road it is 0, so the shadow sits hidden under the road and the outline is
// the normal kerb; over the next metres both grow to the full bridge look, and the road flows
// onto the bridge without a seam.

import { COORDINATE_SYSTEM, Layer, picking, project32, type DefaultProps, type LayerProps, type UpdateParameters } from "@deck.gl/core";
import { Buffer, type Parameters as GpuParameters } from "@luma.gl/core";
import { Model } from "@luma.gl/engine";
import type { ShaderModule } from "@luma.gl/shadertools";
import type { MeshLevel } from "../network/roadMesh";
import { OUTWARD_SCALE } from "../network/roadMesh";

type Rgba = [number, number, number, number];

const uniformBlock = /* glsl */ `\
layout(std140) uniform roadMeshUniforms {
  float growPx;
  float lineScale;
  float kerb;
  float classMix;
  vec4 kerbColor;
  vec4 asphalt;
  vec2 shiftPx;
  float depth;
  float liftGrowPx;
  vec4 liftColor;
} roadMesh;
`;

type RoadMeshProps = {
  growPx: number;
  lineScale: number;
  kerb: number;
  classMix: number;
  kerbColor: Rgba;
  asphalt: Rgba;
  shiftPx: [number, number];
  depth: number;
  liftGrowPx: number;
  liftColor: Rgba;
};

const roadMeshUniforms = {
  name: "roadMesh",
  vs: uniformBlock,
  fs: uniformBlock,
  uniformTypes: {
    growPx: "f32",
    lineScale: "f32",
    kerb: "f32",
    classMix: "f32",
    kerbColor: "vec4<f32>",
    asphalt: "vec4<f32>",
    shiftPx: "vec2<f32>",
    depth: "f32",
    liftGrowPx: "f32",
    liftColor: "vec4<f32>",
  },
} as const satisfies ShaderModule<RoadMeshProps>;

const vs = /* glsl */ `\
#version 300 es
#define SHADER_NAME road-mesh-layer-vertex-shader
in vec2 positions;
in vec2 outward;
in vec2 lineOutward;
in vec4 styles;
in float edges;
in float lift;
out vec4 vColor;
void main(void) {
  // Outward vectors arrive as normalised i16; alpha of styles is the line half width in 1/16 px.
  float scale = ${(32767 / OUTWARD_SCALE).toFixed(6)};
  float linePx = styles.a * 255.0 / 16.0 * roadMesh.lineScale;
  // Kerb and shadow passes grow from growPx (on the ground) to liftGrowPx (on the bridge).
  float growPx = mix(roadMesh.growPx, roadMesh.liftGrowPx, lift);
  // Outward vectors are lengthened at sharp corners so a thin kerb meets itself; growing a wide
  // shadow by that much would make spikes, so beyond a few pixels the lengthening is capped.
  vec2 grow = outward * scale;
  float growLen = length(grow);
  if (growPx > 6.0 && growLen > 1.4) grow *= 1.4 / growLen;
  vec2 offsetPx = lineOutward * scale * linePx + grow * growPx + roadMesh.shiftPx * lift;
  geometry.worldPosition = vec3(positions, 0.0);
  geometry.pickingColor = picking_getPickingColorFromIndex(edges);
  vec3 offset = vec3(project_pixel_size(offsetPx), 0.0);
  gl_Position = project_position_to_clipspace(vec3(positions, 0.0), vec3(0.0), offset, geometry.position);
  DECKGL_FILTER_GL_POSITION(gl_Position, geometry);
  // Shadow passes: a fixed depth per pass (see the layer comment); 0 = leave it.
  if (roadMesh.depth > 0.0) gl_Position.z = roadMesh.depth * gl_Position.w;
  vec4 surface = mix(roadMesh.asphalt, vec4(styles.rgb, 1.0), roadMesh.classMix);
  vec4 kerbColor = mix(roadMesh.kerbColor, roadMesh.liftColor, lift);
  vec4 color = mix(surface, kerbColor, roadMesh.kerb);
  vColor = vec4(color.rgb, color.a * layer.opacity);
  DECKGL_FILTER_COLOR(vColor, geometry);
}
`;

const fs = /* glsl */ `\
#version 300 es
#define SHADER_NAME road-mesh-layer-fragment-shader
precision highp float;
in vec4 vColor;
out vec4 fragColor;
void main(void) {
  fragColor = vColor;
  DECKGL_FILTER_COLOR(fragColor, geometry);
}
`;

export type RoadMeshLayerProps = {
  /** One level of the mesh (positions are lon/lat offsets: see meshCoordinates). */
  mesh: MeshLevel;
  /** Per vertex: RGB class colour, alpha = city-scale half width in 1/16 px (see vertexStyle). */
  styles: Uint8Array;
  /** Per vertex: edge index for picking (−1 = none). */
  edges: Float32Array;
  /** Multiplier for the city-scale line width (0 = true size only). */
  lineScale: number;
  /** 1 = class colours (city scale), 0 = one asphalt colour (detailed view). */
  classMix: number;
  asphalt: Rgba;
  /** Kerb outline width in pixels (on the ground). */
  kerbPx: number;
  /** Outline width and colour where a bridge has fully risen (see the layer comment). */
  liftKerbPx: number;
  liftKerbColor: Rgba;
  /** Kerb colour; its alpha is the outline's opacity (0 = no outline). */
  kerbColor: Rgba;
  /** Drop shadow under this level (bridges), or null. */
  shadow: Shadow | null;
} & LayerProps;

export type Shadow = {
  /** Shadow colour; alpha = darkness in the middle (shared among the passes). */
  color: Rgba;
  /** Shift towards the lower right, in pixels. */
  offsetPx: [number, number];
  /** How far the softest pass reaches beyond the road, in pixels. */
  spreadPx: number;
  /** Depth of this level's first pass (0..1, smaller for higher levels; each pass a bit smaller). */
  depth: number;
};

/** The shadow is drawn in one pass per SHADOW_STEP_PX of spread (between the limits), so its
 *  soft edge never shows steps; the darkness is shared among the passes. */
export const SHADOW_STEP_PX = 1.5;
export const MIN_SHADOW_PASSES = 4;
export const MAX_SHADOW_PASSES = 10;
export function shadowPasses(spreadPx: number): number {
  return Math.min(MAX_SHADOW_PASSES, Math.max(MIN_SHADOW_PASSES, Math.ceil(spreadPx / SHADOW_STEP_PX)));
}

const defaultProps: DefaultProps<RoadMeshLayerProps> = {
  lineScale: 0,
  classMix: 0,
  asphalt: { type: "color", value: [150, 150, 150, 255] },
  kerbPx: 1,
  kerbColor: { type: "color", value: [0, 0, 0, 255] },
  liftKerbPx: 1,
  liftKerbColor: { type: "color", value: [0, 0, 0, 255] },
  shadow: null,
};

type State = {
  model: Model | null;
  buffers: Record<"positions" | "outward" | "lineOutward" | "styles" | "edges" | "lift" | "indices", Buffer> | null;
};

export class RoadMeshLayer extends Layer<RoadMeshLayerProps> {
  static override layerName = "RoadMeshLayer";
  static override defaultProps = defaultProps;
  declare state: State;

  override getShaders() {
    return super.getShaders({ vs, fs, modules: [project32, picking, roadMeshUniforms] });
  }

  override initializeState() {
    this.setState({ model: null, buffers: null });
  }

  override updateState(params: UpdateParameters<this>) {
    super.updateState(params);
    const { props, oldProps } = params;
    if (!this.state.model || props.mesh !== oldProps.mesh) {
      this.rebuild();
    } else {
      const buffers = this.state.buffers!;
      if (props.styles !== oldProps.styles) buffers.styles.write(props.styles);
      if (props.edges !== oldProps.edges) buffers.edges.write(props.edges);
    }
  }

  override finalizeState(context: Parameters<Layer["finalizeState"]>[0]) {
    super.finalizeState(context);
    this.destroyBuffers();
  }

  override draw({ parameters }: { parameters: GpuParameters }) {
    const model = this.state.model;
    if (!model) return;
    // deck.gl passes its own parameters (the picking pass encodes the layer in them); ours are
    // added on top, never instead, or clicking on roads stops working.
    const withDepth = (depth: GpuParameters) => model.setParameters({ ...parameters, ...depth });
    const { lineScale, classMix, kerbPx, liftKerbPx, shadow } = this.props;
    const norm = (c: Rgba) => c.map((v) => v / 255) as Rgba;
    const color = norm(this.props.kerbColor);
    const liftColor = norm(this.props.liftKerbColor);
    const asphalt = norm(this.props.asphalt);
    const common = { lineScale, classMix, kerbColor: color, liftColor, asphalt, shiftPx: [0, 0] as [number, number], depth: 0 };
    // Drop shadow: from the widest, faintest pass to the tightest; together they fade outwards.
    // Where the lift is 0 a pass is exactly the kerb outline, which the kerb pass then covers.
    if (shadow && shadow.color[3] > 0) {
      withDepth({ depthCompare: "less", depthWriteEnabled: true });
      const passes = shadowPasses(shadow.spreadPx);
      // shadow.color's alpha is the total darkness, shared among the passes.
      const shade = norm(shadow.color).map((c, i) => (i === 3 ? c / passes : c)) as Rgba;
      for (let k = 0; k < passes; k++) {
        const spread = (shadow.spreadPx * (passes - k)) / passes;
        model.shaderInputs.setProps({
          roadMesh: {
            ...common,
            growPx: kerbPx,
            liftGrowPx: liftKerbPx + spread,
            kerb: 1,
            kerbColor: shade,
            liftColor: shade,
            shiftPx: shadow.offsetPx,
            depth: shadow.depth - k * 0.0005,
          },
        });
        model.draw(this.context.renderPass);
      }
    }
    withDepth({ depthCompare: "always", depthWriteEnabled: false });
    // Kerb pass (pushed outward, kerb colour), then the surfaces on top, from the same buffers.
    if (color[3] > 0) {
      model.shaderInputs.setProps({ roadMesh: { ...common, growPx: kerbPx, liftGrowPx: liftKerbPx, kerb: 1 } });
      model.draw(this.context.renderPass);
    }
    model.shaderInputs.setProps({ roadMesh: { ...common, growPx: 0, liftGrowPx: 0, kerb: 0 } });
    model.draw(this.context.renderPass);
  }

  private rebuild() {
    this.state.model?.destroy();
    this.destroyBuffers();
    const { device } = this.context;
    const { mesh, styles, edges } = this.props;
    const buffers = {
      positions: device.createBuffer({ data: mesh.positions }),
      outward: device.createBuffer({ data: mesh.outward }),
      lineOutward: device.createBuffer({ data: mesh.lineOutward }),
      styles: device.createBuffer({ data: styles }),
      edges: device.createBuffer({ data: edges }),
      // One float per vertex: single-byte vertex formats are not portable.
      lift: device.createBuffer({ data: Float32Array.from(mesh.lift, (v) => v / 255) }),
      indices: device.createBuffer({ usage: Buffer.INDEX, data: mesh.indices, indexType: "uint32" }),
    };
    const model = new Model(device, {
      ...this.getShaders(),
      id: this.props.id,
      topology: "triangle-list",
      bufferLayout: [
        { name: "positions", format: "float32x2" },
        { name: "outward", format: "snorm16x2" },
        { name: "lineOutward", format: "snorm16x2" },
        { name: "styles", format: "unorm8x4" },
        { name: "edges", format: "float32" },
        { name: "lift", format: "float32" },
      ],
      attributes: {
        positions: buffers.positions,
        outward: buffers.outward,
        lineOutward: buffers.lineOutward,
        styles: buffers.styles,
        edges: buffers.edges,
        lift: buffers.lift,
      },
      indexBuffer: buffers.indices,
      vertexCount: mesh.indices.length,
    });
    this.setState({ model, buffers });
  }

  private destroyBuffers() {
    const buffers = this.state.buffers;
    if (buffers) for (const b of Object.values(buffers)) b.destroy();
    this.state.buffers = null;
  }
}

/** Common props: positions are lon/lat offsets in degrees from the mesh origin. */
export function meshCoordinates(origin: [number, number]) {
  return { coordinateSystem: COORDINATE_SYSTEM.LNGLAT_OFFSETS, coordinateOrigin: [origin[0], origin[1], 0] as [number, number, number] };
}
