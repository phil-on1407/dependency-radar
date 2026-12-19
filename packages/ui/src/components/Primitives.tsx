import type { ButtonHTMLAttributes, InputHTMLAttributes, ReactNode, Ref } from "react";
import { SearchIcon } from "../icons/Icons.js";

export type ButtonVariant = "primary" | "secondary" | "ghost" | "icon";

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  children: ReactNode;
}

export function Button({
  variant = "secondary",
  className = "",
  type = "button",
  children,
  ...props
}: ButtonProps) {
  const variantClass =
    variant === "icon" ? "radar-btn radar-btn-ghost radar-btn-icon" : `radar-btn radar-btn-${variant}`;
  return (
    <button type={type} className={`${variantClass} ${className}`.trim()} {...props}>
      {children}
    </button>
  );
}

export type BadgeTone = "critical" | "warning" | "success" | "unknown" | "sample";

export interface StatusBadgeProps {
  tone: BadgeTone;
  children: ReactNode;
  icon?: ReactNode;
}

export function StatusBadge({ tone, children, icon }: StatusBadgeProps) {
  return (
    <span className={`radar-badge radar-badge-${tone}`}>
      {icon}
      <span>{children}</span>
    </span>
  );
}

export interface SearchInputProps extends InputHTMLAttributes<HTMLInputElement> {
  inputRef?: Ref<HTMLInputElement>;
}

export function SearchInput({ inputRef, className = "", ...props }: SearchInputProps) {
  return (
    <div className="radar-search-wrap">
      <span className="radar-search-icon">
        <SearchIcon size={15} />
      </span>
      <input
        ref={inputRef}
        type="search"
        className={`radar-input radar-input-search ${className}`.trim()}
        {...props}
      />
    </div>
  );
}

export interface VirtualRowProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  selected?: boolean;
  compact?: boolean;
  children: ReactNode;
}

export function VirtualRow({
  selected = false,
  compact = false,
  className = "",
  type = "button",
  children,
  ...props
}: VirtualRowProps) {
  return (
    <button
      type={type}
      role="option"
      aria-selected={selected}
      className={`radar-row ${compact ? "radar-row-compact" : ""} ${className}`.trim()}
      {...props}
    >
      {children}
    </button>
  );
}

export function Skeleton({ width = "100%", height = 14 }: { width?: string | number; height?: number }) {
  return (
    <div
      className="radar-skeleton"
      style={{ width, height }}
      aria-hidden="true"
    />
  );
}

export interface EmptyStateProps {
  title: string;
  description: string;
  action?: ReactNode;
}

export function EmptyState({ title, description, action }: EmptyStateProps) {
  return (
    <div className="radar-empty" role="status">
      <h2 style={{ margin: 0, fontSize: "16px", lineHeight: "24px", fontWeight: 600 }}>{title}</h2>
      <p style={{ margin: 0, fontSize: "13px", lineHeight: "20px", color: "var(--radar-subtle)", maxWidth: "420px" }}>
        {description}
      </p>
      {action && <div style={{ marginTop: "6px" }}>{action}</div>}
    </div>
  );
}

export type CalloutTone = "neutral" | "warning" | "critical" | "success";

export interface CalloutProps {
  tone?: CalloutTone;
  title: string;
  description?: ReactNode;
  icon?: ReactNode;
  action?: ReactNode;
}

export function Callout({ tone = "neutral", title, description, icon, action }: CalloutProps) {
  const toneClass = tone === "neutral" ? "" : `radar-callout-${tone}`;
  return (
    <div className={`radar-callout ${toneClass}`.trim()} role="status">
      {icon && <span style={{ flexShrink: 0, marginTop: "2px", display: "inline-flex" }}>{icon}</span>}
      <div style={{ flex: 1, minWidth: 0 }}>
        <div style={{ fontWeight: 600 }}>{title}</div>
        {description && <div style={{ marginTop: "2px", opacity: 0.92 }}>{description}</div>}
      </div>
      {action && <div style={{ flexShrink: 0 }}>{action}</div>}
    </div>
  );
}
