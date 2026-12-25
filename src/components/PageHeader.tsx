import type { ReactNode } from "react";

interface PageHeaderProps {
  kicker: string;
  kickerTail?: string;
  title: ReactNode;
  lede?: ReactNode;
  size?: "lg" | "md";
}

export function PageHeader({ kicker, kickerTail, title, lede, size = "lg" }: PageHeaderProps) {
  return (
    <header className="page-head">
      <p className="kicker">
        <span className="kicker__dot" aria-hidden="true" />
        <span>{kicker}</span>
        {kickerTail ? (
          <>
            <span className="kicker__sep" aria-hidden="true">
              /
            </span>
            <span className="kicker__strong">{kickerTail}</span>
          </>
        ) : null}
      </p>
      <h1 className={`display${size === "md" ? " display--md" : ""}`}>{title}</h1>
      {lede ? <p className="lede">{lede}</p> : null}
    </header>
  );
}
