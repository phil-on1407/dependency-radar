import { useState } from "react";
import { AlertTriangleIcon, CheckCircleIcon, PackageIcon } from "../icons/Icons.js";
import {
  Button,
  Callout,
  EmptyState,
  SearchInput,
  Skeleton,
  StatusBadge,
  VirtualRow,
} from "../components/Primitives.js";

/** Development-only component gallery showcasing tokens, states, and long-label handling. */
export function ComponentGallery() {
  const [selected, setSelected] = useState("row-2");
  const [query, setQuery] = useState("");

  const longPackageName =
    "@organization-with-a-very-long-scope/extraordinarily-long-internal-template-rendering-utility-package";

  return (
    <div style={{ maxWidth: "820px", display: "flex", flexDirection: "column", gap: "24px" }}>
      <header>
        <h1 style={{ margin: "0 0 4px", fontSize: "22px", lineHeight: "30px" }}>
          UI component gallery (development only)
        </h1>
        <p style={{ margin: 0, color: "var(--radar-subtle)", fontSize: "14px" }}>
          Semantic tokens, accessible controls, keyboard focus rings, and long-label stress cases.
        </p>
      </header>

      <section style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
        <h2 style={{ margin: 0, fontSize: "16px", lineHeight: "24px" }}>Buttons &amp; inputs</h2>
        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap", alignItems: "center" }}>
          <Button variant="primary">Primary action</Button>
          <Button variant="secondary">Secondary action</Button>
          <Button variant="ghost">Ghost action</Button>
          <Button variant="secondary" disabled>
            Disabled
          </Button>
        </div>
        <SearchInput
          aria-label="Filter packages"
          placeholder="Find a package, version or advisory"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </section>

      <section style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
        <h2 style={{ margin: 0, fontSize: "16px", lineHeight: "24px" }}>Status marks</h2>
        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
          <StatusBadge tone="critical">Affected</StatusBadge>
          <StatusBadge tone="warning" icon={<AlertTriangleIcon size={13} />}>
            Unverified
          </StatusBadge>
          <StatusBadge tone="success" icon={<CheckCircleIcon size={13} />}>
            Patched
          </StatusBadge>
          <StatusBadge tone="unknown">Not checked</StatusBadge>
          <StatusBadge tone="sample">Sample project</StatusBadge>
        </div>
      </section>

      <section style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
        <h2 style={{ margin: 0, fontSize: "16px", lineHeight: "24px" }}>Callouts</h2>
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={16} />}
          title="One version could not be checked"
          description="Both paths share one lookup key. The previous finding remains unverified."
        />
      </section>

      <section style={{ display: "flex", flexDirection: "column", gap: "8px" }}>
        <h2 style={{ margin: 0, fontSize: "16px", lineHeight: "24px" }}>
          Rows &amp; long-label stress test
        </h2>
        <div role="listbox" aria-label="Example dependency rows">
          <VirtualRow selected={selected === "row-1"} onClick={() => setSelected("row-1")}>
            <PackageIcon size={15} />
            <span className="radar-mono">order-api / lodash</span>
            <span className="radar-mono" style={{ marginLeft: "auto", color: "var(--radar-subtle)" }}>
              4.17.21
            </span>
            <StatusBadge tone="success">Patched</StatusBadge>
          </VirtualRow>
          <VirtualRow selected={selected === "row-2"} onClick={() => setSelected("row-2")}>
            <PackageIcon size={15} />
            <span className="radar-mono radar-wrap-anywhere">{longPackageName}</span>
            <span className="radar-mono" style={{ marginLeft: "auto", color: "var(--radar-subtle)" }}>
              4.17.20
            </span>
            <StatusBadge tone="critical">Affected</StatusBadge>
          </VirtualRow>
        </div>
      </section>

      <section style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
        <h2 style={{ margin: 0, fontSize: "16px", lineHeight: "24px" }}>Loading &amp; empty</h2>
        <Skeleton width="60%" />
        <Skeleton width="85%" />
        <EmptyState
          title="No matching results"
          description="No matches in the checked packages. View coverage to verify what was evaluated."
          action={<Button variant="secondary">View coverage</Button>}
        />
      </section>
    </div>
  );
}
