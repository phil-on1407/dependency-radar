import { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import {
  FindingsTable,
  RiskInspector,
  filterSafeHttpsUrl,
  type FindingTableRow,
  type RiskInspectorDetail,
} from "@philon-radar/ui";

const rows: FindingTableRow[] = [
  {
    id: "f1",
    packageName: "lodash",
    version: "4.17.20",
    advisoryId: "GHSA-35jh-r3h4-6jhm",
    aliases: ["CVE-2021-23337"],
    workspace: ".",
    impact: "affected",
    severityLabel: "High",
    severityRank: 7.2,
    pathCount: 1,
    fixedVersion: "4.17.21",
    scope: "Dev / CI",
    kevListed: false,
    coverageComplete: true,
    directParents: ["report-builder"],
    summary: "Template injection summary.",
  },
  {
    id: "f2",
    packageName: "<script>alert('xss')</script>",
    version: "1.0.0",
    advisoryId: "RUSTSEC-2025-0001",
    aliases: [],
    workspace: "apps/api",
    impact: "unverified",
    severityLabel: "Unavailable",
    severityRank: -1,
    pathCount: 2,
    fixedVersion: null,
    scope: "Runtime",
    kevListed: true,
    coverageComplete: false,
    directParents: ["api-server"],
    summary: "<img src=x onerror=alert(1)> malicious advisory body",
  },
];

describe("FindingsTable and RiskInspector (Step 21)", () => {
  it("filters to remaining Dev / CI path in Case B, supports KEV and coverage filters, and clears cleanly", () => {
    function Harness() {
      const [selected, setSelected] = useState<string | null>("f1");
      return <FindingsTable rows={rows} selectedId={selected} onSelect={(r) => setSelected(r.id)} />;
    }

    const { container } = render(<Harness />);
    expect(screen.getByText(/report-builder/)).toBeInTheDocument();

    // Filter to KEV only -> isolates f2 and never injects HTML elements from malicious payload.
    fireEvent.click(screen.getByLabelText("KEV only"));
    expect(screen.queryByText("lodash@4.17.20")).toBeNull();
    expect(screen.getByText(/RUSTSEC-2025-0001/)).toBeInTheDocument();
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("img")).toBeNull();

    // Filter to complete + KEV -> empty state with Clear filters button restores all rows.
    fireEvent.change(screen.getByLabelText("Filter by coverage"), { target: { value: "complete" } });
    expect(screen.getByText("No matching findings")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    expect(screen.getByText("lodash@4.17.20")).toBeInTheDocument();
  });

  it("renders non-CVE RiskInspector inertly, filters unsafe URLs, and never implies compromise", () => {
    const detail: RiskInspectorDetail = {
      packageName: "<script>alert(1)</script>",
      version: "1.0.0",
      primaryId: "RUSTSEC-2025-0001",
      isNonCve: true,
      status: "unverified",
      severityLabel: "Unavailable",
      selectedPath: "api → api-server → pkg",
      installedVersionLabel: "Installed copy differs from lockfile",
      affectedRange: "Not specified",
      conditions: "<img src=x onerror=alert(2)> hostile text",
      affectedProcess: "Runtime dependency path",
      remainingUnknowns: ["Lookup timed out."],
      datedIntelligence: ["EPSS 0.12 (2026-12-01)"],
      nextReviewAction: "Retry the missing lookup before closing.",
      validatedReferences: [
        "https://rustsec.org/advisories/RUSTSEC-2025-0001",
        "javascript:alert(1)",
        "http://insecure.example.com",
      ],
      localOnlyEquivalentNote: "Generated locally by deterministic rules with zero AI or outbound calls.",
      severityVsUseNote:
        "Source severity rates theoretical impact only. Lockfile presence or version mismatch does NOT prove runtime reachability, active exploitation, or machine compromise.",
    };

    const { container } = render(<RiskInspector detail={detail} />);
    expect(screen.getByText("Non-CVE ID")).toBeInTheDocument();
    expect(screen.getByText(/does NOT prove runtime reachability/i)).toBeInTheDocument();
    expect(screen.getByText(/Installed copy differs from lockfile/)).toBeInTheDocument();
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("img")).toBeNull();
    expect(screen.getAllByRole("link")).toHaveLength(1);
    expect(filterSafeHttpsUrl("javascript:alert(1)")).toBeNull();
    expect(filterSafeHttpsUrl("https://user:pass@evil.example")).toBeNull();
    expect(filterSafeHttpsUrl("https://rustsec.org/advisories/RUSTSEC-2025-0001")).not.toBeNull();
  });
});

it("keeps review filters scoped to the workspace and preserves affected status",()=>{
  const example=rows[0];
  if(!example)throw new Error("Missing finding");
  render(<FindingsTable selectedId={null} onSelect={()=>{}} rows={[{...example,workspaces:["a","b"],
    reviews:[{workspace:"a",packageVersion:"4.17.20",state:"expired",status:"AcceptedRisk"}]}]}/>);
  const change=(label:string,value:string)=>fireEvent.change(screen.getByLabelText("Filter by "+label),{target:{value}});
  change("review","expired");
  expect(screen.getByRole("table")).toHaveTextContent("Affected");
  change("workspace","b");
  expect(screen.queryByRole("table")).toBeNull();
  change("workspace","a");
  change("review","AcceptedRisk");
  expect(screen.queryByRole("table")).toBeNull();
});
