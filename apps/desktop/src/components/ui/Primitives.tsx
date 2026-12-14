import { useState } from "react";
import { Check, Copy } from "lucide-react";
import { useTranslation } from "react-i18next";

export function IdDisplay({ formattedId }: { formattedId: string }) {
  const { t } = useTranslation();
  const [copied, setCopied] = useState(false);

  const handleCopy = () => {
    void navigator.clipboard?.writeText(formattedId.replace(/\s+/g, ""));
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="flex items-center justify-between gap-2">
      <span className="whitespace-nowrap font-mono text-[20px] font-semibold leading-8 tracking-[0.03em] text-text-primary">
        {formattedId}
      </span>
      <button
        type="button"
        onClick={handleCopy}
        aria-label={copied ? t("app.copied") : t("app.copyId")}
        className="inline-flex h-8 w-8 items-center justify-center rounded-md text-text-secondary transition-colors duration-fast hover:bg-bg-elevated hover:text-brand"
      >
        {copied ? <Check className="h-4 w-4 text-success" /> : <Copy className="h-4 w-4" />}
      </button>
    </div>
  );
}

export function Kbd({ children }: { children: string }) {
  return (
    <kbd className="rounded-sm border border-border-strong bg-bg-sunken px-1.5 py-0.5 font-mono text-[12px] text-text-secondary">
      {children}
    </kbd>
  );
}

export function Toggle({
  checked,
  onChange,
  label,
  description,
  disabled = false,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
  description?: string;
  disabled?: boolean;
}) {
  return (
    <label className={`flex items-center justify-between gap-4 ${disabled ? "opacity-60" : "cursor-pointer"}`}>
      <div className="min-w-0">
        <div className="text-[14px] font-medium text-text-primary">{label}</div>
        {description && <div className="text-[13px] text-text-secondary">{description}</div>}
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => !disabled && onChange(!checked)}
        className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors duration-fast ${
          checked ? "bg-brand" : "bg-border-strong"
        }`}
      >
        <span
          className={`inline-block h-4 w-4 transform rounded-full bg-bg-base transition-transform duration-fast ${
            checked ? "translate-x-[18px]" : "translate-x-0.5"
          }`}
        />
      </button>
    </label>
  );
}
