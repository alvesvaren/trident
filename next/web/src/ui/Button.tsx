import { cva, type VariantProps } from "class-variance-authority";
import type { ButtonHTMLAttributes } from "react";

const button = cva(
  "inline-flex items-center justify-center gap-1.5 rounded border border-control-border bg-control text-control-text transition-colors hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent disabled:opacity-50",
  {
    variants: {
      variant: {
        icon: "size-8",
        toolbar: "h-8 px-3 font-mono text-xs",
      },
    },
    defaultVariants: { variant: "toolbar" },
  },
);

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & VariantProps<typeof button>;

export function Button({ variant, className, type = "button", ...props }: ButtonProps) {
  return <button type={type} className={button({ variant, className })} aria-label={props.title} {...props} />;
}
