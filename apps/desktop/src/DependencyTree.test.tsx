import { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  DependencyTree,
  isSafeRelativeLocator,
  type DependencyTreeNode,
} from "@philon-radar/ui";

function makeSyntheticNodes(): DependencyTreeNode[] {
  const nodes: DependencyTreeNode[] = [
    {
      pathId: "path:.:root@1.0.0",
      occurrenceId: "occ_root",
      parentPathId: null,
      workspace: ".",
      packageName: "monorepo-root",
      canonicalName: "monorepo-root",
      version: "1.0.0",
      alias: null,
      depth: 0,
      directOrTransitive: "root",
      scope: "Runtime",
      status: "none",
      advisoryIds: [],
      childCount: 1502,
      sourceLocator: null,
      sourceLineSpan: null,
      isCycle: false,
      isShared: false,
      isOptional: false,
    },
    {
      pathId: "path:.:root@1.0.0>alpha@1.0.0",
      occurrenceId: "occ_a",
      parentPathId: "path:.:root@1.0.0",
      workspace: ".",
      packageName: "@very-long-scope/service-alpha-connector-module",
      canonicalName: "@very-long-scope/service-alpha-connector-module",
      version: "1.0.0",
      alias: null,
      depth: 1,
      directOrTransitive: "direct",
      scope: "Runtime",
      status: "none",
      advisoryIds: [],
      childCount: 1,
      sourceLocator: "package-lock.json",
      sourceLineSpan: [10, 14],
      isCycle: false,
      isShared: false,
      isOptional: false,
    },
    {
      pathId: "path:.:root@1.0.0>alpha@1.0.0>lodash@4.17.21",
      occurrenceId: "occ_l_new",
      parentPathId: "path:.:root@1.0.0>alpha@1.0.0",
      workspace: ".",
      packageName: "lodash-safe-alias",
      canonicalName: "lodash",
      version: "4.17.21",
      alias: "lodash-safe-alias",
      depth: 2,
      directOrTransitive: "transitive",
      scope: "Runtime",
      status: "patched",
      advisoryIds: [],
      childCount: 0,
      sourceLocator: "package-lock.json",
      sourceLineSpan: [20, 26],
      isCycle: false,
      isShared: true,
      isOptional: false,
    },
    {
      pathId: "path:.:root@1.0.0>beta@2.0.0",
      occurrenceId: "occ_b",
      parentPathId: "path:.:root@1.0.0",
      workspace: ".",
      packageName: "report-builder",
      canonicalName: "report-builder",
      version: "2.0.0",
      alias: null,
      depth: 1,
      directOrTransitive: "direct",
      scope: "Dev / CI",
      status: "none",
      advisoryIds: [],
      childCount: 1,
      sourceLocator: "../unsafe/path.json",
      sourceLineSpan: [1, 1],
      isCycle: false,
      isShared: false,
      isOptional: false,
    },
    {
      pathId: "path:.:root@1.0.0>beta@2.0.0>lodash@4.17.20",
      occurrenceId: "occ_l_old",
      parentPathId: "path:.:root@1.0.0>beta@2.0.0",
      workspace: ".",
      packageName: "lodash",
      canonicalName: "lodash",
      version: "4.17.20",
      alias: null,
      depth: 2,
      directOrTransitive: "transitive",
      scope: "Dev / CI",
      status: "affected",
      advisoryIds: ["GHSA-35jh-r3h4-6jhm", "CVE-2021-23337"],
      childCount: 0,
      sourceLocator: "package-lock.json",
      sourceLineSpan: [44, 52],
      isCycle: true,
      isShared: false,
      isOptional: false,
    },
  ];

  for (let i = 0; i < 1500; i++) {
    nodes.push({
      pathId: `path:.:root@1.0.0>syn-${i}@1.0.0`,
      occurrenceId: `occ_syn_${i}`,
      parentPathId: "path:.:root@1.0.0",
      workspace: ".",
      packageName: `@org/synthetic-package-${i}`,
      canonicalName: `@org/synthetic-package-${i}`,
      version: "1.0.0",
      alias: null,
      depth: 1,
      directOrTransitive: "direct",
      scope: "Runtime",
      status: "none",
      advisoryIds: [],
      childCount: 0,
      sourceLocator: "package-lock.json",
      sourceLineSpan: [100 + i, 102 + i],
      isCycle: false,
      isShared: false,
      isOptional: false,
    });
  }
  return nodes;
}

describe("DependencyTree explorer (Step 19)", () => {
  it("validates relative file locators strictly", () => {
    expect(isSafeRelativeLocator("package-lock.json")).toBe(true);
    expect(isSafeRelativeLocator("apps/web/package-lock.json")).toBe(true);
    expect(isSafeRelativeLocator("../outside.json")).toBe(false);
    expect(isSafeRelativeLocator("/etc/passwd")).toBe(false);
    expect(isSafeRelativeLocator("C:\\Windows\\system32")).toBe(false);
  });

  it("virtualizes 1,500+ nodes, reveals ancestors on search, restores expansion on clear, and navigates via keyboard", () => {
    const nodes = makeSyntheticNodes();
    const onOpenInspector = vi.fn();
    const onOpenSourceLocation = vi.fn();

    function Harness() {
      const [query, setQuery] = useState("");
      const [selected, setSelected] = useState<string | null>("path:.:root@1.0.0");
      return (
        <DependencyTree
          nodes={nodes}
          totalCount={nodes.length + 100}
          truncated
          lowerBoundNote="Showing first 1505 of at least 1605 path nodes (bounded view)."
          workspaceLabel="."
          selectedPathId={selected}
          searchQuery={query}
          onSearchChange={setQuery}
          onSelectNode={(n) => setSelected(n.pathId)}
          onOpenInspector={onOpenInspector}
          onOpenSourceLocation={onOpenSourceLocation}
          viewportHeight={440}
        />
      );
    }

    render(<Harness />);

    // Bounded banner is visible.
    expect(screen.getByText("Bounded dependency view")).toBeInTheDocument();
    // Virtualization keeps DOM row count far below 1,500.
    const initialItems = screen.getAllByRole("treeitem");
    expect(initialItems.length).toBeLessThan(35);

    // Search by advisory ID reveals deep affected node & its ancestor report-builder.
    const search = screen.getByLabelText("Search package, version, alias or advisory");
    fireEvent.change(search, { target: { value: "CVE-2021-23337" } });
    expect(screen.getByText("report-builder")).toBeInTheDocument();
    expect(screen.getByText("lodash")).toBeInTheDocument();
    expect(screen.getByText("Cycle")).toBeInTheDocument();

    // Enter opens inspector for the selected node; validated locator button works.
    const lodashItem = screen.getByRole("treeitem", { name: /lodash/i });
    fireEvent.keyDown(lodashItem, { key: "Enter" });
    expect(onOpenInspector).toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "package-lock.json:44" }));
    expect(onOpenSourceLocation).toHaveBeenCalledWith("package-lock.json", 44);

    // Escape clears search and restores prior collapsed expansion state.
    fireEvent.keyDown(lodashItem, { key: "Escape" });
    expect(search).toHaveValue("");
    expect(screen.queryByRole("treeitem", { name: /lodash/i })).toBeNull();
  });
});
