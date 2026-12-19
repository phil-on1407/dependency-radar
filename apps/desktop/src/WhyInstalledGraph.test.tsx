import { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WhyInstalledGraph, type WhyInstalledGraphData } from "@philon-radar/ui";

const sampleGraph: WhyInstalledGraphData = {
  targetOccurrenceId: "occ_lodash",
  nodes: [
    { id: "occ_root", label: "app@1.0.0", rank: 0, isTarget: false, isRoot: true, isDirectParent: false, isShared: false, isOptional: false, isUnknownOrigin: false },
    { id: "occ_a", label: "order-api@1.0.0", rank: 1, isTarget: false, isRoot: false, isDirectParent: true, isShared: false, isOptional: false, isUnknownOrigin: false },
    { id: "occ_b", label: "report-builder@1.0.0", rank: 1, isTarget: false, isRoot: false, isDirectParent: true, isShared: false, isOptional: true, isUnknownOrigin: false },
    { id: "occ_lodash", label: "lodash@4.17.20", rank: 2, isTarget: true, isRoot: false, isDirectParent: false, isShared: true, isOptional: false, isUnknownOrigin: false },
  ],
  edges: [
    { from: "occ_root", to: "occ_a", kind: "normal", requestedRange: "^1.0.0" },
    { from: "occ_root", to: "occ_b", kind: "optional", requestedRange: "^1.0.0" },
    { from: "occ_a", to: "occ_lodash", kind: "shared", requestedRange: "^4.17.20" },
    { from: "occ_b", to: "occ_lodash", kind: "shared", requestedRange: "^4.17.20" },
  ],
  paths: [
    {
      pathId: "path:.:app@1.0.0>order-api@1.0.0>lodash@4.17.20",
      occurrenceIds: ["occ_root", "occ_a", "occ_lodash"],
      labels: ["app@1.0.0", "order-api@1.0.0", "lodash@4.17.20"],
      directParent: "order-api",
      length: 2,
      isShortest: true,
      hasCycle: false,
      hasOptional: false,
      unknownOrigin: false,
    },
    {
      pathId: "path:.:app@1.0.0>report-builder@1.0.0>lodash@4.17.20",
      occurrenceIds: ["occ_root", "occ_b", "occ_lodash"],
      labels: ["app@1.0.0", "report-builder@1.0.0", "lodash@4.17.20"],
      directParent: "report-builder",
      length: 2,
      isShortest: true,
      hasCycle: true,
      hasOptional: true,
      unknownOrigin: false,
    },
  ],
  nearestDirectParents: ["order-api", "report-builder"],
  totalPathsFound: 4,
  returnedPaths: 2,
  omittedPaths: 2,
  truncatedNodes: 0,
  notice: "Showing 2 of 4 path(s) (2 omitted, 0 node(s) bounded).",
};

describe("WhyInstalledGraph (Step 20)", () => {
  it("synchronizes keyboard path list, supports zoom/fit/reset, shows explicit omissions, and returns to tree", () => {
    const onExpandMore = vi.fn();
    const onReturn = vi.fn();

    function Harness() {
      const [selected, setSelected] = useState<string | null>(sampleGraph.paths[0]?.pathId ?? null);
      return (
        <WhyInstalledGraph
          graph={sampleGraph}
          selectedPathId={selected}
          onSelectPath={(p) => setSelected(p.pathId)}
          onExpandMorePaths={onExpandMore}
          onReturnToTree={onReturn}
        />
      );
    }

    render(<Harness />);

    expect(screen.getByText("Bounded graph view")).toBeInTheDocument();
    expect(screen.getByText("Paths (2 of 4)")).toBeInTheDocument();
    expect(screen.getByText("Cycle")).toBeInTheDocument();
    expect(screen.getAllByText("Optional").length).toBeGreaterThanOrEqual(2);

    // Zoom controls update percentage cleanly.
    fireEvent.click(screen.getByRole("button", { name: "Zoom in" }));
    expect(screen.getByText("115%")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Reset" }));
    expect(screen.getByText("100%")).toBeInTheDocument();

    // Keyboard ArrowDown switches selected path cleanly.
    const opts = screen.getAllByRole("option");
    expect(opts[0]).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(opts[0] as HTMLElement, { key: "ArrowDown" });
    expect(opts[1]).toHaveAttribute("aria-selected", "true");

    // Expand omitted paths & return to tree actions work.
    fireEvent.click(screen.getByRole("button", { name: /Show more paths/i }));
    expect(onExpandMore).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Return to tree" }));
    expect(onReturn).toHaveBeenCalledTimes(1);
  });
});
