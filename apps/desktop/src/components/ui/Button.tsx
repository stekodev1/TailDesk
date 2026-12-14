import { ButtonHTMLAttributes, forwardRef } from "react";
import { Loader2 } from "lucide-react";

export type ButtonVariant = "primary" | "secondary" | "ghost" | "danger" | "icon";
export type ButtonSize = "sm" | "md" | "lg";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
}

const variantClasses: Record<ButtonVariant, string> = {
  primary:
    "bg-brand text-brand-on hover:bg-brand-hover active:bg-brand-pressed font-medium",
  secondary:
    "bg-bg-elevated text-text-primary border border-border-strong hover:border-brand font-medium",
  ghost:
    "bg-transparent text-text-secondary hover:bg-bg-elevated hover:text-text-primary font-medium",
  danger:
    "bg-danger text-brand-on hover:opacity-90 font-medium",
  icon:
    "bg-transparent text-text-secondary hover:bg-bg-elevated hover:text-text-primary p-0 justify-center",
};

const sizeClasses: Record<ButtonSize, string> = {
  sm: "h-8 px-3 text-[13px]",
  md: "h-9 px-3.5 text-[14px]",
  lg: "h-11 px-[18px] text-[14px]",
};

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(
  ({ variant = "secondary", size = "md", loading, className = "", disabled, children, ...rest }, ref) => {
    const iconDims = variant === "icon" ? (size === "sm" ? "w-8 h-8" : size === "lg" ? "w-11 h-11" : "w-9 h-9") : sizeClasses[size];
    return (
      <button
        ref={ref}
        disabled={disabled || loading}
        className={`inline-flex items-center gap-2 rounded-md transition-all duration-fast ease-standard active:scale-[0.98] disabled:opacity-45 disabled:pointer-events-none ${variantClasses[variant]} ${iconDims} ${className}`}
        {...rest}
      >
        {loading && <Loader2 className="h-4 w-4 animate-spin" />}
        {children}
      </button>
    );
  }
);
Button.displayName = "Button";
