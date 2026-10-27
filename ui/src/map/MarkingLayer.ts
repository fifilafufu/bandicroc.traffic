// Road markings built in Rust (lane, centre and edge lines) as thin strips at their real width.
// Each vertex has a side vector, so the strip can be widened by a few pixels to stay at least
// one pixel wide when zoomed out; the colour is white or yellow per vertex (from the profile).

import { Layer, project32, type DefaultProps, type LayerProps, type UpdateParameters } from "@deck.gl/core";
import { Buffer, type Parameters as GpuParameters } from "@luma.gl/core";
import { Model } from "@luma.gl/engine";
import type { ShaderModule } from "@luma.gl/shadertools";
import type { Markings } from "../network/roadMesh";
import { OUTWARD_SCALE } from "../network/roadMesh";

type Rgba = [number, number, number, number];

const uniformBlock = /* glsl */ `\
layout(std140) uniform markingUniforms {
  float growPx;
  vec4 white;
  vec4 yellow;
  vec4 arrow;
} marking;
`;

type MarkingProps = { growPx: number; white: Rgba; yellow: Rgba; arrow: Rgba };

const markingUniforms = {
  name: "marking",
  vs: uniformBlock,
  fs: uniformBlock,
  uniformTypes: { growPx: "f32", white: "vec4<f32>", yellow: "vec4<f32>", arrow: "vec4<f32>" },
} as const satisfies ShaderModule<MarkingProps>;

const vs = /* glsl */ `\
#version 300 es
#define SHADER_NAME marking-layer-vertex-shader
in vec2 positions;
in vec2 side;
in float colors;
out vec4 vColor;
void main(void) {
  float scale = ${(32767 / OUTWARD_SCALE).toFixed(6)};
  vec2 offsetPx = side * scale * marking.growPx;
  geometry.worldPosition = vec3(positions, 0.0);
  vec3 offset = vec3(project_pixel_size(offsetPx), 0.0);
  gl_Position = project_position_to_clipspace(vec3(positions, 0.0), vec3(0.0), offset, geometry.position);
  DECKGL_FILTER_GL_POSITION(gl_Position, geometry);
  // 0 white, 1 yellow, 2 flow arrow (a faint map aid, not a road marking).
  vec4 color = colors > 1.5 ? marking.arrow : colors > 0.5 ? marking.yellow : marking.white;
  vColor = vec4(color.rgb, color.a * layer.opacity);
  DECKGL_FILTER_COLOR(vColor, geometry);
}
`;

const fs = /* glsl */ `\
#version 300 es
#define SHADER_NAME marking-layer-fragment-shader
precision highp float;
in vec4 vColor;
out vec4 fragColor;
void main(void) {
  fragColor = vColor;
  DECKGL_FILTER_COLOR(fragColor, geometry);
}
`;

export type MarkingLayerProps = {
  markings: Markings;
  /** Extra pixels on each side of every line (so thin lines stay visible). */
  growPx: number;
  white: Rgba;
  yellow: Rgba;
  /** Flow arrows: colour with low alpha, so they show the direction without being loud. */
  arrow: Rgba;
} & LayerProps;

const defaultProps: DefaultProps<MarkingLayerProps> = {
  growPx: 0,
  white: { type: "color", value: [255, 255, 255, 255] },
  yellow: { type: "color", value: [240, 200, 60, 255] },
  arrow: { type: "color", value: [255, 255, 255, 64] },
};

type State = {
  model: Model | null;
  buffers: Record<"positions" | "side" | "colors" | "indices", Buffer> | null;
};

export class MarkingLayer extends Layer<MarkingLayerProps> {
  static override layerName = "MarkingLayer";
  static override defaultProps = defaultProps;
  declare state: State;

  override getShaders() {
    return super.getShaders({ vs, fs, modules: [project32, markingUniforms] });
  }

  override initializeState() {
    this.setState({ model: null, buffers: null });
  }

  override updateState(params: UpdateParameters<this>) {
    super.updateState(params);
    if (!this.state.model || params.props.markings !== params.oldProps.markings) this.rebuild();
  }

  override finalizeState(context: Parameters<Layer["finalizeState"]>[0]) {
    super.finalizeState(context);
    this.destroyBuffers();
  }

  override draw({ parameters }: { parameters: GpuParameters }) {
    const model = this.state.model;
    if (!model || this.props.markings.indices.length === 0) return;
    const norm = (c: Rgba) => c.map((v) => v / 255) as Rgba;
    model.shaderInputs.setProps({
      marking: {
        growPx: this.props.growPx,
        white: norm(this.props.white),
        yellow: norm(this.props.yellow),
        arrow: norm(this.props.arrow),
      },
    });
    // Added to deck.gl's own parameters, never instead of them (see RoadMeshLayer).
    model.setParameters({ ...parameters, depthCompare: "always", depthWriteEnabled: false });
    model.draw(this.context.renderPass);
  }

  private rebuild() {
    this.state.model?.destroy();
    this.destroyBuffers();
    const { device } = this.context;
    const m = this.props.markings;
    if (m.vertexCount === 0) {
      this.setState({ model: null, buffers: null });
      return;
    }
    const buffers = {
      positions: device.createBuffer({ data: m.positions }),
      side: device.createBuffer({ data: m.side }),
      // One float per vertex (0 white, 1 yellow): single-byte vertex formats are not portable.
      colors: device.createBuffer({ data: Float32Array.from(m.colors) }),
      indices: device.createBuffer({ usage: Buffer.INDEX, data: m.indices, indexType: "uint32" }),
    };
    const model = new Model(device, {
      ...this.getShaders(),
      id: this.props.id,
      topology: "triangle-list",
      bufferLayout: [
        { name: "positions", format: "float32x2" },
        { name: "side", format: "snorm16x2" },
        { name: "colors", format: "float32" },
      ],
      attributes: { positions: buffers.positions, side: buffers.side, colors: buffers.colors },
      indexBuffer: buffers.indices,
      vertexCount: m.indices.length,
    });
    this.setState({ model, buffers });
  }

  private destroyBuffers() {
    const buffers = this.state.buffers;
    if (buffers) for (const b of Object.values(buffers)) b.destroy();
    this.state.buffers = null;
  }
}
