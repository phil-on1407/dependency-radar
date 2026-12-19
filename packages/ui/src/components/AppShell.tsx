import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import {
  ArrowLeftIcon,
  CloseIcon,
  SearchIcon,
  ChevronDownIcon,
  MonitorIcon,
  MoonIcon,
  PanelLeftIcon,
  PanelRightIcon,
  RadarLogo,
  SunIcon,
} from "../icons/Icons.js";
import { Button } from "./Primitives.js";

export type ThemeMode = "system" | "light" | "dark";

export interface NavItem {
  readonly id: string;
  readonly label: string;
  readonly icon: ReactNode;
  readonly badge?: number | undefined;
  readonly footer?: boolean | undefined;
}

export interface AppShellProps {
  brandName?: string;
  projectName?: string | undefined;
  navItems: readonly NavItem[];
  activeNavId: string;
  onSelectNav: (id: string) => void;
  toolbarTitle: ReactNode;
  compactRail?: boolean;
  onFind?: ((query: string) => void) | undefined;
  onChooseProject?: () => void;
  toolbarMeta?: ReactNode;
  primaryAction?: ReactNode;
  inspectorTitle?: string;
  inspectorContent?: ReactNode;
  inspectorOpen: boolean;
  onInspectorOpenChange: (open: boolean) => void;
  statusLeft: ReactNode;
  statusRight?: ReactNode;
  theme: ThemeMode;
  onThemeChange: (theme: ThemeMode) => void;
  children: ReactNode;
}

const STORAGE_RAIL_KEY = "radar.layout.railCollapsed";
const STORAGE_INSPECTOR_KEY = "radar.layout.inspectorWidth";
const DEFAULT_INSPECTOR_WIDTH = 352;
const MIN_INSPECTOR_WIDTH = 280;
const MAX_INSPECTOR_WIDTH = 520;

function readInitialWidth(): number {
  try {
    const raw = window.localStorage.getItem(STORAGE_INSPECTOR_KEY);
    if (!raw) return DEFAULT_INSPECTOR_WIDTH;
    const parsed = Number(raw);
    if (Number.isFinite(parsed) && parsed >= MIN_INSPECTOR_WIDTH && parsed <= MAX_INSPECTOR_WIDTH) {
      return parsed;
    }
  } catch {
    // Ignore storage access errors in restricted webviews.
  }
  return DEFAULT_INSPECTOR_WIDTH;
}

function readInitialRailCollapsed(): boolean {
  try {
    return window.localStorage.getItem(STORAGE_RAIL_KEY) === "true";
  } catch {
    return false;
  }
}

