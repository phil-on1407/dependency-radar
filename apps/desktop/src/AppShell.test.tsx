import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { AppShell, DependenciesIcon, OverviewIcon, type ThemeMode } from "@philon-radar/ui";
import { useState } from "react";

function TestHarness({ initialWidth }: { initialWidth: number }) {
  const [active, setActive] = useState("overview");
  const [open, setOpen] = useState(true);
  const [theme, setTheme] = useState<ThemeMode>("light");
  if (window.innerWidth !== initialWidth) {
    Object.defineProperty(window, "innerWidth", { writable: true, configurable: true, value: initialWidth });
  }
  return (
    <AppShell
      projectName="shop-demo"
      navItems={[
        { id: "overview", label: "Overview", icon: <OverviewIcon size={16} /> },
        { id: "deps", label: "Dependencies", icon: <DependenciesIcon size={16} /> },
      ]}
      activeNavId={active}
      onSelectNav={setActive}
      toolbarTitle="shop-demo / package-lock.json"
      inspectorTitle="Risk inspector"
      inspectorContent={<div>Inspector body content</div>}
      inspectorOpen={open}
      onInspectorOpenChange={setOpen}
      statusLeft={<span>Sample mode</span>}
      statusRight={<span>npm / Lockfile v3</span>}
      theme={theme}
      onThemeChange={setTheme}
    >
      <div>Main workspace content</div>
    </AppShell>
  );
}

describe("AppShell responsive & accessible behavior", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("switches theme modes cleanly on documentElement", () => {
    render(<TestHarness initialWidth={1440} />);
    fireEvent.click(screen.getByRole("button", { name: "Use dark theme" }));
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    fireEvent.click(screen.getByRole("button", { name: "Use system theme" }));
    expect(document.documentElement.getAttribute("data-theme")).toBe("system");
  });

  it("renders inspector as overlay drawer at 800px and closes on Escape restoring focus", () => {
    Object.defineProperty(window, "innerWidth", { writable: true, configurable: true, value: 800 });
    render(<TestHarness initialWidth={800} />);
    const dialog = screen.getByRole("dialog", { name: "Risk inspector" });
    expect(dialog).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "Risk inspector" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Show inspector" })).toHaveFocus();
  });

  it("supports keyboard resizing and reset layout persistence at 1440px", () => {
    Object.defineProperty(window, "innerWidth", { writable: true, configurable: true, value: 1440 });
    render(<TestHarness initialWidth={1440} />);
    const resizer = screen.getByRole("button", { name: "Resize inspector panel" });
    fireEvent.keyDown(resizer, { key: "ArrowLeft" });
    expect(window.localStorage.getItem("radar.layout.inspectorWidth")).toBe("368");
    fireEvent.click(screen.getByRole("button", { name: "Reset layout" }));
    expect(window.localStorage.getItem("radar.layout.inspectorWidth")).toBe("352");
  });
});
