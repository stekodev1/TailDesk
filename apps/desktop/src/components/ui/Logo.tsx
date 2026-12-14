export function LogoMark({ className = "h-5 w-5" }: { className?: string }) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 64 64"
      fill="none"
      className={className}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="td-bg" x1="6" y1="4" x2="58" y2="60" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#162136" />
          <stop offset="100%" stopColor="#090D16" />
        </linearGradient>
        <linearGradient id="td-back" x1="10" y1="12" x2="40" y2="36" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#5EEAD4" />
          <stop offset="100%" stopColor="#14B8A6" />
        </linearGradient>
        <linearGradient id="td-front" x1="24" y1="28" x2="54" y2="52" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#99F6E4" />
          <stop offset="100%" stopColor="#0D9488" />
        </linearGradient>
      </defs>
      <rect x="2" y="2" width="60" height="60" rx="15" fill="url(#td-bg)" stroke="#243247" strokeWidth="1.5" />
      <rect
        x="11"
        y="13"
        width="30"
        height="22"
        rx="5"
        fill="#14B8A6"
        fillOpacity="0.1"
        stroke="url(#td-back)"
        strokeWidth="3.2"
      />
      <rect
        x="23"
        y="29"
        width="30"
        height="22"
        rx="5"
        fill="#0D1422"
        stroke="url(#td-front)"
        strokeWidth="3.2"
      />
      <circle cx="32" cy="32" r="5" fill="#7C5CFF" stroke="#0B0F1A" strokeWidth="1.5" />
      <circle cx="32" cy="32" r="2" fill="#F8FAFC" />
    </svg>
  );
}

export function Wordmark({ className = "text-base" }: { className?: string }) {
  return (
    <span className={`font-bold tracking-[-0.02em] ${className}`}>
      <span className="text-text-primary">Tail</span>
      <span className="text-brand">Desk</span>
    </span>
  );
}
