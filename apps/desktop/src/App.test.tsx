import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { DEFAULT_BRAND, type AppInfo } from "@philon-radar/contracts";
import { App } from "./App.js";
import type { DesktopBridge } from "./bridge.js";

describe("App version bridge", () => {
  it("renders the version returned by the Rust command bridge and exposes Credits", async () => {
    const info: AppInfo = {
      brand: DEFAULT_BRAND,
      version: "0.1.0",
      protocolMajor: 1,
      protocolSchemaVersion: "1.0.0",
      localOnlyDefault: true,
    };
    const bridge: DesktopBridge = {
      async getAppInfo() {
        return info;
      },
    };
    render(<App bridge={bridge} />);
    expect(await screen.findByTestId("app-version")).toHaveTextContent("0.1.0");
    fireEvent.click(screen.getByRole("button", { name: "About & Credits", hidden: false }));
    expect(screen.getByText("Phil On")).toHaveAttribute("href", "https://philon.net");
    expect(screen.getByText("Support on Ko-fi")).toHaveAttribute(
      "href",
      "https://ko-fi.com/philon1988",
    );
  });

  it("shows an honest alert when the native bridge is unavailable", async () => {
    const bridge: DesktopBridge = {
      async getAppInfo() {
        throw new Error("Native Tauri bridge is unavailable.");
      },
    };
    render(<App bridge={bridge} />);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Native Tauri bridge is unavailable.",
    );
  });
});
