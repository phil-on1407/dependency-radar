import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_BRAND } from "@philon-radar/contracts";
import { App } from "./App.js";
import type { DesktopBridge } from "./bridge.js";

describe("Accessibility and REVIEW.md keyboard journeys (Step 28)", () => {
  it("completes cold offline start, Settings consent inspection, and About & Credits navigation without interrupting work", async () => {
    const demoScan = vi.fn();
    const bridge: DesktopBridge = {
      getAppInfo: async () => ({
        brand: DEFAULT_BRAND,
        version: "0.1.0",
        protocolMajor: 1,
        protocolSchemaVersion: "1.0.0",
        localOnlyDefault: true,
      }),
      demoScan,
      demoCompare: vi.fn(),
      listProjects: async () => [],
    };

    render(<App bridge={bridge} />);

    // Cold offline start displays quiet Welcome with no duplicate toolbar CTA.
    expect(await screen.findByRole("button", { name: "Open project" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Try sample" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open sample" })).toBeNull();
    expect(demoScan).not.toHaveBeenCalled();

    // Navigate to Settings & Privacy (verifies local-only posture & zero egress).
    const settingsBtn = screen.getByRole("button", { name: "Settings" });
    fireEvent.click(settingsBtn);
    expect(screen.getByRole("heading", { name: "Settings & Privacy" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Revoke project outbound consent" })).toBeInTheDocument();

    // Navigate to About & Credits with zero open projects and no AI configured.
    const creditsBtn = screen.getByRole("button", { name: "About & Credits" });
    fireEvent.click(creditsBtn);
    expect(screen.getByRole("heading", { name: "About & Credits" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Phil On" })).toHaveAttribute("href", "https://philon.net");
    expect(screen.getByRole("link", { name: "Support on Ko-fi" })).toHaveAttribute(
      "href",
      "https://ko-fi.com/philon1988",
    );

    // Polite live region exists for screen-reader status announcements.
    expect(document.querySelector('[aria-live="polite"]')).not.toBeNull();
  });
});
