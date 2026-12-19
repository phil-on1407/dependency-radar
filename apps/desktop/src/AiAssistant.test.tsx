import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AiAssistantPanel, type AiActionKey, type GroundedAiDraft } from "./views/AiAssistantPanel.js";

describe("AiAssistantPanel grounded actions (Step 36)", () => {
  it("shows redacted preview before send, runs actions on demand, flags stale drafts, and clears cleanly", async () => {
    const run = vi.fn(async (action: AiActionKey): Promise<GroundedAiDraft> => ({
      action,
      summary: `Grounded result for ${action}`,
      evidenceIds: ["GHSA-35jh-r3h4-6jhm"],
      uncertainties: ["Reachability unknown"],
      suggestedChanges: ["Evaluate upgrade to 4.17.21"],
      regressionChecks: ["Run template tests"],
      sources: ["https://osv.dev/vulnerability/GHSA-35jh-r3h4-6jhm"],
      missingEvidenceNotes: ["Code reachability / usage evidence is unavailable"],
      evidenceFingerprint: "fp-v1",
    }));

    const { rerender } = render(
      <AiAssistantPanel
        currentFingerprint="fp-v1"
        previewDestination="https://api.openai.com/v1/responses"
        previewPayloadJson='{"publicPackage":"lodash","exactVersion":"4.17.20"}'
        onRunAction={run}
      />,
    );

    // Zero automatic requests on mount.
    expect(run).not.toHaveBeenCalled();

    // Preview payload before sending.
    fireEvent.click(screen.getByRole("button", { name: "Preview payload" }));
    expect(screen.getByText(/https:\/\/api\.openai\.com\/v1\/responses/)).toBeInTheDocument();

    // Send explicitly.
    fireEvent.change(screen.getByLabelText("AI action"), { target: { value: "draft_issue" } });
    fireEvent.click(screen.getByRole("button", { name: "Send request" }));
    await waitFor(() => expect(screen.getByText(/Grounded result for draft_issue/)).toBeInTheDocument());
    expect(run).toHaveBeenCalledWith("draft_issue");

    // Changing evidence fingerprint flags draft as stale.
    rerender(
      <AiAssistantPanel
        currentFingerprint="fp-v2"
        previewDestination="https://api.openai.com/v1/responses"
        previewPayloadJson='{"publicPackage":"lodash","exactVersion":"4.17.21"}'
        onRunAction={run}
      />,
    );
    expect(screen.getByText("Draft may be stale")).toBeInTheDocument();

    // Clear draft removes it completely.
    fireEvent.click(screen.getByRole("button", { name: "Clear draft" }));
    expect(screen.queryByText(/Grounded result for draft_issue/)).toBeNull();
  });
});

it("requires a new preview for the selected action and drops canceled output",async()=>{
  let finish!:(value:GroundedAiDraft)=>void;
  const run=vi.fn(()=>new Promise<GroundedAiDraft>(resolve=>{finish=resolve;}));
  const cancel=vi.fn();
  render(<AiAssistantPanel currentFingerprint="fp" previewDestination="local" previewPayloadJson="{}"
    onRunAction={run} onCancel={cancel} onSelectAction={vi.fn()}/>);
  const send=screen.getByRole("button",{name:"Send request"});
  expect(send).toBeDisabled();
  fireEvent.click(screen.getByText("Preview payload"));
  fireEvent.change(screen.getByLabelText("AI action"),{target:{value:"draft_issue"}});
  expect(send).toBeDisabled();
  fireEvent.click(screen.getByText("Preview payload"));
  fireEvent.click(send);fireEvent.click(screen.getByText("Cancel"));
  finish({summary:"stale output"} as GroundedAiDraft);
  await waitFor(()=>expect(cancel).toHaveBeenCalledOnce());
  expect(screen.queryByText(/stale output/)).toBeNull();
});
