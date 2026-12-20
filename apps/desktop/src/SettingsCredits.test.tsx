import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_BRAND } from "@philon-radar/contracts";
import { CreditsView, isAllowedExternalUrl } from "./views/CreditsView.js";
import { SettingsView } from "./views/SettingsView.js";

describe("Settings and About & Credits (Step 27)", () => {
  it("opens exact creator and Ko-fi links only on explicit click and rejects non-https schemes", () => {
    const opener = vi.fn();
    render(
      <CreditsView
        info={{
          brand: DEFAULT_BRAND,
          version: "0.1.0",
          protocolMajor: 1,
          protocolSchemaVersion: "1.0.0",
          localOnlyDefault: true,
        }}
        onOpenExternalUrl={opener}
      />,
    );

    // Offline render sends zero external link requests automatically.
    expect(opener).not.toHaveBeenCalled();
    expect(screen.getByText(/Apache-2.0 · Protocol/)).toBeInTheDocument();
    expect(screen.queryByText(/Apache-2.0 provisional/)).toBeNull();

    fireEvent.click(screen.getByRole("link", { name: "Support on Ko-fi" }));
    expect(opener).toHaveBeenCalledWith("https://ko-fi.com/philon1988");

    fireEvent.click(screen.getByRole("button", { name: "Visit philon.net" }));
    expect(opener).toHaveBeenCalledWith("https://philon.net");

    expect(isAllowedExternalUrl("http://philon.net")).toBe(false);
    expect(isAllowedExternalUrl("javascript:alert(1)")).toBe(false);
    expect(isAllowedExternalUrl("file:///etc/passwd")).toBe(false);
    expect(isAllowedExternalUrl("https://philon.net/?utm_source=x")).toBe(false);
  });

  it("resets settings and clears cache independently of project history", () => {
    const onClearCache = vi.fn();
    const onResetSettings = vi.fn();
    const onThemeChange = vi.fn();
    const onRemove = vi.fn();

    render(
      <SettingsView
        theme="dark"
        onThemeChange={onThemeChange}
        activeProjectName="proj-alpha"
        onClearCache={onClearCache}
        onResetSettings={onResetSettings}
        onRemoveActiveProject={onRemove}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Clear advisory cache" }));
    expect(onClearCache).toHaveBeenCalledTimes(1);
    expect(screen.getByText(/snapshots were kept intact/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Reset settings" }));
    expect(onResetSettings).toHaveBeenCalledTimes(1);
    expect(onThemeChange).toHaveBeenCalledWith("system");

    fireEvent.click(screen.getByRole("button", { name: "Remove project" }));
    expect(onRemove).toHaveBeenCalledTimes(1);
  });

  it("clears masked AI key input after save and deletes keys per provider independently", async () => {
    const onSave = vi.fn();
    const onDelete = vi.fn();
    const onTest = vi.fn();

    render(
      <SettingsView
        theme="light"
        onThemeChange={vi.fn()}
        onSaveAiKey={onSave}
        onDeleteAiKey={onDelete}
        onTestAiConnection={onTest}
      />,
    );

    const keyInput = screen.getByLabelText(/API key/i) as HTMLInputElement;
    expect(keyInput.type).toBe("password");
    fireEvent.change(keyInput, { target: { value: "sk-CANARY-UI-123" } });
    fireEvent.click(screen.getByRole("button", { name: "Save AI profile" }));
    expect(onSave).toHaveBeenCalledWith("openai", "https://api.openai.com/v1", "", "sk-CANARY-UI-123");
    expect(keyInput.value).toBe("");

    fireEvent.click(screen.getByRole("button", { name: "Test connection" }));
    await screen.findByText("Connection verified.");
    expect(onTest).toHaveBeenCalledWith("openai", "https://api.openai.com/v1");

    fireEvent.click(screen.getByRole("button", { name: "Delete AI key" }));
    expect(onDelete).toHaveBeenCalledWith("openai");
  });
});

it("never reports a failed native permission change as successful", async () => {
  render(<SettingsView theme="light" onThemeChange={vi.fn()} onRevokeConsent={async()=>{throw new Error("denied");}} />);
  fireEvent.click(screen.getByRole("button",{name:"Revoke project outbound consent"}));
  expect(await screen.findByText(/Action failed/)).toBeTruthy();
  expect(screen.queryByText("Project approval revoked.")).toBeNull();
});

it("does not access the OS vault on mount or when saving a session", async()=>{
  const vault=vi.fn().mockResolvedValue(undefined);
  render(<SettingsView theme="light" onThemeChange={vi.fn()} onVault={vault} onSaveAiKey={vi.fn()}/>);
  fireEvent.click(screen.getByRole("button",{name:"Save AI profile"}));
  expect(vault).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Load from vault"));
  expect(await screen.findByText("Key loaded for this session.")).toBeTruthy();
  expect(vault).toHaveBeenCalledWith("openai","https://api.openai.com/v1","load");
});

it("restores the provider model and key status without ever filling the password field",async()=>{
  const readProfiles=async()=>[{profileId:"deepseek",enabled:true,secretOriginBound:true,modelId:"saved-model",baseUrl:"https://api.deepseek.com"}];
  render(<SettingsView theme="light" onThemeChange={vi.fn()} readProfiles={readProfiles}
    onTestAiConnection={async()=>{throw "Provider rejected this key.";}}/>);
  expect(await screen.findByDisplayValue("saved-model")).toBeTruthy();
  expect(screen.getByPlaceholderText(/Stored/)).toHaveValue("");
  fireEvent.click(screen.getByRole("button",{name:"Test connection"}));
  expect(await screen.findByText("Provider rejected this key.")).toBeTruthy();
});
