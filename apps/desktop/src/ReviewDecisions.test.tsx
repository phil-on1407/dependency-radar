import { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ReviewDecisionPanel, type LocalReviewDecisionItem } from "./views/ReviewDecisionPanel.js";

describe("ReviewDecisionPanel (Step 24)", () => {
  it("shows exact effective scope before save, supports save/renew/revoke, and keeps technical status separate", () => {
    function Harness() {
      const [items, setItems] = useState<LocalReviewDecisionItem[]>([]);
      return (
        <ReviewDecisionPanel
          workspace="apps/web"
          canonicalPackage="lodash"
          packageVersion="4.17.20"
          advisoryId="GHSA-35jh-r3h4-6jhm"
          decisions={items}
          onSave={(d) =>
            setItems((prev) => [
              ...prev,
              { ...d, decisionId: `dec_${prev.length + 1}`, revokedAt: null },
            ])
          }
          onRevoke={(id) =>
            setItems((prev) =>
              prev.map((d) =>
                d.decisionId === id ? { ...d, revokedAt: "2026-12-20T00:00:00Z" } : d,
              ),
            )
          }
          onRenew={(id, exp) =>
            setItems((prev) =>
              prev.map((d) => (d.decisionId === id ? { ...d, expiresAt: exp, revokedAt: null } : d)),
            )
          }
        />
      );
    }

    render(<Harness />);
    expect(screen.getByText(/Effective scope before save/)).toBeInTheDocument();
    expect(screen.getByText(/never marks a CVE resolved/i)).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("Decision owner"), { target: { value: "phil" } });
    fireEvent.change(screen.getByLabelText("Decision rationale"), {
      target: { value: "Not reachable in CI helper" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save local decision" }));

    expect(screen.getByText(/Saved decisions \(1\)/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Revoke" }));
    expect(screen.getByText("Revoked")).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Expiry date"), {target:{value:"2099-06-30"}});
    fireEvent.click(screen.getByRole("button", { name: "Renew" }));
    expect(screen.getByText(/expires 2099-06-30/)).toBeInTheDocument();
  });
});
