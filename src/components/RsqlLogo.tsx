import rsqlIcon from "@/assets/rsql-icon.png";
import { cn } from "@/lib/utils";

export type RsqlLogoVariant = "symbol" | "horizontal" | "stacked" | "wordmark";
export type RsqlLogoSize = "sm" | "md" | "lg";

export type RsqlLogoProps = {
  variant?: RsqlLogoVariant;
  size?: RsqlLogoSize;
  showTagline?: boolean;
  className?: string;
};

const SYMBOL_SIZE_CLASSES: Record<RsqlLogoSize, string> = {
  sm: "size-5",
  md: "size-8",
  lg: "size-16",
};

const WORDMARK_SIZE_CLASSES: Record<RsqlLogoSize, string> = {
  sm: "text-base",
  md: "text-xl",
  lg: "text-2xl",
};

const TAGLINE_SIZE_CLASSES: Record<RsqlLogoSize, string> = {
  sm: "text-[9px]",
  md: "text-[10px]",
  lg: "text-[11px]",
};

function RsqlSymbol({
  size,
  className,
}: {
  size: RsqlLogoSize;
  className?: string;
}) {
  return (
    <img
      src={rsqlIcon}
      alt=""
      aria-hidden="true"
      draggable={false}
      className={cn(
        "shrink-0 object-contain select-none",
        SYMBOL_SIZE_CLASSES[size],
        className
      )}
    />
  );
}

function RsqlWordmark({
  size,
  showTagline,
  centered = false,
}: {
  size: RsqlLogoSize;
  showTagline: boolean;
  centered?: boolean;
}) {
  return (
    <span
      className={cn(
        "flex flex-col leading-none select-none",
        centered ? "items-center text-center" : "items-start text-left",
        showTagline ? "gap-1" : "gap-0"
      )}
    >
      <span
        className={cn(
          "font-semibold tracking-tight text-foreground",
          WORDMARK_SIZE_CLASSES[size]
        )}
      >
        rSQL
      </span>
      {showTagline ? (
        <span
          className={cn(
            "font-medium uppercase tracking-[0.22em] text-muted-foreground",
            TAGLINE_SIZE_CLASSES[size]
          )}
        >
          MODERN SQL IDE
        </span>
      ) : null}
    </span>
  );
}

export function RsqlLogo({
  variant = "horizontal",
  size = "md",
  showTagline = true,
  className,
}: RsqlLogoProps) {
  if (variant === "symbol") {
    return <RsqlSymbol size={size} className={className} />;
  }

  if (variant === "wordmark") {
    return (
      <span className={cn("inline-flex", className)}>
        <RsqlWordmark size={size} showTagline={showTagline} />
      </span>
    );
  }

  if (variant === "stacked") {
    return (
      <span
        className={cn(
          "inline-flex flex-col items-center justify-center gap-2.5",
          className
        )}
      >
        <RsqlSymbol size={size} />
        <RsqlWordmark size={size} showTagline={showTagline} centered />
      </span>
    );
  }

  return (
    <span className={cn("inline-flex items-center gap-2.5", className)}>
      <RsqlSymbol size={size} />
      <RsqlWordmark size={size} showTagline={showTagline} />
    </span>
  );
}