export function AppShell({
  brandName = "Dependency Radar",
  projectName,
  navItems,
  activeNavId,
  onSelectNav,
  toolbarTitle,
  compactRail = false,
  onFind,
  onChooseProject,
  toolbarMeta,
  primaryAction,
  inspectorTitle = "Risk inspector",
  inspectorContent,
  inspectorOpen,
  onInspectorOpenChange,
  statusLeft,
  statusRight,
  theme,
  onThemeChange,
  children,
}: AppShellProps) {
  const [viewportWidth, setViewportWidth] = useState<number>(() =>
    typeof window !== "undefined" ? window.innerWidth : 1440,
  );
  const [userRailCollapsed, setUserRailCollapsed] = useState<boolean>(readInitialRailCollapsed);
  const [inspectorWidth, setInspectorWidth] = useState<number>(readInitialWidth);
  const inspectorTriggerRef = useRef<HTMLButtonElement | null>(null);
  const closeButtonRef = useRef<HTMLButtonElement | null>(null);
  const dragStartRef = useRef<{ x: number; width: number } | null>(null);

  useEffect(() => {
    const onResize = () => setViewportWidth(window.innerWidth);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  useLayoutEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
  }, [theme]);

  const isSinglePane = viewportWidth < 720;
  const isDrawerMode = viewportWidth < 960;
  const search = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const focus = (e: KeyboardEvent) => {
      if (search.current && (e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        search.current.focus();
        search.current.select();
      }
    };
    window.addEventListener("keydown", focus);
    return () => window.removeEventListener("keydown", focus);
  }, []);
  const effectiveRailCollapsed = viewportWidth < 1200 || compactRail || userRailCollapsed;
  const showRail = !isSinglePane || !inspectorOpen;
  const railWidthPx = isSinglePane ? 56 : effectiveRailCollapsed ? 56 : 212;

  const persistInspectorWidth = useCallback((next: number) => {
    const clamped = Math.max(MIN_INSPECTOR_WIDTH, Math.min(MAX_INSPECTOR_WIDTH, Math.round(next)));
    setInspectorWidth(clamped);
    try {
      window.localStorage.setItem(STORAGE_INSPECTOR_KEY, String(clamped));
    } catch {
      // Ignore storage errors.
    }
  }, []);

  const toggleRail = useCallback(() => {
    setUserRailCollapsed((prev) => {
      const next = !prev;
      try {
        window.localStorage.setItem(STORAGE_RAIL_KEY, String(next));
      } catch {
        // Ignore storage errors.
      }
      return next;
    });
  }, []);

  const resetLayout = useCallback(() => {
    setUserRailCollapsed(false);
    persistInspectorWidth(DEFAULT_INSPECTOR_WIDTH);
    try {
      window.localStorage.setItem(STORAGE_RAIL_KEY, "false");
    } catch {
      // Ignore storage errors.
    }
  }, [persistInspectorWidth]);

  // Close drawer with Escape and restore focus to the toggle button.
  useEffect(() => {
    if (!inspectorOpen || !isDrawerMode) return;
    closeButtonRef.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onInspectorOpenChange(false);
        inspectorTriggerRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [inspectorOpen, isDrawerMode, onInspectorOpenChange]);

  const handleResizerPointerDown = (event: React.PointerEvent<HTMLButtonElement>) => {
    event.preventDefault();
    dragStartRef.current = { x: event.clientX, width: inspectorWidth };
    const onMove = (moveEvent: PointerEvent) => {
      if (!dragStartRef.current) return;
      const delta = dragStartRef.current.x - moveEvent.clientX;
      persistInspectorWidth(dragStartRef.current.width + delta);
    };
    const onUp = () => {
      dragStartRef.current = null;
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  const handleResizerKeyDown = (event: React.KeyboardEvent<HTMLButtonElement>) => {
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      persistInspectorWidth(inspectorWidth + 16);
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      persistInspectorWidth(inspectorWidth - 16);
    } else if (event.key === "Home") {
      event.preventDefault();
      resetLayout();
    }
  };

  const primaryNav = navItems.filter((item) => !item.footer);
  const footerNav = navItems.filter((item) => item.footer);

  const gridColumns = isDrawerMode
    ? showRail
      ? `${railWidthPx}px minmax(0, 1fr)`
      : "minmax(0, 1fr)"
    : inspectorOpen && inspectorContent
      ? `${railWidthPx}px minmax(0, 1fr) 5px ${inspectorWidth}px`
      : `${railWidthPx}px minmax(0, 1fr)`;

  return (
    <div className="radar-shell" data-testid="app-shell" data-view={activeNavId} data-compact={effectiveRailCollapsed}>
      <header className="radar-toolbar">
        <div className="radar-toolbar-left">
          <div className="radar-wordmark"><RadarLogo size={32}/><span>{brandName}</span></div>
          {viewportWidth >= 1200 && !compactRail && (
            <Button
              variant="icon"
              aria-label={effectiveRailCollapsed ? "Expand navigation rail" : "Collapse navigation rail"}
              title={effectiveRailCollapsed ? "Expand navigation rail" : "Collapse navigation rail"}
              onClick={toggleRail}
            >
              <PanelLeftIcon size={16} />
            </Button>
          )}
          {projectName && onChooseProject ? (
            <button type="button" className="project-switch" title="Switch project" onClick={onChooseProject}>
              <span className="radar-toolbar-title">{toolbarTitle}</span><ChevronDownIcon size={15}/>
            </button>
          ) : projectName ? <div className="radar-toolbar-title">{toolbarTitle}</div> : null}
          {toolbarMeta}
        </div>

        <div className="radar-toolbar-right">
          {onFind && <form className="top-search" role="search" onSubmit={e=>{
            e.preventDefault();
            onFind(search.current?.value.trim() ?? "");
          }}>
            <SearchIcon size={17}/>
            <input type="search" ref={search} placeholder="Search" aria-label="Search dependencies" aria-keyshortcuts="Meta+k Control+k" />
            <kbd>⌘ K</kbd>
          </form>}
          <div className="radar-theme-switch" role="group" aria-label="Appearance theme">
            <button
              type="button"
              className="radar-theme-btn"
              aria-label="Use system theme"
              aria-pressed={theme === "system"}
              title="System theme"
              onClick={() => onThemeChange("system")}
            >
              <MonitorIcon size={14} />
            </button>
            <button
              type="button"
              className="radar-theme-btn"
              aria-label="Use light theme"
              aria-pressed={theme === "light"}
              title="Light theme"
              onClick={() => onThemeChange("light")}
            >
              <SunIcon size={14} />
            </button>
            <button
              type="button"
              className="radar-theme-btn"
              aria-label="Use dark theme"
              aria-pressed={theme === "dark"}
              title="Dark theme"
              onClick={() => onThemeChange("dark")}
            >
              <MoonIcon size={14} />
            </button>
          </div>

          {inspectorContent && (
            <button
              ref={inspectorTriggerRef}
              type="button"
              className="radar-btn radar-btn-ghost radar-btn-icon"
              aria-label={inspectorOpen ? "Hide inspector" : "Show inspector"}
              aria-expanded={inspectorOpen}
              title={inspectorOpen ? "Hide inspector" : "Show inspector"}
              onClick={() => onInspectorOpenChange(!inspectorOpen)}
            >
              <PanelRightIcon size={16} />
            </button>
          )}

          {primaryAction}
        </div>
      </header>

      <div className="radar-shell-body" style={{ gridTemplateColumns: gridColumns }}>
        {showRail && (
          <nav
            className="radar-rail"
            aria-label="Primary navigation"
            style={{ width: `${railWidthPx}px` }}
          >
            <ul className="radar-nav-list">
              {primaryNav.map((item) => {
                const active = item.id === activeNavId;
                return (
                  <li key={item.id}>
                    <button
                      type="button"
                      className="radar-nav-item"
                      aria-current={active ? "page" : undefined}
                      aria-label={item.label}
                      title={effectiveRailCollapsed || isSinglePane ? item.label : undefined}
                      onClick={() => onSelectNav(item.id)}
                    >
                      <span style={{ display: "inline-flex", flexShrink: 0 }}>{item.icon}</span>
                      {!effectiveRailCollapsed && !isSinglePane && (
                        <>
                          <span>{item.label}</span>
                          {typeof item.badge === "number" && item.badge > 0 && (
                            <span className="radar-nav-badge" aria-label={`${item.badge} items`}>
                              {item.badge}
                            </span>
                          )}
                        </>
                      )}
                    </button>
                  </li>
                );
              })}
            </ul>

            <div className="radar-rail-footer">
              {footerNav.map((item) => {
                const active = item.id === activeNavId;
                return (
                  <button
                    key={item.id}
                    type="button"
                    className="radar-nav-item"
                    aria-current={active ? "page" : undefined}
                    aria-label={item.label}
                    title={effectiveRailCollapsed || isSinglePane ? item.label : undefined}
                    onClick={() => onSelectNav(item.id)}
                  >
                    <span style={{ display: "inline-flex", flexShrink: 0 }}>{item.icon}</span>
                    {!effectiveRailCollapsed && !isSinglePane && <span>{item.label}</span>}
                  </button>
                );
              })}
            </div>
          </nav>
        )}

        <div className="radar-main-column">
          <main key={activeNavId} className="radar-main-scroll">{children}</main>
        </div>

        {!isDrawerMode && inspectorOpen && inspectorContent && (
          <>
            <button
              type="button"
              className="radar-resizer"
              aria-label="Resize inspector panel"
              title="Drag or use left and right arrows to resize. Press Home to reset layout."
              onPointerDown={handleResizerPointerDown}
              onKeyDown={handleResizerKeyDown}
            />
            <aside className="radar-inspector" aria-label={inspectorTitle} style={{ width: `${inspectorWidth}px` }}>
              <div className="radar-inspector-header">
                <span>{inspectorTitle}</span>
                <Button
                  variant="ghost"
                  style={{ fontSize: "12px", minHeight: "26px", padding: "0 8px" }}
                  onClick={resetLayout}
                  title="Restore default panel widths"
                >
                  Reset layout
                </Button>
                <Button variant="icon" aria-label="Close inspector" onClick={() => onInspectorOpenChange(false)}><CloseIcon size={18}/></Button>
              </div>
              <div className="radar-inspector-body">{inspectorContent}</div>
            </aside>
          </>
        )}

        {isDrawerMode && inspectorOpen && inspectorContent && (
          <>
            <div
              className="radar-drawer-backdrop"
              aria-hidden="true"
              onClick={() => {
                onInspectorOpenChange(false);
                inspectorTriggerRef.current?.focus();
              }}
            />
            <aside
              className="radar-inspector radar-inspector-drawer"
              role="dialog"
              aria-modal="true"
              aria-label={inspectorTitle}
            >
              <div className="radar-inspector-header">
                <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  {isSinglePane && (
                    <Button
                      variant="icon"
                      aria-label="Back to main view"
                      onClick={() => {
                        onInspectorOpenChange(false);
                        inspectorTriggerRef.current?.focus();
                      }}
                    >
                      <ArrowLeftIcon size={16} />
                    </Button>
                  )}
                  <span>{inspectorTitle}</span>
                </div>
                <button
                  ref={closeButtonRef}
                  type="button"
                  className="radar-btn radar-btn-ghost radar-btn-icon"
                  aria-label="Close inspector"
                  onClick={() => {
                    onInspectorOpenChange(false);
                    inspectorTriggerRef.current?.focus();
                  }}
                >
                  <CloseIcon size={16} />
                </button>
              </div>
              <div className="radar-inspector-body">{inspectorContent}</div>
            </aside>
          </>
        )}
      </div>

      <footer className="radar-status-bar" role="status" aria-live="polite">
        <div className="radar-status-left">{statusLeft}</div>
        <div className="radar-status-right">{statusRight}</div>
      </footer>
    </div>
  );
}
