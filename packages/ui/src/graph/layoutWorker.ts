import { computeLayeredLayout, type LayoutGraphEdge, type LayoutGraphNode } from "./layout.js";

interface LayoutRequest {
  requestId: number;
  nodes: LayoutGraphNode[];
  edges: LayoutGraphEdge[];
}

self.onmessage = (event: MessageEvent<LayoutRequest>) => {
  const { requestId, nodes, edges } = event.data;
  const layout = computeLayeredLayout(nodes, edges);
  self.postMessage({ requestId, layout });
};
